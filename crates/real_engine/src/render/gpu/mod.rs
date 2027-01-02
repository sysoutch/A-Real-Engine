//! Turns the scene into GPU work. Each file next to this one has one part of it.

mod bones;
mod capture;
mod collect;
mod draws;
mod frame;
mod images;
mod materials;
mod meshes;
mod on_window;
mod open;
mod passes;
mod programs;
mod reflections;
mod shadows;
mod stats;
mod surroundings;
mod targets;
mod uniforms;
mod window;

use crate::assets::{Assets, Handle};
use crate::render::around::{self, Sides};
use crate::render::arrive::{bytes_of, Arrived, Arriving, Key, Order, Sorted, Work};
use crate::render::blocks::Family;
use crate::render::compress::{exact_memory_of, memory_of, suits, ImageCompression};
use crate::render::culling::{box_around, join, Frustum, Hidden, Occluder, Piece, MOST_RANGES};
use crate::render::features::Features;
use crate::render::filled::{refill, Filled};
use crate::render::lamps::LampsUniform;
use crate::render::light_2d::{KeptRays, LightUniform, Lights2d, MAX_LIGHTS, RAYS};
use crate::render::mirror::{self, Mirror};
use crate::render::overlay::OverlayPass;
use crate::render::packed::{self, pack, Indices, Packed};
use crate::render::picture::{Copier, Drawn};
use crate::render::pipelines::{
    Blend, BloomStep, Look, Own, Pipeline, Pipelines, LIGHT, OBJECTS, OCCLUSION, SHADOW,
};
use crate::render::plants::{layers_at, Plants};
use crate::render::shadow::{self, mix, number_of, Kept, Redraw, SunMaps, MAX_CASCADES};
use crate::render::skin::BoneEntities;
use crate::render::steps::{fitting, Simplifier};
use crate::render::texture::{upload, Levels, Purpose};
use crate::render::*;
use crate::time::Time;
use crate::transform::{Generated, GlobalTransform};
use crate::window::WindowState;
use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::prelude::*;
use bevy_ecs::world::WorldId;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3, Vec4};
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use bones::*;
use collect::*;
use draws::*;
use images::*;
use materials::*;
use meshes::*;
use on_window::*;
use open::*;
use programs::*;
use reflections::*;
use shadows::*;
use surroundings::*;
use targets::*;
use uniforms::*;

pub use frame::Eye;
pub use window::{Ready, WindowSurface};
pub(super) use {
    bones::noise_cell,
    targets::make_target,
    uniforms::{Instance, Lamp, LineVertex},
};

/// Of the scene depth, which shaders read.
pub(super) const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Of the picture itself, see [`Stencil`](super::Stencil). Every graphics card has it,
/// and far away it is as exact as [`DEPTH`].
pub(super) const DEPTH_STENCIL: wgpu::TextureFormat = wgpu::TextureFormat::Depth24PlusStencil8;

/// What the renderer remembers from picture to picture of one camera. Each image
/// that a camera draws has its own, or they would undo each other's work.
#[derive(Default)]
pub(super) struct OfPicture {
    views: Vec<ViewSlot>,
    targets: Vec<Targets>,
    hidden: Hidden,
    kept: Kept,
    still_shadows: Option<ShadowMaps>,
    sun_maps: Option<SunMaps>,
    kept_rays: Mutex<KeptRays>,
    shows_around: bool,
    /// What it was made for.
    samples: u32,
    renewed: u64,
}

