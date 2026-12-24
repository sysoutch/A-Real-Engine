//! The graphics card's programs. Each one is built when it is first needed.

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex};

use super::gpu::{Instance, LineVertex, DEPTH};
use super::own_shader::Part;
use super::{
    BoneWeights, Detail, Material, Quality, QualityLevel, QualityPart, Shader, ShaderProblem,
    Surface, Transparency, Vertex, ViewMode,
};

/// A shader file that a material brings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Own {
    /// The engine's own.
    None,
    /// It has a mistake, so something else is shown that nobody overlooks.
    Broken,
    Shader {
        /// Of the asset.
        version: u64,
        /// Moves corners, so shadows and the scene depth need it too.
        bends: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Blend {
    None,
    Cutout,
    Alpha,
}

/// The parts of a material and its object that need a program of their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) struct Look {
    pub surface: Surface,
    pub blend: Blend,
    pub double_sided: bool,
    /// A negative scale turns triangles around.
    pub mirrored: bool,
    /// Follows bones.
    pub skinned: bool,
    /// Ground whose bumps hide what is behind them. Its program is a lot
    /// larger, so ground without it has one of its own.
    pub relief: bool,
    /// Drawn with the small programs that stand in for the usual ones: with the
    /// quality "Lowest", and for ground as other things mirror it.
    pub sketch: bool,
    /// See-through or with holes, and shows its color without light. Pictures
    /// that keep true light mark those pixels, see [`LIGHT`].
    pub picture: bool,
    pub own: Own,
    /// Plain gray or edges only have programs of their own, so that the
    /// usual look pays nothing for them.
    pub view: ViewMode,
}

