//! Turns the scene into GPU work.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Range;
use std::sync::{Arc, Mutex};

use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::prelude::*;
use bevy_ecs::world::WorldId;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3, Vec4};
use wgpu::util::DeviceExt;

use super::around::{self, Sides};
use super::arrive::{bytes_of, Arrived, Arriving, Key, Order, Sorted, Work};
use super::blocks::Family;
use super::compress::{exact_memory_of, memory_of, suits, ImageCompression};
use super::culling::{box_around, join, Frustum, Hidden, Occluder, Piece, MOST_RANGES};
use super::lamps::LampsUniform;
use super::light_2d::{KeptRays, LightUniform, Lights2d, MAX_LIGHTS, RAYS};
use super::mirror::{self, Mirror};
use super::overlay::OverlayPass;
use super::packed::{self, pack, Indices, Packed};
use super::picture::{Copier, Drawn};
use super::pipelines::{
    Blend, BloomStep, Look, Own, Pipeline, Pipelines, LIGHT, OBJECTS, OCCLUSION, SHADOW,
};
use super::plants::{layers_at, Plants};
use super::shadow::{self, mix, number_of, Kept, Redraw, SunMaps, MAX_CASCADES};
use super::skin::BoneEntities;
use super::steps::{fitting, Simplifier};
use super::texture::{upload, Levels, Purpose};
use super::*;
use crate::assets::{Assets, Handle};
use crate::time::Time;
use crate::transform::{Generated, GlobalTransform};
use crate::window::WindowState;

pub(super) const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// How many dots high a letter is with the gap below it, see `letter_at` in the shader.
const LETTER_PIXELS: f32 = 8.0;
/// Displays with at least so many pixels to a point are those of phones, which are held
/// closer. Letters are smaller there by [`LETTER_NEAR`].
const LETTER_DENSE: f32 = 2.5;
const LETTER_NEAR: f32 = 0.75;
/// After how many pictures it is looked again for things that nothing shows yet.
const UNSEEN_EVERY: u32 = 10;
const SAMPLES: u32 = 4;
/// Smaller shadow pictures are too blurred to be of use.
const SMALLEST_SHADOWS: u32 = 256;
/// There are up to eight pictures of this size.
const LARGEST_SHADOWS: u32 = 4096;
/// So many cameras in one picture can show the lights of a flat game.
const LIT_VIEWS: usize = 4;
/// How far above the calm surface and beside the water a camera still counts
/// as possibly wet, on top of the height of the waves.
const SPLASH_ROOM: f32 = 0.5;
/// Water whose surface climbs more than this is a stream, not a lake. It has no
/// one level, so nobody can be below it.
const LAKE_SLOPE: f32 = 0.25;
/// How much larger than its mesh something is taken to be when bones, wind or
/// waves move it, and how many meters are added on top.
const MOVING_ROOM: f32 = 1.5;
const MOVING_MARGIN: f32 = 2.0;
/// Also in `shader.wgsl`.
const MAX_PRESENCES: usize = 8;
/// How many pixels of images may change their size per picture. The first one
/// always may.
/// How far from a flat mirror something may be to show its image, in meters.
const MIRROR_NEAR: f32 = 0.02;
/// How many copies of one mesh are looked at to find a flat mirror.
const MOST_MIRRORS: usize = 256;
/// How much water counts next to a polished floor of the same size.
const WATER_MIRRORS: f32 = 0.4;
const RESIZED_PER_FRAME: u32 = 1024 * 1024;
/// An image that was replaced this often is one that scripts draw into, and is
/// not put into blocks any more.
const MOST_CHANGES: u32 = 3;
/// Others have to stand still for so many seconds first.
const STILL_FOR: f32 = 1.0;
/// After so many seconds without a change, counting starts anew: another
/// project in the editor also changes all images.
const FORGOTTEN_AFTER: f32 = 5.0;
/// Also in `shader.wgsl`.
const BONES_WIDTH: u32 = 1024;
/// What every graphics card can do.
const BONES_HEIGHT: u32 = 2048;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: Mat4,
    inv_view_proj: Mat4,
    light_view_proj: Mat4,
    shadow_maps: [Vec4; MAX_CASCADES],
    camera: Vec4,
    sun_direction: Vec4,
    sun_color: Vec4,
    sky: Vec4,
    horizon: Vec4,
    counts: Vec4,
    shadows: Vec4,
    occlusion: Vec4,
    relief: Vec4,
    seams: Vec4,
    depth: Vec4,
    water: Vec4,
    water_area: Vec4,
    water_color: Vec4,
    water_deep: Vec4,
    water_waves: Vec4,
    trails: Vec4,
    look: Vec4,
    look_glow: Vec4,
    look_grain: Vec4,
    sky_clouds: Vec4,
    sky_light: Vec4,
    sky_shade: Vec4,
    sky_glow: Vec4,
    sky_more: Vec4,
    sky_image: Vec4,
    plants: Vec4,
    detail: Vec4,
    presences: [Vec4; MAX_PRESENCES],
    flat_light: Vec4,
    flat_counts: Vec4,
    flat_lights: [LightUniform; MAX_LIGHTS],
    around: [Vec4; around::SIDES],
    mirror: [Vec4; 3],
    light_above: Vec4,
    light_below: Vec4,
    fog: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MaterialUniform {
    color: Vec4,
    color2: Vec4,
    emissive: Vec4,
    params: Vec4,
    extra: Vec4,
    /// Cutout limit, unlit, see-through.
    options: Vec4,
    outline: Vec4,
    /// How often images repeat, and how far they are moved.
    uv: Vec4,
    /// X and Y turn and slant images, Z is how many planes cut it.
    slant: Vec4,
    cuts: [Vec4; Material::MOST_CUTS],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Instance {
    model: Mat4,
    color: Vec4,
    /// For characters, X is where their bones start. For all meshes, Y and Z
    /// are the number of the thing they belong to, and W how much it blends
    /// into others.
    region: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct LineVertex {
    position: [f32; 3],
    color: [f32; 4],
}

/// Looks at the world without needing a camera in it, for tools.
pub struct Eye<'a> {
    pub camera: Camera,
    /// Where the camera is.
    pub transform: Mat4,
    /// Drawn in addition to the world's [`Lines`].
    pub lines: &'a [Line],
    /// Also mirror what is not in the picture. It is kept for the next picture,
    /// so this is for views that go on, and not for single small ones.
    pub surroundings: bool,
    /// Which [`Layers`] it sees.
    pub layers: u32,
}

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

#[derive(Clone, Copy, PartialEq, Eq)]
enum Binding {
    /// And which [`Variant`] of it.
    Material(u32, u32),
    Image(Option<u32>),
    /// The pictures of tiles, and which of them is where.
    Tiles(u32, u32),
}

struct Draw {
    pipeline: Pipeline,
    binding: Binding,
    mesh: Option<u32>,
    instances: Range<u32>,
    /// The parts of a large mesh to draw. Empty means all of it.
    ranges: Vec<Range<u32>>,
    /// Shows mirror images, so it is drawn after everything that does not.
    late: bool,
}

/// Something that must be drawn back to front.
struct Blended {
    /// Comes before the distance: on top of everything, and [`DrawOrder`].
    order: (bool, i32),
    depth: f32,
    pipeline: Pipeline,
    binding: Binding,
    mesh: Option<u32>,
    instance: Instance,
}

struct View {
    /// Shows the world's [`Lines`].
    lines: bool,
    camera: Camera,
    /// Where the camera is.
    place: Vec3,
    globals: Globals,
    /// Nothing if none shines into the picture.
    lamps: Option<Box<LampsUniform>>,
    clear: Option<Vec4>,
    sky: bool,
    /// What has to be drawn into the shadow maps, in this order.
    shadow_passes: Vec<ShadowPass>,
    /// Draw solid things into the scene depth first.
    depth: bool,
    /// Find how open every pixel is, from the scene depth.
    occlusion: bool,
    /// Let things melt into each other where they touch.
    seams: bool,
    /// Draw in steps: first everything solid without mirror images, then what
    /// reads that picture.
    split: bool,
    /// Things that mirror are also drawn in the first step, without their mirror
    /// images, so that they show up in each other.
    shiny_twice: bool,
    /// There is water to draw.
    water: bool,
    /// Something shows what is behind it, moved.
    glass: bool,
    under_water: bool,
    opaque: Vec<Draw>,
    blended: Vec<Draw>,
}

/// Draws solid things that throw a shadow into what the camera sees. Not the
/// same as [`View::opaque`]: a tree behind the camera can shade what is in
/// front.
struct ShadowPass {
    map: usize,
    /// What the map sees.
    matrix: Mat4,
    /// Draw the kept picture of still things, not the map that is read.
    keep: bool,
    /// Start with the kept picture of still things.
    from_kept: bool,
    casters: Vec<Draw>,
}

struct GpuMesh {
    version: u64,
    vertices: wgpu::Buffer,
    indices: Indices,
    count: u32,
    /// How its triangles were sorted.
    order: Order,
    /// The edges of its triangles, for [`ViewMode::Wire`]. Made when first
    /// needed: most games never show them.
    edges: Option<(Indices, u32)>,
    /// Its points for [`Pipeline::Outline`], see [`outline_vertices`]. Made
    /// when first needed.
    outline: Option<wgpu::Buffer>,
    center: Vec3,
    /// Opposite corners of the box around it.
    low: Vec3,
    high: Vec3,
    /// The distance from `center` to its farthest corner.
    radius: f32,
    /// The parts of a large mesh, in the order of its indices.
    pieces: Vec<Piece>,
    /// How its plants thin out. Only for the copies of [`plants_of`].
    plants: Option<Plants>,
    /// For each vertex, the bones that hold it.
    skin: Option<wgpu::Buffer>,
    /// What heat did to every vertex.
    heat: Option<wgpu::Buffer>,
    /// More numbers for every vertex, and how many vectors each has.
    extras: Option<(wgpu::Buffer, usize)>,
    /// In how many pictures simpler versions were missed.
    missed: u32,
    /// How far the surface moves in each simpler version, once they are made.
    /// The versions are meshes of their own, see [`step_of`].
    steps: Option<Vec<f32>>,
}

/// The points of a mesh for the line around it. Points at the same place all
/// move the same way, or the line would break open at every hard edge. How much
/// further a corner has to move than a flat side is in `uv`.
fn outline_vertices(vertices: &[Vertex]) -> Vec<Vertex> {
    // Adding zero makes a negative zero an ordinary one.
    let place = |vertex: &Vertex| vertex.position.map(|part| (part + 0.0).to_bits());
    let mut sides: HashMap<[u32; 3], Vec<Vec3>> = HashMap::new();
    for vertex in vertices {
        let normal = Vec3::from(vertex.normal);
        let known = sides.entry(place(vertex)).or_default();
        if known.iter().all(|other| other.dot(normal) < 0.99) {
            known.push(normal);
        }
    }
    let moved = |sides: &Vec<Vec3>| {
        let way = sides.iter().sum::<Vec3>().normalize_or(sides[0]);
        let least = sides.iter().map(|side| side.dot(way)).fold(1.0, f32::min);
        (way, 1.0 / least.max(0.5))
    };
    let moved: HashMap<_, _> = sides
        .iter()
        .map(|(at, sides)| (*at, moved(sides)))
        .collect();
    vertices
        .iter()
        .map(|vertex| {
            let (way, further) = moved[&place(vertex)];
            Vertex {
                normal: way.into(),
                uv: [further, 0.0],
                ..*vertex
            }
        })
        .collect()
}

/// The number of a simpler version of a mesh.
fn step_of(mesh: u32, step: usize) -> u32 {
    mesh | (step as u32 + 1) << 28
}

/// The part of these numbers that says which mesh it is.
const FULL_MESH: u32 = (1 << 28) - 1;

/// A mesh gets simpler versions once it stayed the same for so many pictures
/// in which they would help.
const STAYS: u32 = 10;
/// How long making simpler versions may take in each picture, in milliseconds.
/// One more round can follow, which takes about as long for a common model.
const SIMPLIFY_FOR: f32 = 1.0;
/// Things larger than this on the screen, in pixels, are shown in full anyway.
const LARGE: f32 = 700.0;

impl GpuMesh {
    /// How many triangles the parts have. No parts mean all of it.
    fn triangles(&self, ranges: &[Range<u32>]) -> u32 {
        match ranges {
            [] => self.count / 3,
            _ => ranges.iter().map(|range| range.len() as u32 / 3).sum(),
        }
    }
}

/// A model with everything that decides whether and how a camera draws it.
struct Candidate {
    order: i32,
    look: Look,
    material: u32,
    variant: u32,
    mesh: u32,
    instance: Instance,
    late: bool,
    /// How much larger than its mesh it can get, see [`MOVING_ROOM`].
    room: f32,
    in_view: bool,
    /// The mesh in full, and the ball around it.
    full: u32,
    center: Vec3,
    radius: f32,
    /// How far anything of it is from the middle, without the room to move.
    scale: f32,
    shades: bool,
    solid_shadow: bool,
}

/// What to draw into a shadow map, each with the version of its mesh.
type Casting<'a> = Vec<(u32, &'a Caster)>;

/// Something that throws a shadow.
struct Caster {
    look: Look,
    material: u32,
    variant: u32,
    mesh: u32,
    instance: Instance,
    room: f32,
    /// In the shadow maps.
    place: Vec3,
    radius: f32,
    scale: f32,
    /// Different for everything that looks different.
    number: u64,
    still: bool,
}

/// Whether it comes late, its look, its material with the variant of that, its
/// mesh and how many layers of plants show.
type BatchKey = (bool, Look, (u32, u32), u32, u8);

/// Copies of a mesh, each with its [`Candidate::room`].
type Batch = Vec<(Instance, f32)>;

/// The reach of plants counts for a camera with this tangent of half its
/// field of view, which is the usual 60 degrees.
const PLANTS_VIEW: f32 = 0.577;

/// The number of the copy of a mesh whose plants thin out with the distance.
fn plants_of(mesh: u32) -> u32 {
    mesh | 0xF << 28
}

/// How many of the same large mesh are drawn in pieces. More of them see
/// nearly every piece anyway.
const FEW: usize = 4;

/// A mesh to draw, and where.
struct Model {
    renderer: MeshRenderer,
    /// Its lighter version, if it has one.
    low_poly: Option<LowPoly>,
    /// Values for the shader files of its materials, and which [`Variant`] they
    /// make of the material and of the lighter one.
    values: Option<ShaderValues>,
    variants: [u32; 2],
    matrix: Mat4,
    tint: Vec4,
    /// Casts a shadow.
    shades: bool,
    /// See [`FullShadow`].
    solid_shadow: bool,
    /// Only its shadow is shown.
    unseen: bool,
    /// See [`AllTriangles`].
    exact: bool,
    /// Where its bones start.
    bones: Option<u32>,
    layers: u32,
    /// See [`DrawOrder`].
    order: i32,
    /// The number of the thing it is a part of, and how much that blends.
    object: Vec3,
}

struct GpuImage {
    version: u64,
    /// How many times it was halved to save memory.
    steps: u32,
    view: wgpu::TextureView,
    nearest: bool,
    held: Held,
    /// How often it was replaced by another version, and when the last time.
    changes: u32,
    changed: web_time::Instant,
}

/// How the graphics card holds an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    /// As it is, for now.
    Exact,
    /// In blocks, see [`super::blocks`].
    Packed,
    /// As it is for good, because blocks would do it harm.
    AlwaysExact,
}

impl GpuImage {
    /// Changes with everything that materials have to hear of.
    fn token(&self) -> u64 {
        (self.version * 8 + self.steps as u64) * 2 + (self.held == Held::Packed) as u64
    }
}

/// The picture of the sky, and the light that comes from it.
struct SkyImage {
    /// The image and its version.
    source: Option<(u32, u64)>,
    view: wgpu::TextureView,
    above: Vec3,
    around: Vec3,
}

struct GpuMaterial {
    /// Of the material, its images and its shader file.
    versions: [u64; 8],
    group: wgpu::BindGroup,
    own: Own,
    /// What its shader file reads.
    inputs: Option<OwnInputs>,
    /// The material without its numbers, if a program reads those. Often only
    /// they change, from picture to picture.
    besides: Option<Box<Material>>,
}

impl GpuMaterial {
    fn new(versions: [u64; 8], group: wgpu::BindGroup) -> Self {
        Self {
            versions,
            group,
            own: Own::None,
            inputs: None,
            besides: None,
        }
    }
}

/// What the shader file of a material reads.
struct OwnInputs {
    material: wgpu::Buffer,
    images: [wgpu::TextureView; 6],
    sampler: wgpu::Sampler,
    /// Shows what is behind it.
    looks_behind: bool,
    /// Its roughness can be anything.
    sets_roughness: bool,
    /// The first has the values of the material itself. The others are for
    /// objects with values of their own, in this picture.
    variants: Vec<Variant>,
    used: usize,
    /// Objects with the same values share one, so they are drawn together.
    by_values: HashMap<Vec<u32>, u32>,
}

/// A material with one set of values for its shader file.
struct Variant {
    values: Vec<Vec4>,
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
}

struct ViewSlot {
    buffer: wgpu::Buffer,
    /// Holds a [`LampsUniform`].
    lamps: wgpu::Buffer,
    /// Made for the [`Targets`] with this number, whose pictures they read.
    main: Option<(u64, Groups)>,
    shadow: wgpu::BindGroup,
    /// What each shadow map sees, and the same with the kept shadows.
    maps: Vec<(wgpu::Buffer, wgpu::BindGroup, Option<wgpu::BindGroup>)>,
}

/// The parts of a picture, in the order they are drawn.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
enum Stage {
    /// The sky and solid things. Those that mirror others have no mirror images
    /// yet, see `shiny_twice` in [`View`].
    Plain,
    /// Solid things that mirror others, with their mirror images.
    Shiny,
    /// Water and everything else that is drawn back to front.
    Blended,
}

/// What the passes of one view read.
struct Groups {
    /// For the shaders of the picture. Its scene color holds everything solid,
    /// without mirror images.
    main: wgpu::BindGroup,
    /// The same without the scene color, for the step that draws it. The shader
    /// knows that step by the one pixel in its place.
    early: wgpu::BindGroup,
    /// The same with mirror images in the scene color too, for water.
    last: wgpu::BindGroup,
    /// For passes that only need the scene depth.
    scene_depth: wgpu::BindGroup,
}

struct Targets {
    /// Different for all that were ever made.
    number: u64,
    size: (u32, u32),
    /// Whether the pictures keep true light, see [`LIGHT`].
    light: bool,
    /// None with one sample per pixel: then `resolved` is drawn into.
    color: Option<wgpu::TextureView>,
    depth: wgpu::TextureView,
    /// Solid things only, with one sample per pixel so that shaders can read it.
    scene_depth: wgpu::TextureView,
    /// Which thing every pixel of `scene_depth` belongs to.
    objects: wgpu::TextureView,
    /// How open the place behind every pixel is: first grainy, then blurred.
    occlusion_raw: wgpu::TextureView,
    occlusion_raw_group: wgpu::BindGroup,
    occlusion: wgpu::TextureView,
    /// Everything solid without mirror images, finished, for water and shiny
    /// things to read.
    scene_color: wgpu::TextureView,
    /// The same with mirror images, for water to read.
    scene_color_shiny: wgpu::TextureView,
    /// The finished picture, when something still has to change it.
    resolved: wgpu::TextureView,
    /// Lets a shader read `resolved` as if it were a material's color image,
    /// and the finished glow as its glow image.
    resolved_group: wgpu::BindGroup,
    /// The same without the glow, for the step that starts drawing it.
    resolved_alone: wgpu::BindGroup,
    /// Two pictures at a quarter of the size that the glow of bright places
    /// goes back and forth between, each with what lets a shader read it.
    bloom: [(wgpu::TextureView, wgpu::BindGroup); 2],
}

/// What is around the camera, for mirror images.
struct Around {
    /// Editors draw several.
    world: WorldId,
    sides: Sides,
    /// All sides next to each other, three in a row.
    map: wgpu::TextureView,
    pixels: u32,
    /// What one side is drawn into.
    canvas: Canvas,
    samples: u32,
    /// How large the image of the flat mirror is, which is below the sides.
    mirror_size: (u32, u32),
    /// What that is drawn into, as long as there is a mirror.
    mirror_canvas: Option<Canvas>,
    /// The mirror in that image, and from where it was seen.
    mirror: Option<(Mirror, Vec3)>,
}

impl Around {
    /// For the shaders: the plane, where its image is, and how far something
    /// may be from the plane. The place also tells how large the sides are.
    fn mirror_uniforms(&self, mirror: Option<Mirror>) -> [Vec4; 3] {
        let (wide, high) = self.mirror_size;
        let top = (self.pixels * 2) as f32;
        [
            mirror.map_or(Vec4::ZERO, |mirror| mirror.plane),
            Vec4::new(0.0, top, wide as f32, high as f32),
            Vec4::new(
                MIRROR_NEAR + mirror.map_or(0.0, |mirror| mirror.waves.unwrap_or(0.0) * 2.0),
                mirror.is_some() as u32 as f32,
                0.0,
                0.0,
            ),
        ]
    }
}

/// What a picture for mirror images is drawn into.
struct Canvas {
    targets: Targets,
    slot: Option<ViewSlot>,
}

/// A picture for mirror images, and where it goes.
struct Aside<'a> {
    eye: Eye<'a>,
    map: &'a wgpu::TextureView,
    /// Left, top, width and height in the map.
    place: (u32, u32, u32, u32),
    /// The part of it that is needed. For the image of a flat mirror.
    only: Option<(u32, u32, u32, u32)>,
    /// Leaves out water, which would cover its own image from below.
    dry: bool,
}

struct ShadowMaps {
    size: u32,
    all: wgpu::TextureView,
    each: Vec<wgpu::TextureView>,
}

impl ShadowMaps {
    fn new(device: &wgpu::Device, label: &str, size: u32, count: usize) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: count as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SHADOW,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = |dimension, first, count| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(dimension),
                base_array_layer: first,
                array_layer_count: Some(count),
                ..Default::default()
            })
        };
        let count = count as u32;
        Self {
            size,
            all: view(wgpu::TextureViewDimension::D2Array, 0, count),
            each: (0..count)
                .map(|layer| view(wgpu::TextureViewDimension::D2, layer, 1))
                .collect(),
        }
    }
}

/// A light with its place and, for a spotlight, where it shines.
pub(super) type Lamp = (PointLight, Vec3, Option<(Vec3, SpotCone)>);

fn layers_of(layers: Option<&Layers>) -> u32 {
    layers.copied().unwrap_or_default().0
}

/// A body of water in the world.
struct Water {
    /// Opposite corners of the box around it.
    low: Vec3,
    high: Vec3,
    color: Vec4,
    deep: Vec4,
    /// Wave height, speed and size, and the amount of foam.
    params: Vec4,
    extra: Vec4,
}

