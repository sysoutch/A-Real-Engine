//! The graphics card's programs. Each one is built when it is first needed.

use rustc_hash::FxHashMap;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::cell::{OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::ahead::ShaderList;
use super::aside::{Aside, Started};
#[cfg(not(target_arch = "wasm32"))]
use super::crew::Crew;
use super::features::{Features, GroundParts};
use super::gpu::{Instance, LineVertex, DEPTH, DEPTH_STENCIL};
use super::own_shader::{Part, EXTRAS_WITH_BONES, EXTRA_PLACES};
use super::packed::Packed;
use super::stencil::Stencil;
use super::{
    shaders, BoneWeights, Detail, Material, Quality, QualityLevel, QualityPart, Shader,
    ShaderProblem, Surface, Transparency, ViewMode,
};

/// A shader file that a material brings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub(super) enum Own {
    /// The engine's own.
    None,
    /// It has a mistake, so something else is shown that nobody overlooks.
    Broken,
    Shader {
        /// See `Shader::identity`.
        version: u64,
        /// Moves corners, so shadows and the scene depth need it too.
        bends: bool,
        /// Leaves out pixels by itself.
        cuts: bool,
        /// How many vectors it reads for every corner, see
        /// [`Mesh::extras`](super::Mesh::extras).
        extras: u8,
        /// A whole program, which passes other values from corners to pixels
        /// than those of the engine.
        whole: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub(super) enum Blend {
    None,
    Cutout,
    Alpha,
    /// Adds its light to what is behind it.
    Add,
}

impl Blend {
    /// Shows what is behind it.
    pub fn is_see_through(self) -> bool {
        matches!(self, Self::Alpha | Self::Add)
    }
}

/// The parts of a material and its object that need a program of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub(super) struct Look {
    pub surface: Surface,
    pub blend: Blend,
    /// See-through, and still hides what lies behind it.
    pub covers: bool,
    /// Its own shader changes nothing about its shadow.
    pub plain_shadow: bool,
    pub double_sided: bool,
    /// A negative scale turns triangles around.
    pub mirrored: bool,
    /// Follows bones.
    pub skinned: bool,
    /// Ground whose bumps hide what is behind them. Its program is a lot
    /// larger, so ground without it has one of its own.
    pub relief: bool,
    /// What ground shows. None for a program that can do all of it.
    pub ground: Option<GroundParts>,
    /// Drawn with the small programs that stand in for the usual ones: with the
    /// quality "Lowest", and for ground as other things mirror it.
    pub sketch: bool,
    /// See-through or with holes, and shows its color without light. Pictures
    /// that keep true light mark those pixels, see [`LIGHT`].
    pub picture: bool,
    /// Shows through everything that is in front of it.
    pub on_top: bool,
    /// Shows pictures from all around, see views.rs.
    pub views: bool,
    pub own: Own,
    /// Plain gray or edges only have programs of their own, so that the
    /// usual look pays nothing for them.
    pub view: ViewMode,
    /// How far it is moved in depth: by its slope and by steps, in quarters.
    pub offset: [i16; 2],
    pub stencil: Option<Stencil>,
}

/// Offsets in depth are whole numbers, so that programs can be compared.
const OFFSET_STEPS: f32 = 4.0;

impl Look {
    pub fn new(material: &Material, own: Own, mirrored: bool, skinned: bool) -> Self {
        let blend = match (material.surface, material.transparency) {
            _ if own == Own::Broken => Blend::None,
            (Surface::Lit, Transparency::Blend) if material.adds => Blend::Add,
            (Surface::Lit | Surface::Toon, _) if material.on_top => Blend::Alpha,
            (Surface::Water, _) | (Surface::Lit | Surface::Toon, Transparency::Blend) => {
                Blend::Alpha
            }
            (Surface::Lit | Surface::Toon, Transparency::Cutout(_)) => Blend::Cutout,
            _ if material.is_cut() => Blend::Cutout,
            _ => Blend::None,
        };
        let double_sided = match material.surface {
            Surface::Water | Surface::Grass => true,
            Surface::Lit | Surface::SnowIce | Surface::Ground | Surface::Toon | Surface::Rock => {
                material.double_sided
            }
            // A closed skin, nobody sees its back.
            Surface::Terrain | Surface::Melt => false,
        };
        Self {
            surface: material.surface,
            blend,
            covers: material.covers && blend.is_see_through() && !material.on_top,
            plain_shadow: material.plain_shadow,
            double_sided,
            mirrored,
            // Water and grass have movements of their own.
            skinned: skinned
                && matches!(
                    material.surface,
                    Surface::Lit | Surface::SnowIce | Surface::Toon
                ),
            relief: material.surface == Surface::Ground,
            ground: GroundParts::of(material),
            sketch: false,
            picture: material.surface == Surface::Lit
                && material.unlit
                && !matches!(blend, Blend::None | Blend::Add),
            on_top: material.on_top && blend.is_see_through() && own != Own::Broken,
            views: material.views.is_some() && material.surface == Surface::Lit && own == Own::None,
            own,
            offset: material
                .depth_offset
                .to_array()
                .map(|part| (part * OFFSET_STEPS) as i16),
            view: ViewMode::Material,
            stencil: material.stencil.filter(Stencil::does_something),
        }
    }

    /// Whether it is drawn with the programs in `views.wgsl`.
    fn is_views(self) -> bool {
        self.views && self.view == ViewMode::Material
    }

    /// Which surfaces the quality draws with small programs.
    pub fn sketched(self, quality: &Quality) -> Self {
        let rough = |part| quality.part(part) <= Detail::Low;
        let sketch = quality.level == QualityLevel::Lowest
            && self.own == Own::None
            && match self.surface {
                Surface::Lit | Surface::Rock | Surface::Melt => true,
                Surface::Ground | Surface::Terrain => rough(QualityPart::Ground),
                Surface::SnowIce => rough(QualityPart::Snow),
                Surface::Grass => rough(QualityPart::Plants),
                Surface::Water | Surface::Toon => false,
            };
        Self { sketch, ..self }
    }

    /// The same without the parts that its program does not care about.
    fn for_any_ground(self) -> Self {
        Self {
            ground: None,
            ..self
        }
    }

    /// The program for the line around it. None if its shader file moves the
    /// corners, because the line would stay where they were.
    pub fn outline(&self) -> Option<Pipeline> {
        (!self.bends()).then_some(Pipeline::Outline {
            skinned: self.skinned,
            mirrored: self.mirrored,
        })
    }

    /// The program for its hairs. None if its shader file moves the corners, because they
    /// would stay where they were.
    pub fn fur(&self) -> Option<Pipeline> {
        (!self.bends() && self.own != Own::Broken).then_some(Pipeline::Fur {
            skinned: self.skinned,
            mirrored: self.mirrored,
            double_sided: self.double_sided,
        })
    }

    /// How many vectors its program reads for every corner of the mesh.
    pub fn extras(&self) -> usize {
        match self.own {
            Own::Shader { extras, .. } => extras as usize,
            _ => 0,
        }
    }

    /// Whether its shader file moves the corners of the mesh.
    pub fn bends(&self) -> bool {
        matches!(self.own, Own::Shader { bends: true, .. })
    }

    /// The program for the first step of the picture, which other things
    /// mirror. It is covered later, see `shiny_twice` in `gpu/draws.rs`.
    pub fn mirrored_by_others(self) -> Pipeline {
        Pipeline::Mesh(Self {
            sketch: self.sketch
                || self.surface == Surface::Ground && self.view == ViewMode::Material,
            ..self
        })
    }

    /// How it casts its shadow with [`FullShadow`](super::FullShadow).
    pub fn solid(self) -> Self {
        let blend = match self.own {
            Own::Shader { cuts: true, .. } => Blend::Cutout,
            _ if self.blend.is_see_through() => Blend::None,
            _ => self.blend,
        };
        Self {
            blend,
            covers: false,
            on_top: false,
            ..self
        }
    }

    /// The program for its shadow, if it has one.
    pub fn shadow(&self) -> Option<Pipeline> {
        let parts = self.solid_parts()?;
        if self.plain_shadow && parts.own().is_some() {
            return Some(Pipeline::Shadow {
                cutout: false,
                skinned: self.skinned,
                views: false,
            });
        }
        Some(parts)
    }

    /// What is left of it once its own shader moved it and cut into it.
    fn solid_parts(&self) -> Option<Pipeline> {
        let solid = matches!(
            self.surface,
            Surface::Lit
                | Surface::SnowIce
                | Surface::Ground
                | Surface::Toon
                | Surface::Terrain
                | Surface::Rock
                | Surface::Melt
        );
        let cutout = self.blend == Blend::Cutout;
        (solid && !self.blend.is_see_through()).then_some(match self.own {
            Own::Shader {
                version,
                bends,
                cuts,
                extras,
                ..
            } if bends || cutout => Pipeline::OwnDepth {
                shader: version,
                extras,
                cutout: cutout || cuts,
                skinned: self.skinned,
                shadow: true,
                objects: false,
            },
            _ => Pipeline::Shadow {
                cutout,
                skinned: self.skinned,
                views: self.views,
            },
        })
    }

    /// The program that draws it into the scene depth, if it is solid.
    /// `objects` also writes down which thing every pixel belongs to.
    pub fn depth(&self, objects: bool) -> Option<Pipeline> {
        if self.surface == Surface::Grass {
            return Some(Pipeline::Depth {
                cutout: false,
                skinned: false,
                views: false,
                grass: true,
                objects,
            });
        }
        self.solid_parts().map(|shadow| match shadow {
            Pipeline::Shadow {
                cutout,
                skinned,
                views,
            } => Pipeline::Depth {
                cutout,
                skinned,
                views,
                grass: false,
                objects,
            },
            Pipeline::OwnDepth {
                shader,
                extras,
                cutout,
                skinned,
                ..
            } => Pipeline::OwnDepth {
                shader,
                extras,
                cutout,
                skinned,
                shadow: false,
                objects,
            },
            other => other,
        })
    }

    /// Whether drawing only its depth needs its material.
    pub fn depth_reads_material(&self) -> bool {
        self.blend == Blend::Cutout || self.surface == Surface::Grass || self.bends()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(super) enum Pipeline {
    Mesh(Look),
    /// The line around a thing: its far side, a little larger, in one color.
    Outline {
        skinned: bool,
        mirrored: bool,
    },
    /// Hairs on a thing, in layers, see `fur.rs`.
    Fur {
        skinned: bool,
        mirrored: bool,
        double_sided: bool,
    },
    Sprite,
    /// A block of a map, see [`TileBlock`](super::TileBlock).
    Tiles,
    Billboard {
        additive: bool,
    },
    Sky,
    Lines,
    Shadow {
        cutout: bool,
        skinned: bool,
        /// A sprite from all around, whose pixels have a depth of their own.
        views: bool,
    },
    /// Solid things as the camera sees them, without color.
    Depth {
        cutout: bool,
        skinned: bool,
        views: bool,
        /// Blades that the wind moves.
        grass: bool,
        /// Also writes down which thing every pixel belongs to.
        objects: bool,
    },
    /// The shadow or the scene depth of something whose shader file cuts holes
    /// or moves corners.
    OwnDepth {
        /// The version of the file.
        shader: u64,
        extras: u8,
        cutout: bool,
        skinned: bool,
        shadow: bool,
        objects: bool,
    },
    /// Starts a shadow map with the kept shadows of still things.
    StillShadows,
    /// Lets things melt into each other where they touch.
    Seams,
    /// Finds how open the place behind every pixel is.
    Occlusion,
    /// Evens out the grain of [`Pipeline::Occlusion`].
    OcclusionBlur,
    /// One of the three steps that make bright places glow.
    Bloom(BloomStep),
    /// Takes over one side of what is around the camera, see `around.rs`.
    Around,
    /// Finds the light in the air between the camera and everything, at half the
    /// size.
    Air,
    /// Finds how bright the picture is and how far away its middle, in a single pixel
    /// that changes slowly.
    Meter,
    /// Changes the finished picture: the look of the environment, and what
    /// being under water does.
    Finish,
    /// The same at the start of a pass that goes on with an interface.
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(super) enum BloomStep {
    /// Keeps what is bright enough.
    Bright,
    /// Spreads it sideways, then up and down.
    Across,
    Down,
}

impl Pipeline {
    /// Whether it draws things as they look, not only their shadows or depth.
    fn is_look(&self) -> bool {
        matches!(self, Self::Mesh(_))
    }

    /// Whether it draws single things, so that a picture without it only lacks those or their shadows.
    fn is_of_thing(&self) -> bool {
        matches!(
            self,
            Self::Mesh(_)
                | Self::Outline { .. }
                | Self::Fur { .. }
                | Self::Shadow { .. }
                | Self::Depth { .. }
                | Self::OwnDepth { .. }
        )
    }

    /// The shader file it is made from. Then it reads the values and images of
    /// that file too.
    pub fn own(self) -> Option<u64> {
        match self {
            Self::Mesh(Look {
                own: Own::Shader { version, .. },
                view: ViewMode::Material,
                ..
            }) => Some(version),
            Self::OwnDepth { shader, .. } => Some(shader),
            _ => None,
        }
    }

    /// How many vectors it reads for every corner of a mesh, besides those that
    /// all meshes have.
    pub fn extras(self) -> usize {
        match self {
            Self::Mesh(look) if self.own().is_some() => look.extras(),
            Self::OwnDepth { extras, .. } => extras as usize,
            _ => 0,
        }
    }

    /// Which kind of ground it is for.
    /// Ground, terrain and snow are the engine's own. Pages for three.js, which bring a
    /// picture of their surroundings, never have them.
    fn mirrors_picture(self) -> bool {
        let own = |look: Look| {
            matches!(
                look.surface,
                Surface::Ground | Surface::Terrain | Surface::SnowIce
            )
        };
        !matches!(self, Self::Mesh(look) if own(look))
    }

    fn ground(self) -> Option<GroundParts> {
        match self {
            Self::Mesh(look) => look.ground,
            _ => None,
        }
    }

    /// The same ground with puddles, or without.
    fn wet_or_dry(self) -> Option<Self> {
        let Self::Mesh(look) = self else {
            return None;
        };
        let ground = look.ground.map(|ground| GroundParts {
            wet: !ground.wet,
            ..ground
        })?;
        Some(Self::Mesh(Look {
            ground: Some(ground),
            ..look
        }))
    }

    /// Draws into a picture of the scene, which may keep true light.
    fn is_in_scene(self) -> bool {
        match self {
            Self::Mesh(look) => look.view == ViewMode::Material,
            Self::Sprite
            | Self::Tiles
            | Self::Fur { .. }
            | Self::Outline { .. }
            | Self::Billboard { .. }
            | Self::Sky
            | Self::Lines
            | Self::Seams
            | Self::Around
            | Self::Meter
            | Self::Air
            | Self::Bloom(_) => true,
            _ => false,
        }
    }

    /// Which of these its program can use. Only those of pages leave something out:
    /// a page has many, all of them made while the player waits. The engine's own
    /// begin before the scene is there, and most would have to be made twice.
    fn features(self, all: Features) -> Features {
        match self {
            Self::Mesh(Look {
                own: Own::Shader { whole: true, .. },
                view: ViewMode::Material,
                ..
            }) => all,
            _ => Features::ALL,
        }
    }

    /// Smaller programs that can stand in for this one, best first.
    fn simpler(self) -> &'static [&'static str] {
        match self {
            // The small ones do not fit to what its corners pass on.
            Self::Mesh(Look {
                own: Own::Shader { whole: true, .. },
                ..
            }) => &[],
            // Without the shader file, a surface that gets all its color from it
            // would be black or white until then.
            Self::Mesh(look) if self.own().is_some() => match look.surface {
                Surface::Lit | Surface::Toon => &["fs_own_simple"],
                _ => &[],
            },
            Self::Mesh(look) if look.is_views() => &["fs_views_simple"],
            Self::Mesh(look) if look.view == ViewMode::Material => match look.surface {
                Surface::Lit | Surface::Toon => &["fs_lit_simple"],
                Surface::Ground => &["fs_ground_simple", "fs_lit_simple"],
                Surface::SnowIce => &["fs_snow_ice_simple"],
                Surface::Grass => &["fs_grass_simple"],
                Surface::Water => &["fs_water_simple"],
                Surface::Terrain => &["fs_terrain_simple"],
                Surface::Rock | Surface::Melt => &["fs_melt_simple"],
            },
            Self::Sky => &["fs_sky_simple"],
            _ => &[],
        }
    }

    /// Fills the whole picture and needs no depth.
    fn is_screen_pass(self) -> bool {
        matches!(
            self,
            Self::Occlusion
                | Self::OcclusionBlur
                | Self::Bloom(_)
                | Self::Around
                | Self::Meter
                | Self::Air
                | Self::Finish
        )
    }
}

/// Shadow maps. Half the memory of what the picture's own depth needs.
pub(super) const SHADOW: wgpu::TextureFormat = wgpu::TextureFormat::Depth16Unorm;

/// What the openness of every pixel is stored as.
pub(super) const OCCLUSION: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;

/// What the number of the thing at every pixel is stored as, and how much it
/// blends.
pub(super) const OBJECTS: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Pictures that keep how bright things really are. Their alpha is how much of a
/// pixel is light: 0 for sprites and others that only show their own colors.
pub(super) const LIGHT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// What came of something that browsers check on the side.
#[derive(Debug, Clone, Default)]
enum Check {
    #[default]
    Waiting,
    Good,
    Bad(ShaderProblem),
}

type Checked = Arc<Mutex<Check>>;

/// What the entry points read their corners from.
enum Buffers {
    None,
    Mesh,
    Melt,
    Skinned,
    Sprite,
    Line,
}

struct Parts<'a> {
    layout: &'a wgpu::PipelineLayout,
    buffers: Buffers,
    vertex: &'static str,
    fragment: Option<&'static str>,
}

/// A program of the graphics card. With WebGL several pipelines share one, for
/// example with and without blending.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Program {
    /// Of a shader file.
    own: Option<u64>,
    vertex: &'static str,
    fragment: Option<&'static str>,
    relief: bool,
    ground: Option<GroundParts>,
    features: Features,
    /// With WebGPU: the one pipeline that it is for, and its samples.
    exact: Option<(Key, u32)>,
}

/// How far a browser is with a program, see [`Aside`].
enum Progress {
    /// It is the turn of others.
    Queued,
    Running(Started),
    /// Keeps it alive, so that others are made from it in no time.
    Good(wgpu::RenderPipeline),
    Refused,
}

/// A pipeline and the kind of picture it is for.
pub(super) type Key = (Pipeline, bool);

/// How many of the largest programs a browser gets at once. Each needs a lot of
/// memory while it is translated.
const LARGE_AT_ONCE: usize = 3;

/// What is made aside.
struct Later {
    aside: Aside,
    /// The same as the usual one. wgpu remembers which programs did not work,
    /// and those that are started here never do. Not needed with WebGPU.
    shader: Option<wgpu::ShaderModule>,
    programs: HashMap<Program, Progress>,
    /// What is still to be started or finished, and whether it is a large one
    /// that something smaller stands in for.
    open: Vec<(Program, Key, Option<&'static str>, bool)>,
    /// Pipelines that are not made yet, or not from their best program.
    wanted: Vec<Key>,
    /// What the scenes had so far.
    features: Features,
    /// Something that this picture needs is not there.
    missing: bool,
}

/// A pipeline as its thread made it, and what the driver said against it. Without
/// one, the thread broke off.
type Outcome = (Key, u32, Option<(wgpu::RenderPipeline, Option<String>)>);

/// A program that a thread makes, and for how many samples.
type Job = (Key, u32);

/// Makes programs on threads of their own, while the window goes on answering the
/// system. A single one can take many seconds when it is made for the first time.
struct Beside {
    /// How long a picture waits for its programs. `None` makes them at once.
    until: Option<web_time::Instant>,
    /// What this picture needs and does not have.
    asked: Vec<Key>,
    /// How many things this picture draws, and how many of them have no program yet.
    things: (usize, usize),
    /// What threads work on or will soon, and for how many samples.
    running: Vec<Job>,
    /// Those among them that only a list of shaders asked for.
    for_later: Vec<Key>,
    #[cfg(not(target_arch = "wasm32"))]
    crew: Crew<Job>,
    done: (Sender<Outcome>, Receiver<Outcome>),
    /// The last picture had to wait. What no picture needs yet comes later.
    behind: bool,
    /// How long games wait for something new, and what goes missing then.
    patience: Option<(Duration, Without)>,
    /// What games already waited for that long, and what is still not there.
    late: Vec<Key>,
    /// This picture goes on without a few things.
    leaves_out: bool,
    /// Threads take forever.
    #[cfg(test)]
    held: bool,
}

/// What a game does not show when programs take long.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Without {
    /// The whole picture. An image keeps what it showed.
    Picture,
    /// What the programs are for, if that is little.
    Things,
}

impl Default for Beside {
    fn default() -> Self {
        Self {
            until: None,
            asked: Vec::new(),
            things: (0, 0),
            running: Vec::new(),
            for_later: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            crew: Crew::new(most_threads()),
            done: channel(),
            behind: false,
            patience: None,
            late: Vec::new(),
            leaves_out: false,
            #[cfg(test)]
            held: false,
        }
    }
}

impl Beside {
    /// Until when a picture that began to wait at `begun` does so, and whether it goes on
    /// without what is asked for then. It also gets how many things the picture draws, and how
    /// many of them lack their program.
    fn deadline(
        &self,
        begun: web_time::Instant,
        until: web_time::Instant,
        (all, missing): (usize, usize),
    ) -> (web_time::Instant, bool) {
        let Some((patience, without)) = self.patience else {
            return (until, false);
        };
        let looks = self.asked.iter().filter(|key| key.0.is_look()).count();
        let is_little = (looks <= FEW_LOOKS || missing * LITTLE <= all)
            && self.asked.iter().all(|key| key.0.is_of_thing());
        if without == Without::Things && !is_little {
            return (until, false);
        }
        let is_new = self.asked.iter().any(|key| !self.late.contains(key));
        let soon = begun + if is_new { patience } else { Duration::ZERO };
        (soon.min(until), without == Without::Things)
    }

    /// Remembers that this was waited for.
    fn give_up(&mut self) {
        let asked = std::mem::take(&mut self.asked);
        if self.patience.is_some() {
            let new = asked.into_iter().filter(|key| !self.late.contains(key));
            let new: Vec<Key> = new.collect();
            self.late.extend(new);
        }
    }

    /// Whether more of what no picture needs yet may stand in line.
    fn has_room(&self) -> bool {
        self.running.len() < MOST_IN_LINE
    }

    /// Leaves out what no thread has begun.
    #[cfg(not(target_arch = "wasm32"))]
    fn forget(&mut self) {
        let forgotten = self.crew.forget();
        self.running.retain(|job| !forgotten.contains(job));
    }

    #[cfg(target_arch = "wasm32")]
    fn forget(&mut self) {}
}

/// Half of the processor at most, because the rest of the program goes on.
#[cfg(not(target_arch = "wasm32"))]
fn most_threads() -> usize {
    let cores = std::thread::available_parallelism().map_or(2, |cores| cores.get());
    (cores / 2).clamp(1, MOST_THREADS)
}

/// Tells that a program is finished, also if its thread breaks off.
#[cfg(not(target_arch = "wasm32"))]
struct Tell {
    result: Option<Outcome>,
    to: Sender<Outcome>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for Tell {
    fn drop(&mut self) {
        // Nobody listens any more once the renderer is gone.
        self.to.send(self.result.take().expect("told once")).ok();
    }
}

/// The first match of a large game needs hundreds of programs, and a driver that has never seen
/// them takes a tenth of a second for each.
#[cfg(not(target_arch = "wasm32"))]
const MOST_THREADS: usize = 8;

/// So many programs may wait for a thread. A script can be busy for a second before the next
/// picture brings more, and the threads need something to do meanwhile.
const MOST_IN_LINE: usize = 256;

/// So many looks of things can always be left out of a picture for a moment. Their shadows and depths
/// do not count.
const FEW_LOOKS: usize = 6;

/// More looks can too, as in a fight with many new effects, if no more than one of so many things
/// lacks its own. Else a scene has just begun.
const LITTLE: usize = 4;

/// What all programs are made with.
#[derive(Clone)]
struct Maker {
    format: wgpu::TextureFormat,
    main: wgpu::PipelineLayout,
    plain: wgpu::PipelineLayout,
    shadow: wgpu::PipelineLayout,
    shadow_cutout: wgpu::PipelineLayout,
    own: wgpu::PipelineLayout,
    own_depth: wgpu::PipelineLayout,
    still_shadows: wgpu::PipelineLayout,
    occlusion: wgpu::PipelineLayout,
    occlusion_blur: wgpu::PipelineLayout,
    /// How many samples a pixel gets in the main picture.
    samples: u32,
}

/// The programs of a shader file, before they are made for a material.
struct OwnModules {
    /// Which asset it is a version of. None if it was made ahead.
    index: Option<u32>,
    /// How many came before it.
    since: usize,
    /// Its problem was told.
    told: bool,
    shader: Shader,
    picture: OwnPart,
    depth: OwnPart,
    /// [`Later`] wants programs of its own.
    twice: bool,
    checked: Checked,
}

/// One of the two programs. Reading it takes long in browsers, and many things
/// cast no shadow, so it is only made when something asks for it.
#[derive(Default)]
struct OwnPart {
    module: OnceCell<wgpu::ShaderModule>,
    /// The same once more, for [`Later`].
    again: OnceCell<wgpu::ShaderModule>,
    /// What was read for one of them, until the other one has it too.
    read: RefCell<Option<wgpu::naga::Module>>,
}

/// How many versions of a shader file stay ready. The editor shows two worlds,
/// which may have different ones.
const KEPT_VERSIONS: usize = 3;

/// What a future holds that has nothing to wait for.
fn at_once<T>(future: impl std::future::Future<Output = T>) -> Option<T> {
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    match std::pin::pin!(future).poll(&mut context) {
        std::task::Poll::Ready(value) => Some(value),
        std::task::Poll::Pending => None,
    }
}

impl Maker {
    /// The layout and the entry points of a pipeline.
    fn parts(&self, pipeline: Pipeline) -> Parts<'_> {
        let objects = matches!(
            pipeline,
            Pipeline::Depth { objects: true, .. } | Pipeline::OwnDepth { objects: true, .. }
        );
        let (layout, buffers, vertex, fragment) = match pipeline {
            Pipeline::Mesh(look) if pipeline.own().is_some() => {
                let (buffers, vertex) = match look.skinned {
                    true => (Buffers::Skinned, "vs_own_skinned"),
                    false => (Buffers::Mesh, "vs_own"),
                };
                let fragment = match look.surface {
                    Surface::Toon => "fs_own_toon",
                    _ => "fs_own",
                };
                (&self.own, buffers, vertex, Some(fragment))
            }
            Pipeline::OwnDepth {
                cutout, skinned, ..
            } => {
                let (buffers, vertex) = match skinned {
                    true => (Buffers::Skinned, "vs_own_skinned"),
                    false => (Buffers::Mesh, "vs_own"),
                };
                let fragment = match (objects, cutout) {
                    (true, _) => Some("fs_own_object"),
                    (false, true) => Some("fs_own_depth"),
                    (false, false) => None,
                };
                (&self.own_depth, buffers, vertex, fragment)
            }
            Pipeline::Mesh(look) => {
                // Shown plain, it is a mesh like any other.
                let shaded = look.view == ViewMode::Material;
                let (buffers, mesh) = match look.skinned {
                    _ if look.is_views() => (Buffers::Mesh, "vs_views"),
                    true => (Buffers::Skinned, "vs_mesh_skinned"),
                    false if shaded && look.surface == Surface::Rock => (Buffers::Mesh, "vs_rock"),
                    false if shaded && look.surface == Surface::Melt => (Buffers::Melt, "vs_melt"),
                    false => (Buffers::Mesh, "vs_mesh"),
                };
                let (vertex, fragment) = match look.surface {
                    _ if look.own == Own::Broken => (mesh, "fs_broken"),
                    _ if look.is_views() => (mesh, "fs_views"),
                    Surface::Lit => (mesh, "fs_lit"),
                    Surface::Toon => (mesh, "fs_toon"),
                    Surface::Water => ("vs_water", "fs_water"),
                    Surface::SnowIce => (mesh, "fs_snow_ice"),
                    Surface::Grass => ("vs_grass", "fs_grass"),
                    Surface::Ground => (mesh, "fs_ground"),
                    Surface::Terrain => (mesh, "fs_terrain"),
                    Surface::Rock | Surface::Melt => (mesh, "fs_melt"),
                };
                let fragment = match look.view {
                    ViewMode::Material if look.sketch => {
                        pipeline.simpler().first().copied().unwrap_or(fragment)
                    }
                    ViewMode::Material => fragment,
                    ViewMode::Solid => "fs_solid",
                    ViewMode::Wire => "fs_wire",
                };
                (&self.main, buffers, vertex, Some(fragment))
            }
            Pipeline::Outline { skinned, .. } => {
                let (buffers, vertex) = match skinned {
                    true => (Buffers::Skinned, "vs_outline_skinned"),
                    false => (Buffers::Mesh, "vs_outline"),
                };
                (&self.main, buffers, vertex, Some("fs_outline"))
            }
            Pipeline::Fur { skinned, .. } => {
                let (buffers, vertex) = match skinned {
                    true => (Buffers::Skinned, "vs_fur_skinned"),
                    false => (Buffers::Mesh, "vs_fur"),
                };
                (&self.main, buffers, vertex, Some("fs_fur"))
            }
            Pipeline::Sprite => (&self.main, Buffers::Sprite, "vs_sprite", Some("fs_sprite")),
            Pipeline::Tiles => (&self.main, Buffers::Sprite, "vs_tiles", Some("fs_tiles")),
            Pipeline::Billboard { .. } => (
                &self.main,
                Buffers::Sprite,
                "vs_billboard",
                Some("fs_billboard"),
            ),
            Pipeline::Sky => (&self.plain, Buffers::None, "vs_sky", Some("fs_sky")),
            Pipeline::Seams => (&self.plain, Buffers::None, "vs_sky", Some("fs_seams")),
            Pipeline::Lines => (&self.plain, Buffers::Line, "vs_line", Some("fs_line")),
            Pipeline::Around => (&self.plain, Buffers::None, "vs_sky", Some("fs_around")),
            Pipeline::Finish | Pipeline::Below => {
                (&self.main, Buffers::None, "vs_sky", Some("fs_finish"))
            }
            Pipeline::Air => (&self.main, Buffers::None, "vs_sky", Some("fs_air")),
            Pipeline::Meter => (&self.main, Buffers::None, "vs_sky", Some("fs_meter")),
            Pipeline::Bloom(step) => (
                &self.main,
                Buffers::None,
                "vs_sky",
                Some(match step {
                    BloomStep::Bright => "fs_bloom_bright",
                    BloomStep::Across => "fs_bloom_across",
                    BloomStep::Down => "fs_bloom_down",
                }),
            ),
            Pipeline::StillShadows => (
                &self.still_shadows,
                Buffers::None,
                "vs_sky",
                Some("fs_still_shadows"),
            ),
            Pipeline::Occlusion => (
                &self.occlusion,
                Buffers::None,
                "vs_sky",
                Some("fs_occlusion"),
            ),
            Pipeline::OcclusionBlur => (
                &self.occlusion_blur,
                Buffers::None,
                "vs_sky",
                Some("fs_occlusion_blur"),
            ),
            Pipeline::Depth { grass: true, .. } => (
                &self.shadow_cutout,
                Buffers::Mesh,
                "vs_depth_grass",
                objects.then_some("fs_no_object"),
            ),
            Pipeline::Shadow { views: true, .. } | Pipeline::Depth { views: true, .. } => (
                &self.shadow_cutout,
                Buffers::Mesh,
                "vs_views",
                Some(match objects {
                    true => "fs_views_object",
                    false => "fs_views_depth",
                }),
            ),
            Pipeline::Shadow {
                cutout, skinned, ..
            }
            | Pipeline::Depth {
                cutout, skinned, ..
            } => {
                let buffers = match skinned {
                    true => Buffers::Skinned,
                    false => Buffers::Mesh,
                };
                let vertex = match (cutout, skinned) {
                    (false, false) if objects => "vs_object",
                    (false, true) if objects => "vs_object_skinned",
                    (false, false) => "vs_depth",
                    (false, true) => "vs_depth_skinned",
                    (true, false) => "vs_depth_cutout",
                    (true, true) => "vs_depth_cutout_skinned",
                };
                match cutout {
                    true => (
                        &self.shadow_cutout,
                        buffers,
                        vertex,
                        Some(match objects {
                            true => "fs_object_cutout",
                            false => "fs_depth_cutout",
                        }),
                    ),
                    false => {
                        let fragment = objects.then_some("fs_object");
                        (&self.shadow, buffers, vertex, fragment)
                    }
                }
            }
        };
        Parts {
            layout,
            buffers,
            vertex,
            fragment,
        }
    }

    /// The same from another module, or for the other kind of picture.
    fn build_from(
        &self,
        device: &wgpu::Device,
        module: &wgpu::ShaderModule,
        (pipeline, light): (Pipeline, bool),
        simpler: Option<&str>,
        features: Features,
    ) -> wgpu::RenderPipeline {
        let vertex_attributes = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Snorm16x2, 2 => Float32x2, 9 => Unorm8x4
        ];
        let instance_attributes = wgpu::vertex_attr_array![
            3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4,
            7 => Float32x4, 8 => Float32x4
        ];
        let line_attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4];
        let vertices = Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Packed>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &vertex_attributes,
        });
        let instances = Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Instance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &instance_attributes,
        });
        let lines = Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<LineVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &line_attributes,
        });
        let bone_attributes = wgpu::vertex_attr_array![10 => Uint16x4, 11 => Unorm16x4];
        let bones = Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<BoneWeights>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &bone_attributes,
        });
        let heat_attributes = wgpu::vertex_attr_array![10 => Unorm8x4];
        let heat = Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<[u8; 4]>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &heat_attributes,
        });
        const EACH: usize = size_of::<[f32; 4]>();
        let extra_count = pipeline.extras().min(EXTRA_PLACES.len());
        let extra_attributes: [_; EXTRA_PLACES.len()] =
            std::array::from_fn(|at| wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: (at * EACH) as u64,
                shader_location: EXTRA_PLACES[at],
            });
        let extras = |most: usize| {
            (extra_count > 0).then(|| {
                Some(wgpu::VertexBufferLayout {
                    array_stride: (extra_count * EACH) as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &extra_attributes[..extra_count.min(most)],
                })
            })
        };
        let mut mesh_buffers = vec![vertices.clone(), instances.clone()];
        mesh_buffers.extend(extras(EXTRA_PLACES.len()));
        let melt_buffers = [vertices.clone(), instances.clone(), heat];
        let mut skinned_buffers = vec![vertices, instances.clone(), bones];
        skinned_buffers.extend(extras(EXTRAS_WITH_BONES));
        let sprite_buffers = [instances];
        let line_buffers = [lines];

        let alpha = wgpu::BlendState::ALPHA_BLENDING;
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::OVER,
        };
        // The part of the new that counts is set for every picture.
        let part = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Constant,
            dst_factor: wgpu::BlendFactor::OneMinusConstant,
            operation: wgpu::BlendOperation::Add,
        };
        let slowly = wgpu::BlendState {
            color: part,
            alpha: part,
        };
        let shadow = matches!(
            pipeline,
            Pipeline::Shadow { .. } | Pipeline::OwnDepth { shadow: true, .. }
        );
        let still = pipeline == Pipeline::StillShadows;
        // These draw no color.
        let depth_only = still
            || shadow
            || matches!(pipeline, Pipeline::Depth { .. } | Pipeline::OwnDepth { .. });
        let objects = matches!(
            pipeline,
            Pipeline::Depth { objects: true, .. } | Pipeline::OwnDepth { objects: true, .. }
        );
        let cutout = match pipeline {
            Pipeline::Mesh(look) => look.blend == Blend::Cutout,
            Pipeline::Fur { .. } => true,
            _ => false,
        };
        let covers = matches!(pipeline, Pipeline::Mesh(look) if look.covers);
        let Parts {
            layout,
            buffers,
            vertex,
            fragment,
        } = self.parts(pipeline);
        let buffers = match buffers {
            Buffers::None => &[][..],
            Buffers::Mesh => &mesh_buffers[..],
            Buffers::Melt => &melt_buffers[..],
            Buffers::Skinned => &skinned_buffers[..],
            Buffers::Sprite => &sprite_buffers[..],
            Buffers::Line => &line_buffers[..],
        };
        let fragment = simpler.or(fragment);
        let blend = match pipeline {
            Pipeline::Mesh(look) if look.blend == Blend::Alpha => Some(alpha),
            Pipeline::Mesh(look) if look.blend == Blend::Add => Some(additive),
            Pipeline::Billboard { additive: true } => Some(additive),
            Pipeline::Meter => Some(slowly),
            Pipeline::Sprite
            | Pipeline::Tiles
            | Pipeline::Billboard { .. }
            | Pipeline::Lines
            | Pipeline::Seams => Some(alpha),
            _ => None,
        };
        let light = light && pipeline.is_in_scene();
        // What only shows its own colors takes the place of light.
        let hides_light = |blend: Option<wgpu::BlendState>| wgpu::BlendState {
            color: blend.map_or(wgpu::BlendComponent::REPLACE, |blend| blend.color),
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: match blend {
                    Some(_) => wgpu::BlendFactor::OneMinusSrcAlpha,
                    None => wgpu::BlendFactor::Zero,
                },
                operation: wgpu::BlendOperation::Add,
            },
        };
        let is_picture = match pipeline {
            Pipeline::Mesh(look) => look.picture,
            Pipeline::Sprite
            | Pipeline::Tiles
            | Pipeline::Billboard { additive: false }
            | Pipeline::Lines => true,
            _ => false,
        };
        let solid = blend.is_none();
        let blend = match light && is_picture {
            true => Some(hides_light(blend)),
            false => blend,
        };
        let (cull, mirrored) = match pipeline {
            // Edges show from both sides.
            Pipeline::Mesh(look) => (
                !look.double_sided && look.view != ViewMode::Wire,
                look.mirrored,
            ),
            // Its near side is what is left out.
            Pipeline::Outline { mirrored, .. } => (true, !mirrored),
            Pipeline::Fur {
                mirrored,
                double_sided,
                ..
            } => (!double_sided, mirrored),
            _ => (false, false),
        };
        let targets = [Some(wgpu::ColorTargetState {
            format: match pipeline {
                Pipeline::Occlusion | Pipeline::OcclusionBlur => OCCLUSION,
                Pipeline::Depth { .. } | Pipeline::OwnDepth { .. } => OBJECTS,
                _ if light => LIGHT,
                _ => self.format,
            },
            blend,
            // A cutout's alpha only decides how much of a pixel it covers.
            write_mask: if cutout && !(light && is_picture) {
                wgpu::ColorWrites::COLOR
            } else {
                wgpu::ColorWrites::ALL
            },
        })];
        let relief = matches!(pipeline, Pipeline::Mesh(look) if look.relief);
        let ground = pipeline.ground().filter(|_| simpler.is_none());
        let constants =
            [pipeline
                .features(features)
                .constant(relief, ground, pipeline.mirrors_picture())];
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(&format!("{pipeline:?}")),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(vertex),
                compilation_options: Default::default(),
                buffers,
            },
            primitive: wgpu::PrimitiveState {
                topology: match pipeline {
                    Pipeline::Lines => wgpu::PrimitiveTopology::LineList,
                    Pipeline::Mesh(look) if look.view == ViewMode::Wire => {
                        wgpu::PrimitiveTopology::LineList
                    }
                    _ => wgpu::PrimitiveTopology::TriangleList,
                },
                front_face: if mirrored {
                    wgpu::FrontFace::Cw
                } else {
                    wgpu::FrontFace::Ccw
                },
                cull_mode: cull.then_some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: (!pipeline.is_screen_pass()).then(|| wgpu::DepthStencilState {
                format: match depth_only {
                    true if shadow || still => SHADOW,
                    true => DEPTH,
                    false => DEPTH_STENCIL,
                },
                depth_write_enabled: Some(
                    (solid || covers) && !matches!(pipeline, Pipeline::Sky | Pipeline::Below),
                ),
                depth_compare: Some(match pipeline {
                    // Things that mirror are drawn twice, at the same depth.
                    Pipeline::Mesh(look) if look.on_top => wgpu::CompareFunction::Always,
                    Pipeline::Mesh(_) if solid || covers => wgpu::CompareFunction::LessEqual,
                    Pipeline::Mesh(_)
                    | Pipeline::Outline { .. }
                    | Pipeline::Fur { .. }
                    | Pipeline::Shadow { .. }
                    | Pipeline::Depth { .. }
                    | Pipeline::OwnDepth { .. } => wgpu::CompareFunction::Less,
                    Pipeline::Sprite
                    | Pipeline::Tiles
                    | Pipeline::Billboard { .. }
                    | Pipeline::Lines => wgpu::CompareFunction::LessEqual,
                    _ => wgpu::CompareFunction::Always,
                }),
                stencil: match pipeline {
                    Pipeline::Mesh(Look { stencil, .. }) => stencil,
                    _ => None,
                }
                .map_or_else(Default::default, |stencil| stencil.state()),
                bias: if shadow {
                    wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 2.0,
                        clamp: 0.0,
                    }
                } else {
                    match pipeline {
                        // Lines cannot be moved.
                        Pipeline::Mesh(look) if look.view != ViewMode::Wire => {
                            let [slope, steps] = look.offset.map(|part| part as f32 / OFFSET_STEPS);
                            wgpu::DepthBiasState {
                                constant: steps as i32,
                                slope_scale: slope,
                                clamp: 0.0,
                            }
                        }
                        _ => Default::default(),
                    }
                },
            }),
            multisample: wgpu::MultisampleState {
                count: if depth_only || pipeline.is_screen_pass() {
                    1
                } else {
                    self.samples
                },
                // Gives cutouts smooth edges.
                alpha_to_coverage_enabled: cutout && self.samples > 1,
                ..Default::default()
            },
            fragment: fragment.map(|entry| wgpu::FragmentState {
                module,
                entry_point: Some(entry),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &constants,
                    ..Default::default()
                },
                targets: if depth_only && !objects {
                    &[]
                } else {
                    &targets
                },
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

pub(super) struct Pipelines {
    shader: wgpu::ShaderModule,
    /// With WebGL, the driver may refuse a program that others accept.
    may_be_refused: bool,
    maker: Maker,
    /// Those that draw into the scene exist once for each kind of picture: true
    /// for one that keeps true light.
    made: FxHashMap<(Pipeline, bool), wgpu::RenderPipeline>,
    /// By the version of the asset, which only grows.
    modules: HashMap<u64, OwnModules>,
    /// How many there were so far.
    learned: usize,
    /// Programs of shader files that may still turn out to be wrong.
    unsure: HashMap<(Pipeline, bool), Checked>,
    /// The kind of picture that is drawn now.
    light: bool,
    /// Only with WebGL, whose programs take long.
    later: Option<Later>,
    beside: Beside,
}

impl Drop for Pipelines {
    /// Drivers may crash if the program ends while they are at work.
    fn drop(&mut self) {
        self.beside.forget();
        while !self.beside.running.is_empty() {
            match self.beside.done.1.recv() {
                Ok((key, samples, _)) => {
                    let running = &mut self.beside.running;
                    running.retain(|job| *job != (key, samples));
                }
                Err(_) => break,
            }
        }
    }
}

impl Pipelines {
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        globals: &wgpu::BindGroupLayout,
        [shadow, still_shadows]: [&wgpu::BindGroupLayout; 2],
        scene_depth: &wgpu::BindGroupLayout,
        [material, own]: [&wgpu::BindGroupLayout; 2],
        samples: u32,
    ) -> Self {
        let layout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: groups,
                immediate_size: 0,
            })
        };
        let may_be_refused = device.adapter_info().backend == wgpu::Backend::Gl;
        Self {
            shader: device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("shaders"),
                source: wgpu::ShaderSource::Wgsl(shaders::engine(may_be_refused)),
            }),
            may_be_refused,
            maker: Maker {
                format,
                main: layout(&[Some(globals), Some(material)]),
                plain: layout(&[Some(globals)]),
                shadow: layout(&[Some(shadow)]),
                shadow_cutout: layout(&[Some(shadow), Some(material)]),
                own: layout(&[Some(globals), Some(own)]),
                own_depth: layout(&[Some(shadow), Some(own)]),
                still_shadows: layout(&[Some(still_shadows)]),
                occlusion: layout(&[Some(scene_depth)]),
                occlusion_blur: layout(&[Some(scene_depth), Some(material)]),
                samples,
            },
            made: FxHashMap::default(),
            modules: HashMap::new(),
            learned: 0,
            unsure: HashMap::new(),
            light: false,
            later: None,
            beside: Beside::default(),
        }
    }

    /// From now on programs are made aside, and simpler ones stand in for large
    /// ones until then.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub fn make_aside(&mut self, device: &wgpu::Device, aside: Aside) {
        let shader = (!aside.is_exact()).then(|| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("shaders"),
                source: wgpu::ShaderSource::Wgsl(shaders::engine(self.may_be_refused)),
            })
        });
        self.later = Some(Later {
            aside,
            shader,
            programs: HashMap::new(),
            open: Vec::new(),
            wanted: Vec::new(),
            features: Features::NONE,
            missing: false,
        });
    }

    /// Whether the picture has to wait for a program. Asks about everything
    /// since the last time.
    pub fn is_missing(&mut self, device: &wgpu::Device) -> bool {
        let late = self.wait_beside(device);
        self.beside.behind = late;
        let later = self.later.as_mut();
        later.is_some_and(|later| std::mem::take(&mut later.missing)) || late
    }

    /// From now on, pictures wait only so long for programs, until it is called
    /// again. Those that need more are left out, see [`Self::is_missing`].
    pub fn hurry(&mut self, longest: Option<Duration>) {
        // Browsers have ways of their own, and what a driver may refuse is
        // tried one by one.
        let threads = !cfg!(target_arch = "wasm32") && !self.may_be_refused;
        let longest = longest.filter(|_| threads);
        self.beside.until = longest.map(|longest| web_time::Instant::now() + longest);
        self.beside.patience = None;
        if longest.is_none() {
            self.beside.behind = false;
        }
    }

    /// After [`Self::hurry`]: pictures wait only so long for something new, and not once more
    /// for what they waited for before.
    pub fn be_impatient(&mut self, after: Duration, without: Without) {
        self.beside.patience = self.beside.until.map(|_| (after, without));
    }

    /// Whether this picture goes on without some things. [`Self::has`] says which.
    pub fn is_leaving_out(&self) -> bool {
        self.beside.leaves_out
    }

    /// Whether there is a program for this, or one that is known to be wrong.
    pub fn has(&self, pipeline: Pipeline) -> bool {
        self.made.contains_key(&self.key(pipeline))
    }

    /// The same for one kind of picture, whichever is drawn now.
    pub fn has_for(&self, pipeline: Pipeline, light: bool) -> bool {
        let (pipeline, _) = self.key(pipeline);
        let light = light && pipeline.is_in_scene();
        self.made.contains_key(&(pipeline, light))
    }

    /// Chooses the kind of picture without making anything for it.
    pub fn draw_light(&mut self, light: bool) {
        self.light = light;
    }

    /// Whether a picture waits for every program that it needs.
    pub fn waits_for_all(&self) -> bool {
        self.later.is_none() && self.beside.until.is_none()
    }

    /// Whether threads make new programs while pictures go on.
    pub fn makes_beside(&self) -> bool {
        self.beside.until.is_some()
    }

    /// Whether threads are at work on programs that things are drawn with now.
    pub fn is_making_things(&mut self) -> bool {
        self.take_finished();
        let mut coming = self.beside.running.iter().map(|(key, _)| *key);
        let is_for_now = |key: &Key| !self.beside.for_later.contains(key);
        coming.any(|key| key.0.is_of_thing() && key == self.key(key.0) && is_for_now(&key))
    }

    /// Whether threads are still at work. Until they are done, this cannot go away, so they
    /// begin nothing more.
    pub fn is_making(&mut self) -> bool {
        self.beside.forget();
        self.take_finished();
        !self.beside.running.is_empty()
    }

    /// Gives the picture what threads make for it. Returns whether something is
    /// still missing when the time is up.
    fn wait_beside(&mut self, device: &wgpu::Device) -> bool {
        self.take_finished();
        self.beside.leaves_out = false;
        let things = std::mem::take(&mut self.beside.things);
        let Some(until) = self.beside.until else {
            self.beside.asked.clear();
            return false;
        };
        let begun = web_time::Instant::now();
        // Decided once: at the start of a scene much is missing, and all of it is waited for,
        // also the last few.
        let mut deadline = None;
        loop {
            let asked = std::mem::take(&mut self.beside.asked);
            let open = |key: &Key| !self.made.contains_key(key);
            let asked: Vec<Key> = asked.into_iter().filter(open).collect();
            if asked.is_empty() {
                return false;
            }
            for key in &asked {
                self.make_beside(device, *key, true);
            }
            self.beside.asked = asked;
            let (until, goes_on) =
                *deadline.get_or_insert_with(|| self.beside.deadline(begun, until, things));
            let left = until.saturating_duration_since(web_time::Instant::now());
            #[cfg(test)]
            if self.beside.held {
                assert!(goes_on, "waits for {:?}", self.beside.asked);
                self.beside.leaves_out = true;
                return false;
            }
            match self.beside.done.1.recv_timeout(left) {
                Ok(result) => self.take_over(result),
                Err(_) if goes_on => {
                    self.beside.give_up();
                    self.beside.leaves_out = true;
                    return false;
                }
                Err(_) => {
                    // The next picture asks for what it needs.
                    self.beside.give_up();
                    return true;
                }
            }
        }
    }

    /// As if no thread was ever done, until it is called again. Not for a first picture, which waits.
    #[cfg(test)]
    pub fn hold(&mut self, held: bool) {
        self.beside.held = held;
    }

    fn take_finished(&mut self) {
        #[cfg(test)]
        if self.beside.held {
            return;
        }
        while let Ok(result) = self.beside.done.1.try_recv() {
            self.take_over(result);
        }
    }

    fn take_over(&mut self, (key, samples, made): Outcome) {
        let running = &mut self.beside.running;
        running.retain(|job| *job != (key, samples));
        self.beside.late.retain(|late| *late != key);
        self.beside.for_later.retain(|later| *later != key);
        let is_known = |own| self.modules.contains_key(&own);
        let outdated = samples != self.maker.samples || !key.0.own().is_none_or(is_known);
        // One that broke off is asked for again.
        let Some((made, problem)) = made.filter(|_| !outdated) else {
            return;
        };
        if let Some(modules) = key.0.own().and_then(|own| self.modules.get(&own)) {
            let check = match problem {
                None => Check::Good,
                Some(error) => Check::Bad(ShaderProblem {
                    line: None,
                    message: format!("the graphics card does not take it. {error}"),
                }),
            };
            if matches!(check, Check::Bad(_)) {
                *lock(&modules.checked) = check.clone();
            }
            self.unsure.insert(key, Arc::new(Mutex::new(check)));
        }
        self.made.insert(key, made);
    }

    /// Browsers have no such threads, and [`Self::hurry`] does nothing in them.
    #[cfg(target_arch = "wasm32")]
    fn make_beside(&mut self, _: &wgpu::Device, _: Key, _: bool) {}

    /// Lets a thread make a program. What a picture waits for comes first.
    #[cfg(not(target_arch = "wasm32"))]
    fn make_beside(&mut self, device: &wgpu::Device, key: Key, is_urgent: bool) {
        self.beside.for_later.retain(|later| *later != key);
        let job = (key, self.maker.samples);
        if self.beside.running.contains(&job) {
            if is_urgent {
                self.beside.crew.hurry(&job);
            }
            return;
        }
        let (device, maker) = (device.clone(), self.maker.clone());
        let module = self.module(&device, key.0).clone();
        let to = self.beside.done.0.clone();
        let is_coming = self.beside.crew.add(job, is_urgent, move || {
            let mut tell = Tell {
                result: Some((job.0, job.1, None)),
                to,
            };
            let is_own = key.0.own().is_some();
            // They only hear of this thread.
            let guards = is_own.then(|| {
                [wgpu::ErrorFilter::Validation, wgpu::ErrorFilter::Internal]
                    .map(|filter| device.push_error_scope(filter))
            });
            let made = maker.build_from(&device, &module, key, None, Features::ALL);
            let problem = guards.and_then(|[outer, inner]| {
                // The last one that was pushed has to go first.
                let (inner, outer) = (at_once(inner.pop()), at_once(outer.pop()));
                inner.flatten().or(outer.flatten())
            });
            let problem = problem.map(|error| error.to_string());
            tell.result = Some((job.0, job.1, Some((made, problem))));
        });
        if is_coming {
            self.beside.running.push(job);
        }
    }

    /// Looks what the browser has finished, and gives it more to do. Once per
    /// picture.
    pub fn go_on(&mut self, device: &wgpu::Device) {
        let Some(mut later) = self.later.take() else {
            return;
        };
        let mut news = false;
        let open = std::mem::take(&mut later.open);
        for (program, key, simpler, large) in open {
            let done = match later.programs.get(&program) {
                Some(Progress::Running(started)) => later.aside.is_done(started),
                _ => false,
            };
            if !done {
                later.open.push((program, key, simpler, large));
                continue;
            }
            let Some(Progress::Running(started)) = later.programs.remove(&program) else {
                continue;
            };
            news = true;
            let guards = [wgpu::ErrorFilter::Validation, wgpu::ErrorFilter::Internal]
                .map(|filter| device.push_error_scope(filter));
            let mut made = None;
            later.aside.take(started, || {
                made = Some(self.maker.build_from(
                    device,
                    self.module(device, key.0),
                    key,
                    simpler,
                    program.features,
                ));
            });
            let [outer, inner] = guards;
            // The last one that was pushed has to go first.
            let (inner, outer) = (at_once(inner.pop()), at_once(outer.pop()));
            let progress = match (inner.flatten().or(outer.flatten()), made) {
                (None, Some(made)) => Progress::Good(made),
                (error, _) => {
                    let error = error.map(|error| error.to_string()).unwrap_or_default();
                    self.refused(key.0, &error);
                    Progress::Refused
                }
            };
            later.programs.insert(program, progress);
        }
        self.start_more(device, &mut later);
        let wanted = match news {
            true => std::mem::take(&mut later.wanted),
            false => Vec::new(),
        };
        self.later = Some(later);
        for key in wanted {
            self.choose(device, key);
        }
    }

    /// Tells about a program that the driver does not take.
    fn refused(&self, pipeline: Pipeline, error: &str) {
        if let Some(modules) = pipeline.own().and_then(|own| self.modules.get(&own)) {
            *lock(&modules.checked) = Check::Bad(ShaderProblem {
                line: None,
                message: format!("the graphics card does not take it. {error}"),
            });
            return;
        }
        log::warn!("{pipeline:?} was refused, a simpler one takes its place: {error}");
        #[cfg(target_arch = "wasm32")]
        crate::window::tell_page("data-refused", &format!("{pipeline:?}: {error}"));
    }

    /// Starts all small programs, and large ones once no small one is open.
    fn start_more(&self, device: &wgpu::Device, later: &mut Later) {
        let mut running = 0;
        let mut small = false;
        for (program, _, _, large) in &later.open {
            let runs = matches!(later.programs.get(program), Some(Progress::Running(_)));
            running += (runs && *large) as usize;
            small |= !large;
        }
        for (program, key, simpler, large) in &later.open {
            if !matches!(later.programs.get(program), Some(Progress::Queued)) {
                continue;
            }
            if *large && (small || running >= LARGE_AT_ONCE) {
                continue;
            }
            let module = self
                .module_again(device, key.0)
                .or(later.shader.as_ref().filter(|_| key.0.own().is_none()))
                .unwrap_or_else(|| self.module(device, key.0));
            // It is meant to go wrong.
            let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
            let wrong = device.push_error_scope(wgpu::ErrorFilter::Validation);
            let started = later.aside.start(|| {
                self.maker
                    .build_from(device, module, *key, *simpler, program.features);
            });
            let _ = (at_once(wrong.pop()), at_once(internal.pop()));
            running += *large as usize;
            // Without a program there is nothing to wait for, and taking it
            // tells why.
            let progress = started.map_or(Progress::Refused, Progress::Running);
            later.programs.insert(*program, progress);
            if *large {
                // The next one with the next picture.
                break;
            }
        }
        let programs = &later.programs;
        later
            .open
            .retain(|(program, ..)| !matches!(programs.get(program), Some(Progress::Refused)));
    }

    fn module_again(
        &self,
        device: &wgpu::Device,
        pipeline: Pipeline,
    ) -> Option<&wgpu::ShaderModule> {
        let modules = self.modules.get(&pipeline.own()?)?;
        modules.again(device, part_of(pipeline))
    }

    /// Makes a pipeline from the best program that is ready, and orders better
    /// ones.
    fn choose(&mut self, device: &wgpu::Device, key: Key) {
        let Some(mut later) = self.later.take() else {
            return;
        };
        let (pipeline, _) = key;
        let sketch = matches!(pipeline, Pipeline::Mesh(look) if look.sketch);
        let simpler = pipeline.simpler();
        let mut wants_more = false;
        let mut found = None;
        let mut finished = None;
        // What it is made for, if not for this.
        let mut shown = key;
        let features = pipeline.features(later.features);
        for choice in std::iter::once(None).chain(simpler.iter().copied().map(Some)) {
            let parts = self.maker.parts(pipeline);
            let program = Program {
                own: pipeline.own(),
                vertex: parts.vertex,
                fragment: choice.or(parts.fragment),
                relief: matches!(pipeline, Pipeline::Mesh(look) if look.relief),
                ground: pipeline.ground().filter(|_| choice.is_none()),
                features,
                exact: later.aside.is_exact().then_some((key, self.maker.samples)),
            };
            let large = choice.is_none() && !simpler.is_empty() && !sketch;
            match later.programs.get(&program) {
                Some(Progress::Good(made)) => {
                    found = Some(choice);
                    finished = program.exact.map(|_| made.clone());
                    break;
                }
                Some(Progress::Refused) => continue,
                known => {
                    let is_new = known.is_none();
                    // When rain begins, the dry ground stays until the wet one is there.
                    // The other way around, the wet one can do all that is needed.
                    let twin = program.ground.zip(pipeline.wet_or_dry());
                    if let Some((ground, twin)) = twin {
                        let twin = (twin, key.1);
                        let other = Program {
                            ground: twin.0.ground(),
                            exact: program.exact.map(|(_, samples)| (twin, samples)),
                            ..program
                        };
                        if let Some(Progress::Good(made)) = later.programs.get(&other) {
                            found = Some(choice);
                            finished = program.exact.map(|_| made.clone());
                            shown = twin;
                            if !ground.wet {
                                break;
                            }
                        }
                    }
                    if is_new {
                        later.programs.insert(program, Progress::Queued);
                        later.open.push((program, key, choice, large));
                    }
                }
            }
            wants_more = true;
            if !large || found.is_some() {
                break;
            }
        }
        let nothing_works = found.is_none() && !wants_more && pipeline.own().is_none();
        if nothing_works {
            // Lets the page tell what the driver said.
            found = Some(simpler.last().copied());
        }
        if let Some(choice) = found {
            let made = finished.unwrap_or_else(|| {
                self.maker.build_from(
                    device,
                    self.module(device, pipeline),
                    shown,
                    choice,
                    features,
                )
            });
            self.made.insert(key, made);
        }
        if wants_more && !later.wanted.contains(&key) {
            later.wanted.push(key);
        }
        self.later = Some(later);
    }

    /// Tells what the next picture shows. Programs that lack some of it go on being
    /// used until better ones are there. Nothing is taken out again: a scene that
    /// changes back and forth would never come to rest.
    pub fn grow(&mut self, device: &wgpu::Device, needed: Features) {
        let Some(later) = &mut self.later else {
            return;
        };
        let before = later.features;
        let now = before.and(needed);
        if now == before {
            return;
        }
        later.features = now;
        let changes = |key: &Key| key.0.features(before) != key.0.features(now);
        // Nobody needs those any more that have not begun.
        let programs = &mut later.programs;
        later.open.retain(|(program, key, ..)| {
            let queued = matches!(programs.get(program), Some(Progress::Queued));
            let outdated = queued && changes(key);
            if outdated {
                programs.remove(program);
            }
            !outdated
        });
        let again = later.wanted.iter().chain(self.made.keys());
        let again: HashSet<Key> = again.copied().filter(changes).collect();
        for key in again {
            self.choose(device, key);
        }
    }

    /// Like [`Self::prepare`], for something that no picture needs yet.
    pub fn warm(&mut self, device: &wgpu::Device, pipeline: Pipeline) {
        let missing = self.later.as_ref().is_some_and(|later| later.missing);
        let (asked, things) = (self.beside.asked.len(), self.beside.things);
        self.prepare(device, pipeline);
        self.beside.things = things;
        if self.beside.asked.len() > asked {
            self.beside.asked.truncate(asked);
            self.make_beside(device, self.key(pipeline), false);
        }
        if let Some(later) = &mut self.later {
            later.missing = missing;
        }
    }

    /// Whether the last picture kept true light.
    pub fn keeps_light(&self) -> bool {
        self.light
    }

    /// The same for one kind of picture, whichever is drawn now.
    pub fn warm_for(&mut self, device: &wgpu::Device, pipeline: Pipeline, light: bool) {
        let now = std::mem::replace(&mut self.light, light);
        self.warm(device, pipeline);
        self.light = now;
    }

    /// The same for what was needed another time. Nothing waits for it.
    pub fn warm_ahead(&mut self, device: &wgpu::Device, (pipeline, light): Key) {
        let before = self.beside.running.len();
        self.warm_for(device, pipeline, light);
        if self.beside.running.len() > before {
            let new = self.beside.running.last().map(|(key, _)| *key);
            self.beside.for_later.extend(new);
        }
    }

    /// Chooses the kind of picture that the following programs are for.
    pub fn set_light(&mut self, device: &wgpu::Device, light: bool) {
        self.light = light;
        // Nearly every game needs these, so they are not left for later.
        for pipeline in [
            Pipeline::Sky,
            Pipeline::Lines,
            Pipeline::Shadow {
                cutout: false,
                skinned: false,
                views: false,
            },
            Pipeline::Sprite,
            // Particles, which often first show in the middle of a game.
            Pipeline::Billboard { additive: false },
            Pipeline::Billboard { additive: true },
        ] {
            self.prepare(device, pipeline);
        }
    }

    fn key(&self, pipeline: Pipeline) -> (Pipeline, bool) {
        let pipeline = match pipeline {
            // Only browsers need so long for a program that one for each kind is worth it.
            Pipeline::Mesh(look)
                if self.later.is_none() || look.sketch || look.view != ViewMode::Material =>
            {
                Pipeline::Mesh(look.for_any_ground())
            }
            other => other,
        };
        (pipeline, self.light && pipeline.is_in_scene())
    }

    /// Whether anything of a scene can be drawn into this kind of picture yet.
    pub fn knows(&self, light: bool) -> bool {
        self.made
            .keys()
            .any(|(pipeline, kind)| *kind == light && matches!(pipeline, Pipeline::Mesh(_)))
    }

    /// Programs are made for one number of samples, so all of the main picture
    /// have to be made anew.
    pub fn set_samples(&mut self, samples: u32) {
        self.beside.forget();
        self.maker.samples = samples;
        self.made.retain(|(pipeline, _), _| {
            pipeline.is_screen_pass()
                || matches!(
                    pipeline,
                    Pipeline::Shadow { .. }
                        | Pipeline::Depth { .. }
                        | Pipeline::OwnDepth { .. }
                        | Pipeline::StillShadows
                )
        });
        self.unsure.retain(|key, _| self.made.contains_key(key));
        if let Some(later) = &mut self.later {
            // Those that are still needed are asked for again.
            later.wanted.clear();
            let programs = &mut later.programs;
            let is_queued = |state: Option<&Progress>| matches!(state, Some(Progress::Queued));
            later.open.retain(|(program, ..)| {
                let outdated = program.exact.is_some() && is_queued(programs.get(program));
                if outdated {
                    programs.remove(program);
                }
                !outdated
            });
        }
    }

    /// Only works after [`Self::prepare`], and if nothing [is missing](Self::is_missing).
    pub fn get(&self, pipeline: Pipeline) -> &wgpu::RenderPipeline {
        &self.made[&self.key(pipeline)]
    }

    /// Whether it can be drawn with. Never before [`Self::prepare`], and those
    /// of shader files not before a browser has looked at them.
    pub fn is_made(&self, pipeline: Pipeline) -> bool {
        let key = self.key(pipeline);
        let good = |checked: &Checked| matches!(*lock(checked), Check::Good);
        self.made.contains_key(&key) && self.unsure.get(&key).is_none_or(good)
    }

    pub fn prepare(&mut self, device: &wgpu::Device, pipeline: Pipeline) {
        let key = self.key(pipeline);
        // What several share must not be made for one of them.
        let pipeline = key.0;
        let is_there = self.made.contains_key(&key);
        if pipeline.is_look() {
            self.beside.things.0 += 1;
            self.beside.things.1 += !is_there as usize;
        }
        if is_there {
            return;
        }
        if let Some(later) = &mut self.later {
            let is_own = pipeline.own().is_some();
            let before = later.missing;
            later.missing |= !is_own;
            let modules = pipeline.own().and_then(|own| self.modules.get(&own));
            let good = modules.is_some_and(|own| matches!(*lock(&own.checked), Check::Good));
            if (good || !is_own) && !later.wanted.contains(&key) {
                self.choose(device, key);
                // It may be there at once.
                if let (true, Some(later)) = (self.made.contains_key(&key), &mut self.later) {
                    later.missing = before;
                }
            }
            return;
        }
        if let Some(own) = pipeline.own() {
            // An invalid program would make the whole picture black.
            let modules = self.modules.get(&own);
            if !modules.is_some_and(|own| matches!(*lock(&own.checked), Check::Good)) {
                return;
            }
        }
        if self.beside.until.is_some() {
            if !self.beside.asked.contains(&key) {
                self.beside.asked.push(key);
            }
            return;
        }
        // Somebody else may be at it already.
        #[cfg(not(target_arch = "wasm32"))]
        self.beside.crew.hurry(&(key, self.maker.samples));
        while self.beside.running.contains(&(key, self.maker.samples)) {
            match self.beside.done.1.recv() {
                Ok(result) => self.take_over(result),
                Err(_) => break,
            }
        }
        if self.made.contains_key(&key) {
            return;
        }
        let Some(version) = pipeline.own() else {
            let made = match self.may_be_refused {
                true => self.build_or_simpler(device, pipeline),
                false => self.build(device, pipeline, None),
            };
            self.made.insert(key, made);
            return;
        };
        let Some(modules) = self.modules.get(&version) else {
            return;
        };
        let all = modules.checked.clone();
        let checked = Checked::default();
        let guards = [wgpu::ErrorFilter::Validation, wgpu::ErrorFilter::Internal]
            .map(|filter| device.push_error_scope(filter));
        let made = self.build(device, pipeline, None);
        let [outer, inner] = guards;
        // The last one that was pushed has to go first.
        let (inner, outer) = (inner.pop(), outer.pop());
        self.made.insert(key, made);
        self.unsure.insert(key, checked.clone());
        soon(async move {
            let problem = match inner.await {
                Some(error) => Some(error),
                None => outer.await,
            };
            *lock(&checked) = Check::Good;
            if let Some(error) = problem {
                let bad = Check::Bad(ShaderProblem {
                    line: None,
                    message: format!("the graphics card does not take it. {error}"),
                });
                *lock(&checked) = bad.clone();
                *lock(&all) = bad;
            }
        });
    }

    /// Whether a browser still looks at the shader file that this is made from,
    /// so that it cannot be made yet, or there is no time for it now.
    pub fn has_to_wait(&self, pipeline: Pipeline) -> bool {
        if self.beside.until.is_some() && (self.beside.behind || !self.beside.has_room()) {
            return true;
        }
        let modules = pipeline.own().and_then(|own| self.modules.get(&own));
        modules.is_some_and(|modules| matches!(*lock(&modules.checked), Check::Waiting))
    }

    /// Whether a new shader takes so long that a picture has time for one only.
    pub fn reads_slowly(&self) -> bool {
        self.later.is_some()
    }

    /// Grows with everything that is made.
    pub fn progress(&self) -> usize {
        self.made.len() + self.learned
    }

    /// Writes down what was made so far. Without what belongs to a file of the project, which is
    /// read before the scene that needs it. Returns whether anything is new.
    pub fn note(&self, list: &mut ShaderList) -> bool {
        let mut is_new = false;
        for (mark, own) in &self.modules {
            if let Some(program) = &own.shader.whole {
                is_new |= list.add_shader(*mark, program);
            }
        }
        for key in self.made.keys() {
            let is_lasting = match key.0.own() {
                Some(own) => (self.modules.get(&own)).is_some_and(|own| own.shader.whole.is_some()),
                None => true,
            };
            let is_seldom = matches!(
                key.0,
                Pipeline::Mesh(look) if look.view != ViewMode::Material || look.own == Own::Broken
            );
            if is_lasting && !is_seldom {
                is_new |= list.add_use(*key);
            }
        }
        is_new
    }

    pub fn has_read(&self, version: u64) -> bool {
        self.modules.contains_key(&version)
    }

    /// Gets the programs of a shader file ready, and tells what to draw with.
    pub fn learn(
        &mut self,
        device: &wgpu::Device,
        (index, version): (Option<u32>, u64),
        shader: &Shader,
    ) -> Own {
        if shader.problem.is_some() {
            return Own::Broken;
        }
        if !self.modules.contains_key(&version) {
            let others = self.modules.iter();
            let mut others: Vec<u64> = others
                .filter(|(_, modules)| index.is_some() && modules.index == index)
                .map(|(version, _)| *version)
                .collect();
            others.sort_unstable_by_key(|version| self.modules[version].since);
            others.truncate((others.len() + 1).saturating_sub(KEPT_VERSIONS));
            let is_old = |pipeline: &Pipeline| {
                let own = pipeline.own();
                own.is_some_and(|version| others.contains(&version))
            };
            self.made.retain(|(pipeline, _), _| !is_old(pipeline));
            self.unsure.retain(|(pipeline, _), _| !is_old(pipeline));
            self.modules.retain(|version, _| !others.contains(version));
            if let Some(later) = &mut self.later {
                let is_old = |own: Option<u64>| own.is_some_and(|own| others.contains(&own));
                later.programs.retain(|program, _| !is_old(program.own));
                later.open.retain(|(program, ..)| !is_old(program.own));
                later.wanted.retain(|(pipeline, _)| !is_old(pipeline.own()));
            }
            let twice = (self.later.as_ref()).is_some_and(|later| !later.aside.is_exact());
            self.modules.insert(
                version,
                OwnModules::new(device, (index, self.learned), shader, twice),
            );
            self.learned += 1;
        }
        match &*lock(&self.modules[&version].checked) {
            Check::Bad(_) => Own::Broken,
            _ => Own::Shader {
                version,
                bends: shader.has_vertex(),
                cuts: shader.whole.as_ref().is_some_and(|whole| whole.cuts),
                extras: shader.whole.as_ref().map_or(0, |whole| whole.extras as u8),
                whole: shader.whole.is_some(),
            },
        }
    }

    /// What the graphics card or the browser said against a shader file. Only
    /// the first time that one asks.
    pub fn new_problem(&mut self, version: u64) -> Option<ShaderProblem> {
        let modules = self.modules.get_mut(&version).filter(|own| !own.told)?;
        let problem = match &*lock(&modules.checked) {
            Check::Bad(problem) => problem.clone(),
            _ => return None,
        };
        modules.told = true;
        Some(problem)
    }

    /// The program that the parts of a pipeline are in.
    fn module(&self, device: &wgpu::Device, pipeline: Pipeline) -> &wgpu::ShaderModule {
        let own = pipeline
            .own()
            .and_then(|version| self.modules.get(&version));
        own.map_or(&self.shader, |own| own.module(device, part_of(pipeline)))
    }

    /// Builds a program, or a smaller one that looks plainer if the driver
    /// refuses it. Without that, one refused program would end the game.
    fn build_or_simpler(&self, device: &wgpu::Device, pipeline: Pipeline) -> wgpu::RenderPipeline {
        let mut fragment = None;
        for simpler in pipeline.simpler() {
            // What a driver refuses counts as internal.
            let refused = device.push_error_scope(wgpu::ErrorFilter::Internal);
            let wrong = device.push_error_scope(wgpu::ErrorFilter::Validation);
            let made = self.build(device, pipeline, fragment);
            let wrong = at_once(wrong.pop()).flatten();
            let Some(error) = at_once(refused.pop()).flatten().or(wrong) else {
                return made;
            };
            log::warn!("{pipeline:?} was refused, {simpler} takes its place: {error}");
            #[cfg(target_arch = "wasm32")]
            crate::window::tell_page("data-refused", &format!("{simpler}: {error}"));
            fragment = Some(*simpler);
        }
        self.build(device, pipeline, fragment)
    }

    /// `simpler` is the program for the pixels to use instead of the usual one.
    fn build(
        &self,
        device: &wgpu::Device,
        pipeline: Pipeline,
        simpler: Option<&str>,
    ) -> wgpu::RenderPipeline {
        let module = self.module(device, pipeline);
        self.maker.build_from(
            device,
            module,
            (pipeline, self.light),
            simpler,
            Features::ALL,
        )
    }
}