impl Look {
    pub fn new(material: &Material, own: Own, mirrored: bool, skinned: bool) -> Self {
        let blend = match (material.surface, material.transparency) {
            _ if own == Own::Broken => Blend::None,
            (Surface::Water, _) | (Surface::Lit | Surface::Toon, Transparency::Blend) => {
                Blend::Alpha
            }
            (Surface::Lit | Surface::Toon, Transparency::Cutout(_)) => Blend::Cutout,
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
            double_sided,
            mirrored,
            // Water and grass have movements of their own.
            skinned: skinned
                && matches!(
                    material.surface,
                    Surface::Lit | Surface::SnowIce | Surface::Toon
                ),
            relief: material.surface == Surface::Ground,
            sketch: false,
            picture: material.surface == Surface::Lit && material.unlit && blend != Blend::None,
            own,
            view: ViewMode::Material,
        }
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

    /// The program for the line around it. None if its shader file moves the
    /// corners, because the line would stay where they were.
    pub fn outline(&self) -> Option<Pipeline> {
        (!self.bends()).then_some(Pipeline::Outline {
            skinned: self.skinned,
            mirrored: self.mirrored,
        })
    }

    /// Whether its shader file moves the corners of the mesh.
    pub fn bends(&self) -> bool {
        matches!(self.own, Own::Shader { bends: true, .. })
    }

    /// The program for the first step of the picture, which other things
    /// mirror. It is covered later, see `shiny_twice` in `gpu.rs`.
    pub fn mirrored_by_others(self) -> Pipeline {
        Pipeline::Mesh(Self {
            sketch: self.sketch
                || self.surface == Surface::Ground && self.view == ViewMode::Material,
            ..self
        })
    }

    /// The program for its shadow, if it has one.
    pub fn shadow(&self) -> Option<Pipeline> {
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
        (solid && self.blend != Blend::Alpha).then_some(match self.own {
            Own::Shader { version, bends } if bends || cutout => Pipeline::OwnDepth {
                shader: version,
                cutout,
                skinned: self.skinned,
                shadow: true,
                objects: false,
            },
            _ => Pipeline::Shadow {
                cutout,
                skinned: self.skinned,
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
                grass: true,
                objects,
            });
        }
        self.shadow().map(|shadow| match shadow {
            Pipeline::Shadow { cutout, skinned } => Pipeline::Depth {
                cutout,
                skinned,
                grass: false,
                objects,
            },
            Pipeline::OwnDepth {
                shader,
                cutout,
                skinned,
                ..
            } => Pipeline::OwnDepth {
                shader,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Pipeline {
    Mesh(Look),
    /// The line around a thing: its far side, a little larger, in one color.
    Outline {
        skinned: bool,
        mirrored: bool,
    },
    Sprite,
    Billboard {
        additive: bool,
    },
    Sky,
    Lines,
    Shadow {
        cutout: bool,
        skinned: bool,
    },
    /// Solid things as the camera sees them, without color.
    Depth {
        cutout: bool,
        skinned: bool,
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
    /// Changes the finished picture: the look of the environment, and what
    /// being under water does.
    Finish,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum BloomStep {
    /// Keeps what is bright enough.
    Bright,
    /// Spreads it sideways, then up and down.
    Across,
    Down,
}

impl Pipeline {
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

    /// Draws into a picture of the scene, which may keep true light.
    fn is_in_scene(self) -> bool {
        match self {
            Self::Mesh(look) => look.view == ViewMode::Material,
            Self::Sprite
            | Self::Outline { .. }
            | Self::Billboard { .. }
            | Self::Sky
            | Self::Lines
            | Self::Seams
            | Self::Bloom(_) => true,
            _ => false,
        }
    }

    /// Smaller programs that can stand in for this one, best first.
    fn simpler(self) -> &'static [&'static str] {
        match self {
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
            Self::Occlusion | Self::OcclusionBlur | Self::Bloom(_) | Self::Finish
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

/// The programs of a shader file, before they are made for a material.
struct OwnModules {
    /// Which asset it is a version of.
    index: u32,
    /// Its problem was told.
    told: bool,
    picture: wgpu::ShaderModule,
    depth: wgpu::ShaderModule,
    checked: Checked,
}

/// How many versions of a shader file stay ready. The editor shows two worlds,
/// which may have different ones.
const KEPT_VERSIONS: usize = 3;

/// The shader without the parts between `relief{` and `}relief`. WebGL never
/// shows the relief of the ground, and phones refuse programs that are too long.
fn without_relief(shader: &str) -> String {
    let mut inside = false;
    let mut kept = String::with_capacity(shader.len());
    for line in shader.lines() {
        inside |= line.trim_start().starts_with("// relief{");
        if !inside {
            kept += line;
        }
        // Empty lines keep the numbers in messages right.
        kept.push('\n');
        inside &= !line.trim_start().starts_with("// }relief");
    }
    kept
}

/// What a future holds that has nothing to wait for.
fn at_once<T>(future: impl std::future::Future<Output = T>) -> Option<T> {
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    match std::pin::pin!(future).poll(&mut context) {
        std::task::Poll::Ready(value) => Some(value),
        std::task::Poll::Pending => None,
    }
}

pub(super) struct Pipelines {
    shader: wgpu::ShaderModule,
    /// With WebGL, the driver may refuse a program that others accept.
    may_be_refused: bool,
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
    /// Those that draw into the scene exist once for each kind of picture: true
    /// for one that keeps true light.
    made: HashMap<(Pipeline, bool), wgpu::RenderPipeline>,
    /// By the version of the asset, which only grows.
    modules: HashMap<u64, OwnModules>,
    /// Programs of shader files that may still turn out to be wrong.
    unsure: HashMap<(Pipeline, bool), Checked>,
    /// The kind of picture that is drawn now.
    light: bool,
    /// How many samples a pixel gets in the main picture.
    samples: u32,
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
        let source = concat!(
            include_str!("shader.wgsl"),
            include_str!("terrain.wgsl"),
            include_str!("melt.wgsl")
        );
        let source = match may_be_refused {
            true => without_relief(source).into(),
            false => source.into(),
        };
        Self {
            shader: device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("shader.wgsl"),
                source: wgpu::ShaderSource::Wgsl(source),
            }),
            may_be_refused,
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
            made: HashMap::new(),
            modules: HashMap::new(),
            unsure: HashMap::new(),
            light: false,
            samples,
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
        self.samples = samples;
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
    }

    /// Only works after [`Self::prepare`].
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
        // An invalid program would make the whole picture black.
        if !matches!(*lock(&modules.checked), Check::Good) {
            return;
        }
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
    /// so that it cannot be made yet.
    pub fn has_to_wait(&self, pipeline: Pipeline) -> bool {
        let modules = pipeline.own().and_then(|own| self.modules.get(&own));
        modules.is_some_and(|modules| matches!(*lock(&modules.checked), Check::Waiting))
    }

    /// Gets the programs of a shader file ready, and tells what to draw with.
    pub fn learn(
        &mut self,
        device: &wgpu::Device,
        (index, version): (u32, u64),
        shader: &Shader,
    ) -> Own {
        if shader.problem.is_some() {
            return Own::Broken;
        }
        if !self.modules.contains_key(&version) {
            let mut others: Vec<u64> = self
                .modules
                .iter()
                .filter(|(_, modules)| modules.index == index)
                .map(|(version, _)| *version)
                .collect();
            others.sort_unstable();
            others.truncate((others.len() + 1).saturating_sub(KEPT_VERSIONS));
            let is_old = |pipeline: &Pipeline| {
                let own = pipeline.own();
                own.is_some_and(|version| others.contains(&version))
            };
            self.made.retain(|(pipeline, _), _| !is_old(pipeline));
            self.unsure.retain(|(pipeline, _), _| !is_old(pipeline));
            self.modules.retain(|version, _| !others.contains(version));
            self.modules
                .insert(version, OwnModules::new(device, index, shader));
        }
        match &*lock(&self.modules[&version].checked) {
            Check::Bad(_) => Own::Broken,
            _ => Own::Shader {
                version,
                bends: shader.has_vertex(),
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
    fn module(&self, pipeline: Pipeline) -> &wgpu::ShaderModule {
        let own = pipeline
            .own()
            .and_then(|version| self.modules.get(&version));
        match (own, pipeline) {
            (Some(own), Pipeline::OwnDepth { .. }) => &own.depth,
            (Some(own), _) => &own.picture,
            (None, _) => &self.shader,
        }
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
        let vertex_attributes = wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 9 => Unorm8x4
        ];
        let instance_attributes = wgpu::vertex_attr_array![
            3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4,
            7 => Float32x4, 8 => Float32x4
        ];
        let line_attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x4];
        let vertices = Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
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
        let mesh_buffers = [vertices.clone(), instances.clone()];
        let melt_buffers = [vertices.clone(), instances.clone(), heat];
        let skinned_buffers = [vertices, instances.clone(), bones];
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
        let cutout = matches!(pipeline, Pipeline::Mesh(look) if look.blend == Blend::Cutout);
        let (layout, buffers, vertex, fragment) = match pipeline {
            Pipeline::Mesh(look) if pipeline.own().is_some() => {
                let (buffers, vertex) = match look.skinned {
                    true => (&skinned_buffers[..], "vs_own_skinned"),
                    false => (&mesh_buffers[..], "vs_own"),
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
                    true => (&skinned_buffers[..], "vs_own_skinned"),
                    false => (&mesh_buffers[..], "vs_own"),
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
                    true => (&skinned_buffers[..], "vs_mesh_skinned"),
                    false if shaded && look.surface == Surface::Rock => {
                        (&mesh_buffers[..], "vs_rock")
                    }
                    false if shaded && look.surface == Surface::Melt => {
                        (&melt_buffers[..], "vs_melt")
                    }
                    false => (&mesh_buffers[..], "vs_mesh"),
                };
                let (vertex, fragment) = match look.surface {
                    _ if look.own == Own::Broken => (mesh, "fs_broken"),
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
                    true => (&skinned_buffers[..], "vs_outline_skinned"),
                    false => (&mesh_buffers[..], "vs_outline"),
                };
                (&self.main, buffers, vertex, Some("fs_outline"))
            }
            Pipeline::Sprite => (
                &self.main,
                &sprite_buffers[..],
                "vs_sprite",
                Some("fs_sprite"),
            ),
            Pipeline::Billboard { .. } => (
                &self.main,
                &sprite_buffers[..],
                "vs_billboard",
                Some("fs_billboard"),
            ),
            Pipeline::Sky => (&self.plain, &[][..], "vs_sky", Some("fs_sky")),
            Pipeline::Seams => (&self.plain, &[][..], "vs_sky", Some("fs_seams")),
            Pipeline::Lines => (&self.plain, &line_buffers[..], "vs_line", Some("fs_line")),
            Pipeline::Finish => (&self.main, &[][..], "vs_sky", Some("fs_finish")),
            Pipeline::Bloom(step) => (
                &self.main,
                &[][..],
                "vs_sky",
                Some(match step {
                    BloomStep::Bright => "fs_bloom_bright",
                    BloomStep::Across => "fs_bloom_across",
                    BloomStep::Down => "fs_bloom_down",
                }),
            ),
            Pipeline::StillShadows => (
                &self.still_shadows,
                &[][..],
                "vs_sky",
                Some("fs_still_shadows"),
            ),
            Pipeline::Occlusion => (&self.occlusion, &[][..], "vs_sky", Some("fs_occlusion")),
            Pipeline::OcclusionBlur => (
                &self.occlusion_blur,
                &[][..],
                "vs_sky",
                Some("fs_occlusion_blur"),
            ),
            Pipeline::Depth { grass: true, .. } => (
                &self.shadow_cutout,
                &mesh_buffers[..],
                "vs_depth_grass",
                objects.then_some("fs_no_object"),
            ),
            Pipeline::Shadow { cutout, skinned }
            | Pipeline::Depth {
                cutout, skinned, ..
            } => {
                let buffers = match skinned {
                    true => &skinned_buffers[..],
                    false => &mesh_buffers[..],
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
        let fragment = simpler.or(fragment);
        let blend = match pipeline {
            Pipeline::Mesh(look) if look.blend == Blend::Alpha => Some(alpha),
            Pipeline::Billboard { additive: true } => Some(additive),
            Pipeline::Sprite | Pipeline::Billboard { .. } | Pipeline::Lines | Pipeline::Seams => {
                Some(alpha)
            }
            _ => None,
        };
        let light = self.light && pipeline.is_in_scene();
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
            Pipeline::Sprite | Pipeline::Billboard { additive: false } | Pipeline::Lines => true,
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
        let constants = [("SHOWS_RELIEF", relief as u32 as f64)];
        let module = self.module(pipeline);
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
                format: if shadow || still { SHADOW } else { DEPTH },
                depth_write_enabled: Some(solid && pipeline != Pipeline::Sky),
                depth_compare: Some(match pipeline {
                    // Things that mirror are drawn twice, at the same depth.
                    Pipeline::Mesh(_) if solid => wgpu::CompareFunction::LessEqual,
                    Pipeline::Mesh(_)
                    | Pipeline::Outline { .. }
                    | Pipeline::Shadow { .. }
                    | Pipeline::Depth { .. }
                    | Pipeline::OwnDepth { .. } => wgpu::CompareFunction::Less,
                    Pipeline::Sprite | Pipeline::Billboard { .. } | Pipeline::Lines => {
                        wgpu::CompareFunction::LessEqual
                    }
                    _ => wgpu::CompareFunction::Always,
                }),
                stencil: Default::default(),
                bias: if shadow {
                    wgpu::DepthBiasState {
                        constant: 2,
                        slope_scale: 2.0,
                        clamp: 0.0,
                    }
                } else {
                    Default::default()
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

impl OwnModules {
    fn new(device: &wgpu::Device, index: u32, shader: &Shader) -> Self {
        let make = |part| {
            let (text, before) = shader.program(part);
            let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("own shader"),
                source: wgpu::ShaderSource::Wgsl(text.into()),
            });
            let info = module.get_compilation_info();
            (module, before, info, scope.pop())
        };
        let picture = make(Part::Picture);
        let depth = make(Part::Depth);
        let checked = Checked::default();
        let (result, shader) = (checked.clone(), shader.clone());
        let (picture, before, info, failed) = picture;
        let (depth, depth_before, depth_info, depth_failed) = depth;
        soon(async move {
            let mut problem = None;
            for (before, info, failed) in [
                (before, info.await, failed.await),
                (depth_before, depth_info.await, depth_failed.await),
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
        Self {
            index,
            told: false,
            picture,
            depth,
            checked,
        }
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
    fn every_large_program_has_a_small_one_that_works() {
        let Ok(renderer) = pollster::block_on(super::super::Renderer::headless(true)) else {
            return;
        };
        let look = Look {
            surface: Surface::Lit,
            own: Own::None,
            blend: Blend::None,
            double_sided: false,
            mirrored: false,
            skinned: false,
            relief: false,
            sketch: false,
            picture: false,
            view: ViewMode::Material,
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
        let problems = renderer
            .pipelines()
            .problems(renderer.device(), Pipeline::Sky);
        assert!(problems.is_empty(), "{problems:?}");
    }

    #[test]
    fn a_line_never_stays_behind_moved_corners() {
        let material = Material::lit(glam::Vec4::ONE).with_outline(glam::Vec3::ZERO, 4.0);
        let outline = |bends| {
            let own = Own::Shader { version: 1, bends };
            Look::new(&material, own, false, false).outline()
        };
        assert!(outline(false).is_some());
        assert!(outline(true).is_none());
    }

    #[test]
    fn the_shader_for_browsers_carries_no_relief() {
        let whole = include_str!("shader.wgsl");
        let short = without_relief(whole);
        assert_eq!(whole.lines().count(), short.lines().count());
        for (call, there) in [
            ("top = relief_top(", false),
            ("hit = ground_hit(", false),
            ("fn fs_ground(", true),
        ] {
            assert!(whole.contains(call));
            assert_eq!(short.contains(call), there, "{call}");
        }
    }
}