/// What shaders of other things react to.
struct Surroundings {
    waters: Vec<Water>,
    /// Position and radius.
    presences: Vec<Vec4>,
}

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    globals_layout: wgpu::BindGroupLayout,
    shadow_layout: wgpu::BindGroupLayout,
    scene_depth_layout: wgpu::BindGroupLayout,
    material_layout: wgpu::BindGroupLayout,
    own_layout: wgpu::BindGroupLayout,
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
    /// Programs that are built ahead, one per frame.
    to_warm: Vec<Pipeline>,
    /// Programs that nothing needs yet, but something that is switched off would, and
    /// whether for a picture that keeps true light. All that were asked for, and those
    /// still to be made.
    unseen: HashSet<(Pipeline, bool)>,
    unseen_to_warm: Vec<(Pipeline, bool)>,
    /// Pictures since what is unseen was looked through.
    since_unseen: u32,
    /// See [`Self::is_waiting`].
    waiting: bool,
    overlay: OverlayPass,
    /// The shadow maps, sharp ones first, as layers.
    shadow_maps: ShadowMaps,
    /// The still things in them, once that is worth it.
    still_shadows: Option<ShadowMaps>,
    kept: Kept,
    still_layout: wgpu::BindGroupLayout,
    /// Marks in snow, see [`SnowTrails`].
    trails: wgpu::Texture,
    trail_sampler: wgpu::Sampler,
    noise: wgpu::TextureView,
    /// Pixels of images that got another size for this picture.
    resized: u32,
    sky: SkyImage,
    sky_sampler: wgpu::Sampler,
    /// How far the lights of flat games shine, see `light_2d.rs`.
    flat_rays: wgpu::Texture,
    /// Whether pictures read the surroundings, and not the rays of 2D lights.
    shows_around: bool,
    kept_rays: Mutex<KeptRays>,
    /// WebGL2 takes too long to get ready for the relief of the ground.
    can_relief: bool,
    /// Reads single pixels of the scene depth.
    depth_sampler: wgpu::Sampler,
    targets_made: u64,
    shadow_sampler: wgpu::Sampler,
    smooth: wgpu::Sampler,
    nearest: wgpu::Sampler,
    white: wgpu::TextureView,
    /// Rock, sand and turf, once ground made of volume is shown.
    terrain: Option<[wgpu::TextureView; 3]>,
    /// The broken stone of things that melt.
    melt: Option<wgpu::TextureView>,
    /// A normal map without bumps.
    even: wgpu::TextureView,
    meshes: HashMap<u32, GpuMesh>,
    /// Meshes that were see-through at least once, see [`Self::keep_order`].
    see_through: HashSet<u32>,
    images: HashMap<(u32, Purpose), GpuImage>,
    /// The compressed images that the card reads.
    family: Option<Family>,
    materials: HashMap<u32, GpuMaterial>,
    sprites: HashMap<Option<u32>, GpuMaterial>,
    /// By the pictures of the tiles and by which of them is where.
    tiles: HashMap<(u32, u32), GpuMaterial>,
    /// For games with a window, after their first picture. Without it,
    /// everything is sent as soon as something shows it.
    arriving: Option<Arriving>,
    views: Vec<ViewSlot>,
    around: Option<Around>,
    /// The flat mirror that the last picture showed.
    mirror: Option<Mirror>,
    /// The flat sides of what mirrors, by mesh, with its version.
    flats: HashMap<u32, (u64, Vec<mirror::Flat>)>,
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
    pub(super) pictures: HashMap<u32, Drawn>,
    pub(super) pictures_made: u64,
    pub(super) copier: Option<Copier>,
    /// It draws into one of them now.
    pub(super) is_picture: bool,
    /// Something in the last picture is not loaded yet.
    pub(super) lacks: bool,
    /// Goes up when what views refer to was replaced.
    renewed: u64,
}

/// Enough for the editor's views, without keeping every size of a window that
/// is being resized.
const MAX_TARGETS: usize = 3;

async fn open_instance(backends: wgpu::Backends) -> wgpu::Instance {
    let mut options = wgpu::InstanceDescriptor::new_without_display_handle().with_env();
    options.backends &= backends;
    wgpu::util::new_instance_with_webgpu_detection(options).await
}

async fn find_adapter(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<wgpu::Adapter, String> {
    instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            ..Default::default()
        })
        .await
        .map_err(|error| error.to_string())
}

/// Looks for a graphics card without OpenGL first, and with it only if there is
/// no other way to a real one. Every instance with OpenGL has a thread and a
/// context of its own, used or not. When one renderer is closed while another
/// opens, NVIDIA's OpenGL driver on Windows can lock up: the ending thread
/// waits for the driver, and the driver for the ending thread.
async fn find_adapter_without_window() -> Result<wgpu::Adapter, String> {
    let modern = open_instance(wgpu::Backends::PRIMARY).await;
    match find_adapter(&modern, None).await {
        Ok(adapter) if adapter.get_info().device_type != wgpu::DeviceType::Cpu => Ok(adapter),
        _ => find_adapter(&open_instance(wgpu::Backends::all()).await, None).await,
    }
}

async fn open_device(adapter: &wgpu::Adapter) -> Result<(wgpu::Device, wgpu::Queue), String> {
    let opened = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("engine"),
            // Asking only for WebGL2 limits means that anything working on
            // desktop also works on the web and on phones.
            required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                .using_resolution(adapter.limits()),
            // Every card reads other compressed images, and some none.
            required_features: adapter.features() & Family::features(),
            ..Default::default()
        })
        .await
        .map_err(|error| error.to_string())?;
    log::info!("graphics: {:?}", adapter.get_info());
    Ok(opened)
}