impl OwnModules {
    fn new(
        device: &wgpu::Device,
        (index, since): (Option<u32>, usize),
        shader: &Shader,
        twice: bool,
    ) -> Self {
        let modules = Self {
            index,
            since,
            told: false,
            shader: shader.clone(),
            picture: OwnPart::default(),
            depth: OwnPart::default(),
            twice,
            checked: Checked::default(),
        };
        if reads_itself(device) {
            // Its answer comes later, and nothing can be made before that.
            modules.ask_browser(device);
        } else {
            // It was checked when it was read.
            *lock(&modules.checked) = Check::Good;
        }
        modules
    }

    fn part(&self, part: Part) -> &OwnPart {
        match part {
            Part::Picture => &self.picture,
            Part::Depth => &self.depth,
        }
    }

    fn module(&self, device: &wgpu::Device, part: Part) -> &wgpu::ShaderModule {
        let kept = self.part(part);
        let keep = self.twice && kept.again.get().is_none();
        kept.module.get_or_init(|| self.make(device, part, keep))
    }

    fn again(&self, device: &wgpu::Device, part: Part) -> Option<&wgpu::ShaderModule> {
        let kept = self.part(part);
        let keep = kept.module.get().is_none();
        let make = || self.make(device, part, keep);
        self.twice.then(|| kept.again.get_or_init(make))
    }