pub struct Renderer {
    device: wgpu::Device,
    /// See [`Self::is_lost`].
    lost: Arc<AtomicBool>,
    queue: wgpu::Queue,
    /// How wide and high an image may be. Remembered, because browsers take long to say it.
    largest_image: u32,
    format: wgpu::TextureFormat,
    layouts: Layouts,
    samplers: Samplers,
    pipelines: Pipelines,
    hidden: Hidden,
    /// The mesh that gets simpler versions now, and its version.
    simplifying: Option<(u32, u64, Simplifier)>,
    /// The graphics card can draw, blend and smooth pictures of [`LIGHT`].
    /// Some with WebGL2 cannot.
    can_light: bool,
    /// Whether pictures of the world keep true light now.
    light: bool,
    /// How many materials were looked at for programs to build ahead.
    warmed: usize,
    samples: u32,
    /// What the game needed another time, and how much of it is on its way.
    ahead: Option<(ShadersAhead, usize)>,
    /// How much was made when that was last written down.
    noted: usize,
    /// Programs that are built ahead, one per frame.
    to_warm: Vec<Pipeline>,
    /// Programs that nothing needs yet, but something that is switched off would, and
    /// whether for a picture that keeps true light. All that were asked for, and those
    /// still to be made.
    unseen: HashSet<(Pipeline, bool)>,
    unseen_to_warm: Vec<(Pipeline, bool)>,
    /// See [`Self::for_pictures`].
    only_shown: bool,
    /// Pictures since what is unseen was looked through.
    since_unseen: u32,
    /// For cameras that draw at the size of the window, and whether their programs are there.
    on_window: Option<WindowTargets>,
    on_window_ready: bool,
    /// Pictures since one was drawn in the pixels of a [`PixelGrid`].
    since_grid: u32,
    /// See [`Self::is_waiting`].
    waiting: bool,
    overlay: OverlayPass,
    /// The shadow maps, sharp ones first, as layers.
    shadow_maps: ShadowMaps,
    /// The still things in them, once that is worth it.
    still_shadows: Option<ShadowMaps>,
    kept: Kept,
    /// Marks in snow, see [`SnowTrails`].
    trails: wgpu::Texture,
    /// Whether it has them. Later it only gets what changes.
    has_trails: bool,
    /// Pixels of images that got another size for this picture.
    resized: u32,
    sky: SkyImage,
    bounce: Bounce,
    /// Light shows in the air.
    airy: bool,
    /// Whose picture the meter saw last, and when.
    metered: Option<((WorldId, i32), f64)>,
    /// How far the lights of flat games shine, see `light_2d.rs`.
    flat_rays: wgpu::Texture,
    /// Whether pictures read the surroundings, and not the rays of 2D lights.
    shows_around: bool,
    kept_rays: Mutex<KeptRays>,
    /// WebGL2 takes too long to get ready for the relief of the ground.
    can_relief: bool,
    targets_made: u64,
    white: wgpu::TextureView,
    /// Rock, sand and turf, once ground made of volume is shown.
    terrain: Option<[wgpu::TextureView; 3]>,
    /// The broken stone of things that melt.
    melt: Option<wgpu::TextureView>,
    /// A normal map without bumps.
    even: wgpu::TextureView,
    meshes: FxHashMap<u32, GpuMesh>,
    /// Meshes that were see-through at least once, see [`Self::keep_order`].
    see_through: HashSet<u32>,
    images: FxHashMap<(u32, Purpose), GpuImage>,
    /// The compressed images that the card reads.
    family: Option<Family>,
    materials: FxHashMap<u32, GpuMaterial>,
    sprites: FxHashMap<Option<u32>, GpuMaterial>,
    /// By the pictures of the tiles and by which of them is where.
    tiles: FxHashMap<(u32, u32), GpuMaterial>,
    /// For games with a window, after their first picture. Without it,
    /// everything is sent as soon as something shows it.
    arriving: Option<Arriving>,
    views: Vec<ViewSlot>,
    around: Option<Around>,
    /// The flat mirror that the last picture showed.
    mirror: Option<Mirror>,
    /// The flat sides of what mirrors, by mesh, with its version.
    flats: HashMap<u32, (u64, Vec<mirror::Flat>)>,
    /// What the mirror images have read of the world, for the picture after them.
    read_models: Option<collect::ReadModels>,
    /// The size of the last picture.
    size: (u32, u32),
    /// The camera of the last picture, if something in it shows mirror images.
    mirrors_for: Option<(WorldId, Camera, Vec3)>,
    /// The maps of the last picture, which its surroundings use too.
    sun_maps: Option<SunMaps>,
    /// What drawing the surroundings cost, for the counters.
    around_stats: FrameStats,
    instances: wgpu::Buffer,
    /// Matrices of all bones, three texels each. A texture, because WebGL2 has
    /// no other place for that many numbers.
    bones: wgpu::Texture,
    lines: wgpu::Buffer,
    /// One per picture size in use, most recent last.
    targets: Vec<Targets>,
    /// Images that cameras draw into.
    pub(super) pictures: FxHashMap<u32, Drawn>,
    pub(super) pictures_made: u64,
    pub(super) copier: Option<Copier>,
    /// It draws into one of them now.
    pub(super) is_picture: bool,
    /// Something in the last picture is not loaded yet.
    pub(super) lacks: bool,
    /// Goes up when what views refer to was replaced.
    renewed: u64,
    /// How long the last picture took once it did not need the world any more.
    rest_ms: f32,
}

fn quality_of(world: &World) -> Quality {
    world.get_resource::<Quality>().copied().unwrap_or_default()
}

/// What the scene asks for, cut down to what the quality allows.
fn allowed(world: &World) -> Environment {
    quality_of(world).limit(world.resource::<Environment>())
}

impl Renderer {
    /// Whether the graphics card was taken away. Nothing that this renderer draws
    /// shows any more then, and only a new one helps.
    pub fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    /// Tells the same while the renderer is on another thread.
    pub(crate) fn loss(&self) -> Arc<AtomicBool> {
        self.lost.clone()
    }

    /// Gives the graphics card back as if it was taken away, for tests.
    #[doc(hidden)]
    pub fn lose(&self) {
        self.lost.store(true, Ordering::Relaxed);
        self.device.destroy();
    }

    #[cfg(test)]
    pub(super) fn pipelines(&self) -> &Pipelines {
        &self.pipelines
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// What targets passed to [`Self::render`] must be made of.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// Exchanges what is remembered of the screen with that of another picture.
    pub(super) fn swap_picture(&mut self, own: &mut OfPicture) {
        use std::mem::swap;
        swap(&mut self.views, &mut own.views);
        swap(&mut self.targets, &mut own.targets);
        swap(&mut self.hidden, &mut own.hidden);
        swap(&mut self.kept, &mut own.kept);
        swap(&mut self.still_shadows, &mut own.still_shadows);
        swap(&mut self.sun_maps, &mut own.sun_maps);
        swap(&mut self.kept_rays, &mut own.kept_rays);
        swap(&mut self.shows_around, &mut own.shows_around);
        let (samples, renewed) = (own.samples, own.renewed);
        (own.samples, own.renewed) = (self.samples, self.renewed);
        if samples != self.samples {
            self.targets.clear();
        }
        if renewed != self.renewed {
            self.views.clear();
        }
        self.leave_old_shadows();
    }

    /// Counts what an image cost together with the picture on the screen.
    pub(super) fn add_stats(&mut self, stats: &FrameStats) {
        let all = &mut self.around_stats;
        all.draws += stats.draws;
        all.objects += stats.objects;
        all.triangles += stats.triangles;
        all.passes += stats.passes;
    }
}