impl Renderer {
    /// A renderer without a window, for tools and tests. See
    /// [`WindowSurface::open`] for `srgb`.
    pub async fn headless(srgb: bool) -> Result<Self, String> {
        let adapter = find_adapter_without_window().await?;
        let (device, queue) = open_device(&adapter).await?;
        let format = if srgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        Ok(Self::new(&adapter, device, queue, format))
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

    fn new(
        adapter: &wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> Self {
        let uniform = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let texture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layers = |binding, sample_type| wgpu::BindGroupLayoutEntry {
            ty: wgpu::BindingType::Texture {
                sample_type,
                view_dimension: wgpu::TextureViewDimension::D2Array,
                multisampled: false,
            },
            ..texture(binding, sample_type)
        };
        let sampler = |binding, kind| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(kind),
            count: None,
        };
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let bones = wgpu::BindGroupLayoutEntry {
            visibility: wgpu::ShaderStages::VERTEX,
            ..texture(3, wgpu::TextureSampleType::Float { filterable: false })
        };
        // Grass also reads it to move its blades.
        let noise = wgpu::BindGroupLayoutEntry {
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ..texture(11, wgpu::TextureSampleType::Float { filterable: false })
        };
        let globals_layout = layout(
            "globals",
            &[
                uniform(0),
                layers(1, wgpu::TextureSampleType::Depth),
                sampler(2, wgpu::SamplerBindingType::Comparison),
                bones,
                texture(4, wgpu::TextureSampleType::Float { filterable: false }),
                texture(5, wgpu::TextureSampleType::Float { filterable: true }),
                sampler(6, wgpu::SamplerBindingType::Filtering),
                sampler(7, wgpu::SamplerBindingType::NonFiltering),
                texture(8, wgpu::TextureSampleType::Float { filterable: true }),
                texture(9, wgpu::TextureSampleType::Float { filterable: true }),
                texture(10, wgpu::TextureSampleType::Float { filterable: false }),
                noise,
                texture(12, wgpu::TextureSampleType::Float { filterable: true }),
                sampler(13, wgpu::SamplerBindingType::Filtering),
                texture(14, wgpu::TextureSampleType::Float { filterable: false }),
                uniform(16),
            ],
        );
        // For passes that only read the scene depth.
        let scene_depth_layout = layout(
            "scene depth",
            &[
                uniform(0),
                texture(4, wgpu::TextureSampleType::Float { filterable: false }),
                sampler(7, wgpu::SamplerBindingType::NonFiltering),
                noise,
            ],
        );
        let shadow_layout = layout("shadow globals", &[uniform(0), bones, noise]);
        let still_layout = layout(
            "still shadows",
            &[
                uniform(0),
                sampler(7, wgpu::SamplerBindingType::NonFiltering),
                layers(15, wgpu::TextureSampleType::Float { filterable: false }),
            ],
        );
        let screen_layout = layout("screen", &[uniform(0)]);
        let picture =
            |binding| texture(binding, wgpu::TextureSampleType::Float { filterable: true });
        let of_material = [
            uniform(0),
            picture(1),
            sampler(2, wgpu::SamplerBindingType::Filtering),
            picture(3),
            picture(4),
            picture(5),
            picture(6),
        ];
        let material_layout = layout("material", &of_material);
        // With a shader file there is one more image and the values. With the
        // images above, these are all that WebGL2 can read in one program.
        let mut of_own = of_material.to_vec();
        of_own.extend([picture(7), uniform(9)]);
        let own_layout = layout("material with its own shader", &of_own);

        let pipelines = Pipelines::new(
            &device,
            format,
            &globals_layout,
            [&shadow_layout, &still_layout],
            &scene_depth_layout,
            [&material_layout, &own_layout],
            SAMPLES,
        );

        let features = adapter.get_texture_format_features(LIGHT);
        let needed = wgpu::TextureFormatFeatureFlags::FILTERABLE
            | wgpu::TextureFormatFeatureFlags::BLENDABLE
            | wgpu::TextureFormatFeatureFlags::MULTISAMPLE_X4
            | wgpu::TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE;
        let can_light = features.flags.contains(needed)
            && features
                .allowed_usages
                .contains(wgpu::TextureUsages::RENDER_ATTACHMENT);

        let shadow_size = Environment::default().shadow_resolution;
        let shadow_maps = ShadowMaps::new(&device, "shadow maps", shadow_size, MAX_CASCADES);
        let trail_size = SnowTrails::resolution();
        let trails = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("snow trails"),
            size: extent((trail_size, trail_size)),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rg8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let noise = make_noise(&device, &queue);
        let can_relief = device.adapter_info().backend != wgpu::Backend::Gl;
        let trail_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let depth_sampler = device.create_sampler(&Default::default());
        // A picture of the sky goes on where it ends at the sides.
        let sky_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let make_sampler = |filter, compare| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                address_mode_u: if compare {
                    wgpu::AddressMode::ClampToEdge
                } else {
                    wgpu::AddressMode::Repeat
                },
                address_mode_v: if compare {
                    wgpu::AddressMode::ClampToEdge
                } else {
                    wgpu::AddressMode::Repeat
                },
                mag_filter: filter,
                min_filter: filter,
                mipmap_filter: match filter {
                    wgpu::FilterMode::Linear => wgpu::MipmapFilterMode::Linear,
                    wgpu::FilterMode::Nearest => wgpu::MipmapFilterMode::Nearest,
                },
                // Keeps floors sharp that are seen from the side.
                anisotropy_clamp: match filter {
                    wgpu::FilterMode::Linear if !compare => 8,
                    _ => 1,
                },
                compare: compare.then_some(wgpu::CompareFunction::LessEqual),
                ..Default::default()
            })
        };
        let shadow_sampler = make_sampler(wgpu::FilterMode::Linear, true);
        let smooth = make_sampler(wgpu::FilterMode::Linear, false);
        let nearest = make_sampler(wgpu::FilterMode::Nearest, false);
        let single = |rgba: [u8; 4], purpose| {
            let image = Image {
                width: 1,
                height: 1,
                rgba: rgba.to_vec(),
                nearest: false,
            };
            upload(&device, &queue, Arc::new(image), purpose, 0, None).0
        };
        let white = single([255; 4], Purpose::Picture);
        let even = single([128, 128, 255, 255], Purpose::Data);
        let instances = make_vertex_buffer::<Instance>(&device, 1024);
        let bones = make_bone_texture(&device, 1);
        let rows = (MAX_LIGHTS * LIT_VIEWS) as u32;
        let flat_rays = make_number_texture(&device, "rays of 2D lights", (RAYS as u32, rows));
        let overlay = OverlayPass::new(&device, format, &screen_layout, &material_layout);
        let lines = make_vertex_buffer::<LineVertex>(&device, 256);

        let family = Family::of(device.features());
        Self {
            device,
            queue,
            format,
            globals_layout,
            shadow_layout,
            scene_depth_layout,
            material_layout,
            own_layout,
            pipelines,
            hidden: Hidden::default(),
            simplifying: None,
            can_light,
            light: false,
            warmed: 0,
            samples: SAMPLES,
            to_warm: Vec::new(),
            unseen: HashSet::new(),
            unseen_to_warm: Vec::new(),
            since_unseen: UNSEEN_EVERY,
            waiting: false,
            overlay,
            shadow_maps,
            still_shadows: None,
            kept: Kept::default(),
            still_layout,
            trails,
            trail_sampler,
            noise,
            resized: 0,
            sky: SkyImage {
                source: None,
                view: white.clone(),
                above: Vec3::ZERO,
                around: Vec3::ZERO,
            },
            sky_sampler,
            flat_rays,
            shows_around: false,
            kept_rays: Default::default(),
            can_relief,
            depth_sampler,
            targets_made: 0,
            shadow_sampler,
            smooth,
            nearest,
            white,
            terrain: None,
            melt: None,
            even,
            meshes: HashMap::new(),
            see_through: HashSet::new(),
            images: HashMap::new(),
            family,
            materials: HashMap::new(),
            sprites: HashMap::new(),
            tiles: HashMap::new(),
            arriving: None,
            views: Vec::new(),
            around: None,
            mirror: None,
            flats: HashMap::new(),
            size: (1, 1),
            mirrors_for: None,
            sun_maps: None,
            around_stats: FrameStats::default(),
            instances,
            bones,
            lines,
            targets: Vec::new(),
            pictures: HashMap::new(),
            pictures_made: 0,
            copier: None,
            is_picture: false,
            lacks: false,
            renewed: 0,
        }
    }

    /// Draws what every camera in the world sees into `target`, and the
    /// [`Overlay`] on top.
    /// While a browser still translates what the picture needs, `target` stays as
    /// it is and [`Self::is_waiting`] is true.
    pub fn render(&mut self, world: &mut World, target: &wgpu::TextureView, size: (u32, u32)) {
        self.draw_pictures(world);
        self.draw_around(world, None, false);
        self.render_from(world, target, size, None);
    }

    /// Whether the last picture was left out, because programs for it are not
    /// ready. Only happens in browsers without WebGPU.
    pub fn is_waiting(&self) -> bool {
        self.waiting
    }

    /// Lets the browser of this canvas translate programs on the side.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn make_programs_aside(&mut self, canvas: &wasm_bindgen::JsValue) {
        use super::aside::Aside;
        let aside = match self.device.adapter_info().backend {
            wgpu::Backend::Gl => Aside::webgl(canvas),
            _ => {
                let device = self.device.as_webgpu();
                device.and_then(|device| Aside::webgpu(wasm_bindgen::JsValue::from(device)))
            }
        };
        if let Some(aside) = aside {
            self.pipelines.make_aside(&self.device, aside);
        }
    }

    #[cfg(test)]
    pub(super) fn act_like_browser(&mut self, exact: bool) {
        let aside = super::aside::Aside { exact };
        self.pipelines.make_aside(&self.device, aside);
    }

    /// Draws what `eye` sees into `target`, ignoring the world's cameras.
    pub fn render_eye(
        &mut self,
        world: &mut World,
        target: &wgpu::TextureView,
        size: (u32, u32),
        eye: &Eye,
    ) {
        if eye.surroundings {
            self.draw_pictures(world);
            self.draw_around(world, Some(eye), false);
        }
        self.render_from(world, target, size, Some(eye));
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
    }

    pub(super) fn forget_image(&mut self, index: u32) {
        self.images.retain(|(image, _), _| *image != index);
    }

    /// Counts what an image cost together with the picture on the screen.
    pub(super) fn add_stats(&mut self, stats: &FrameStats) {
        let all = &mut self.around_stats;
        all.draws += stats.draws;
        all.objects += stats.objects;
        all.triangles += stats.triangles;
        all.passes += stats.passes;
    }

    pub(super) fn render_from(
        &mut self,
        world: &mut World,
        target: &wgpu::TextureView,
        size: (u32, u32),
        eye: Option<&Eye>,
    ) {
        let started = web_time::Instant::now();
        let quality = quality_of(world);
        self.waiting = false;
        self.pipelines.go_on(&self.device);
        self.fit_shadows(
            allowed(world).shadow_resolution,
            shadow::count(quality.part(QualityPart::Shadows)),
        );
        if quality.samples() != self.samples {
            self.samples = quality.samples();
            self.pipelines.set_samples(self.samples);
            self.targets.clear();
            // The programs of all materials follow, one per frame.
            self.warmed = 0;
            self.unseen.clear();
            self.unseen_to_warm.clear();
            self.since_unseen = UNSEEN_EVERY;
        }
        let preloads = self.arriving.is_some() || world.contains_resource::<Preload>();
        if eye.is_none() && preloads {
            self.since_unseen += 1;
            if self.since_unseen > UNSEEN_EVERY {
                self.since_unseen = 0;
                let look = allowed(world).look;
                let light = self.pipelines.keeps_light();
                self.prepare_unseen(world, light, &look, &quality);
            }
        }
        // A smaller or larger picture is made to fit at the end.
        let window = size;
        let largest = self.device.limits().max_texture_dimension_2d as f32;
        let scale = quality
            .render_scale()
            .min(largest / size.0.max(size.1).max(1) as f32);
        let size = match scale == 1.0 {
            true => size,
            false => (
                ((size.0 as f32 * scale) as u32).max(1),
                ((size.1 as f32 * scale) as u32).max(1),
            ),
        };
        self.upload_trails(world);
        self.resized = 0;
        self.go_on_loading(world);
        self.prepare_sky(world);
        let mut instances = Vec::new();
        let mut bones = Vec::new();
        let mut views = self.collect(world, size, eye, false, &mut instances, &mut bones);
        let mode = world
            .get_resource::<ViewMode>()
            .copied()
            .unwrap_or_default();
        if mode != ViewMode::Material {
            for view in &mut views {
                view.opaque
                    .retain(|draw| !matches!(draw.pipeline, Pipeline::Outline { .. }));
                for draw in view.opaque.iter_mut().chain(&mut view.blended) {
                    if let Pipeline::Mesh(look) = &mut draw.pipeline {
                        look.view = mode;
                        if let (ViewMode::Wire, Some(mesh)) = (mode, draw.mesh) {
                            self.prepare_edges(world, mesh);
                        }
                    }
                }
                // A calm background instead of the sky, as modelling programs
                // have it.
                view.sky = false;
                view.clear = Some(Vec4::new(0.028, 0.03, 0.036, 1.0));
            }
        }
        self.upload_bones(bones);
        let lines: Vec<LineVertex> = world
            .resource::<Lines>()
            .0
            .iter()
            .filter(|_| !self.is_picture)
            .chain(eye.map_or(&[][..], |eye| eye.lines))
            .flat_map(|line| [(line.from, line.color), (line.to, line.color)])
            .map(|(position, color)| LineVertex {
                position: position.into(),
                color: color.into(),
            })
            .collect();
        let bytes: &[u8] = bytemuck::cast_slice(&lines);
        if bytes.len() as u64 > self.lines.size() {
            let count = lines.len().next_power_of_two();
            self.lines = make_vertex_buffer::<LineVertex>(&self.device, count);
        }
        self.queue.write_buffer(&self.lines, 0, bytes);

        let overlay = match eye {
            Some(_) => &[][..],
            None => &world.resource::<Overlay>().0,
        };
        if !overlay.is_empty() {
            for quads in overlay.chunk_by(|a, b| a.image == b.image) {
                self.prepare_sprite(world, quads[0].image.map(|image| image.index));
            }
            let encode = !self.format.is_srgb();
            self.overlay
                .prepare(&self.device, &self.queue, window, encode, overlay);
        }

        let look = allowed(world).look;
        let light = mode == ViewMode::Material
            && views.iter().any(|view| view.sky)
            && self.keeps_light(&views, &look, &quality);
        self.pipelines.set_light(&self.device, light);
        for view in &mut views {
            view.globals.detail.w = light as u32 as f32;
        }

        let seams = views.iter().any(|view| view.seams);
        if seams {
            self.pipelines.prepare(&self.device, Pipeline::Seams);
        }
        // Building a program takes long enough to make a game stop for a
        // moment, most of all in a browser. So the programs of all materials
        // are built soon after the materials arrive, and not when something
        // with a new look first comes into view. One per frame: all at once
        // kept the first picture of a large scene away for many seconds
        // where the browser has to translate every program first.
        let has_relief = self.has_relief(world);
        let materials = world.resource::<Assets<Material>>();
        if materials.count() != self.warmed {
            let is_first = std::mem::replace(&mut self.warmed, materials.count()) == 0;
            let spare = world.get_resource::<SpareMaterials>();
            let spare = spare.map_or(&[][..], |spare| &spare.0);
            for (handle, material) in materials.iter() {
                if spare.contains(&handle) {
                    continue;
                }
                let own = learn(&mut self.pipelines, &self.device, world, material);
                let mut look = Look::new(material, own, false, false).sketched(&quality);
                // Without this, WebGL2 spent 20 seconds on a program that it
                // never uses.
                look.relief &= has_relief;
                let all = [
                    Some(Pipeline::Mesh(look)),
                    look.shadow(),
                    look.depth(false),
                    material.has_outline().then(|| look.outline()).flatten(),
                ];
                for pipeline in all.into_iter().flatten() {
                    if !self.pipelines.is_made(pipeline) && !self.to_warm.contains(&pipeline) {
                        self.to_warm.push(pipeline);
                    }
                }
            }
            let melts = materials.iter().any(|(handle, material)| {
                matches!(material.surface, Surface::Rock | Surface::Melt)
                    && !world
                        .get_resource::<SpareMaterials>()
                        .is_some_and(|spare| spare.0.contains(&handle))
            });
            if melts {
                self.prepare_melt();
            }
            if is_first {
                // With the first picture, or the game stops for a moment when
                // its objects stand still for the first time.
                self.to_warm.push(Pipeline::StillShadows);
            }
        }
        if self.arriving.is_none() && world.contains_resource::<Uploads>() {
            self.arriving = Some(Arriving::default());
        }
        if let Some(pipeline) = self.to_warm.pop() {
            match self.pipelines.has_to_wait(pipeline) {
                true => self.to_warm.insert(0, pipeline),
                false => self.pipelines.warm(&self.device, pipeline),
            }
        } else if let Some((pipeline, light)) = self.unseen_to_warm.pop() {
            match self.pipelines.has_to_wait(pipeline) {
                true => self.unseen_to_warm.insert(0, (pipeline, light)),
                false => self.pipelines.warm_for(&self.device, pipeline, light),
            }
        }
        for draw in views.iter().flat_map(|view| &view.blended) {
            if let Some(mesh) = draw.mesh {
                self.keep_order(world, mesh);
            }
        }
        for draw in views.iter().flat_map(|view| &view.opaque) {
            if let (Pipeline::Outline { .. }, Some(mesh)) = (draw.pipeline, draw.mesh) {
                self.prepare_outline(world, mesh);
            }
        }
        let passes = views.iter().flat_map(|view| &view.shadow_passes);
        for draw in passes.flat_map(|pass| &pass.casters) {
            if let Pipeline::Mesh(look) = draw.pipeline {
                if let Some(shadow) = look.shadow() {
                    self.pipelines.prepare(&self.device, shadow);
                }
            }
        }
        for draw in views
            .iter()
            .flat_map(|view| view.opaque.iter().chain(&view.blended))
        {
            self.pipelines.prepare(&self.device, draw.pipeline);
            if let Pipeline::Mesh(look) = draw.pipeline {
                let others = [
                    look.shadow(),
                    look.depth(false),
                    look.depth(true).filter(|_| seams),
                ];
                for other in others.into_iter().flatten() {
                    self.pipelines.prepare(&self.device, other);
                }
            }
        }
        for view in views.iter().filter(|view| view.shiny_twice) {
            for draw in view.opaque.iter().filter(|draw| draw.late) {
                if let Pipeline::Mesh(look) = draw.pipeline {
                    self.pipelines
                        .prepare(&self.device, look.mirrored_by_others());
                }
            }
        }
        if views
            .iter()
            .flat_map(|view| &view.shadow_passes)
            .any(|pass| pass.keep)
        {
            self.pipelines.prepare(&self.device, Pipeline::StillShadows);
            if self.still_shadows.is_none() {
                let ShadowMaps { size, each, .. } = &self.shadow_maps;
                let maps = ShadowMaps::new(&self.device, "still shadows", *size, each.len());
                self.still_shadows = Some(maps);
            }
        }
        // The view whose camera is below water, if any.
        let dived = views.iter().position(|view| view.under_water);
        // The view whose look the finished picture gets: the one below water,
        // or else the first that shows a world.
        // Bumps that are painted into a flat surface have edges in its middle,
        // where the usual smoothing of outlines does not look.
        let painted_edges = views.iter().position(|view| {
            view.sky
                && view.opaque.iter().any(
                    |draw| matches!(draw.pipeline, Pipeline::Mesh(look) if look.relief && look.view == ViewMode::Material),
                )
        });
        if let Some(index) = painted_edges {
            views[index].globals.look_grain.w = 1.0;
        }
        let full = eye.is_none_or(|eye| eye.surroundings);
        let flat_lit = views.iter().any(|view| view.globals.flat_counts.x > 0.0);
        if full {
            let mirrors = |view: &&View| {
                let perspective = matches!(view.camera.projection, Projection::Perspective { .. });
                let shown = view.globals.shadows.w > 0.5 && !view.under_water;
                shown && perspective && !flat_lit
            };
            let shown = views.iter().find(mirrors);
            self.mirrors_for = shown.map(|view| (world.id(), view.camera, view.place));
            self.mirror = match views.iter().find(mirrors) {
                Some(view) => self.find_mirror(world, view, &instances),
                None => None,
            };
            self.size = size;
        }
        let known = |around: &Around| around.world == world.id();
        let shows_around = full && !flat_lit && self.around.as_ref().is_some_and(known);
        if shows_around != self.shows_around {
            self.shows_around = shows_around;
            self.renew_groups();
        }
        if !shows_around {
            for view in &mut views {
                view.globals.around = [Vec4::ZERO; around::SIDES];
            }
        } else if let Some(around) = &self.around {
            for view in &mut views {
                let shown = around.mirror.filter(|(_, from)| *from == view.place);
                view.globals.mirror = around.mirror_uniforms(shown.map(|(mirror, _)| mirror));
            }
        }
        // How many pixels high a letter is, if the picture is made of them.
        let in_letters = world.get_resource::<Ascii>().is_some_and(|ascii| ascii.0);
        if in_letters {
            let scale = world.get_resource::<WindowState>();
            let height = letter_height(scale.map_or(1.0, |window| window.scale_factor));
            for view in &mut views {
                view.globals.light_below.w = height;
            }
        }
        let finished = dived
            .or_else(|| {
                // A flat world has no sky. Small pictures of single things
                // are made without one too, and stay as they are.
                let is_world = |camera: &Camera| {
                    camera.sky || matches!(camera.projection, Projection::Orthographic { .. })
                };
                let plain = look.is_plain() && !in_letters;
                if plain || eye.is_some_and(|eye| !is_world(&eye.camera)) {
                    return None;
                }
                let with_sky = views.iter().position(|view| view.sky);
                with_sky.or((!views.is_empty()).then_some(0))
            })
            .or(painted_edges.filter(|_| eye.is_none_or(|eye| eye.camera.sky)))
            // The last step is also the one that stretches a smaller picture,
            // and the one that smooths edges when nothing else does.
            .or(((size != window || self.samples == 1) && !views.is_empty()).then_some(0))
            // And the one that turns true light into a picture for the screen.
            .or(light
                .then(|| views.iter().position(|view| view.sky))
                .flatten());
        if let Some(index) = finished {
            let smooth = &mut views[index].globals.look_grain.w;
            match quality.part(QualityPart::Antialiasing) {
                Detail::Off => *smooth = 0.0,
                Detail::Low | Detail::Ultra => *smooth = 1.0,
                _ => {}
            }
        }
        let glows = finished.is_some() && !look.is_plain() && look.bloom > 0.0;
        if finished.is_some() {
            let steps =
                [BloomStep::Bright, BloomStep::Across, BloomStep::Down].map(Pipeline::Bloom);
            for pipeline in steps.into_iter().chain([Pipeline::Finish]) {
                self.pipelines.prepare(&self.device, pipeline);
            }
        }
        if views.iter().any(|view| view.occlusion) {
            self.pipelines.prepare(&self.device, Pipeline::Occlusion);
            self.pipelines
                .prepare(&self.device, Pipeline::OcclusionBlur);
        }
        if self.pipelines.is_missing() {
            // Half of a picture would look broken. What was already sent to the
            // graphics card is kept, only shadows that were about to be drawn
            // are not.
            self.waiting = true;
            self.kept.forget();
            self.queue.submit([]);
            return;
        }

        let bytes: &[u8] = bytemuck::cast_slice(&instances);
        if bytes.len() as u64 > self.instances.size() {
            let count = instances.len().next_power_of_two();
            self.instances = make_vertex_buffer::<Instance>(&self.device, count);
        }
        self.queue.write_buffer(&self.instances, 0, bytes);
        while self.views.len() < views.len() {
            let slot = self.make_view_slot();
            self.views.push(slot);
        }
        for (view, slot) in views.iter().zip(&self.views) {
            self.send_view(view, slot);
            for pass in &view.shadow_passes {
                let mut globals = view.globals;
                globals.view_proj = pass.matrix;
                globals.shadows.w = pass.map as f32;
                self.queue
                    .write_buffer(&slot.maps[pass.map].0, 0, bytemuck::bytes_of(&globals));
            }
        }
        if let Some(still) = &self.still_shadows {
            for (view, slot) in views.iter().zip(&mut self.views) {
                for pass in view.shadow_passes.iter().filter(|pass| pass.from_kept) {
                    let (buffer, _, group) = &mut slot.maps[pass.map];
                    group.get_or_insert_with(|| {
                        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some("still shadows"),
                            layout: &self.still_layout,
                            entries: &[
                                wgpu::BindGroupEntry {
                                    binding: 0,
                                    resource: buffer.as_entire_binding(),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 7,
                                    resource: wgpu::BindingResource::Sampler(&self.depth_sampler),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 15,
                                    resource: wgpu::BindingResource::TextureView(&still.all),
                                },
                            ],
                        })
                    });
                }
            }
        }
        let targets = match self
            .targets
            .iter()
            .position(|t| t.size == size && t.light == light)
        {
            Some(index) => self.targets.remove(index),
            None => self.make_targets(size, light),
        };
        if self.targets.len() == MAX_TARGETS {
            self.targets.remove(0);
        }
        self.targets.push(targets);
        let targets = &self.targets[self.targets.len() - 1];
        for index in 0..views.len() {
            let current = self.views[index].main.as_ref().map(|groups| groups.0);
            if current != Some(targets.number) {
                let slot = &self.views[index];
                let buffer = (&slot.buffer, &slot.lamps);
                let groups = Groups {
                    main: self.make_main_group(buffer, targets, &targets.scene_color, true),
                    early: self.make_main_group(buffer, targets, &self.white, false),
                    last: self.make_main_group(buffer, targets, &targets.scene_color_shiny, true),
                    scene_depth: self.make_scene_depth_group(&slot.buffer, targets),
                };
                self.views[index].main = Some((targets.number, groups));
            }
        }
        fn groups(slot: &ViewSlot) -> &Groups {
            &slot.main.as_ref().expect("made above").1
        }
        // The picture goes through one more step when a camera is under water.
        let picture = match finished {
            Some(_) => &targets.resolved,
            None => target,
        };

        let mut encoder = self.device.create_command_encoder(&Default::default());
        for (index, (view, slot)) in views.iter().zip(&self.views).enumerate() {
            for pass in &view.shadow_passes {
                self.draw_shadows(&mut encoder, pass, slot);
            }
            if view.depth {
                self.draw_scene_depth(&mut encoder, view, slot, targets);
            }
            if view.occlusion {
                self.draw_occlusion(&mut encoder, slot, targets);
            }
            let load = match view.clear {
                // A plain color is no light.
                Some(color) if light => {
                    wgpu::LoadOp::Clear(self.clear_color(color.truncate().extend(0.0)))
                }
                Some(color) => wgpu::LoadOp::Clear(self.clear_color(color)),
                None if index == 0 => wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                None => wgpu::LoadOp::Load,
            };
            // With mirrors the picture is drawn in steps, and each step can
            // read what the ones before it drew: first everything solid, then
            // shiny things again with what they mirror, then water and other
            // see-through things.
            // Each entry is where a step ends, and what it reads.
            let groups = groups(slot);
            let shiny = view.opaque.iter().any(|draw| draw.late);
            let twice = view.shiny_twice;
            // Blending edges is a step too: it reads the picture of all solid
            // things, and see-through ones come on top.
            let after = view.water || view.seams || view.glass;
            let steps: &[(Stage, &wgpu::BindGroup)] = match (view.split, shiny, after) {
                (false, ..) if view.seams => &[
                    (Stage::Shiny, &groups.early),
                    (Stage::Blended, &groups.main),
                ],
                (false, ..) => &[(Stage::Blended, &groups.main)],
                (true, true, true) => &[
                    (Stage::Plain, &groups.early),
                    (Stage::Shiny, &groups.main),
                    (Stage::Blended, &groups.last),
                ],
                (true, ..) => &[
                    (Stage::Plain, &groups.early),
                    (Stage::Blended, &groups.main),
                ],
            };
            let mut next = Stage::Plain;
            for (index, &(end, group)) in steps.iter().enumerate() {
                let (first, last) = (index == 0, index + 1 == steps.len());
                let kept = match index {
                    0 => &targets.scene_color,
                    _ => &targets.scene_color_shiny,
                };
                // With one sample there is nothing to resolve. The picture is
                // drawn in its place, and copied for the steps that read it.
                let (view_of_color, resolve_target) = match &targets.color {
                    Some(color) => (color, Some(if last { picture } else { kept })),
                    None => (&targets.resolved, None),
                };
                if targets.color.is_none() && index > 0 {
                    let before = match index {
                        1 => &targets.scene_color,
                        _ => &targets.scene_color_shiny,
                    };
                    encoder.copy_texture_to_texture(
                        targets.resolved.texture().as_image_copy(),
                        before.texture().as_image_copy(),
                        extent(size),
                    );
                }
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("main"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: view_of_color,
                        depth_slice: None,
                        resolve_target,
                        ops: wgpu::Operations {
                            load: if first { load } else { wgpu::LoadOp::Load },
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &targets.depth,
                        depth_ops: Some(wgpu::Operations {
                            load: if first {
                                wgpu::LoadOp::Clear(1.0)
                            } else {
                                wgpu::LoadOp::Load
                            },
                            store: if last {
                                wgpu::StoreOp::Discard
                            } else {
                                wgpu::StoreOp::Store
                            },
                        }),
                        stencil_ops: None,
                    }),
                    ..Default::default()
                });
                pass.set_bind_group(0, group, &[]);
                let stages = [Stage::Plain, Stage::Shiny, Stage::Blended];
                for stage in stages
                    .into_iter()
                    .filter(|stage| (next..=end).contains(stage))
                {
                    match stage {
                        Stage::Plain => {
                            if view.sky {
                                pass.set_pipeline(self.pipelines.get(Pipeline::Sky));
                                pass.draw(0..3, 0..1);
                            }
                            for draw in &view.opaque {
                                match (draw.late, draw.pipeline) {
                                    (false, pipeline) => self.draw(&mut pass, draw, pipeline),
                                    (true, Pipeline::Mesh(look)) if twice => {
                                        self.draw(&mut pass, draw, look.mirrored_by_others());
                                    }
                                    _ => {}
                                }
                            }
                        }
                        Stage::Shiny => {
                            for draw in view.opaque.iter().filter(|draw| draw.late) {
                                self.draw(&mut pass, draw, draw.pipeline);
                            }
                        }
                        Stage::Blended => {
                            if view.seams {
                                pass.set_pipeline(self.pipelines.get(Pipeline::Seams));
                                pass.draw(0..3, 0..1);
                            }
                            for draw in &view.blended {
                                self.draw(&mut pass, draw, draw.pipeline);
                            }
                            if !lines.is_empty() && view.lines {
                                pass.set_pipeline(self.pipelines.get(Pipeline::Lines));
                                pass.set_vertex_buffer(0, self.lines.slice(..));
                                pass.draw(0..lines.len() as u32, 0..1);
                            }
                        }
                    }
                }
                next = match end {
                    Stage::Plain => Stage::Shiny,
                    _ => Stage::Blended,
                };
            }
        }
        if views.is_empty() {
            // Without a camera, still show a defined picture.
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("clear"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
        }
        if let Some(index) = finished {
            let globals = &groups(&self.views[index]).early;
            let [(first, first_group), (second, second_group)] = &targets.bloom;
            // The glow: what is bright, spread sideways, then up and down. The
            // last step always runs and adds the result to the picture.
            let mut steps = vec![(Pipeline::Finish, target, &targets.resolved_group)];
            if glows {
                steps = vec![
                    (
                        Pipeline::Bloom(BloomStep::Bright),
                        first,
                        &targets.resolved_alone,
                    ),
                    (Pipeline::Bloom(BloomStep::Across), second, first_group),
                    (Pipeline::Bloom(BloomStep::Down), first, second_group),
                    (Pipeline::Finish, target, &targets.resolved_group),
                ];
            }
            for (pipeline, into, image) in steps {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("finish"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: into,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                pass.set_pipeline(self.pipelines.get(pipeline));
                pass.set_bind_group(0, globals, &[]);
                pass.set_bind_group(1, image, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        if !overlay.is_empty() {
            self.overlay.draw(&mut encoder, target, overlay, |image| {
                let group = self.sprites.get(&image.map(|image| image.index));
                group.map(|material| &material.group)
            });
        }
        let extra = std::mem::take(&mut self.around_stats);
        let mut stats = FrameStats {
            hidden: self.hidden.found,
            ..extra
        };
        for view in &views {
            for draw in view.opaque.iter().chain(&view.blended) {
                let mesh = draw.mesh.and_then(|mesh| self.meshes.get(&mesh));
                let triangles = mesh.map_or(2, |mesh| mesh.triangles(&draw.ranges)) as u64;
                stats.in_view += triangles * draw.instances.len() as u64;
            }
            // Solid things are drawn once for the picture and once more for
            // the scene depth, and those that mirror once more. Shadows have a
            // list of their own.
            let times = 1 + view.depth as u32;
            let twice = view.shiny_twice;
            for (draw, times) in view
                .opaque
                .iter()
                .map(|draw| (draw, times + (twice && draw.late) as u32))
                .chain(view.blended.iter().map(|draw| (draw, 1)))
                .chain(
                    view.shadow_passes
                        .iter()
                        .flat_map(|pass| &pass.casters)
                        .map(|draw| (draw, 1)),
                )
            {
                let count = draw.instances.len() as u32;
                let mesh = draw.mesh.and_then(|mesh| self.meshes.get(&mesh));
                let triangles = mesh.map_or(2, |mesh| mesh.triangles(&draw.ranges));
                stats.draws += times * draw.ranges.len().max(1) as u32;
                stats.objects += count * times;
                stats.triangles += (triangles * count * times) as u64;
            }
            let steps = match (view.split, view.water || view.seams || view.glass) {
                (false, _) => 1 + view.seams as u32,
                (true, true) if view.opaque.iter().any(|draw| draw.late) => 3,
                (true, _) => 2,
            };
            stats.passes += steps + view.shadow_passes.len() as u32 + view.depth as u32;
            stats.draws += view
                .shadow_passes
                .iter()
                .filter(|pass| pass.from_kept)
                .count() as u32;
            stats.passes += 2 * view.occlusion as u32;
        }
        // Simpler versions share the points of the full mesh.
        stats.mesh_memory = self
            .meshes
            .iter()
            .map(|(number, mesh)| {
                let more = [&mesh.outline, &mesh.skin, &mesh.heat];
                let extras = mesh.extras.as_ref().map(|(buffer, _)| buffer);
                let more = more.into_iter().flatten().chain(extras);
                let more = more.map(wgpu::Buffer::size);
                let full = number & FULL_MESH;
                let is_step = *number != full && *number != plants_of(full);
                let points = mesh.vertices.size() + more.sum::<u64>();
                mesh.indices.bytes() + if is_step { 0 } else { points }
            })
            .sum();
        let textures = || self.images.values().map(|image| image.view.texture());
        stats.image_memory = textures().map(memory_of).sum();
        let exact: u64 = textures().map(exact_memory_of).sum();
        stats.image_memory_saved = exact.saturating_sub(stats.image_memory);
        stats.passes += finished.map_or(0, |_| 1 + 3 * glows as u32);
        self.queue.submit([encoder.finish()]);
        stats.prepare_ms = started.elapsed().as_secs_f32() * 1000.0;
        world.insert_resource(stats);
    }

    fn forget_around_slot(&mut self) {
        if let Some(around) = &mut self.around {
            around.canvas.slot = None;
            if let Some(canvas) = &mut around.mirror_canvas {
                canvas.slot = None;
            }
        }
    }

    /// Draws the side of the surroundings that needs it most, or `all` of them.
    /// Only when the last picture had mirror images. It uses the programs of the
    /// picture, so it waits for those that are not made yet.
    fn draw_around(&mut self, world: &mut World, eye: Option<&Eye>, all: bool) {
        let quality = quality_of(world);
        let detail = quality.part(QualityPart::Reflections);
        let is_plain = world.get_resource::<ViewMode>() == Some(&ViewMode::Wire)
            || world.get_resource::<ViewMode>() == Some(&ViewMode::Solid);
        if detail < Detail::High || !allowed(world).reflections {
            if self.around.take().is_some() {
                self.renew_groups();
            }
            return;
        }
        let known = |(of, ..): &(WorldId, Camera, Vec3)| *of == world.id() && !is_plain;
        let Some((_, camera, place)) = self.mirrors_for.filter(known) else {
            return;
        };
        let (light, samples) = (self.light, self.samples);
        // A small picture in between may have used the other programs.
        self.pipelines.set_light(&self.device, light);
        let pixels = around::pixels(detail == Detail::Ultra);
        let mirror_size = self.mirror_size(detail, pixels);
        let fits = |around: &Around| {
            let made = (around.canvas.targets.light, around.samples, around.pixels);
            around.world == world.id()
                && made == (light, samples, pixels)
                && around.mirror_size == mirror_size
        };
        if quality.samples() != samples {
            return;
        }
        if !self.around.as_ref().is_some_and(fits) {
            let format = if light { LIGHT } else { self.format };
            let size = ((pixels * 3).max(mirror_size.0), pixels * 2 + mirror_size.1);
            let around = Around {
                world: world.id(),
                sides: Sides::default(),
                map: make_target(&self.device, "surroundings", size, 1, format),
                pixels,
                canvas: self.make_canvas((pixels, pixels), light),
                samples,
                mirror_size,
                mirror_canvas: None,
                mirror: None,
            };
            self.around = Some(around);
            self.renew_groups();
        }
        // Taken out, because the rest of the renderer is needed to draw it.
        let Some(mut around) = self.around.take() else {
            return;
        };
        let mut next = around.sides.next(place);
        if all {
            next = Some(0);
        }
        while let Some(side) = next {
            if !self.draw_side(world, &mut around, (camera, place), side) {
                break;
            }
            around.sides.set(side, place);
            next = (all && side + 1 < around::SIDES).then_some(side + 1);
        }
        self.draw_mirror(world, &mut around, eye);
        self.around = Some(around);
    }

    fn make_canvas(&mut self, size: (u32, u32), light: bool) -> Canvas {
        Canvas {
            targets: self.make_targets(size, light),
            slot: None,
        }
    }

    /// How large the image of a flat mirror is, for a picture like the last one.
    fn mirror_size(&self, detail: Detail, pixels: u32) -> (u32, u32) {
        let (wide, high) = self.size;
        let part = if detail == Detail::Ultra { 1 } else { 2 };
        let largest = self.device.limits().max_texture_dimension_2d;
        (
            wide.div_ceil(part).clamp(1, largest),
            high.div_ceil(part).clamp(1, largest - pixels * 2),
        )
    }

    /// The flat thing in the picture that mirrors most.
    fn find_mirror(
        &mut self,
        world: &World,
        view: &View,
        instances: &[Instance],
    ) -> Option<Mirror> {
        let meshes = world.resource::<Assets<Mesh>>();
        let materials = world.resource::<Assets<Material>>();
        let mut all = Vec::new();
        for draw in view.opaque.iter().chain(&view.blended) {
            let (Some(number), Binding::Material(material, _)) = (draw.mesh, draw.binding) else {
                continue;
            };
            let Some((material, _)) = materials.versioned(material) else {
                continue;
            };
            let is_water = material.surface == Surface::Water;
            if !draw.late && !is_water {
                continue;
            }
            let Some((mesh, version)) = meshes.versioned(number) else {
                continue;
            };
            let known = self.flats.entry(number).or_insert((0, Vec::new()));
            if known.0 != version + 1 {
                let sides = match is_water {
                    true => mirror::whole_side(mesh).into_iter().collect(),
                    false => mirror::flat_sides(mesh),
                };
                *known = (version + 1, sides);
            }
            // Waves are as high as this, and the image has to begin below them.
            let (worth, waves) = match is_water {
                true => (WATER_MIRRORS, Some(material.params.x.max(0.0))),
                false => {
                    let rough = (material.params.y / MIRROR_ROUGHEST).clamp(0.0, 1.0);
                    (1.0 - rough, None)
                }
            };
            let start = draw.instances.start as usize;
            let end = (draw.instances.end as usize).min(start + MOST_MIRRORS);
            for instance in instances.get(start..end).unwrap_or_default() {
                all.extend(known.1.iter().filter_map(|flat| {
                    let sight = view.globals.view_proj;
                    Mirror::new(flat, instance.model, sight, view.place, (worth, waves))
                }));
            }
        }
        Mirror::best(all.into_iter(), self.mirror.as_ref())
    }

    /// Draws what the flat mirror of the last picture shows from here.
    fn draw_mirror(&mut self, world: &mut World, around: &mut Around, eye: Option<&Eye>) {
        around.mirror = None;
        let Some(mirror) = self.mirror else {
            around.mirror_canvas = None;
            return;
        };
        let seen = match eye {
            Some(eye) => Some((eye.camera, eye.transform, eye.layers)),
            None => {
                let mut cameras = world.query::<(&Camera, &GlobalTransform, Option<&Layers>)>();
                let of_world = |camera: &Camera| {
                    camera.sky && matches!(camera.projection, Projection::Perspective { .. })
                };
                cameras
                    .iter(world)
                    .filter(|(camera, ..)| of_world(camera))
                    .min_by_key(|(camera, ..)| camera.order)
                    .map(|(camera, place, layers)| (*camera, place.0, layers_of(layers)))
            }
        };
        let Some((camera, place, layers)) = seen else {
            return;
        };
        let from = place.w_axis.truncate();
        if camera.near_plane.is_some() || mirror.plane.dot(from.extend(1.0)) <= 0.0 {
            return;
        }
        let (camera, transform) = mirror.eye(camera, place);
        let size = around.mirror_size;
        let mut canvas = match around.mirror_canvas.take() {
            Some(canvas) => canvas,
            None => self.make_canvas(size, around.canvas.targets.light),
        };
        let aside = Aside {
            eye: Eye {
                camera,
                transform,
                lines: &[],
                surroundings: false,
                layers,
            },
            map: &around.map,
            place: (0, around.pixels * 2, size.0, size.1),
            only: Some(mirror.area(size)),
            dry: mirror.waves.is_some(),
        };
        if self.draw_aside(world, &mut canvas, &aside) {
            around.mirror = Some((mirror, from));
        }
        around.mirror_canvas = Some(canvas);
    }

    /// The groups of all views have to read other pictures from now on.
    fn renew_groups(&mut self) {
        self.renewed += 1;
        for view in &mut self.views {
            view.main = None;
        }
    }

    fn draw_side(
        &mut self,
        world: &mut World,
        around: &mut Around,
        (camera, place): (Camera, Vec3),
        side: usize,
    ) -> bool {
        let pixels = around.pixels;
        let (camera, transform) = around::eye(camera, place, side, pixels);
        let (column, row) = (side as u32 % 3, side as u32 / 3);
        let aside = Aside {
            eye: Eye {
                camera,
                transform,
                lines: &[],
                surroundings: false,
                layers: Layers::FIRST,
            },
            map: &around.map,
            place: (column * pixels, row * pixels, pixels, pixels),
            only: None,
            dry: false,
        };
        self.draw_aside(world, &mut around.canvas, &aside)
    }

    /// False if programs for it are missing.
    fn draw_aside(&mut self, world: &mut World, canvas: &mut Canvas, aside: &Aside) -> bool {
        let (left, top, wide, high) = aside.place;
        let size = (wide, high);
        let (mut instances, mut bones) = (Vec::new(), Vec::new());
        let mut views = self.collect(
            world,
            size,
            Some(&aside.eye),
            true,
            &mut instances,
            &mut bones,
        );
        let Some(mut view) = views.pop() else {
            return false;
        };
        view.globals.detail.w = canvas.targets.light as u32 as f32;
        view.globals.around = [Vec4::ZERO; around::SIDES];
        if aside.only.is_some() {
            // Behind a mirror one is not under water.
            view.globals.counts.w = 0.0;
        }
        if aside.dry {
            let materials = world.resource::<Assets<Material>>();
            let is_dry = |draw: &Draw| match draw.binding {
                Binding::Material(material, _) => materials
                    .versioned(material)
                    .is_none_or(|(material, _)| material.surface != Surface::Water),
                _ => true,
            };
            view.opaque.retain(is_dry);
            view.blended.retain(is_dry);
        }
        let mut needed = vec![Pipeline::Sky, Pipeline::Around];
        for draw in view.opaque.iter().chain(&view.blended) {
            needed.push(draw.pipeline);
            if let Pipeline::Mesh(look) = draw.pipeline {
                needed.extend(look.depth(false));
            }
        }
        let mut is_ready = true;
        for pipeline in needed {
            if pipeline.own().is_none() && !self.pipelines.is_made(pipeline) {
                self.pipelines.warm(&self.device, pipeline);
                is_ready &= self.pipelines.is_made(pipeline);
            }
        }
        if !is_ready {
            return false;
        }
        for draw in &view.opaque {
            if let (Pipeline::Outline { .. }, Some(mesh)) = (draw.pipeline, draw.mesh) {
                self.prepare_outline(world, mesh);
            }
        }
        let before = self.bones.height();
        self.upload_bones(bones);
        if self.bones.height() != before {
            canvas.slot = None;
        }
        let bytes: &[u8] = bytemuck::cast_slice(&instances);
        if bytes.len() as u64 > self.instances.size() {
            let count = instances.len().next_power_of_two();
            self.instances = make_vertex_buffer::<Instance>(&self.device, count);
        }
        self.queue.write_buffer(&self.instances, 0, bytes);

        let targets = &canvas.targets;
        let (into, resolve_target) = match &targets.color {
            Some(color) => (color, Some(&targets.scene_color)),
            None => (&targets.scene_color, None),
        };
        let mut slot = canvas.slot.take().unwrap_or_else(|| self.make_view_slot());
        if slot.main.is_none() {
            let buffers = (&slot.buffer, &slot.lamps);
            let groups = Groups {
                main: self.make_main_group(buffers, targets, &targets.scene_color, false),
                early: self.make_main_group(buffers, targets, &self.white, false),
                last: self.make_main_group(buffers, targets, &self.white, false),
                scene_depth: self.make_scene_depth_group(&slot.buffer, targets),
            };
            slot.main = Some((targets.number, groups));
        }
        let groups = &slot.main.as_ref().expect("made above").1;
        self.send_view(&view, &slot);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        if view.depth {
            self.draw_scene_depth(&mut encoder, &view, &slot, targets);
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("surroundings"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: into,
                    depth_slice: None,
                    resolve_target,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &targets.depth,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            if let Some((x, y, wide, high)) = aside.only {
                pass.set_scissor_rect(x, y, wide, high);
            }
            pass.set_bind_group(0, &groups.early, &[]);
            pass.set_pipeline(self.pipelines.get(Pipeline::Sky));
            pass.draw(0..3, 0..1);
            for draw in view.opaque.iter().chain(&view.blended) {
                self.draw(&mut pass, draw, draw.pipeline);
            }
        }
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("side of the surroundings"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: aside.map,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            let [x, y, w, h] = [left, top, wide, high].map(|number| number as f32);
            pass.set_viewport(x, y, w, h, 0.0, 1.0);
            if let Some((x, y, wide, high)) = aside.only {
                pass.set_scissor_rect(left + x, top + y, wide, high);
            }
            pass.set_pipeline(self.pipelines.get(Pipeline::Around));
            pass.set_bind_group(0, &groups.main, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        canvas.slot = Some(slot);

        let stats = &mut self.around_stats;
        stats.passes += 3;
        for (draws, times) in [(&view.opaque, 2), (&view.blended, 1)] {
            for draw in draws {
                let count = draw.instances.len() as u32;
                let mesh = draw.mesh.and_then(|mesh| self.meshes.get(&mesh));
                let triangles = mesh.map_or(2, |mesh| mesh.triangles(&draw.ranges));
                stats.draws += times * draw.ranges.len().max(1) as u32;
                stats.objects += count * times;
                stats.triangles += (triangles * count * times) as u64;
            }
        }
        true
    }

    /// Draws what throws shadows into a shadow map, as the sun sees it.
    fn draw_shadows(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        shadows: &ShadowPass,
        slot: &ViewSlot,
    ) {
        let maps = match (shadows.keep, &self.still_shadows) {
            (true, Some(still)) => still,
            _ => &self.shadow_maps,
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &maps.each[shadows.map],
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        let (_, group, still) = &slot.maps[shadows.map];
        if let (true, Some(still)) = (shadows.from_kept, still) {
            pass.set_pipeline(self.pipelines.get(Pipeline::StillShadows));
            pass.set_bind_group(0, still, &[]);
            pass.draw(0..3, 0..1);
        }
        pass.set_bind_group(0, group, &[]);
        for draw in &shadows.casters {
            let Pipeline::Mesh(look) = draw.pipeline else {
                continue;
            };
            let Some(pipeline) = look.shadow() else {
                continue;
            };
            let Some(material) = self.group(draw, pipeline) else {
                continue;
            };
            if !self.is_ready(pipeline) {
                continue;
            }
            pass.set_pipeline(self.pipelines.get(pipeline));
            let cutout = matches!(pipeline, Pipeline::Shadow { cutout: true, .. });
            if cutout || pipeline.own().is_some() {
                pass.set_bind_group(1, material, &[]);
            }
            self.draw_geometry(&mut pass, draw);
        }
    }

    /// Draws solid things without color into the scene depth, as the camera
    /// sees them.
    fn draw_scene_depth(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &View,
        slot: &ViewSlot,
        targets: &Targets,
    ) {
        let objects = view.seams.then_some({
            Some(wgpu::RenderPassColorAttachment {
                view: &targets.objects,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene depth"),
            color_attachments: objects.as_slice(),
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.scene_depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &slot.shadow, &[]);
        for draw in &view.opaque {
            let Pipeline::Mesh(look) = draw.pipeline else {
                continue;
            };
            let Some(pipeline) = look.depth(view.seams) else {
                continue;
            };
            let Some(material) = self.group(draw, pipeline) else {
                continue;
            };
            if !self.is_ready(pipeline) {
                continue;
            }
            pass.set_pipeline(self.pipelines.get(pipeline));
            if look.depth_reads_material() {
                pass.set_bind_group(1, material, &[]);
            }
            self.draw_geometry(&mut pass, draw);
        }
    }

    /// Finds how open the place behind every pixel is, then blurs the result.
    fn draw_occlusion(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        slot: &ViewSlot,
        targets: &Targets,
    ) {
        let Some((_, groups)) = &slot.main else {
            return;
        };
        let scene_depth = &groups.scene_depth;
        let steps = [
            (Pipeline::Occlusion, &targets.occlusion_raw, None),
            (
                Pipeline::OcclusionBlur,
                &targets.occlusion,
                Some(&targets.occlusion_raw_group),
            ),
        ];
        for (pipeline, target, image) in steps {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("occlusion"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(self.pipelines.get(pipeline));
            pass.set_bind_group(0, scene_depth, &[]);
            if let Some(image) = image {
                pass.set_bind_group(1, image, &[]);
            }
            pass.draw(0..3, 0..1);
        }
    }

    /// Makes the shadow maps as many and as large as asked for, or as the
    /// graphics card allows.
    fn fit_shadows(&mut self, wanted: u32, count: usize) {
        let largest = LARGEST_SHADOWS.min(self.device.limits().max_texture_dimension_2d);
        let size = wanted.clamp(SMALLEST_SHADOWS, largest);
        if size != self.shadow_maps.size || count != self.shadow_maps.each.len() {
            self.shadow_maps = ShadowMaps::new(&self.device, "shadow maps", size, count);
            self.still_shadows = None;
            self.kept.forget();
            // They refer to the old maps.
            self.views.clear();
            self.renewed += 1;
            self.forget_around_slot();
        }
    }

    /// Sends the part of the snow trails that changed.
    fn upload_trails(&mut self, world: &mut World) {
        let Some(mut trails) = world.get_resource_mut::<SnowTrails>() else {
            return;
        };
        let Some(update) = trails.bypass_change_detection().take_update() else {
            return;
        };
        let [left, top, right, bottom] = update.changed;
        let texel = self.trails.format().block_copy_size(None).unwrap_or(2);
        let row = update.resolution * texel;
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                origin: wgpu::Origin3d {
                    x: left,
                    y: top,
                    z: 0,
                },
                ..self.trails.as_image_copy()
            },
            update.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: (top * row + left * texel) as u64,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
            extent((right - left, bottom - top)),
        );
    }

    /// Brings to the graphics card what no picture shows yet, but the next one might:
    /// objects that are switched off, and what the other styles show instead of others.
    /// So nothing stops when a game switches. Large things come little by little.
    fn prepare_unseen(
        &mut self,
        world: &mut World,
        light: bool,
        look: &super::Look,
        quality: &Quality,
    ) {
        let mut shapes = world
            .query_filtered::<(&MeshRenderer, Option<&LowPoly>, Has<Disabled>), Allow<Disabled>>();
        let shapes: Vec<(MeshRenderer, Option<LowPoly>, bool)> = shapes
            .iter(world)
            .map(|(shown, low, off)| (*shown, low.copied(), off))
            .collect();
        let mut sprites = world.query_filtered::<&Sprite, (Without<Standing>, Allow<Disabled>)>();
        let mut images: HashSet<Option<Handle<Image>>> =
            sprites.iter(world).map(|sprite| sprite.image).collect();
        let mut tiles = world.query_filtered::<&TileBlock, Allow<Disabled>>();
        let mut tiles: Vec<TileBlock> = tiles.iter(world).copied().collect();
        let world = &*world;

        let materials = world.resource::<Assets<Material>>();
        let is_grass = |handle| {
            let material = materials.get(handle);
            material.is_some_and(|material| material.surface == Surface::Grass)
        };
        let simple = world.get_resource::<SimpleMeshes>();
        let mut meshes: BTreeSet<u32> = BTreeSet::new();
        let mut used: BTreeSet<u32> = BTreeSet::new();
        for (shown, low, _) in &shapes {
            let pairs = [
                Some((shown.mesh, shown.material)),
                low.map(|low| (low.mesh, low.material)),
            ];
            for (mesh, material) in pairs.into_iter().flatten() {
                let instead = simple.and_then(|simple| simple.get(mesh));
                let grass = is_grass(material);
                meshes.insert(match grass {
                    true => plants_of(mesh.index),
                    false => mesh.index,
                });
                if let Some(instead) = instead {
                    meshes.insert(instead.index);
                } else if grass && low.is_none_or(|low| low.mesh == mesh) {
                    meshes.insert(mesh.index);
                }
                used.insert(material.index);
            }
        }
        if let Some(parts) = world.get_resource::<StandingParts>() {
            let (shapes, looks) = parts.all();
            meshes.extend(shapes.map(|mesh| mesh.index));
            used.extend(looks.map(|material| material.index));
        }
        if let Some(pixels) = world.get_resource::<PixelImages>() {
            let others = images.iter().filter_map(|image| pixels.get((*image)?));
            let others: Vec<_> = others.map(Some).collect();
            images.extend(others);
            let others = tiles.iter().filter_map(|block| {
                let pictures = pixels.get(block.pictures)?;
                Some(TileBlock { pictures, ..*block })
            });
            let others: Vec<_> = others.collect();
            tiles.extend(others);
        }
        for mesh in meshes {
            self.prepare_mesh(world, mesh);
        }
        for material in &used {
            self.prepare_material(world, *material, None);
        }
        for image in &images {
            self.prepare_sprite(world, image.map(|image| image.index));
        }
        for block in &tiles {
            self.prepare_tiles(world, block);
        }

        // A world without a sky is drawn into another kind of picture than one with it,
        // and each needs programs of its own.
        let mut wanted = Vec::new();
        let steps = [BloomStep::Bright, BloomStep::Across, BloomStep::Down];
        let is_off = |(.., off): &(MeshRenderer, Option<LowPoly>, bool)| *off;
        if !light && self.wants_light(look, quality) && shapes.iter().any(is_off) {
            let has_relief = self.has_relief(world);
            for index in &used {
                let Some((material, _)) = materials.versioned(*index) else {
                    continue;
                };
                let own = learn(&mut self.pipelines, &self.device, world, material);
                let mut look = Look::new(material, own, false, false).sketched(quality);
                look.relief &= has_relief;
                wanted.push((Pipeline::Mesh(look), true));
            }
            wanted.push((Pipeline::Sky, true));
            wanted.extend(steps.map(|step| (Pipeline::Bloom(step), true)));
        }
        let kinds = match light || self.wants_light(look, quality) {
            true => &[true, false][..],
            false => &[false][..],
        };
        for kind in kinds {
            if !images.is_empty() {
                wanted.push((Pipeline::Sprite, *kind));
            }
            if !tiles.is_empty() {
                wanted.push((Pipeline::Tiles, *kind));
            }
        }
        if !images.is_empty() || !tiles.is_empty() {
            let flat = [
                Pipeline::Lines,
                Pipeline::Billboard { additive: false },
                Pipeline::Billboard { additive: true },
            ];
            wanted.extend(flat.map(|pipeline| (pipeline, false)));
            wanted.extend(steps.map(|step| (Pipeline::Bloom(step), false)));
        }
        // It also makes pictures of letters.
        wanted.push((Pipeline::Finish, false));
        for pipeline in wanted {
            if self.unseen.insert(pipeline) {
                self.unseen_to_warm.push(pipeline);
            }
        }
    }

    /// Whether a view with a sky would keep true light.
    fn wants_light(&self, look: &super::Look, quality: &Quality) -> bool {
        let glow = quality.part(QualityPart::Glow) != Detail::Off;
        let needed = !look.is_plain() && (look.bloom > 0.0 || look.exposure != 1.0);
        let stays = self.light && (glow || quality.auto_tune);
        self.can_light && (stays || (glow && needed))
    }

    /// Whether this picture of a world keeps true light. Only glow and exposure
    /// need it. It does not go back and forth: building the programs for the
    /// other kind takes a browser seconds, so a scene keeps what it has when
    /// the look turns plain or a slow computer steps down by itself.
    fn keeps_light(&mut self, views: &[View], look: &super::Look, quality: &Quality) -> bool {
        let wanted = self.wants_light(look, quality);
        if wanted == self.light {
            return wanted;
        }
        let slow = matches!(
            self.device.adapter_info().backend,
            wgpu::Backend::Gl | wgpu::Backend::BrowserWebGpu
        );
        if slow && self.pipelines.knows(self.light) {
            // In a browser one program per picture, and the change once all of
            // them are there.
            self.pipelines.set_light(&self.device, wanted);
            let draws = views
                .iter()
                .flat_map(|view| view.opaque.iter().chain(&view.blended))
                .map(|draw| draw.pipeline);
            let needed: Vec<Pipeline> = draws.chain([Pipeline::Seams]).collect();
            let mut missing = needed
                .into_iter()
                .filter(|pipeline| !self.pipelines.is_made(*pipeline));
            if let Some(pipeline) = missing.next() {
                self.pipelines.warm(&self.device, pipeline);
                return self.light;
            }
        }
        self.light = wanted;
        // The other materials follow.
        self.warmed = 0;
        wanted
    }

    fn make_targets(&mut self, size: (u32, u32), light: bool) -> Targets {
        let nothing = self.make_uniform(MaterialUniform::zeroed());
        self.targets_made += 1;
        let format = if light { LIGHT } else { self.format };
        let resolved = make_target(&self.device, "resolved", size, 1, format);
        let occlusion_raw = make_target(&self.device, "occlusion", size, 1, OCCLUSION);
        let quarter = ((size.0 / 4).max(1), (size.1 / 4).max(1));
        let bloom = [(); 2].map(|_| make_target(&self.device, "bloom", quarter, 1, format));
        Targets {
            number: self.targets_made,
            size,
            light,
            occlusion_raw_group: self.make_group(
                &nothing,
                [Some(&occlusion_raw), None, None, None, None],
                &self.smooth,
            ),
            occlusion_raw,
            occlusion: make_target(&self.device, "blurred occlusion", size, 1, OCCLUSION),
            scene_color: make_target(&self.device, "scene color", size, 1, format),
            scene_color_shiny: make_target(&self.device, "scene color", size, 1, format),
            color: (self.samples > 1)
                .then(|| make_target(&self.device, "color", size, self.samples, format)),
            depth: make_target(&self.device, "depth", size, self.samples, DEPTH),
            scene_depth: make_target(&self.device, "scene depth", size, 1, DEPTH),
            objects: make_target(&self.device, "objects", size, 1, OBJECTS),
            resolved_group: self.make_group(
                &nothing,
                [Some(&resolved), None, None, Some(&bloom[0]), None],
                &self.smooth,
            ),
            resolved_alone: self.make_group(
                &nothing,
                [Some(&resolved), None, None, None, None],
                &self.smooth,
            ),
            bloom: bloom.map(|view| {
                let images = [Some(&view), None, None, None, None];
                let group = self.make_group(&nothing, images, &self.smooth);
                (view, group)
            }),
            resolved,
        }
    }

    /// What a program reads of the material or image that something has.
    fn group(&self, draw: &Draw, pipeline: Pipeline) -> Option<&wgpu::BindGroup> {
        match draw.binding {
            Binding::Material(index, variant) => {
                let material = self.materials.get(&index)?;
                match (pipeline.own(), &material.inputs) {
                    (Some(_), Some(own)) => Some(&own.variants.get(variant as usize)?.group),
                    (Some(_), None) => None,
                    (None, _) => Some(&material.group),
                }
            }
            Binding::Image(index) => Some(&self.sprites.get(&index)?.group),
            Binding::Tiles(pictures, cells) => Some(&self.tiles.get(&(pictures, cells))?.group),
        }
    }

    /// Browsers take a moment to look at a shader file. Until then, what it
    /// belongs to is left out: a program that turns out to be wrong would make
    /// the whole picture black.
    fn is_ready(&self, pipeline: Pipeline) -> bool {
        pipeline.own().is_none() || self.pipelines.is_made(pipeline)
    }

    fn draw(&self, pass: &mut wgpu::RenderPass, draw: &Draw, pipeline: Pipeline) {
        let Some(group) = self.group(draw, pipeline) else {
            return;
        };
        if !self.is_ready(pipeline) {
            return;
        }
        pass.set_pipeline(self.pipelines.get(pipeline));
        pass.set_bind_group(1, group, &[]);
        self.draw_geometry(pass, draw);
    }

    fn draw_geometry(&self, pass: &mut wgpu::RenderPass, draw: &Draw) {
        // WebGL2 cannot start at a later instance, so offset the buffer instead.
        let offset = draw.instances.start as u64 * size_of::<Instance>() as u64;
        let count = draw.instances.len() as u32;
        match draw.mesh {
            Some(mesh) => {
                let Some(mesh) = self.meshes.get(&mesh) else {
                    return;
                };
                let points = match (draw.pipeline, &mesh.outline) {
                    (Pipeline::Outline { .. }, Some(points)) => points,
                    (Pipeline::Outline { .. }, None) => return,
                    _ => &mesh.vertices,
                };
                pass.set_vertex_buffer(0, points.slice(..));
                pass.set_vertex_buffer(1, self.instances.slice(offset..));
                if let Some(more) = mesh.skin.as_ref().or(mesh.heat.as_ref()) {
                    pass.set_vertex_buffer(2, more.slice(..));
                }
                if let (Some((extras, _)), 1..) = (&mesh.extras, draw.pipeline.extras()) {
                    let after = 2 + mesh.skin.is_some() as u32;
                    pass.set_vertex_buffer(after, extras.slice(..));
                }
                let wire =
                    matches!(draw.pipeline, Pipeline::Mesh(look) if look.view == ViewMode::Wire);
                let (indices, indexed) = match (wire, &mesh.edges) {
                    (true, Some((edges, edge_count))) => (edges, *edge_count),
                    (true, None) => return,
                    (false, _) => (&mesh.indices, mesh.count),
                };
                indices.set(pass);
                if wire || draw.ranges.is_empty() {
                    pass.draw_indexed(0..indexed, 0, 0..count);
                } else {
                    for range in &draw.ranges {
                        pass.draw_indexed(range.clone(), 0, 0..count);
                    }
                }
            }
            None => {
                pass.set_vertex_buffer(0, self.instances.slice(offset..));
                pass.draw(0..6, 0..count);
            }
        }
    }

    fn clear_color(&self, color: Vec4) -> wgpu::Color {
        let encode = |c: f32| {
            if self.format.is_srgb() {
                c as f64
            } else if c <= 0.003_130_8 {
                c as f64 * 12.92
            } else {
                1.055 * (c as f64).powf(1.0 / 2.4) - 0.055
            }
        };
        wgpu::Color {
            r: encode(color.x),
            g: encode(color.y),
            b: encode(color.z),
            a: color.w as f64,
        }
    }

    /// Reads the scene, uploads new assets, and builds a draw list per camera.
    fn collect(
        &mut self,
        world: &mut World,
        size: (u32, u32),
        eye: Option<&Eye>,
        // Draws the surroundings of the camera for mirror images, small and plain.
        around: bool,
        instances: &mut Vec<Instance>,
        bones: &mut Vec<Vec4>,
    ) -> Vec<View> {
        // With its own light, and which layers it sees.
        let mut cameras: Vec<(Camera, Mat4, Option<PlainLight>, u32)> = match eye {
            Some(eye) => vec![(eye.camera, eye.transform, None, eye.layers)],
            None => world
                .query::<(
                    &Camera,
                    &GlobalTransform,
                    Option<&OwnLight>,
                    Option<&Layers>,
                )>()
                .iter(world)
                .map(|(camera, transform, light, layers)| {
                    (
                        *camera,
                        transform.0,
                        light.map(|light| light.0),
                        layers_of(layers),
                    )
                })
                .collect(),
        };
        cameras.sort_by_key(|(camera, ..)| camera.order);
        let seen_layers = cameras.iter().fold(0, |all, (.., layers)| all | layers);
        // Lights without layers shine for every camera.
        let shines_for = |layers: Option<&Layers>| layers.map_or(!0, |layers| layers.0);
        let suns: Vec<_> = world
            .query::<(&DirectionalLight, &GlobalTransform, Option<&Layers>)>()
            .iter(world)
            .map(|(light, transform, layers)| ((*light, transform.0), shines_for(layers)))
            .collect();
        let lamps: Vec<(Lamp, u32)> = world
            .query::<(
                &PointLight,
                &GlobalTransform,
                Option<&SpotCone>,
                Option<&Layers>,
            )>()
            .iter(world)
            .map(|(light, transform, cone, layers)| {
                let ahead = -transform.0.z_axis.truncate().normalize_or(Vec3::Z);
                let cone = cone.map(|cone| (ahead, *cone));
                let lamp = (*light, transform.translation(), cone);
                (lamp, shines_for(layers))
            })
            .collect();
        let mut skinned = Vec::new();
        let mut models: Vec<Model> = Vec::new();
        type Shown<'a> = (
            Entity,
            &'a MeshRenderer,
            Option<&'a LowPoly>,
            &'a GlobalTransform,
            Option<&'a BoneEntities>,
            Option<&'a ShaderValues>,
            Option<&'a Tint>,
            (
                Option<&'a NoShadow>,
                Option<&'a OnlyShadow>,
                Option<&'a FullShadow>,
                Option<&'a AllTriangles>,
            ),
            Option<&'a Layers>,
            Option<&'a DrawOrder>,
        );
        for (
            entity,
            renderer,
            low_poly,
            transform,
            bones,
            values,
            tint,
            (no_shadow, only_shadow, full_shadow, exact),
            layers,
            order,
        ) in world.query::<Shown>().iter(world)
        {
            if layers_of(layers) & seen_layers == 0 {
                continue;
            }
            if let Some(bones) = bones {
                skinned.push((models.len(), bones.entities.clone()));
            }
            models.push(Model {
                renderer: *renderer,
                low_poly: low_poly.copied(),
                values: values.cloned(),
                variants: [0; 2],
                matrix: transform.0,
                tint: tint.map_or(Vec4::ONE, |tint| tint.0),
                shades: no_shadow.is_none(),
                solid_shadow: full_shadow.is_some(),
                unseen: only_shadow.is_some(),
                exact: exact.is_some(),
                bones: None,
                layers: layers_of(layers),
                order: order.map_or(0, |order| order.0),
                object: object_of(world, entity, bones.is_some()),
            });
        }
        let watched = cameras.first().map(|(camera, eye, ..)| (*camera, *eye));
        for (entity, sprite, standing, look, transform, tint, no_shadow, layers) in world
            .query::<(
                Entity,
                &Sprite,
                &Standing,
                &StandingLook,
                &GlobalTransform,
                Option<&Tint>,
                Option<&NoShadow>,
                Option<&Layers>,
            )>()
            .iter(world)
        {
            let (Some((camera, eye)), true) = (watched, layers_of(layers) & seen_layers != 0)
            else {
                continue;
            };
            models.push(Model {
                renderer: look.0,
                low_poly: None,
                values: None,
                variants: [0; 2],
                matrix: standing.matrix(transform.0, sprite.size, &camera, eye),
                tint: sprite.color * tint.map_or(Vec4::ONE, |tint| tint.0),
                shades: no_shadow.is_none(),
                solid_shadow: false,
                unseen: false,
                exact: true,
                bones: None,
                layers: layers_of(layers),
                order: 0,
                object: object_of(world, entity, false),
            });
        }
        let presences: Vec<Vec4> = world
            .query::<(&Presence, &GlobalTransform)>()
            .iter(world)
            .map(|(presence, transform)| transform.translation().extend(presence.radius.max(0.01)))
            .collect();
        let mut sprites: Vec<(Sprite, f32, Mat4, u32)> = world
            .query_filtered::<(
                &Sprite,
                Option<&SpriteFoot>,
                &GlobalTransform,
                Option<&Layers>,
            ), Without<Standing>>()
            .iter(world)
            .map(|(sprite, foot, transform, layers)| {
                let back = foot.map_or(0.0, |foot| foot.back(transform.translation().y));
                (*sprite, back, transform.0, layers_of(layers))
            })
            .filter(|(.., layers)| layers & seen_layers != 0)
            .collect();
        let mut tiles: Vec<(TileBlock, Mat4, u32)> = world
            .query::<(&TileBlock, &GlobalTransform, Option<&Layers>)>()
            .iter(world)
            .map(|(block, transform, layers)| {
                (*block, block.matrix(transform.0), layers_of(layers))
            })
            .filter(|(.., layers)| layers & seen_layers != 0)
            .collect();
        if world.get_resource::<ArtStyle>() == Some(&ArtStyle::PixelArt) {
            if let Some(pixels) = world.get_resource::<PixelImages>() {
                for (sprite, ..) in &mut sprites {
                    let other = sprite.image.and_then(|image| pixels.get(image));
                    sprite.image = other.or(sprite.image);
                }
                for (block, ..) in &mut tiles {
                    let other = pixels.get(block.pictures);
                    block.pictures = other.unwrap_or(block.pictures);
                }
            }
        }

        let flat = Lights2d::collect(world);
        let kept = self.kept_rays.get_mut();
        if !around {
            kept.expect("no one stopped halfway").next_picture();
        }
        let world = &*world;
        for (index, entities) in skinned {
            place_bones(world, &mut models[index], &entities, bones);
        }
        let materials = world.resource::<Assets<Material>>();
        let billboards = &world.resource::<Billboards>().0;
        let low_poly_style = world.get_resource::<ArtStyle>() == Some(&ArtStyle::LowPoly);
        let simple_mesh = |mesh| {
            let simple = world.get_resource::<SimpleMeshes>()?;
            simple.get(mesh)
        };
        // One looks through the wireframe.
        let see_through = world.get_resource::<ViewMode>() == Some(&ViewMode::Wire);
        // Plants have a copy of their mesh that thins out with the distance.
        // The low-poly style has few of them, and draws them as they are.
        let mesh_of = |renderer: &MeshRenderer| {
            let material = materials.get(renderer.material);
            let grass = material.is_some_and(|material| material.surface == Surface::Grass);
            match grass && !low_poly_style && !see_through {
                true => plants_of(renderer.mesh.index),
                false => renderer.mesh.index,
            }
        };
        for inputs in self.materials.values_mut().flat_map(|m| &mut m.inputs) {
            inputs.used = 1;
            inputs.by_values.clear();
        }
        // Many objects share a material, so each is looked at once.
        let mut ready: BTreeSet<u32> = BTreeSet::new();
        for model in &mut models {
            self.prepare_mesh(world, mesh_of(&model.renderer));
            let values = model.values.as_ref();
            let index = model.renderer.material.index;
            if ready.insert(index) || values.is_some() {
                model.variants[0] = self.prepare_material(world, index, values);
            }
            if let Some(low_poly) = model.low_poly {
                let low_poly = MeshRenderer {
                    mesh: low_poly.mesh,
                    material: low_poly.material,
                };
                self.prepare_mesh(world, mesh_of(&low_poly));
                let index = low_poly.material.index;
                if ready.insert(index) || values.is_some() {
                    model.variants[1] = self.prepare_material(world, index, values);
                }
            }
            if low_poly_style {
                let meshes = [
                    Some(model.renderer.mesh),
                    model.low_poly.map(|low| low.mesh),
                ];
                for simple in meshes.into_iter().flatten().filter_map(simple_mesh) {
                    self.prepare_mesh(world, simple.index);
                }
            }
        }
        for (sprite, ..) in &sprites {
            self.prepare_sprite(world, sprite.image.map(|image| image.index));
        }
        for (block, ..) in &tiles {
            self.prepare_tiles(world, block);
        }
        for billboard in billboards {
            self.prepare_sprite(world, billboard.image.map(|image| image.index));
        }
        let waters = models
            .iter()
            .filter_map(|model| {
                let material = materials.get(model.renderer.material)?;
                let mesh = self.meshes.get(&model.renderer.mesh.index)?;
                (material.surface == Surface::Water).then(|| {
                    let corners = (0..8).map(|corner| {
                        let pick = |bit: u32, low: f32, high: f32| match corner >> bit & 1 {
                            0 => low,
                            _ => high,
                        };
                        model.matrix.transform_point3(Vec3::new(
                            pick(0, mesh.low.x, mesh.high.x),
                            pick(1, mesh.low.y, mesh.high.y),
                            pick(2, mesh.low.z, mesh.high.z),
                        ))
                    });
                    Water {
                        low: corners.clone().reduce(Vec3::min).unwrap_or_default(),
                        high: corners.reduce(Vec3::max).unwrap_or_default(),
                        color: material.color,
                        deep: material.color2,
                        params: material.params,
                        extra: material.extra,
                    }
                })
            })
            .collect();
        let surroundings = Surroundings { waters, presences };
        let quality = quality_of(world);
        let allowed = allowed(world);
        let occlusion = allowed.ambient_occlusion > 0.0 && !around;
        let reflections = allowed.reflections && !around;
        // Flat facets are meant to have hard edges.
        let blending = allowed.edge_blend > 0.0 && !low_poly_style && !around;
        let has_relief = self.has_relief(world);

        let culling = world.get_resource::<Culling>().copied().unwrap_or_default();
        // Taken out, because the rest of the renderer is only read below.
        let mut hidden = std::mem::take(&mut self.hidden);
        if !around {
            hidden.begin();
        }
        let mut kept = std::mem::take(&mut self.kept);
        if !around {
            kept.begin();
        }
        let hiding = !around && culling.hidden && !see_through && hidden.is_worth_it();
        let plain_light = world.contains_resource::<PlainLight>();
        let meshes = world.resource::<Assets<Mesh>>();
        let lacks = Cell::new(false);
        // Images are often drawn once, or from ever new places.
        let keeps_shadows = culling.shadows && !self.is_picture;
        let mut missing: BTreeSet<u32> = BTreeSet::new();
        let mut sun_maps = None;
        let views = cameras
            .iter()
            .enumerate()
            .map(|(index, (camera, transform, own_light, sees))| {
                let shines = |layers: &u32| layers & sees != 0;
                let sun = suns.iter().find(|(_, layers)| shines(layers));
                let sun = sun.map(|(sun, _)| *sun);
                let points = lamps.iter().filter(|(_, layers)| shines(layers));
                let points: Vec<Lamp> = points.map(|(lamp, _)| *lamp).collect();
                let shadows = (camera.sky || plain_light)
                    && sun.is_some_and(|(light, _)| light.shadows)
                    && quality.part(QualityPart::Shadows) != Detail::Off;
                let position = transform.w_axis.truncate();
                let forward = -transform.z_axis.truncate().normalize_or(Vec3::Z);
                // Around the camera, the shadows of the last picture do.
                let last = self.sun_maps.clone().filter(|_| around);
                let shadows = shadows && (!around || last.is_some());
                let maps = last.unwrap_or_else(|| {
                    kept.maps(
                        (position, forward),
                        to_sun(sun),
                        (allowed.shadow_distance, allowed.shadow_softness),
                        quality.part(QualityPart::Shadows),
                        self.shadow_maps.size,
                    )
                });
                if shadows && index == 0 {
                    sun_maps = Some(maps.clone());
                }
                let mut globals = self.globals(
                    world,
                    size,
                    (camera, *transform, own_light.as_ref()),
                    sun,
                    shadows.then_some(&maps),
                    &surroundings,
                );
                let shining = LampsUniform::new(&points, position, globals.view_proj);
                let lamps = shining.map(|(lamps, count)| {
                    globals.counts.x = count as f32;
                    lamps
                });
                if around {
                    globals.detail.x = 0.0;
                    globals.detail.z *= 0.5;
                    globals.plants.x *= 0.5;
                } else if index < LIT_VIEWS {
                    self.light_sprites(&mut globals, &flat, (camera, *transform), size, index);
                }
                // How many pixels one unit covers, one unit away. Without
                // perspective, it is the same everywhere.
                let (unit, far_is_small) = match camera.projection {
                    Projection::Perspective { fov_y, .. } => {
                        (size.1 as f32 * 0.5 / (fov_y * 0.5).tan(), true)
                    }
                    Projection::Orthographic { height, .. } => (size.1 as f32 / height, false),
                };

                let (reach, blades) = (globals.plants.x, globals.detail.z);
                // How many layers of the plants in a box can show.
                let layers = |matrix: &Mat4, low: Vec3, high: Vec3| {
                    let (low, high) = box_around(matrix, low, high);
                    let away = position.distance(position.clamp(low, high));
                    let reach = match culling.steps {
                        true => reach * largest_scale(matrix),
                        false => 0.0,
                    };
                    layers_at(away, reach, blades)
                };

                // Those that show mirror images come last. The last number is
                // for plants, how many layers show.
                let mut batches: BTreeMap<BatchKey, Batch> = BTreeMap::new();
                let mut casters: Vec<Caster> = Vec::new();
                let mut candidates: Vec<Candidate> = Vec::with_capacity(models.len());
                let mut occluders: Vec<Occluder> = Vec::new();
                let mut blended = Vec::new();
                let mut glass = false;
                // What the camera cannot see is left out.
                let seen = Frustum::new(globals.view_proj);
                let lacks = &lacks;
                for model in models.iter().filter(|model| shines(&model.layers)) {
                    let matrix = &model.matrix;
                    // In the low-poly style, and from where it is asked for,
                    // the lighter version takes the place of the full one.
                    let mut renderer = model.renderer;
                    let mut variant = model.variants[0];
                    let is_there = |renderer: &MeshRenderer| {
                        self.meshes.contains_key(&mesh_of(renderer))
                            && self.materials.contains_key(&renderer.material.index)
                    };
                    if let Some(low_poly) = model.low_poly {
                        let full = self.meshes.get(&mesh_of(&renderer));
                        let center = full.map_or(Vec3::ZERO, |shape| shape.center);
                        let distance = matrix.transform_point3(center).distance(position);
                        let mut other = MeshRenderer {
                            mesh: low_poly.mesh,
                            material: low_poly.material,
                        };
                        let mut other_variant = model.variants[1];
                        if low_poly_style || low_poly.shown(distance, &quality) {
                            std::mem::swap(&mut renderer, &mut other);
                            std::mem::swap(&mut variant, &mut other_variant);
                        }
                        // One stands in for the other while that is loaded.
                        if !is_there(&renderer) && is_there(&other) {
                            renderer = other;
                            variant = other_variant;
                        }
                    }
                    if low_poly_style {
                        let simple = simple_mesh(renderer.mesh);
                        let simple = simple.map(|mesh| MeshRenderer { mesh, ..renderer });
                        renderer = simple.filter(is_there).unwrap_or(renderer);
                    }
                    let renderer = &renderer;
                    if !is_there(renderer) {
                        let mesh = meshes.get(renderer.mesh);
                        if mesh.is_some_and(|mesh| !mesh.indices.is_empty()) {
                            lacks.set(true);
                        }
                        continue;
                    }
                    let Some(material) = materials.get(renderer.material) else {
                        continue;
                    };
                    let instance = Instance {
                        model: *matrix,
                        color: model.tint,
                        region: Vec4::new(
                            model.bones.unwrap_or(0) as f32,
                            model.object.x,
                            model.object.y,
                            // What shines on its own or is a flat picture
                            // has no light to share.
                            if material.unlit { 0.0 } else { model.object.z },
                        ),
                    };
                    let (material_index, full) = (renderer.material.index, mesh_of(renderer));
                    let prepared = self.materials.get(&material_index);
                    let own = prepared.map_or(Own::None, |material| material.own);
                    let inputs = prepared.and_then(|material| material.inputs.as_ref());
                    let inputs = inputs.filter(|_| matches!(own, Own::Shader { .. }));
                    let mut look = Look::new(
                        material,
                        own,
                        matrix.determinant() < 0.0,
                        model.bones.is_some(),
                    )
                    .sketched(&quality);
                    look.relief &= has_relief;
                    let sent = self.meshes.get(&full);
                    if look.surface == Surface::Melt && sent.is_none_or(|mesh| mesh.heat.is_none())
                    {
                        // Its program reads the heat, and this mesh has none.
                        look.surface = Surface::Rock;
                    }
                    let extras = sent.and_then(|mesh| mesh.extras.as_ref());
                    if look.extras() > 0 && extras.is_none_or(|(_, each)| *each != look.extras()) {
                        // Its program needs numbers that this mesh does not bring.
                        continue;
                    }
                    let full_count = sent.map_or(0, |mesh| mesh.count);
                    let mut mesh = full;
                    // Small on the screen, fewer triangles look the same. What
                    // waves or sinks in needs all its points.
                    let shape = self.meshes.get(&full);
                    if let (true, Surface::Lit | Surface::Toon, Some(shape)) = (
                        culling.steps && !model.exact && !look.bends(),
                        material.surface,
                        shape,
                    ) {
                        let scale = largest_scale(matrix);
                        let center = matrix.transform_point3(shape.center);
                        let away = center.distance(position) - shape.radius * scale;
                        let pixels = match far_is_small {
                            true => scale * unit / away.max(1e-3),
                            false => scale * unit,
                        };
                        match &shape.steps {
                            Some(errors) => {
                                // The crisp edge of a cartoon's shade shows
                                // every triangle. And of leaves there are
                                // many: a little less of each leaves a tree
                                // bare.
                                let pixels = match (material.surface, material.transparency) {
                                    (Surface::Toon, _) | (_, Transparency::Cutout(_)) => {
                                        pixels * 8.0
                                    }
                                    _ => pixels,
                                };
                                let step = fitting(errors, pixels, quality.detail_reach());
                                mesh = step.map_or(full, |step| step_of(full, step));
                            }
                            None if pixels * shape.radius * 2.0 < LARGE => {
                                missing.insert(full);
                            }
                            None => {}
                        }
                    }
                    // A ball around the mesh, as large as its largest scale
                    // makes it. Bones, wind and waves move things out of
                    // their mesh, so those get room.
                    let (in_view, room, center, radius, scale) = match self.meshes.get(&mesh) {
                        Some(shape) => {
                            let center = matrix.transform_point3(shape.center);
                            let scale = largest_scale(matrix);
                            let room = match (model.bones.is_some(), material.surface) {
                                (true, _) => MOVING_ROOM * 2.0,
                                (_, Surface::Grass | Surface::Water) => MOVING_ROOM,
                                _ if look.bends() => MOVING_ROOM,
                                _ => 1.0,
                            };
                            let radius = shape.radius * scale * room + MOVING_MARGIN * (room - 1.0);
                            let in_view = !model.unseen && seen.touches(center, radius);
                            // What bends in the wind, has holes or can be seen
                            // through hides nothing.
                            let solid = look.blend == Blend::None
                                && look.surface != Surface::Grass
                                && !look.bends()
                                && !look.skinned;
                            let occluder = Occluder {
                                mesh: full,
                                matrix: *matrix,
                                double_sided: look.double_sided,
                                apparent: radius / center.distance(position).max(0.01),
                                triangles: full_count as usize / 3,
                            };
                            if hiding && camera.sky && in_view && solid && occluder.is_useful() {
                                occluders.push(occluder);
                            }
                            (in_view, room, center, radius, scale)
                        }
                        None => (!model.unseen, 1.0, Vec3::ZERO, 0.0, 1.0),
                    };
                    candidates.push(Candidate {
                        look,
                        material: material_index,
                        variant,
                        mesh,
                        instance,
                        late: reflections
                            && (material.mirrors()
                                || inputs.is_some_and(|own| own.sets_roughness && !material.unlit)),
                        room,
                        in_view,
                        full,
                        center,
                        radius,
                        scale,
                        shades: model.shades,
                        solid_shadow: model.solid_shadow,
                        order: model.order,
                    });
                }

                let hides = !occluders.is_empty()
                    && hidden.draw(globals.view_proj, size, occluders, |mesh| {
                        meshes.versioned(mesh)
                    });
                // Whether a box of a mesh is behind something else.
                let mut is_hidden =
                    |matrix: &Mat4, low: Vec3, high: Vec3, room: f32, triangles: u32| {
                        let (low, high) = box_around(matrix, low, high);
                        let margin = Vec3::splat(MOVING_MARGIN * (room - 1.0));
                        let is_hidden = hides && hidden.hides(low - margin, high + margin);
                        if is_hidden {
                            hidden.count(triangles);
                        }
                        is_hidden
                    };
                for candidate in candidates {
                    let Candidate {
                        look,
                        material: material_index,
                        variant,
                        mesh,
                        instance,
                        late,
                        room,
                        mut in_view,
                        full,
                        center,
                        radius,
                        scale,
                        shades,
                        solid_shadow,
                        order: model_order,
                    } = candidate;
                    let matrix = &instance.model;
                    let shape = self.meshes.get(&mesh);
                    if let (true, Some(shape), false) =
                        (in_view, shape, look.skinned || look.on_top)
                    {
                        in_view = !is_hidden(matrix, shape.low, shape.high, room, shape.count / 3);
                    }
                    let casts = if solid_shadow { look.solid() } else { look };
                    if shadows && shades && !around && casts.shadow().is_some() {
                        let place = maps.place(center);
                        if (0..maps.len()).any(|map| maps.holds(map, place, radius)) {
                            let version = self.meshes.get(&full).map_or(0, |mesh| mesh.version);
                            let group = self.materials.get(&material_index);
                            let versions = group.map_or([0; 8], |group| group.versions);
                            let number = [full as u64, version, material_index as u64]
                                .into_iter()
                                .chain(versions)
                                .fold(number_of(matrix), mix);
                            casters.push(Caster {
                                look: casts,
                                material: material_index,
                                variant,
                                mesh: full,
                                instance,
                                room,
                                place,
                                radius,
                                scale,
                                number,
                                // What a shader file does can change all the
                                // time.
                                still: keeps_shadows
                                    && !look.skinned
                                    && casts.shadow().is_none_or(|shadow| shadow.own().is_none())
                                    && kept.is_still(number),
                            });
                        }
                    }
                    if !in_view {
                        continue;
                    }
                    if look.blend.is_see_through() {
                        let inputs = self.materials.get(&material_index);
                        let inputs = inputs.and_then(|material| material.inputs.as_ref());
                        glass |=
                            look.own != Own::None && inputs.is_some_and(|own| own.looks_behind);
                        let center = self.meshes.get(&mesh).map(|mesh| mesh.center);
                        let center = matrix.transform_point3(center.unwrap_or_default());
                        blended.push(Blended {
                            order: (look.on_top, model_order),
                            depth: (center - position).dot(forward),
                            pipeline: Pipeline::Mesh(look),
                            binding: Binding::Material(material_index, variant),
                            mesh: Some(mesh),
                            instance,
                        });
                    } else {
                        let plants = shape.filter(|shape| shape.plants.is_some());
                        let layers =
                            plants.map_or(0, |shape| layers(matrix, shape.low, shape.high));
                        batches
                            .entry((late, look, (material_index, variant), mesh, layers))
                            .or_default()
                            .push((instance, room));
                    }
                }
                // The parts of a large mesh that any of its few copies shows.
                // Nothing at all is `None`.
                let mut parts = |mesh: u32,
                                 batch: &[(Instance, f32)],
                                 within: &Frustum,
                                 also_hidden: bool,
                                 most: u8|
                 -> Option<Vec<Range<u32>>> {
                    let plants = self.meshes.get(&mesh).and_then(|mesh| mesh.plants.as_ref());
                    if let Some(plants) = plants {
                        if !culling.pieces || batch.len() > FEW {
                            return Some(vec![plants.whole(most)]);
                        }
                        let ranges = plants.parts(|low, high, triangles| {
                            let shown = batch.iter().map(|(instance, room)| {
                                let matrix = &instance.model;
                                let (from, to) = box_around(matrix, low, high);
                                let radius =
                                    (to - from).length() * 0.5 + MOVING_MARGIN * (room - 1.0);
                                match within.touches((from + to) * 0.5, radius)
                                    && !is_hidden(matrix, low, high, *room, triangles)
                                {
                                    true => layers(matrix, low, high),
                                    false => 0,
                                }
                            });
                            shown.max().unwrap_or(0)
                        });
                        return (!ranges.is_empty()).then_some(ranges);
                    }
                    let pieces = match self.meshes.get(&mesh) {
                        Some(mesh) if culling.pieces && batch.len() <= FEW => &mesh.pieces,
                        _ => return Some(Vec::new()),
                    };
                    if pieces.is_empty() {
                        return Some(Vec::new());
                    }
                    let visible = pieces.iter().filter(|piece| {
                        batch.iter().any(|(instance, room)| {
                            let (low, high) = box_around(&instance.model, piece.low, piece.high);
                            let radius = (high - low).length() * 0.5 + MOVING_MARGIN * (room - 1.0);
                            within.touches((low + high) * 0.5, radius)
                                && !(also_hidden
                                    && is_hidden(
                                        &instance.model,
                                        piece.low,
                                        piece.high,
                                        *room,
                                        piece.indices.len() as u32 / 3,
                                    ))
                        })
                    });
                    let ranges = join(visible.map(|piece| piece.indices.clone()), MOST_RANGES);
                    (!ranges.is_empty()).then_some(ranges)
                };
                let opaque = batches
                    .into_iter()
                    .flat_map(|((late, look, material, mesh, layers), batch)| {
                        let Some(ranges) = parts(mesh, &batch, &seen, true, layers) else {
                            return [None, None];
                        };
                        let start = instances.len() as u32;
                        instances.extend(batch.into_iter().map(|(instance, _)| instance));
                        let range = start..instances.len() as u32;
                        let lined = materials
                            .versioned(material.0)
                            .is_some_and(|(material, _)| material.has_outline());
                        // A simpler version gets the line of the full mesh.
                        let whole = mesh & !(!0 << 28);
                        let line = lined.then(|| look.outline()).flatten();
                        let outline = line.map(|pipeline| Draw {
                            ranges: match whole == mesh {
                                true => ranges.clone(),
                                false => Vec::new(),
                            },
                            pipeline,
                            binding: Binding::Material(material.0, material.1),
                            mesh: Some(whole),
                            instances: range.clone(),
                            // It mirrors nothing, so the first step is enough.
                            late: false,
                        });
                        let draw = Draw {
                            ranges,
                            pipeline: Pipeline::Mesh(look),
                            binding: Binding::Material(material.0, material.1),
                            mesh: Some(mesh),
                            instances: range,
                            late,
                        };
                        [Some(draw), outline]
                    })
                    .flatten()
                    .collect();
                let mut shadow_passes = Vec::new();
                for map in (0..maps.len()).filter(|_| shadows) {
                    let matrix = maps.matrix_of(map);
                    let mut still_number = number_of(&matrix);
                    let (mut still, mut moving) = (Vec::new(), Vec::new());
                    for caster in &casters {
                        if !maps.holds(map, caster.place, caster.radius) {
                            continue;
                        }
                        // As simple as the pixels of the map allow, wherever
                        // the camera is: a kept shadow stays right.
                        let steps = self.meshes.get(&caster.mesh).map(|mesh| &mesh.steps);
                        let step = match (steps, caster.look.surface) {
                            (Some(Some(errors)), Surface::Lit | Surface::Toon) if culling.steps => {
                                let mut pixels = caster.scale * maps.pixels(map);
                                if caster.look.blend == Blend::Cutout {
                                    pixels *= 8.0;
                                }
                                fitting(errors, pixels, quality.detail_reach())
                            }
                            _ => None,
                        };
                        let mesh = step.map_or(caster.mesh, |step| step_of(caster.mesh, step));
                        if caster.still {
                            // In whatever order they come.
                            let number = mix(caster.number, mesh as u64);
                            still_number = still_number.wrapping_add(number);
                            still.push((mesh, caster));
                        } else if !maps.is_covered(map, caster.place, caster.radius) {
                            moving.push((mesh, caster));
                        }
                    }
                    let still_number = (!still.is_empty()).then_some(still_number);
                    let mut passes: Vec<(bool, bool, Casting)> = Vec::new();
                    match kept.redraw(map, still_number, !moving.is_empty()) {
                        Redraw::Nothing => {}
                        Redraw::All => {
                            still.append(&mut moving);
                            passes.push((false, false, still));
                        }
                        Redraw::Moving { keep } => {
                            if keep {
                                passes.push((true, false, still));
                            }
                            passes.push((false, true, moving));
                        }
                    }
                    let lit = Frustum::new(matrix);
                    for (keep, from_kept, casters) in passes {
                        let mut casting: BTreeMap<(Look, (u32, u32), u32), Batch> = BTreeMap::new();
                        for (mesh, caster) in casters {
                            casting
                                .entry((caster.look, (caster.material, caster.variant), mesh))
                                .or_default()
                                .push((caster.instance, caster.room));
                        }
                        let casters = casting
                            .into_iter()
                            .filter_map(|((look, material, mesh), batch)| {
                                let ranges = parts(mesh, &batch, &lit, false, u8::MAX)?;
                                let start = instances.len() as u32;
                                instances.extend(batch.into_iter().map(|(instance, _)| instance));
                                Some(Draw {
                                    ranges,
                                    pipeline: Pipeline::Mesh(look),
                                    binding: Binding::Material(material.0, material.1),
                                    mesh: Some(mesh),
                                    instances: start..instances.len() as u32,
                                    late: false,
                                })
                            })
                            .collect();
                        shadow_passes.push(ShadowPass {
                            map,
                            matrix,
                            keep,
                            from_kept,
                            casters,
                        });
                    }
                }

                for (sprite, back, model, layers) in &sprites {
                    if !shines(layers) {
                        continue;
                    }
                    let mut region = sprite.region;
                    if sprite.flip_x {
                        (region.x, region.z) = (region.z, region.x);
                    }
                    if sprite.flip_y {
                        (region.y, region.w) = (region.w, region.y);
                    }
                    blended.push(Blended {
                        order: (false, 0),
                        depth: (model.w_axis.truncate() - position).dot(forward) + back,
                        pipeline: Pipeline::Sprite,
                        binding: Binding::Image(sprite.image.map(|image| image.index)),
                        mesh: None,
                        instance: Instance {
                            model: {
                                let mut model = *model * Mat4::from_scale(sprite.size.extend(1.0));
                                // The last row is always the same, so it has
                                // room for this.
                                model.x_axis.w = !sprite.unlit as u32 as f32;
                                model
                            },
                            color: sprite.color,
                            region,
                        },
                    });
                }
                for (block, matrix, layers) in &tiles {
                    let (middle, reach) = block.ball(*matrix);
                    if !shines(layers) || !seen.touches(middle, reach) {
                        continue;
                    }
                    let mut model = *matrix;
                    model.x_axis.w = 1.0;
                    blended.push(Blended {
                        order: (false, 0),
                        depth: (matrix.w_axis.truncate() - position).dot(forward),
                        pipeline: Pipeline::Tiles,
                        binding: Binding::Tiles(block.pictures.index, block.cells.index),
                        mesh: Some(block.layer),
                        instance: Instance {
                            model,
                            color: block.color,
                            region: block.region(),
                        },
                    });
                }
                let facing = Quat::from_mat4(transform);
                let perspective = matches!(camera.projection, Projection::Perspective { .. });
                let mut soft = false;
                let billboards = billboards.iter().filter(|_| shines(&Layers::FIRST));
                for billboard in billboards {
                    let depth = (billboard.position - position).dot(forward);
                    // Right in front of the camera, a single flake would cover
                    // the whole picture, so it fades out on its way there.
                    let near = match perspective {
                        true => ((depth / billboard.size.max(1e-4) - 0.5) / 2.0).clamp(0.0, 1.0),
                        false => 1.0,
                    };
                    let reach = billboard.size + billboard.stretch.length();
                    if near == 0.0 || !seen.touches(billboard.position, reach) {
                        continue;
                    }
                    soft |= billboard.soft > 0.0;
                    let mut scale = Vec3::splat(billboard.size);
                    scale.x *= billboard.squeeze;
                    let mut angle = billboard.rotation;
                    if billboard.stretch != Vec3::ZERO {
                        let seen = facing.inverse() * billboard.stretch;
                        scale.x += seen.x.hypot(seen.y);
                        angle = seen.y.atan2(seen.x);
                    }
                    let mut model = Mat4::from_scale_rotation_translation(
                        scale,
                        facing * Quat::from_rotation_z(angle),
                        billboard.position - billboard.stretch * 0.5,
                    );
                    // The last row of the matrix is always the same, so it has
                    // room for what only billboards need.
                    model.x_axis.w = billboard.soft;
                    model.y_axis.w = if camera.sky { billboard.lit } else { 0.0 };
                    blended.push(Blended {
                        order: (false, 0),
                        depth,
                        pipeline: Pipeline::Billboard {
                            additive: billboard.additive,
                        },
                        binding: Binding::Image(billboard.image.map(|image| image.index)),
                        mesh: None,
                        instance: Instance {
                            model,
                            color: billboard.color * Vec4::new(1.0, 1.0, 1.0, near),
                            region: billboard.region,
                        },
                    });
                }

                // Back to front. Things that are equally far away, such as all
                // sprites of a flat game's layer, are put next to their like:
                // one call draws all neighbours with the same image. In the
                // order they happened to come in, every change of image
                // between two of them cost a call of its own.
                let alike = |item: &Blended| {
                    // Figures stand in front of the tiles of their layer.
                    let kind = match item.pipeline {
                        Pipeline::Tiles => 0,
                        Pipeline::Sprite => 1,
                        Pipeline::Billboard { additive: false } => 2,
                        Pipeline::Billboard { additive: true } => 3,
                        _ => 4,
                    };
                    let image = match item.binding {
                        Binding::Image(image) => (image.map_or(0, |image| image as u64 + 1), 0),
                        Binding::Material(material, variant) => {
                            (material as u64 + (1 << 32), variant)
                        }
                        // The number of the layer, which stands in for a mesh.
                        Binding::Tiles(..) => (item.mesh.unwrap_or(0) as u64, 0),
                    };
                    (kind, image, item.mesh)
                };
                blended.sort_by(|a, b| {
                    a.order
                        .cmp(&b.order)
                        .then_with(|| b.depth.total_cmp(&a.depth))
                        .then_with(|| alike(a).cmp(&alike(b)))
                });
                let mut draws: Vec<Draw> = Vec::new();
                for item in blended {
                    let index = instances.len() as u32;
                    instances.push(item.instance);
                    match draws.last_mut() {
                        Some(last)
                            if last.pipeline == item.pipeline
                                && last.binding == item.binding
                                && last.mesh == item.mesh =>
                        {
                            last.instances.end = index + 1;
                        }
                        _ => draws.push(Draw {
                            ranges: Vec::new(),
                            late: false,
                            pipeline: item.pipeline,
                            binding: item.binding,
                            mesh: item.mesh.filter(|_| item.pipeline != Pipeline::Tiles),
                            instances: index..index + 1,
                        }),
                    }
                }

                // Only worth drawing when something reads it.
                let opaque: Vec<Draw> = opaque;
                let mirrors = reflections
                    && (!surroundings.waters.is_empty() || opaque.iter().any(|draw| draw.late));
                let glass = glass && quality.level > QualityLevel::Low && !around;
                let depth = camera.sky
                    && camera.near_plane.is_none()
                    && !opaque.is_empty()
                    && (occlusion
                        || around
                        || mirrors
                        || glass
                        || blending
                        || !surroundings.waters.is_empty()
                        || (soft && quality.level > QualityLevel::Low));
                let split = depth && (mirrors || glass);
                // A single thing that mirrors has no other to show up in.
                let shiny = opaque.iter().filter(|draw| draw.late);
                let shiny_twice =
                    depth && mirrors && shiny.map(|draw| draw.instances.len()).sum::<usize>() > 1;
                globals.shadows.w = (depth && mirrors) as u32 as f32;
                globals.flat_counts.z = (depth && glass) as u32 as f32;
                globals.occlusion.z = depth as u32 as f32;
                globals.occlusion.w = (depth && occlusion) as u32 as f32;
                View {
                    camera: *camera,
                    place: position,
                    split,
                    shiny_twice,
                    seams: depth && blending,
                    water: !surroundings.waters.is_empty(),
                    glass: depth && glass,
                    occlusion: depth && occlusion,
                    under_water: camera.sky && globals.counts.w > 0.5,
                    globals,
                    lamps,
                    clear: camera.clear,
                    sky: camera.sky,
                    shadow_passes,
                    depth,
                    lines: self.is_picture || shines(&Layers::FIRST),
                    opaque,
                    blended: draws,
                }
            })
            .collect();
        if !around {
            hidden.finish();
        }
        self.lacks |= lacks.get();
        self.hidden = hidden;
        self.kept = kept;
        self.sun_maps = sun_maps;
        self.make_steps(world, &missing);
        views
    }

    /// Whether the ground looks deep now: programs with relief take the longest
    /// to build, so they are only made where they are used.
    fn has_relief(&self, world: &World) -> bool {
        self.can_relief
            && allowed(world).relief > 0.0
            && world.get_resource::<ArtStyle>() != Some(&ArtStyle::LowPoly)
    }

    fn globals(
        &self,
        world: &World,
        size: (u32, u32),
        (camera, transform, own_light): (&Camera, Mat4, Option<&PlainLight>),
        sun: Option<(DirectionalLight, Mat4)>,
        shadows: Option<&SunMaps>,
        surroundings: &Surroundings,
    ) -> Globals {
        let environment = &allowed(world);
        let quality = quality_of(world);
        let skybox = &environment.skybox;
        let position = transform.w_axis.truncate();
        let aspect = size.0 as f32 / size.1 as f32;
        let view_proj = camera.sight(aspect, transform);

        let sun_color = sun.map_or(Vec3::ZERO, |(light, _)| light.color * light.intensity);

        let by_distance = |a: &Vec3, b: &Vec3| {
            a.distance_squared(position)
                .total_cmp(&b.distance_squared(position))
        };
        let mut near = surroundings.presences.clone();
        near.sort_by(|a, b| by_distance(&a.truncate(), &b.truncate()));
        near.truncate(MAX_PRESENCES);
        let mut presences = [Vec4::ZERO; MAX_PRESENCES];
        presences[..near.len()].copy_from_slice(&near);

        // How far the camera is from a body of water, seen from above.
        let beside = |water: &Water| {
            let outside = (water.low - position)
                .max(position - water.high)
                .max(Vec3::ZERO);
            outside.x.hypot(outside.z)
        };
        let water = surroundings
            .waters
            .iter()
            .filter(|water| water.high.y - water.low.y < LAKE_SLOPE)
            .min_by(|a, b| beside(a).total_cmp(&beside(b)));
        // Whether the camera can be under water at all. Waves and the size of
        // its glass decide the rest for every pixel.
        let dived = water.is_some_and(|water| {
            let reach = water.params.x.abs() + SPLASH_ROOM;
            beside(water) < SPLASH_ROOM && position.y < water.high.y + reach
        });
        let depth = match camera.projection {
            Projection::Perspective { near, far, .. } => {
                Vec4::new(near * far, 0.0, far, near - far)
            }
            Projection::Orthographic { near, far, .. } => Vec4::new(near, far - near, 1.0, 0.0),
        };

        let sky = match &self.sky.source {
            Some(_) => self.sky.above * skybox.image_brightness,
            None => environment.sky.truncate(),
        };
        let horizon = match &self.sky.source {
            Some(_) => self.sky.around * skybox.image_brightness,
            None => environment.horizon.truncate(),
        };
        let plain = own_light.or(world.get_resource::<PlainLight>());
        // Light from the sky above and from the ground below.
        let (above, below) = match plain {
            Some(plain) => (plain.above, plain.below),
            None => (
                (sky + horizon) * 0.5 * environment.ambient,
                horizon * Vec3::new(0.34, 0.32, 0.28) * environment.ambient,
            ),
        };

        Globals {
            view_proj,
            inv_view_proj: transform * camera.matrix(aspect).inverse(),
            light_view_proj: shadows.map_or(Mat4::IDENTITY, SunMaps::matrix),
            shadow_maps: shadows.map_or([Vec4::ZERO; MAX_CASCADES], SunMaps::uniforms),
            camera: position.extend(world.resource::<Time>().elapsed as f32),
            sun_direction: to_sun(sun).extend(shadows.is_some() as u32 as f32),
            sun_color: sun_color.extend(0.0),
            sky: sky.extend(!self.format.is_srgb() as u32 as f32),
            horizon: horizon.extend(environment.fog_density),
            counts: Vec4::new(
                // Filled in when the lamps are sorted.
                0.0,
                environment.ambient,
                near.len() as f32,
                dived as u32 as f32,
            ),
            shadows: Vec4::new(
                1.0 / self.shadow_maps.size as f32,
                environment.shadow_softness.clamp(0.0, 3.0),
                environment.shadow_strength.clamp(0.0, 1.0),
                0.0,
            ),
            // Whether the scene depth can be read is known once the view is built.
            occlusion: Vec4::new(
                environment.ambient_occlusion.clamp(0.0, 1.0),
                environment.ambient_occlusion_radius.max(0.01),
                0.0,
                0.0,
            ),
            relief: {
                let (steps, sun_steps, far) = match quality.part(QualityPart::Ground) {
                    Detail::Ultra => (18.0, 7.0, 30.0),
                    _ => (14.0, 3.0, 14.0),
                };
                Vec4::new(steps, sun_steps, far, environment.relief.max(0.0))
            },
            seams: Vec4::new(
                environment.edge_blend.max(0.0),
                // Directions to look into, and steps along each.
                match quality.part(QualityPart::SoftEdges) {
                    Detail::Ultra => 16.0,
                    Detail::High => 8.0,
                    _ => 6.0,
                },
                match quality.part(QualityPart::SoftEdges) {
                    Detail::Ultra => 14.0,
                    Detail::High => 7.0,
                    _ => 5.0,
                },
                // Pixels that a meter takes up at a distance of one.
                camera.matrix(size.0 as f32 / size.1 as f32).y_axis.y * size.1 as f32 * 0.5,
            ),
            depth,
            water: water.map_or(Vec4::ZERO, |water| {
                Vec4::new(water.high.y, water.extra.y, water.extra.z, 1.0)
            }),
            water_area: water.map_or(Vec4::ZERO, |water| {
                Vec4::new(water.low.x, water.low.z, water.high.x, water.high.z)
            }),
            water_color: water.map_or(Vec4::ZERO, |water| water.color),
            water_deep: water.map_or(Vec4::ZERO, |water| water.deep),
            water_waves: water.map_or(Vec4::ZERO, |water| water.params),
            look: Vec4::new(
                environment.look.exposure.max(0.0),
                environment.look.contrast.max(0.0),
                environment.look.saturation.max(0.0),
                environment.look.temperature.clamp(-2.0, 2.0),
            ),
            look_glow: Vec4::new(
                environment.look.bloom.max(0.0),
                environment.look.bloom_threshold.clamp(0.0, 1.0),
                environment.look.vignette.clamp(0.0, 1.0),
                environment.look.fade.clamp(0.0, 1.0),
            ),
            look_grain: Vec4::new(
                environment.look.grain.clamp(0.0, 1.0),
                (!environment.look.is_plain()) as u32 as f32,
                (world.get_resource::<ArtStyle>() == Some(&ArtStyle::LowPoly)) as u32 as f32,
                0.0,
            ),
            sky_clouds: Vec4::new(
                skybox.clouds.clamp(0.0, 1.0),
                skybox.cloud_softness.clamp(0.0, 1.0),
                1.0 / skybox.cloud_size.max(0.05),
                skybox.cloud_speed,
            ),
            sky_light: skybox.cloud_color.truncate().extend(skybox.stars.max(0.0)),
            sky_shade: skybox.cloud_shade.truncate().extend(skybox.aurora.max(0.0)),
            sky_glow: skybox.glow.truncate().extend(skybox.glow_strength.max(0.0)),
            sky_more: Vec4::new(
                skybox.sun_size.max(0.0),
                skybox.moon as u32 as f32,
                // Looks into the clouds.
                match quality.part(QualityPart::Clouds) {
                    _ if quality.level == QualityLevel::Lowest => 1.0,
                    Detail::Off | Detail::Low => 3.0,
                    Detail::Medium => 5.0,
                    Detail::High => 8.0,
                    Detail::Ultra => 14.0,
                },
                match self.sky.source {
                    Some(_) => skybox.image_brightness.max(0.0),
                    None => 0.0,
                },
            ),
            sky_image: Vec4::new(
                skybox.image_turn / 360.0,
                // With a sky no place is clear, and alpha says what is light.
                (self.is_picture && !camera.sky) as u32 as f32,
                0.0,
                0.0,
            ),
            plants: {
                // Zoomed in, far plants look as large as near ones. Without
                // perspective there is no far and near.
                let zoom = match camera.projection {
                    Projection::Perspective { fov_y, .. } => PLANTS_VIEW / (fov_y * 0.5).tan(),
                    Projection::Orthographic { .. } => 0.0,
                };
                Vec4::new(quality.plants_reach() * zoom, 0.0, 0.0, 0.0)
            },
            detail: {
                let step = |part| match quality.part(part) {
                    Detail::Off | Detail::Low => 0.0,
                    Detail::Medium => 1.0,
                    Detail::High | Detail::Ultra => 2.0,
                };
                Vec4::new(
                    step(QualityPart::Water),
                    step(QualityPart::Snow),
                    quality.blades(),
                    0.0,
                )
            },
            trails: world
                .get_resource::<SnowTrails>()
                .and_then(SnowTrails::area)
                .map_or(Vec4::ZERO, |(center, size)| center.extend(size).extend(1.0)),
            presences,
            // Filled in by `light_sprites`.
            flat_light: Vec4::ZERO,
            flat_counts: Vec4::ZERO,
            flat_lights: [LightUniform::zeroed(); MAX_LIGHTS],
            around: match &self.around {
                Some(around) => around.sides.uniforms(),
                None => [Vec4::ZERO; around::SIDES],
            },
            mirror: [Vec4::ZERO; 3],
            light_above: above.extend(plain.is_some_and(|plain| !plain.film) as u32 as f32),
            light_below: below.extend(0.0),
            fog: match plain.map_or(FogShape::Usual, |plain| plain.fog) {
                FogShape::Usual => Vec4::ZERO,
                FogShape::Squared => Vec4::X,
                // Without any width, there would be no edge.
                FogShape::Between(near, far) => Vec4::new(2.0, near, far.max(near + 0.001), 0.0),
            }
            .with_w(plain.is_some() as u32 as f32),
        }
    }

    /// Adds the lights of a flat game to what the shaders of a camera get.
    fn light_sprites(
        &self,
        globals: &mut Globals,
        flat: &Lights2d,
        (camera, transform): (&Camera, Mat4),
        size: (u32, u32),
        view: usize,
    ) {
        let position = transform.w_axis.truncate();
        let half = match camera.projection {
            Projection::Orthographic { height, .. } => height * 0.5,
            // Looks at the flat world from the side.
            Projection::Perspective { fov_y, .. } => {
                (position.z.abs() * (fov_y * 0.5).tan()).clamp(5.0, 100.0)
            }
        };
        let reach = half * (size.0 as f32 / size.1.max(1) as f32).hypot(1.0);
        let mut kept = self.kept_rays.lock().expect("no one stopped halfway");
        let shown = flat.seen_from(position.truncate(), reach, &mut kept);
        let row = view * MAX_LIGHTS;
        globals.flat_light = shown.ambient;
        globals.flat_counts = Vec4::new(shown.count as f32, row as f32, 0.0, 0.0);
        globals.flat_lights = shown.lights;
        if shown.rays.is_empty() {
            return;
        }
        let mut target = self.flat_rays.as_image_copy();
        target.origin.y = row as u32;
        self.queue.write_texture(
            target,
            bytemuck::cast_slice(&shown.rays),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some((RAYS * size_of::<Vec4>()) as u32),
                rows_per_image: None,
            },
            extent((RAYS as u32, (shown.rays.len() / RAYS) as u32)),
        );
    }

    fn upload_bones(&mut self, mut bones: Vec<Vec4>) {
        if bones.is_empty() {
            return;
        }
        let height = (bones.len() as u32).div_ceil(BONES_WIDTH);
        bones.resize((height * BONES_WIDTH) as usize, Vec4::ZERO);
        if height > self.bones.height() {
            self.bones = make_bone_texture(&self.device, height.next_power_of_two());
            // They refer to the old texture.
            self.views.clear();
            self.renewed += 1;
            self.forget_around_slot();
        }
        self.queue.write_texture(
            self.bones.as_image_copy(),
            bytemuck::cast_slice(&bones),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(BONES_WIDTH * size_of::<Vec4>() as u32),
                rows_per_image: None,
            },
            extent((BONES_WIDTH, height)),
        );
    }

    /// Makes the list of edges of a mesh, each one once.
    fn prepare_edges(&mut self, world: &World, index: u32) {
        self.prepare_mesh(world, index);
        if self
            .meshes
            .get(&index)
            .is_none_or(|mesh| mesh.edges.is_some())
        {
            return;
        }
        let Some((mesh, _)) = world.resource::<Assets<Mesh>>().versioned(index) else {
            return;
        };
        let edges = self.edges(&mesh.indices, mesh.vertices.len());
        if let Some(mesh) = self.meshes.get_mut(&index) {
            mesh.edges = Some(edges);
        }
    }

    fn edges(&self, indices: &[u32], points: usize) -> (Indices, u32) {
        let mut seen = std::collections::HashSet::new();
        let mut edges: Vec<u32> = Vec::new();
        for triangle in indices.chunks_exact(3) {
            for (from, to) in [(0, 1), (1, 2), (2, 0)] {
                let (a, b) = (triangle[from], triangle[to]);
                if seen.insert((a.min(b), a.max(b))) {
                    edges.extend([a, b]);
                }
            }
        }
        let count = edges.len() as u32;
        (Indices::new(&self.device, &edges, points), count)
    }

    /// Makes simpler versions of the meshes that were missing them, one mesh
    /// after the other and a little in each picture.
    fn make_steps(&mut self, world: &World, missing: &BTreeSet<u32>) {
        for mesh in missing {
            if let Some(mesh) = self.meshes.get_mut(mesh) {
                mesh.missed += 1;
            }
        }
        let meshes = world.resource::<Assets<Mesh>>();
        let started = web_time::Instant::now();
        while started.elapsed().as_secs_f32() * 1000.0 < SIMPLIFY_FOR {
            let Some((index, version, mut simplifier)) = self.simplifying.take() else {
                let next = missing.iter().find(|index| {
                    let mesh = self.meshes.get(index);
                    mesh.is_some_and(|mesh| mesh.steps.is_none() && mesh.missed > STAYS)
                });
                let Some(&index) = next else { return };
                let found = meshes.versioned(index);
                self.simplifying = found.and_then(|(mesh, version)| {
                    Simplifier::new(mesh).map(|simplifier| (index, version, simplifier))
                });
                if self.simplifying.is_none() {
                    if let Some(mesh) = self.meshes.get_mut(&index) {
                        mesh.steps = Some(Vec::new());
                    }
                }
                continue;
            };
            // The mesh changed or is gone.
            let full = self.meshes.get(&index);
            let Some(full) = full.filter(|mesh| mesh.version == version) else {
                continue;
            };
            let Some(mut steps) = simplifier.go_on() else {
                self.simplifying = Some((index, version, simplifier));
                continue;
            };
            if full.order == Order::Quick {
                for step in &mut steps {
                    packed::order(&mut step.indices);
                }
            }
            let points = (full.vertices.size() / size_of::<Packed>() as u64) as usize;
            let made: Vec<GpuMesh> = steps
                .iter()
                .map(|step| GpuMesh {
                    outline: None,
                    version,
                    // The points are the same.
                    vertices: full.vertices.clone(),
                    indices: Indices::new(&self.device, &step.indices, points),
                    order: full.order,
                    count: step.indices.len() as u32,
                    edges: Some(self.edges(&step.indices, points)),
                    center: full.center,
                    low: full.low,
                    high: full.high,
                    radius: full.radius,
                    pieces: Vec::new(),
                    plants: None,
                    skin: full.skin.clone(),
                    heat: full.heat.clone(),
                    extras: full.extras.clone(),
                    missed: 0,
                    steps: Some(Vec::new()),
                })
                .collect();
            for (step, mesh) in made.into_iter().enumerate() {
                self.meshes.insert(step_of(index, step), mesh);
            }
            if let Some(full) = self.meshes.get_mut(&index) {
                full.steps = Some(steps.iter().map(|step| step.error).collect());
            }
        }
    }

    fn prepare_outline(&mut self, world: &World, index: u32) {
        self.prepare_mesh(world, index);
        if self
            .meshes
            .get(&index)
            .is_none_or(|mesh| mesh.outline.is_some())
        {
            return;
        }
        let Some((mesh, _)) = world.resource::<Assets<Mesh>>().versioned(index) else {
            return;
        };
        let points = pack(&outline_vertices(&mesh.vertices));
        let buffer = self
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("outline"),
                contents: bytemuck::cast_slice(&points),
                usage: wgpu::BufferUsages::VERTEX,
            });
        if let Some(mesh) = self.meshes.get_mut(&index) {
            mesh.outline = Some(buffer);
        }
    }

    /// Sends a mesh to the graphics card if it is new, also by the number of
    /// [`plants_of`].
    fn prepare_mesh(&mut self, world: &World, number: u32) {
        let index = number & !plants_of(0);
        let Some((mesh, version)) = world.resource::<Assets<Mesh>>().shared(index) else {
            return;
        };
        let current = self.meshes.get(&number).map(|mesh| mesh.version);
        if current == Some(version) || mesh.indices.is_empty() {
            return;
        }
        let order = match current {
            _ if number != index => Order::Thins,
            None if !self.see_through.contains(&index) => Order::Quick,
            _ => Order::Kept,
        };
        if let (None, Some(arriving)) = (current, &mut self.arriving) {
            let key = Key::Mesh(number);
            if !arriving.is_small(key, bytes_of(&mesh)) {
                let sorted = None;
                arriving.add(key, version, || Work::Mesh {
                    mesh,
                    order,
                    sorted,
                });
                return;
            }
        }
        self.send_mesh(number, version, Sorted::new(mesh, order));
    }

    /// Which triangle comes first shows on something see-through, so such a mesh
    /// goes back to its own order.
    fn keep_order(&mut self, world: &World, number: u32) {
        let index = number & FULL_MESH;
        if number == plants_of(index) || !self.see_through.insert(index) {
            return;
        }
        let is_quick = |mesh: &GpuMesh| mesh.order == Order::Quick;
        if !self.meshes.get(&index).is_some_and(is_quick) {
            return;
        }
        if let Some((mesh, version)) = world.resource::<Assets<Mesh>>().shared(index) {
            self.send_mesh(index, version, Sorted::new(mesh, Order::Kept));
        }
    }

    fn send_mesh(&mut self, number: u32, version: u64, sorted: Sorted) {
        let buffer = |contents, usage| {
            self.device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("mesh"),
                    contents,
                    usage,
                })
        };
        let points = bytemuck::cast_slice(&sorted.points);
        let indices = Indices::new(&self.device, sorted.indices(), sorted.points.len());
        let mesh = GpuMesh {
            version,
            center: (sorted.low + sorted.high) * 0.5,
            low: sorted.low,
            high: sorted.high,
            radius: (sorted.high - sorted.low).length() * 0.5,
            vertices: buffer(points, wgpu::BufferUsages::VERTEX),
            indices,
            order: sorted.order,
            count: sorted.mesh.indices.len() as u32,
            edges: None,
            outline: None,
            missed: 0,
            steps: None,
            skin: sorted.mesh.skin.as_ref().map(|skin| {
                buffer(
                    bytemuck::cast_slice(&skin.weights),
                    wgpu::BufferUsages::VERTEX,
                )
            }),
            heat: (!sorted.mesh.heat.is_empty()).then(|| {
                let heat = bytemuck::cast_slice(&sorted.mesh.heat);
                buffer(heat, wgpu::BufferUsages::VERTEX)
            }),
            extras: (!sorted.mesh.extras.is_empty()).then(|| {
                let extras = bytemuck::cast_slice(&sorted.mesh.extras);
                let extras = buffer(extras, wgpu::BufferUsages::VERTEX);
                (extras, sorted.mesh.extras_each())
            }),
            pieces: sorted.pieces,
            plants: sorted.plants,
        };
        self.meshes.insert(number, mesh);
    }

    /// Goes on with what is on its way to the graphics card, and with what the
    /// game wants to have there before it shows it.
    fn go_on_loading(&mut self, world: &mut World) {
        let Some(arriving) = &mut self.arriving else {
            return;
        };
        for arrived in arriving.go_on(&self.device, &self.queue) {
            match arrived {
                Arrived::Mesh {
                    number,
                    version,
                    sorted,
                } => self.send_mesh(number, version, sorted),
                Arrived::Image {
                    key,
                    version,
                    steps,
                    nearest,
                    view,
                    again: false,
                } => {
                    let image = GpuImage {
                        version,
                        steps,
                        view,
                        nearest,
                        held: Held::Exact,
                        changes: 0,
                        changed: web_time::Instant::now(),
                    };
                    self.images.insert(key, image);
                }
                Arrived::Image {
                    key,
                    version,
                    steps,
                    view,
                    ..
                } => {
                    // It may have changed in the meantime.
                    let same =
                        |image: &&mut GpuImage| (image.version, image.steps) == (version, steps);
                    if let Some(image) = self.images.get_mut(&key).filter(same) {
                        (image.view, image.held) = (view, Held::Packed);
                    }
                }
                Arrived::StaysExact { key, version } => {
                    if let Some(image) = self.images.get_mut(&key) {
                        if image.version == version {
                            image.held = Held::AlwaysExact;
                        }
                    }
                }
            }
        }
        let Some(mut uploads) = world.get_resource_mut::<Uploads>() else {
            return;
        };
        let wanted = std::mem::take(&mut uploads.wanted);
        let there: Vec<Upload> = wanted
            .iter()
            .copied()
            .filter(|upload| self.bring(world, *upload))
            .collect();
        let mut uploads = world.resource_mut::<Uploads>();
        uploads.there.extend(there);
    }

    /// Gives whether it is there, or never will be.
    fn bring(&mut self, world: &World, upload: Upload) -> bool {
        let is_broken = |renderer: &Self, key| {
            let arriving = renderer.arriving.as_ref();
            arriving.is_some_and(|arriving| arriving.is_broken(key))
        };
        let images = world.resource::<Assets<Image>>();
        let is_empty = |image: Handle<Image>| images.get(image).is_none_or(Image::is_empty);
        match upload {
            Upload::Mesh(mesh) => {
                self.prepare_mesh(world, mesh.index);
                let mesh_is_empty = world
                    .resource::<Assets<Mesh>>()
                    .get(mesh)
                    .is_none_or(|mesh| mesh.indices.is_empty());
                mesh_is_empty
                    || self.meshes.contains_key(&mesh.index)
                    || is_broken(self, Key::Mesh(mesh.index))
            }
            Upload::Material(material) => {
                self.prepare_material(world, material.index, None);
                let known = world.resource::<Assets<Material>>().get(material);
                self.materials.contains_key(&material.index)
                    || known.is_none_or(|known| {
                        let shader = known.shader.filter(|_| known.surface.takes_shader());
                        let shader = shader
                            .and_then(|shader| world.resource::<Assets<Shader>>().get(shader))
                            .filter(|shader| shader.problem.is_none());
                        images_of(known, shader)
                            .into_iter()
                            .any(|(image, purpose)| {
                                image.is_some_and(|image| {
                                    is_empty(image)
                                        || is_broken(self, Key::Image(image.index, purpose))
                                })
                            })
                    })
            }
            Upload::Picture(image) => {
                let there = self.prepare_image(world, Some(image.index), Purpose::Picture);
                there.is_some()
                    || is_empty(image)
                    || is_broken(self, Key::Image(image.index, Purpose::Picture))
            }
        }
    }

    /// Sends the picture of the sky, if there is one and it is new.
    fn prepare_sky(&mut self, world: &World) {
        let name = &world.resource::<Environment>().skybox.image;
        let images = world.resource::<Assets<Image>>();
        let wanted = (!name.is_empty())
            .then(|| images.find(name))
            .flatten()
            .and_then(|handle| {
                let (image, version) = images.versioned(handle.index)?;
                (image.width > 0 && image.height > 0).then_some((handle.index, version, image))
            });
        let source = wanted.map(|(index, version, _)| (index, version));
        if source == self.sky.source {
            return;
        }
        // The old sky stays until the new one is there.
        let index = source.map(|(index, _)| index);
        if self.prepare_image(world, index, Purpose::Picture).is_none() {
            return;
        }
        self.sky.source = source;
        self.sky.view = self.white.clone();
        if let Some((index, _, image)) = wanted {
            if let Some(sent) = self.images.get(&(index, Purpose::Picture)) {
                self.sky.view = sent.view.clone();
            }
            self.sky.above = average(image, 0.0, 0.4);
            self.sky.around = average(image, 0.42, 0.5);
        }
        self.renew_groups();
        self.forget_around_slot();
    }

    /// Sends an image if it is new and gives its version, or nothing while it
    /// is on its way.
    fn prepare_image(
        &mut self,
        world: &World,
        index: Option<u32>,
        purpose: Purpose,
    ) -> Option<u64> {
        let Some(index) = index else {
            return Some(0);
        };
        let Some((image, version)) = world.resource::<Assets<Image>>().shared(index) else {
            return Some(0);
        };
        let key = (index, purpose);
        if let Some(picture) = self.pictures.get(&index) {
            // A camera draws it.
            let sent = self.images.get(&key).map(|image| image.version);
            if sent != Some(picture.version) {
                let image = GpuImage {
                    version: picture.version,
                    steps: 0,
                    view: picture.view.clone(),
                    nearest: image.nearest,
                    held: Held::AlwaysExact,
                    changes: 0,
                    changed: web_time::Instant::now(),
                };
                self.images.insert(key, image);
            }
            return Some(picture.version);
        }
        if image.is_empty() {
            return None;
        }
        let mut steps = quality_of(world).texture_steps();
        if purpose == Purpose::Picture
            || image.nearest
            || image.width.min(image.height) <= super::texture::SMALLEST
        {
            steps = 0;
        }
        let limit = self.device.limits().max_texture_dimension_2d;
        let known = self.images.get(&key);
        let changes = known.map_or(0, |known| {
            let is_new = known.version != version;
            let is_long_ago = known.changed.elapsed().as_secs_f32() > FORGOTTEN_AFTER;
            match is_new && is_long_ago {
                true => 1,
                false => known.changes + is_new as u32,
            }
        });
        let allowed = world
            .get_resource::<ImageCompression>()
            .is_none_or(|compression| compression.allows(index));
        let family = self
            .family
            .filter(|_| allowed && changes < MOST_CHANGES && suits(&image, purpose, steps, limit));
        // In a window, images are shown as they are first, because blocks take
        // time that nobody should wait for.
        let packs_later = self.arriving.is_some() || world.contains_resource::<Uploads>();
        if let Some(known) = known.filter(|known| known.version == version) {
            let fits = match known.held {
                Held::Packed => family.is_some(),
                Held::Exact => family.is_none() || packs_later,
                Held::AlwaysExact => true,
            };
            if fits && known.steps == steps {
                let token = known.token();
                let is_still =
                    known.changes == 0 || known.changed.elapsed().as_secs_f32() > STILL_FOR;
                if let (Held::Exact, true, Some(family), Some(arriving)) =
                    (known.held, is_still, family, &mut self.arriving)
                {
                    arriving.pack_later(Key::Image(index, purpose), version, || Work::Image {
                        nearest: image.nearest,
                        levels: Box::new({
                            let mut levels = Levels::new(image, purpose, steps, limit);
                            levels.pack(family);
                            levels
                        }),
                        steps,
                        again: true,
                    });
                }
                return Some(token);
            }
            // Another size of the same image can wait, so that a change of
            // quality does not stop the game: one large image per picture.
            if self.resized >= RESIZED_PER_FRAME {
                return Some(known.token());
            }
            self.resized += image.width * image.height;
        }
        if let (None, Some(arriving)) = (known, &mut self.arriving) {
            let key = Key::Image(index, purpose);
            if !arriving.is_small(key, image.rgba.len()) {
                arriving.add(key, version, || Work::Image {
                    nearest: image.nearest,
                    levels: Box::new(Levels::new(image, purpose, steps, limit)),
                    steps,
                    again: false,
                });
                return None;
            }
        }
        let nearest = image.nearest;
        let now = family.filter(|_| !packs_later);
        let (view, is_packed) = upload(&self.device, &self.queue, image, purpose, steps, now);
        let sent = GpuImage {
            version,
            steps,
            view,
            nearest,
            held: match (is_packed, now) {
                (true, _) => Held::Packed,
                // It was tried.
                (false, Some(_)) => Held::AlwaysExact,
                (false, None) => Held::Exact,
            },
            changes,
            changed: web_time::Instant::now(),
        };
        // Another size is something new for the materials that use it.
        let token = sent.token();
        self.images.insert(key, sent);
        Some(token)
    }

    /// Sends a material if it is new. Returns the [`Variant`] of it that has
    /// these values for its shader file.
    fn prepare_material(
        &mut self,
        world: &World,
        index: u32,
        values: Option<&ShaderValues>,
    ) -> u32 {
        let materials = world.resource::<Assets<Material>>();
        let Some((material, version)) = materials.versioned(index) else {
            return 0;
        };
        let own = learn(&mut self.pipelines, &self.device, world, material);
        let shaders = world.resource::<Assets<Shader>>();
        let shader = match (own, material.shader) {
            (Own::Shader { .. }, Some(handle)) => shaders.versioned(handle.index),
            _ => None,
        };
        let changed = self.prepare_images_of(world, index, (material, version), shader, own);
        let (Some((shader, _)), Some(material_of_gpu)) = (shader, self.materials.get_mut(&index))
        else {
            return 0;
        };
        let Some(inputs) = &mut material_of_gpu.inputs else {
            return 0;
        };
        if changed {
            let packed = shader.pack(material, None);
            inputs.set(&self.device, &self.queue, &self.own_layout, 0, packed);
        }
        let Some(values) = values.filter(|values| !values.0.is_empty()) else {
            return 0;
        };
        let packed = shader.pack(material, Some(values));
        if packed == inputs.variants[0].values {
            return 0;
        }
        let key = bytemuck::cast_slice(&packed).to_vec();
        if let Some(&known) = inputs.by_values.get(&key) {
            return known;
        }
        let variant = inputs.used;
        inputs.used += 1;
        inputs.by_values.insert(key, variant as u32);
        inputs.set(&self.device, &self.queue, &self.own_layout, variant, packed);
        variant as u32
    }

    /// Whether anything had to be sent.
    fn prepare_images_of(
        &mut self,
        world: &World,
        index: u32,
        (material, version): (&Material, u64),
        shader: Option<(&Shader, u64)>,
        own: Own,
    ) -> bool {
        let images = images_of(material, shader.map(|(shader, _)| shader))
            .map(|(image, purpose)| (image.map(|image| image.index), purpose));
        // All of them at once, so that they arrive together.
        let known = images.map(|(image, purpose)| self.prepare_image(world, image, purpose));
        let [Some(a), Some(b), Some(c), Some(d), Some(e), Some(f)] = known else {
            return false;
        };
        let of_shader = shader.map_or(0, |(_, version)| version);
        let versions = [version, a, b, c, d, e, f, of_shader];
        if let Some(known) = self.materials.get_mut(&index) {
            if known.versions == versions {
                known.own = own;
                return false;
            }
            let besides = known.besides.as_deref();
            if known.versions[1..] == versions[1..]
                && besides.is_some_and(|before| same_besides_numbers(before, material))
            {
                known.versions = versions;
                known.own = own;
                return true;
            }
        }
        let (cutout, blend) = match material.transparency {
            // What shows through everything is blended, so its alpha has to be its own.
            Transparency::None => (0.0, material.on_top as u32 as f32),
            // Zero would mean that there is no limit.
            Transparency::Cutout(limit) => (limit.max(0.001), 0.0),
            Transparency::Blend => (0.0, 1.0),
        };
        let mut params = material.params;
        if material.surface == Surface::Grass && material.texture.is_none() {
            // Without a picture of the ground there is no color to take from it.
            params.w = 0.0;
        }
        let mut extra = material.extra;
        if material.surface == Surface::Lit {
            extra.z = (shader.is_none() && material.height_texture.is_some()) as u32 as f32;
            extra.w = material.normal_texture.is_some() as u32 as f32;
        }
        let sway = match material.surface {
            Surface::Lit | Surface::Toon => material.color2.w,
            Surface::Ground => material.color2.w.min(0.0),
            _ => 0.0,
        };
        let cut = &material.cuts[..material.cuts.len().min(Material::MOST_CUTS)];
        let cut = if material.is_cut() { cut } else { &[] };
        let mut cuts = [Vec4::ZERO; Material::MOST_CUTS];
        cuts[..cut.len()].copy_from_slice(cut);
        let uniform = MaterialUniform {
            color: material.color,
            color2: material.color2,
            emissive: material.emissive.extend(sway),
            params,
            extra,
            options: Vec4::new(
                cutout,
                material.unlit as u32 as f32,
                blend,
                material.texture.is_some() as u32 as f32,
            ),
            outline: material.outline,
            uv: material.uv,
            slant: material
                .uv_slant
                .extend(cut.len() as f32)
                .extend(f32::from(u8::from(material.no_shadows))),
            cuts,
        };
        let buffer = self.make_uniform(uniform);
        let [a, b, c, d, e, _] = images;
        let group = match material.surface {
            Surface::Terrain => self.make_terrain_group(&buffer, [a, b, c, d, e]),
            Surface::Rock | Surface::Melt => self.make_melt_group(&buffer, [a, b, c, d]),
            _ => self.make_material_group(&buffer, [a, b, c, d, e]),
        };
        let inputs = shader.map(|(shader, _)| {
            let first = self.image_of(images[0]);
            let mut at = 0;
            let views = images.map(|image| {
                let usual = match at {
                    1 => &self.even,
                    // Even too, if it is one with directions in it.
                    4.. if image.1 == Purpose::Data => &self.even,
                    _ => &self.white,
                };
                at += 1;
                self.image_of(image)
                    .map_or(usual, |image| &image.view)
                    .clone()
            });
            OwnInputs {
                material: buffer,
                images: views,
                sampler: self.sampler_for(first).clone(),
                looks_behind: shader.looks_behind,
                sets_roughness: shader.sets_roughness,
                variants: Vec::new(),
                used: 1,
                by_values: HashMap::new(),
            }
        });
        let mut made = GpuMaterial::new(versions, group);
        (made.own, made.inputs) = (own, inputs);
        let has_numbers = shader.is_some_and(|(shader, _)| shader.whole.is_some());
        made.besides = has_numbers.then(|| {
            Box::new(Material {
                numbers: Vec::new(),
                ..material.clone()
            })
        });
        self.materials.insert(index, made);
        true
    }

    fn image_of(&self, (index, purpose): (Option<u32>, Purpose)) -> Option<&GpuImage> {
        self.images.get(&(index?, purpose))
    }

    fn prepare_sprite(&mut self, world: &World, image: Option<u32>) {
        let normals = image.and_then(|image| world.get_resource::<NormalImages>()?.of(image));
        let Some(version) = self.prepare_image(world, image, Purpose::Picture) else {
            return;
        };
        // Until they are there, it is lit as if it was flat.
        let bumps = self.prepare_image(world, normals, Purpose::Normals);
        let normals = normals.filter(|_| bumps.is_some());
        let bumps = bumps.unwrap_or(0);
        let versions = [
            version,
            bumps,
            normals.map_or(0, |index| index as u64 + 1),
            0,
            0,
            0,
            0,
            0,
        ];
        if self.sprites.get(&image).map(|m| m.versions) == Some(versions) {
            return;
        }
        let mut images = [(None, Purpose::Data); 5];
        images[0] = (image, Purpose::Picture);
        images[1] = (normals, Purpose::Normals);
        let hard = self
            .images
            .get(&(image.unwrap_or(u32::MAX), Purpose::Picture));
        let hard = hard.is_some_and(|image| image.nearest);
        let uniform = MaterialUniform {
            options: Vec4::new(
                normals.is_some() as u32 as f32,
                hard as u32 as f32,
                0.0,
                0.0,
            ),
            ..MaterialUniform::zeroed()
        };
        let group = self.make_material_group(&self.make_uniform(uniform), images);
        self.sprites
            .insert(image, GpuMaterial::new(versions, group));
    }

    fn prepare_tiles(&mut self, world: &World, block: &TileBlock) {
        let (pictures, cells) = (block.pictures.index, block.cells.index);
        let normals = world.get_resource::<NormalImages>();
        let normals = normals.and_then(|normals| normals.of(pictures));
        let known = [
            (Some(pictures), Purpose::Color),
            (Some(cells), Purpose::Data),
            (normals, Purpose::Data),
        ]
        .map(|(image, purpose)| self.prepare_image(world, image, purpose));
        let [Some(a), Some(b), bumps] = known else {
            return;
        };
        let normals = normals.filter(|_| bumps.is_some());
        let of_normals = normals.map_or(0, |index| index as u64 + 1);
        let grid = (block.grid.0 as u64) << 32 | block.grid.1 as u64;
        let versions = [a, b, bumps.unwrap_or(0), of_normals, grid, 0, 0, 0];
        let key = (pictures, cells);
        if self.tiles.get(&key).map(|known| known.versions) == Some(versions) {
            return;
        }
        let images = [
            (Some(pictures), Purpose::Color),
            (normals, Purpose::Data),
            (Some(cells), Purpose::Data),
            (None, Purpose::Data),
            (None, Purpose::Data),
        ];
        let hard = self.image_of(images[0]).is_some_and(|image| image.nearest);
        let uniform = MaterialUniform {
            options: Vec4::new(
                normals.is_some() as u32 as f32,
                hard as u32 as f32,
                block.grid.0 as f32,
                block.grid.1 as f32,
            ),
            ..MaterialUniform::zeroed()
        };
        let group = self.make_material_group(&self.make_uniform(uniform), images);
        self.tiles.insert(key, GpuMaterial::new(versions, group));
    }

    /// Ground made of volume has images of its own, unless the material brings
    /// others.
    fn make_terrain_group(
        &mut self,
        uniform: &wgpu::Buffer,
        images: [(Option<u32>, Purpose); 5],
    ) -> wgpu::BindGroup {
        let maps = self.terrain.take().unwrap_or_else(|| {
            super::terrain::images().map(|image| {
                let image = Arc::new(image);
                upload(&self.device, &self.queue, image, Purpose::Data, 0, None).0
            })
        });
        let own = |index: usize| {
            let (image, purpose) = images[index];
            Some(&self.images.get(&(image?, purpose))?.view)
        };
        let [rock, sand, turf] = &maps;
        let views = [
            None,
            own(1).or(Some(rock)),
            own(2).or(Some(sand)),
            None,
            own(4).or(Some(turf)),
        ];
        let group = self.make_group(uniform, views, &self.smooth);
        self.terrain = Some(maps);
        group
    }

    /// What melts looks as usual, with broken stone in place of heights.
    fn make_melt_group(
        &mut self,
        uniform: &wgpu::Buffer,
        images: [(Option<u32>, Purpose); 4],
    ) -> wgpu::BindGroup {
        self.prepare_melt();
        let [a, b, c, d] = images.map(|image| self.image_of(image));
        let view = |image: Option<&'_ GpuImage>| image.map(|image| image.view.clone());
        let views = [view(a), view(b), view(c), view(d), self.melt.clone()];
        self.make_group(
            uniform,
            views.each_ref().map(Option::as_ref),
            self.sampler_for(a),
        )
    }

    fn prepare_melt(&mut self) {
        if self.melt.is_none() {
            let image = Arc::new(super::terrain::broken_stone());
            let sent = upload(&self.device, &self.queue, image, Purpose::Data, 0, None);
            self.melt = Some(sent.0);
        }
    }

    /// The images are color, normals, surface and emissive.
    fn make_material_group(
        &self,
        uniform: &wgpu::Buffer,
        images: [(Option<u32>, Purpose); 5],
    ) -> wgpu::BindGroup {
        let images = images.map(|image| self.image_of(image));
        self.make_group(
            uniform,
            images.map(|image| image.map(|image| &image.view)),
            self.sampler_for(images[0]),
        )
    }

    fn sampler_for(&self, image: Option<&GpuImage>) -> &wgpu::Sampler {
        match image {
            Some(image) if image.nearest => &self.nearest,
            _ => &self.smooth,
        }
    }

    fn make_uniform(&self, uniform: MaterialUniform) -> wgpu::Buffer {
        self.device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("material"),
                contents: bytemuck::bytes_of(&uniform),
                usage: wgpu::BufferUsages::UNIFORM,
            })
    }

    /// Missing images are replaced by ones that change nothing.
    fn make_group(
        &self,
        uniform: &wgpu::Buffer,
        images: [Option<&wgpu::TextureView>; 5],
        sampler: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        let view = |index: usize, other| {
            wgpu::BindingResource::TextureView(images[index].unwrap_or(other))
        };
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("material"),
            layout: &self.material_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: view(0, &self.white),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: view(1, &self.even),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: view(2, &self.white),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: view(3, &self.white),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: view(4, &self.white),
                },
            ],
        })
    }

    /// What the shaders of the picture read: the camera, and the pictures that
    /// were drawn before it.
    fn make_main_group(
        &self,
        (buffer, lamps): (&wgpu::Buffer, &wgpu::Buffer),
        targets: &Targets,
        scene_color: &wgpu::TextureView,
        // Whether it can show mirror images.
        mirrors: bool,
    ) -> wgpu::BindGroup {
        let around = self
            .around
            .as_ref()
            .filter(|_| mirrors && self.shows_around);
        let bones = self.bones.create_view(&Default::default());
        let trails = self.trails.create_view(&Default::default());
        // Browsers with WebGL have no room for both. See `extra_map`.
        let extra = match around {
            Some(around) => around.map.clone(),
            None => self.flat_rays.create_view(&Default::default()),
        };
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &self.globals_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&self.shadow_maps.all),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.shadow_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&bones),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&targets.scene_depth),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&trails),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::Sampler(&self.trail_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::Sampler(&self.depth_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(&targets.occlusion),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::TextureView(scene_color),
                },
                wgpu::BindGroupEntry {
                    binding: 10,
                    resource: wgpu::BindingResource::TextureView(&targets.objects),
                },
                wgpu::BindGroupEntry {
                    binding: 11,
                    resource: wgpu::BindingResource::TextureView(&self.noise),
                },
                wgpu::BindGroupEntry {
                    binding: 12,
                    resource: wgpu::BindingResource::TextureView(&self.sky.view),
                },
                wgpu::BindGroupEntry {
                    binding: 13,
                    resource: wgpu::BindingResource::Sampler(&self.sky_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 14,
                    resource: wgpu::BindingResource::TextureView(&extra),
                },
                wgpu::BindGroupEntry {
                    binding: 16,
                    resource: lamps.as_entire_binding(),
                },
            ],
        })
    }

    /// For passes that only read the camera and the scene depth.
    fn make_scene_depth_group(&self, buffer: &wgpu::Buffer, targets: &Targets) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("scene depth"),
            layout: &self.scene_depth_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&targets.scene_depth),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::Sampler(&self.depth_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 11,
                    resource: wgpu::BindingResource::TextureView(&self.noise),
                },
            ],
        })
    }

    fn send_view(&self, view: &View, slot: &ViewSlot) {
        self.queue
            .write_buffer(&slot.buffer, 0, bytemuck::bytes_of(&view.globals));
        if let Some(lamps) = &view.lamps {
            self.queue
                .write_buffer(&slot.lamps, 0, bytemuck::bytes_of(&**lamps));
        }
    }

    fn make_view_slot(&self) -> ViewSlot {
        let bones = self.bones.create_view(&Default::default());
        let make = || {
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("globals"),
                size: size_of::<Globals>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("shadow globals"),
                layout: &self.shadow_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: buffer.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(&bones),
                    },
                    wgpu::BindGroupEntry {
                        binding: 11,
                        resource: wgpu::BindingResource::TextureView(&self.noise),
                    },
                ],
            });
            (buffer, group)
        };
        let (buffer, shadow) = make();
        let lamps = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lamps"),
            size: size_of::<LampsUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        ViewSlot {
            buffer,
            lamps,
            main: None,
            shadow,
            maps: (0..self.shadow_maps.each.len())
                .map(|_| {
                    let (buffer, group) = make();
                    (buffer, group, None)
                })
                .collect(),
        }
    }

    /// Draws the world `frames` times without showing it, and returns the
    /// average time per picture in milliseconds, with the graphics card's work.
    /// For measuring what something costs.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn time_frames(&mut self, world: &mut World, size: (u32, u32), frames: u32) -> f32 {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("timing"),
            size: extent(size),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let finish = |renderer: &mut Self, world: &mut World| {
            renderer.render(world, &view, size);
            let _ = renderer.device.poll(wgpu::PollType::wait_indefinitely());
        };
        // The first pictures build programs and send meshes, which is not
        // what a running game pays.
        for _ in 0..3 {
            finish(self, world);
        }
        let started = web_time::Instant::now();
        for _ in 0..frames.max(1) {
            finish(self, world);
        }
        started.elapsed().as_secs_f32() * 1000.0 / frames.max(1) as f32
    }

    /// Draws the world to an image. Only for renderers made with [`Self::headless`].
    #[cfg(not(target_arch = "wasm32"))]
    pub fn capture(&mut self, world: &mut World, width: u32, height: u32) -> Result<Image, String> {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("capture"),
            size: extent((width, height)),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        self.render(world, &view, (width, height));
        if self.mirrors_for.is_some() && !self.waiting {
            // A game has its surroundings after some pictures.
            self.draw_around(world, None, true);
            self.render_from(world, &view, (width, height), None);
        }
        self.read(&texture)
    }

    /// Copies a texture back from the graphics card. It needs `COPY_SRC` usage
    /// and four bytes per pixel.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read(&self, texture: &wgpu::Texture) -> Result<Image, String> {
        let (width, height) = (texture.width(), texture.height());
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("capture"),
            size: (row * height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            extent((width, height)),
        );
        self.queue.submit([encoder.finish()]);
        buffer.map_async(wgpu::MapMode::Read, .., |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| error.to_string())?;
        let data = buffer
            .get_mapped_range(..)
            .map_err(|error| error.to_string())?;
        let rgba = data
            .chunks(row as usize)
            .flat_map(|line| &line[..width as usize * 4])
            .copied()
            .collect();
        Ok(Image {
            width,
            height,
            rgba,
            nearest: false,
        })
    }
}