    /// Hands a program over that is read here. `keep` holds on to what was read, for
    /// the other one of its kind.
    fn make(&self, device: &wgpu::Device, part: Part, keep: bool) -> wgpu::ShaderModule {
        let known = self.part(part).read.take();
        let source = match known.or_else(|| self.shader.module(part)) {
            Some(read) => {
                if keep {
                    *self.part(part).read.borrow_mut() = Some(read.clone());
                }
                wgpu::ShaderSource::Naga(Cow::Owned(read))
            }
            None => wgpu::ShaderSource::Wgsl(self.shader.program(part).0.into()),
        };
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("own shader"),
            source,
        });
        let failed = scope.pop();
        let (checked, shader) = (self.checked.clone(), self.shader.clone());
        soon(async move {
            if let Some(error) = failed.await {
                let (_, before) = shader.program(part);
                *lock(&checked) = Check::Bad(shader.problem_at(None, before, &error.to_string()));
            }
        });
        module
    }

    /// Gives the text of both parts to a browser that reads it itself.
    fn ask_browser(&self, device: &wgpu::Device) {
        let [picture, depth] = [Part::Picture, Part::Depth].map(|part| {
            let (text, before) = self.shader.program(part);
            let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("own shader"),
                source: wgpu::ShaderSource::Wgsl(text.into()),
            });
            let info = module.get_compilation_info();
            let failed = scope.pop();
            let _ = self.part(part).module.set(module);
            (before, info, failed)
        });
        // Nobody else needs it, and it is large.
        self.shader.take_read();
        let (result, shader) = (self.checked.clone(), self.shader.clone());
        soon(async move {
            let mut problem = None;
            for (before, info, failed) in [
                (picture.0, picture.1.await, picture.2.await),
                (depth.0, depth.1.await, depth.2.await),
            ] {
                let mut messages = info.messages.into_iter();
                let is_error = |m: &wgpu::CompilationMessage| {
                    m.message_type == wgpu::CompilationMessageType::Error
                };
                let found = messages.find(is_error).map(|message| {
                    let line = message.location.map(|place| place.line_number as usize);
                    shader.problem_at(line, before, &message.message)
                });
                let failed =
                    failed.map(|error| shader.problem_at(None, before, &error.to_string()));
                problem = problem.or(found).or(failed);
            }
            *lock(&result) = problem.map_or(Check::Good, Check::Bad);
        });
    }
}