/// The quality in use. Worlds made without an app have none, and get the
/// usual one.
impl OwnInputs {
    /// Gives a variant its values.
    fn set(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        variant: usize,
        values: Vec<Vec4>,
    ) {
        if let Some(known) = self.variants.get_mut(variant) {
            if known.values != values {
                queue.write_buffer(&known.buffer, 0, bytemuck::cast_slice(&values));
                known.values = values;
            }
            return;
        }
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("values of a shader file"),
            contents: bytemuck::cast_slice(&values),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let mut entries = vec![
            wgpu::BindGroupEntry {
                binding: 0,
                resource: self.material.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(&self.sampler),
            },
            wgpu::BindGroupEntry {
                binding: 9,
                resource: buffer.as_entire_binding(),
            },
        ];
        let images = self.images.iter().zip([1, 3, 4, 5, 6, 7]);
        entries.extend(images.map(|(image, binding)| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(image),
        }));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("material with its own shader"),
            layout,
            entries: &entries,
        });
        self.variants.push(Variant {
            values,
            buffer,
            group,
        });
    }
}

/// How many pixels high a letter is on a display with so many pixels to a point. The size
/// of the window does not matter: a larger one shows more letters, not larger ones. Each
/// dot takes whole pixels, or it would be blurred.
fn letter_height(scale: f32) -> f32 {
    let dot = match scale >= LETTER_DENSE {
        true => scale * LETTER_NEAR,
        false => scale,
    };
    dot.round().max(1.0) * LETTER_PIXELS
}

/// Which shader file a material is drawn with, and gets that ready. What a
/// graphics card or a browser finds wrong with it goes to the console.
fn learn(
    pipelines: &mut Pipelines,
    device: &wgpu::Device,
    world: &World,
    material: &Material,
) -> Own {
    let shaders = world.resource::<Assets<Shader>>();
    let handle = material.shader.filter(|_| material.surface.takes_shader());
    let Some((handle, (shader, version))) =
        handle.and_then(|handle| Some((handle, shaders.versioned(handle.index)?)))
    else {
        return Own::None;
    };
    let own = pipelines.learn(device, (handle.index, version), shader);
    if own == Own::Broken {
        if let Some(problem) = pipelines.new_problem(version) {
            let name = shaders.name(handle).unwrap_or("a shader");
            log::error!("{name}: {problem}");
        }
    }
    own
}

/// Whether two materials only differ in what they give to a program.
fn same_besides_numbers(one: &Material, other: &Material) -> bool {
    one.color == other.color
        && one.color2 == other.color2
        && one.emissive == other.emissive
        && one.params == other.params
        && one.extra == other.extra
        && one.outline == other.outline
        && (one.uv, one.uv_slant) == (other.uv, other.uv_slant)
        && one.depth_offset == other.depth_offset
        && one.cuts == other.cuts
        && one.texture == other.texture
        && one.normal_texture == other.normal_texture
        && one.surface_texture == other.surface_texture
        && one.emissive_texture == other.emissive_texture
        && one.covers == other.covers
        && one.plain_shadow == other.plain_shadow
        && one.no_shadows == other.no_shadows
        && one.images == other.images
        && one.surface == other.surface
        && one.transparency == other.transparency
        && (one.unlit, one.on_top, one.adds) == (other.unlit, other.on_top, other.adds)
}