/// Only a browser's own WebGPU reads the text itself. For all others that is done here.
fn reads_itself(device: &wgpu::Device) -> bool {
    device.adapter_info().backend == wgpu::Backend::BrowserWebGpu
}

fn part_of(pipeline: Pipeline) -> Part {
    match pipeline {
        Pipeline::OwnDepth { .. } => Part::Depth,
        _ => Part::Picture,
    }
}

fn lock(checked: &Checked) -> std::sync::MutexGuard<'_, Check> {
    checked.lock().unwrap_or_else(|broken| broken.into_inner())
}

/// Browsers answer questions about programs later. Everything else does at once.
fn soon(work: impl Future<Output = ()> + 'static) {
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(work);
    #[cfg(not(target_arch = "wasm32"))]
    pollster::block_on(work);
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Pipelines {
        /// Builds every program that can stand in for this one. Gives what the
        /// graphics card said about them.
        fn problems(&self, device: &wgpu::Device, pipeline: Pipeline) -> Vec<String> {
            let mut problems = Vec::new();
            for simpler in pipeline.simpler() {
                let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
                self.build(device, pipeline, Some(simpler));
                if let Some(error) = pollster::block_on(scope.pop()) {
                    problems.push(format!("{simpler}: {error}"));
                }
            }
            problems
        }
    }

    #[test]
    fn a_picture_waits_for_a_new_scene_but_not_for_some_new_things() {
        let look = Look::new(&Material::lit(glam::Vec4::ONE), Own::None, false, false);
        let mesh = |number| {
            let offset = [number, 0];
            (Pipeline::Mesh(Look { offset, ..look }), false)
        };
        let few: Vec<Key> = (0..3).map(mesh).collect();
        let many: Vec<Key> = (0..12).map(mesh).collect();
        let shadows = look.shadow().into_iter().chain(look.depth(false));
        let with_shadows = many.iter().copied().chain(shadows.map(|it| (it, false)));
        let with_sky = few.iter().copied().chain([(Pipeline::Sky, false)]);
        let goes_on = |asked: Vec<Key>, things| {
            let beside = Beside {
                asked,
                patience: Some((Duration::ZERO, Without::Things)),
                ..Beside::default()
            };
            let now = web_time::Instant::now();
            beside.deadline(now, now, things).1
        };
        assert!(goes_on(few.clone(), (3, 3)));
        assert!(goes_on(with_shadows.collect(), (200, 14)));
        assert!(!goes_on(many, (20, 14)), "most of a new scene is missing");
        assert!(!goes_on(with_sky.collect(), (200, 3)), "no sky");
    }

    #[test]
    fn every_large_program_has_a_small_one_that_works() {
        let Ok(renderer) = pollster::block_on(super::super::Renderer::headless(true)) else {
            return;
        };
        let look = Look {
            surface: Surface::Lit,
            own: Own::None,
            blend: Blend::None,
            covers: false,
            plain_shadow: false,
            double_sided: false,
            mirrored: false,
            skinned: false,
            relief: false,
            ground: None,
            sketch: false,
            picture: false,
            on_top: false,
            views: false,
            view: ViewMode::Material,
            offset: [0, 0],
            stencil: None,
        };
        for surface in [
            Surface::Lit,
            Surface::Ground,
            Surface::SnowIce,
            Surface::Grass,
            Surface::Water,
            Surface::Toon,
            Surface::Terrain,
            Surface::Rock,
            Surface::Melt,
        ] {
            let pipeline = Pipeline::Mesh(Look { surface, ..look });
            assert!(!pipeline.simpler().is_empty());
            let problems = renderer.pipelines().problems(renderer.device(), pipeline);
            assert!(problems.is_empty(), "{problems:?}");
        }
        let views = Pipeline::Mesh(Look {
            blend: Blend::Cutout,
            views: true,
            ..look
        });
        let problems = renderer.pipelines().problems(renderer.device(), views);
        assert!(problems.is_empty(), "{problems:?}");
        let own = Own::Shader {
            version: 1,
            bends: true,
            cuts: false,
            extras: 0,
            whole: true,
        };
        let whole = Pipeline::Mesh(Look { own, ..look });
        assert!(whole.simpler().is_empty(), "none of them fits");
        let problems = renderer
            .pipelines()
            .problems(renderer.device(), Pipeline::Sky);
        assert!(problems.is_empty(), "{problems:?}");
    }

    #[test]
    fn a_line_never_stays_behind_moved_corners() {
        let material = Material::lit(glam::Vec4::ONE).with_outline(glam::Vec3::ZERO, 4.0);
        let outline = |bends| {
            let own = Own::Shader {
                version: 1,
                bends,
                cuts: false,
                extras: 0,
                whole: false,
            };
            Look::new(&material, own, false, false).outline()
        };
        assert!(outline(false).is_some());
        assert!(outline(true).is_none());
    }
}