/// The images of a material and what they are for: color, normals, surface,
/// glow, and height or the two that a shader file names.
fn images_of(
    material: &Material,
    shader: Option<&Shader>,
) -> [(Option<Handle<Image>>, Purpose); 6] {
    let named = |at: usize| {
        let Some(image) = shader.and_then(|shader| shader.images.get(at)) else {
            return (None, Purpose::Data);
        };
        let purpose = match image.data {
            true => Purpose::Data,
            false => Purpose::Color,
        };
        (material.images.get(&image.name).copied(), purpose)
    };
    if let Some(whole) = shader.and_then(|shader| shader.whole.as_ref()) {
        let usual = [
            (material.texture, Purpose::Color),
            (material.normal_texture, Purpose::Normals),
            (material.surface_texture, Purpose::Data),
            (material.emissive_texture, Purpose::Color),
        ];
        return std::array::from_fn(|at| {
            match whole.images.iter().find(|(place, ..)| *place == at) {
                Some((_, name, data)) => {
                    let purpose = match data {
                        true => Purpose::Data,
                        false => Purpose::Color,
                    };
                    (material.images.get(name).copied(), purpose)
                }
                None => usual.get(at).copied().unwrap_or((None, Purpose::Data)),
            }
        });
    }
    // Ground and rock keep more in this image than directions.
    let normals = match material.surface {
        Surface::Lit | Surface::Toon => Purpose::Normals,
        _ => Purpose::Data,
    };
    [
        (material.texture, Purpose::Color),
        (material.normal_texture, normals),
        (material.surface_texture, Purpose::Data),
        (material.emissive_texture, Purpose::Color),
        match shader {
            Some(_) => named(0),
            None => (material.height_texture, Purpose::Data),
        },
        named(1),
    ]
}

fn quality_of(world: &World) -> Quality {
    world.get_resource::<Quality>().copied().unwrap_or_default()
}

/// What the scene asks for, cut down to what the quality allows.
fn allowed(world: &World) -> Environment {
    quality_of(world).limit(world.resource::<Environment>())
}

/// Whether this is one of the blocks that show a rock while it melts.
fn is_block(world: &World, entity: Entity) -> bool {
    let renderer = world
        .get::<Generated>(entity)
        .and(world.get::<MeshRenderer>(entity));
    renderer.is_some_and(|renderer| {
        let material = world.resource::<Assets<Material>>().get(renderer.material);
        material.is_some_and(|material| material.surface == Surface::Melt)
    })
}

/// The number of the thing that `entity` is a part of, as two bytes from 0 to
/// 1, and how much it blends into others.
fn object_of(world: &World, entity: Entity, has_bones: bool) -> Vec3 {
    let mut next = Some(entity);
    let (mut root, mut amount) = (entity, if has_bones { 0.0 } else { 1.0 });
    while let Some(above) = next {
        if let Some(blend) = world.get::<EdgeBlend>(above) {
            (root, amount) = (above, blend.amount.clamp(0.0, 1.0));
            break;
        }
        next = world.get::<ChildOf>(above).map(ChildOf::parent);
        // The blocks of a rock that melts are one thing, without seams.
        if let (true, Some(parent)) = (above == entity && is_block(world, entity), next) {
            root = parent;
        }
    }
    // Zero means nothing is there. Two things would need to be 65535 apart to
    // be taken for one.
    let number = root.index_u32() % 0xFFFF + 1;
    let byte = |value: u32| (value & 0xFF) as f32 / 255.0;
    Vec3::new(byte(number >> 8), byte(number), amount)
}

/// How much the largest of a matrix's three scales stretches things.
fn largest_scale(matrix: &Mat4) -> f32 {
    [matrix.x_axis, matrix.y_axis, matrix.z_axis]
        .map(|axis| axis.truncate().length())
        .into_iter()
        .fold(0.0, f32::max)
}

/// Adds the matrices of a character's bones. They replace its own place.
fn place_bones(
    world: &World,
    model: &mut Model,
    entities: &[Option<Entity>],
    bones: &mut Vec<Vec4>,
) {
    let mesh = world.resource::<Assets<Mesh>>().get(model.renderer.mesh);
    let Some(skin) = mesh.and_then(|mesh| mesh.skin.as_ref()) else {
        return;
    };
    let fits = bones.len() + skin.bones.len() * 3 <= (BONES_WIDTH * BONES_HEIGHT) as usize;
    if entities.len() != skin.bones.len() || !fits {
        return;
    }
    let own = model.matrix;
    model.bones = Some(bones.len() as u32);
    for (index, (bone, entity)) in skin.bones.iter().zip(entities).enumerate() {
        let place = entity.and_then(|entity| world.get::<GlobalTransform>(entity));
        let matrix = place.map_or(own, |place| place.0 * bone.bind);
        if index == 0 {
            model.matrix = matrix;
        }
        let rows = matrix.transpose();
        bones.extend([rows.x_axis, rows.y_axis, rows.z_axis]);
    }
}

fn make_bone_texture(device: &wgpu::Device, height: u32) -> wgpu::Texture {
    make_number_texture(device, "bones", (BONES_WIDTH, height))
}

fn make_number_texture(device: &wgpu::Device, label: &str, size: (u32, u32)) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: extent(size),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// `shader.wgsl` counts on this size.
const NOISE_SIZE: usize = 256;

/// "SplitMix64" by Sebastiano Vigna.
pub(super) fn noise_cell(x: usize, y: usize) -> u8 {
    let cell = (y % NOISE_SIZE) * NOISE_SIZE + x % NOISE_SIZE + 1;
    let mut state = (cell as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    state = (state ^ (state >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    state = (state ^ (state >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (state >> 56) as u8
}

/// Random numbers for the shaders, in whole cells. Each texel also has those of
/// the cells right of it and below, so a smooth noise takes one look at it.
/// Working them out in the shader takes some compilers minutes.
fn make_noise(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    const SIZE: usize = NOISE_SIZE;
    let random = noise_cell;
    let mut texels = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            texels.extend([
                random(x, y),
                random(x + 1, y),
                random(x, y + 1),
                random(x + 1, y + 1),
            ]);
        }
    }
    device
        .create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("noise"),
                size: extent((SIZE as u32, SIZE as u32)),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &texels,
        )
        .create_view(&Default::default())
}

/// The light from a part of a picture of the sky, between two heights from 0 at
/// the top to 1 at the bottom.
fn average(image: &Image, from: f32, to: f32) -> Vec3 {
    let row = |part: f32| (part * image.height as f32) as u32;
    let rows = row(from)..row(to).max(row(from) + 1).min(image.height);
    // A few thousand looks are enough.
    let (across, down) = ((image.width / 128).max(1), (image.height / 128).max(1));
    let (mut sum, mut count) = (Vec3::ZERO, 0.0);
    for y in rows.step_by(down as usize) {
        for x in (0..image.width).step_by(across as usize) {
            let at = (y * image.width + x) as usize * 4;
            let [r, g, b] = [0, 1, 2].map(|c| image.rgba[at + c] as f32 / 255.0);
            // As `sky_picture` in the shader does it.
            let light = srgb(r, g, b).truncate().to_array().map(|y| {
                let (a, b) = (2.51 - 2.43 * y, 0.03 - 0.59 * y);
                ((b * b + 0.56 * a * y).sqrt() - b) / (1.6 * a)
            });
            sum += Vec3::from(light).min(Vec3::splat(3.0));
            count += 1.0;
        }
    }
    sum / f32::max(count, 1.0)
}

fn extent((width, height): (u32, u32)) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

/// The way to the sun. Straight up without one.
fn to_sun(sun: Option<(DirectionalLight, Mat4)>) -> Vec3 {
    sun.map_or(Vec3::Y, |(_, transform)| {
        transform.z_axis.truncate().normalize_or(Vec3::Y)
    })
}

pub(super) fn make_target(
    device: &wgpu::Device,
    label: &str,
    size: (u32, u32),
    samples: u32,
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let mut usage = wgpu::TextureUsages::RENDER_ATTACHMENT;
    if samples == 1 {
        usage |= wgpu::TextureUsages::TEXTURE_BINDING;
        if !format.is_depth_stencil_format() {
            usage |= wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST;
        }
    }
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: extent(size),
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

fn make_vertex_buffer<T>(device: &wgpu::Device, count: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("changing vertices"),
        size: (count * size_of::<T>()) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// The window's drawable area.
pub struct WindowSurface {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

impl WindowSurface {
    /// `srgb` lets the graphics card convert linear colors when it can. Turn it
    /// off to mix the engine's picture with tools that write sRGB themselves.
    pub async fn open(
        window: Arc<winit::window::Window>,
        srgb: bool,
    ) -> Result<(Renderer, Self), String> {
        let size = window.inner_size();
        #[cfg(target_arch = "wasm32")]
        let backends = wgpu::Backends::all();
        #[cfg(not(target_arch = "wasm32"))]
        let backends = crate::starting::allowed();
        let instance = open_instance(backends).await;
        let surface = instance
            .create_surface(window)
            .map_err(|error| error.to_string())?;
        let adapter = find_adapter(&instance, Some(&surface)).await?;
        #[cfg(not(target_arch = "wasm32"))]
        crate::starting::note(&format!("graphics: {:?}", adapter.get_info()));
        let (device, queue) = open_device(&adapter).await?;
        #[cfg(not(target_arch = "wasm32"))]
        device.set_device_lost_callback(|reason, message| {
            // Closing the program ends it too.
            if reason != wgpu::DeviceLostReason::Destroyed {
                log::error!("the graphics card is gone: {message}");
                crate::starting::lost(&message);
            }
        });
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("this graphics card cannot draw to the window")?;
        let formats = surface.get_capabilities(&adapter).formats;
        if let Some(format) = formats.iter().find(|format| format.is_srgb() == srgb) {
            config.format = *format;
        }
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &config);
        let renderer = Renderer::new(&adapter, device, queue, config.format);
        Ok((renderer, Self { surface, config }))
    }

    /// Gets the next picture, lets `paint` fill it, and shows it. Skips the
    /// frame when the window cannot show anything.
    pub fn draw(
        &mut self,
        renderer: &mut Renderer,
        (width, height): (u32, u32),
        paint: impl FnOnce(&mut Renderer, &wgpu::TextureView),
    ) {
        if (self.config.width, self.config.height) != (width, height) {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&renderer.device, &self.config);
        }
        use wgpu::CurrentSurfaceTexture as Current;
        let (frame, stale) = match self.surface.get_current_texture() {
            Current::Success(frame) => (frame, false),
            Current::Suboptimal(frame) => (frame, true),
            Current::Outdated | Current::Lost => {
                self.surface.configure(&renderer.device, &self.config);
                return;
            }
            Current::Timeout | Current::Occluded => return,
            Current::Validation => {
                log::error!("the window surface is not valid");
                return;
            }
        };
        let view = frame.texture.create_view(&Default::default());
        paint(renderer, &view);
        if renderer.waiting {
            // The page keeps showing what it has.
            return;
        }
        renderer.queue.present(frame);
        #[cfg(not(target_arch = "wasm32"))]
        crate::starting::shown();
        if stale {
            self.surface.configure(&renderer.device, &self.config);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_go_by_the_display() {
        // Usual displays, dense ones, and phones.
        for (scale, height) in [
            (0.0, 8.0),
            (1.0, 8.0),
            (1.25, 8.0),
            (1.5, 16.0),
            (2.0, 16.0),
            (2.625, 16.0),
            (3.0, 16.0),
            (4.0, 24.0),
        ] {
            assert_eq!(letter_height(scale), height, "{scale}");
        }
    }

    #[test]
    fn the_line_around_a_box_has_no_gaps() {
        let points = outline_vertices(&Mesh::cuboid(Vec3::ONE).vertices);
        for point in &points {
            // The three sides that meet in a corner all move it to one place,
            // and each of them as far out as a flat side.
            let moved = Vec3::from(point.normal) * point.uv[0];
            let corner = Vec3::from(point.position).signum();
            assert!(moved.distance(corner) < 1e-3, "{corner} moves by {moved}");
        }
    }

    #[test]
    fn a_small_picture_between_two_others_does_not_harm_mirrors() {
        use crate::prelude::{srgb, App, Transform};
        let Ok(mut renderer) = pollster::block_on(Renderer::headless(false)) else {
            return;
        };
        let mut world = App::new().world;
        world.insert_resource(Quality {
            level: QualityLevel::Ultra,
            ..Default::default()
        });
        let mut environment = Environment {
            reflections: true,
            ..Default::default()
        };
        // Glow keeps true light, which needs another kind of picture.
        environment.look.bloom = 0.5;
        world.insert_resource(environment);
        let mesh = world
            .resource_mut::<Assets<Mesh>>()
            .add(Mesh::plane(20.0, 1));
        let metal = Material::lit(srgb(0.8, 0.8, 0.8)).metallic_roughness(1.0, 0.05);
        let material = world.resource_mut::<Assets<Material>>().add(metal);
        world.spawn((MeshRenderer { mesh, material }, Transform::default()));
        let place = Transform::from_xyz(0.0, 3.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y);
        world.spawn((Camera::perspective(), place));
        renderer.capture(&mut world, 64, 64).unwrap();
        assert!(renderer.light && renderer.mirrors_for.is_some());

        let target = make_target(&renderer.device, "small", (32, 32), 1, renderer.format);
        let eye = Eye {
            camera: Camera {
                sky: false,
                ..Camera::perspective()
            },
            transform: place.matrix(),
            lines: &[],
            surroundings: false,
            layers: Layers::FIRST,
        };
        renderer.render_eye(&mut world, &target, (32, 32), &eye);
        // Without the right programs, the graphics card stops the test here.
        renderer.draw_around(&mut world, None, true);
    }
}
