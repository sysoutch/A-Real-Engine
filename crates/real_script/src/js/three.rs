//! Shows what scripts make with `import * as THREE from "three"`.
//!
//! The classes with the names of three.js are our own, in the folder `three`.
//! They keep the scene in JavaScript, and `renderer.render` sends what changed
//! since the last picture. Here it becomes ordinary objects of the engine: flat
//! ones, because JavaScript already knows where each of them is in the world.

use std::collections::{BTreeMap, HashMap};

use real_engine::prelude::*;
use real_engine::render::{Bone, BoneWeights, Skin, Vertex};
use real_scene::{Loading, Prefabs, SceneEntity};

use super::glsl::Picture;
use crate::data::{map, Data};

mod ahead;
mod mirror;

/// The files that scripts can import without having them.
pub(super) const FILES: &[(&str, &str)] = &[
    ("engine:three/index.js", include_str!("three/index.js")),
    ("engine:three/math.js", include_str!("three/math.js")),
    ("engine:three/core.js", include_str!("three/core.js")),
    ("engine:three/shapes.js", include_str!("three/shapes.js")),
    (
        "engine:three/animation.js",
        include_str!("three/animation.js"),
    ),
    ("engine:three/render.js", include_str!("three/render.js")),
    ("engine:three/chunks.js", include_str!("three/chunks.js")),
    ("engine:three/copies.js", include_str!("three/copies.js")),
    (
        "engine:three/surroundings.js",
        include_str!("three/surroundings.js"),
    ),
    (
        "engine:three/programs.js",
        include_str!("three/programs.js"),
    ),
    ("engine:three/loaders.js", include_str!("three/loaders.js")),
    ("engine:three/addons.js", include_str!("three/addons.js")),
    ("engine:three/page.js", include_str!("three/page.js")),
    ("engine:three/canvas.js", include_str!("three/canvas.js")),
    ("engine:three/wires.js", include_str!("three/wires.js")),
    ("engine:three/sounds.js", include_str!("three/sounds.js")),
    ("engine:three/events.js", include_str!("three/events.js")),
    ("engine:three/workers.js", include_str!("three/workers.js")),
    ("engine:three/packets.js", include_str!("three/packets.js")),
    ("engine:three/worker.js", include_str!("three/worker.js")),
];

pub(super) fn is_built_in(file: &str) -> bool {
    text(file).is_some()
}

pub(super) fn text(file: &str) -> Option<&'static str> {
    let mut files = FILES.iter();
    files.find(|(name, _)| *name == file).map(|(_, text)| *text)
}

/// The built-in file that a script means, by what it imports.
pub(super) fn find(wanted: &str, user: &str) -> Option<&'static str> {
    let known = |name: &str| {
        let mut files = FILES.iter().map(|(file, _)| *file);
        files.find(|file| *file == name)
    };
    if is_built_in(user) {
        return known(&format!("engine:three/{}", wanted.strip_prefix("./")?));
    }
    // Pages often name the address of a copy on some server.
    let wanted = match wanted.split_once("://") {
        Some((_, address)) => &address[address.find("/three")? + 1..],
        None => wanted,
    };
    let (package, rest) = wanted.split_once('/').unwrap_or((wanted, ""));
    if package != "three" && !package.starts_with("three@") {
        return None;
    }
    let whole = ["", "webgpu"].contains(&rest)
        || rest.starts_with("build/three.module")
        || rest.starts_with("build/three.webgpu");
    match whole {
        true => known("engine:three/index.js"),
        false if rest.starts_with("addons/") || rest.starts_with("examples/jsm/") => {
            known("engine:three/addons.js")
        }
        false => None,
    }
}

/// Many numbers at once, which pass without being looked at one by one.
#[derive(Debug, Clone)]
pub(super) enum Numbers {
    Floats(Vec<f32>),
    Whole(Vec<u32>),
    Bytes(Vec<u8>),
}

impl Numbers {
    fn floats(&self) -> &[f32] {
        match self {
            Self::Floats(values) => values,
            _ => &[],
        }
    }

    fn whole(&self) -> &[u32] {
        match self {
            Self::Whole(values) => values,
            _ => &[],
        }
    }
}

// What `pour` can bring. Also in `three/render.js`.
const MESH: i32 = 0;
const IMAGE: i32 = 1;
const PLACES: i32 = 2;
const INSTANCES: i32 = 3;
const LINES: i32 = 4;
const POINTS: i32 = 5;
const BONES: i32 = 6;
const VISIBLE: i32 = 7;
const SHEET: i32 = 8;
const NUMBERS: i32 = 9;

/// What a mesh brings for each of its copies, among its lists.
const COPY_EXTRAS: usize = 9;
const COPY_COLORS: usize = 10;

const FLAT: u32 = 1;
const INSIDE_OUT: u32 = 2;
/// Its normals stay, because a shader of the page turns them.
const KEEPS_NORMALS: u32 = 4;

// What is known about an image that a shader of a page reads. The place of a
// usual one comes after them. Also in `three/programs.js`.
const FLIPPED: u32 = 1;
const IS_DATA: u32 = 2;
const USUAL: u32 = 4;
const SHARP: u32 = 8;
const FROM_SCREEN: u32 = 16;
const BEHIND: u32 = 32;
/// The page reads it by itself, and the engine looks for it at the same place.
const PLACED: u32 = 64;
const PLACE_BITS: u32 = 7;

/// Something that is shown.
struct Thing {
    /// Has no place of its own. Bones are found by name below it.
    holder: Entity,
    entity: Entity,
    renderer: Option<MeshRenderer>,
    /// Which drawings show it, one bit for each. The first is the screen.
    layers: u32,
    /// See [`DrawOrder`].
    order: i32,
    /// Later things lie on top of those that are as far away.
    turn: u32,
    bones: Vec<Entity>,
    /// Casts a shadow.
    shades: bool,
    /// Only its shadow is shown.
    unseen: bool,
    /// Its shader puts it anywhere, see [`AlwaysDrawn`].
    always: bool,
    /// Only its copies are shown, never the thing itself.
    instanced: bool,
    instances: Vec<Entity>,
    /// Where its copies are, seen from the thing itself.
    places: Vec<Mat4>,
    matrix: Mat4,
}

#[derive(Default)]
struct LineSet {
    points: Vec<Vec3>,
    colors: Vec<Vec4>,
    /// Multiplied with `colors`.
    color: Vec4,
}

struct PointSet {
    places: Vec<Vec3>,
    colors: Vec<Vec4>,
    size: f32,
    /// Smaller when they are farther away.
    shrinks: bool,
    mesh: Handle<Mesh>,
}

/// Everything that came from three.js.
#[derive(Resource, Default)]
pub(super) struct Shown {
    meshes: HashMap<u32, Handle<Mesh>>,
    images: HashMap<u32, Handle<Image>>,
    materials: HashMap<u32, Handle<Material>>,
    /// Shaders that pages write themselves.
    programs: HashMap<u32, Handle<Shader>>,
    // Assets are never removed, so what is not needed any more is used again.
    spare_meshes: Vec<Handle<Mesh>>,
    spare_images: Vec<Handle<Image>>,
    spare_materials: Vec<Handle<Material>>,
    spare_programs: Vec<Handle<Shader>>,
    things: HashMap<u32, Thing>,
    lines: HashMap<u32, LineSet>,
    points: HashMap<u32, PointSet>,
    camera: Option<Entity>,
    /// Cameras whose pictures are drawn on top of the first one's.
    overlays: HashMap<u32, Entity>,
    /// Cameras that draw into an image, by its number.
    pictures: HashMap<u32, Entity>,
    /// By the layer that they shine on.
    lights: HashMap<u32, Vec<Entity>>,
    /// Images that are shown as the sky, with their versions.
    skies: HashMap<u32, u64>,
    /// What the scene had before.
    before: Option<Environment>,
    /// What the page made of it: its ambient occlusion and its blended edges.
    edges: (f32, f32),
}

fn shown(world: &mut World) -> Mut<'_, Shown> {
    world.get_resource_or_init::<Shown>()
}

/// What pages use of one kind, by its number, and what can be used again.
type Kept<'a, T> = (&'a mut HashMap<u32, Handle<T>>, &'a mut Vec<Handle<T>>);

/// A handle for something new, or one that is not in use any more.
fn asset<T: Send + Sync + 'static>(
    world: &mut World,
    kept: fn(&mut Shown) -> Kept<'_, T>,
    id: u32,
    value: T,
) -> Handle<T> {
    let mut shown = shown(world);
    let (known, spare) = kept(&mut shown);
    let handle = known.get(&id).copied().or_else(|| spare.pop());
    let mut assets = world.resource_mut::<Assets<T>>();
    let handle = match handle {
        Some(handle) => {
            assets.set(handle, value);
            handle
        }
        None => assets.add(value),
    };
    kept(&mut self::shown(world)).0.insert(id, handle);
    handle
}

fn meshes(shown: &mut Shown) -> (&mut HashMap<u32, Handle<Mesh>>, &mut Vec<Handle<Mesh>>) {
    (&mut shown.meshes, &mut shown.spare_meshes)
}

fn images(shown: &mut Shown) -> (&mut HashMap<u32, Handle<Image>>, &mut Vec<Handle<Image>>) {
    (&mut shown.images, &mut shown.spare_images)
}

type Materials<'a> = (
    &'a mut HashMap<u32, Handle<Material>>,
    &'a mut Vec<Handle<Material>>,
);

fn materials(shown: &mut Shown) -> Materials<'_> {
    (&mut shown.materials, &mut shown.spare_materials)
}

type Programs<'a> = (
    &'a mut HashMap<u32, Handle<Shader>>,
    &'a mut Vec<Handle<Shader>>,
);

fn programs(shown: &mut Shown) -> Programs<'_> {
    (&mut shown.programs, &mut shown.spare_programs)
}

fn vectors(values: &[f32]) -> impl Iterator<Item = Vec3> + '_ {
    values
        .as_chunks::<3>()
        .0
        .iter()
        .copied()
        .map(Vec3::from_array)
}

fn matrices(values: &[f32]) -> impl Iterator<Item = Mat4> + '_ {
    values.as_chunks::<16>().0.iter().map(Mat4::from_cols_array)
}

pub(super) fn pour(world: &mut World, op: i32, lists: &[Numbers]) -> Result<Data, String> {
    let list = |index: usize| {
        lists
            .get(index)
            .unwrap_or(&Numbers::Bytes(Vec::new()))
            .clone()
    };
    let head = list(0);
    let head = head.whole();
    let id = *head.first().ok_or("nothing was sent")?;
    match op {
        MESH => {
            let mut mesh = mesh_from(head.get(1).copied().unwrap_or(0), &lists[1..]);
            if let Some(&copies) = head.get(2) {
                let floats = |at: usize| lists.get(at + 1).map_or(&[][..], Numbers::floats);
                copy_mesh(&mut mesh, copies, floats(COPY_EXTRAS), floats(COPY_COLORS));
            }
            asset(world, meshes, id, mesh);
        }
        IMAGE => {
            let &[_, width, height, nearest] = head else {
                return Err("an image needs a size".into());
            };
            let Some(Numbers::Bytes(rgba)) = lists.get(1) else {
                return Err("an image needs pixels".into());
            };
            if rgba.len() as u64 != u64::from(width) * u64::from(height) * 4 {
                return Err(format!(
                    "{width} x {height} pixels need four bytes each, but there are {}",
                    rgba.len()
                ));
            }
            let rgba = rgba.clone();
            set_image(world, id, (width, height, rgba), nearest != 0);
        }
        // What a canvas shows, which is here already.
        SHEET => {
            let &[_, canvas, nearest] = head else {
                return Err("an image needs a canvas".into());
            };
            if let Some(picture) = super::canvas::picture(canvas) {
                set_image(world, id, picture, nearest != 0);
            }
        }
        PLACES => {
            let places = list(1);
            for (id, matrix) in head.iter().zip(matrices(places.floats())) {
                place(world, *id, matrix);
            }
        }
        INSTANCES => {
            let (places, colors) = (list(1), list(2));
            instances(world, id, places.floats(), colors.floats());
        }
        LINES => {
            let (points, colors) = (list(1), list(2));
            let color = |c: Vec3| c.extend(1.0);
            let mut shown = shown(world);
            let lines = shown.lines.entry(id).or_default();
            lines.points = vectors(points.floats()).collect();
            lines.colors = vectors(colors.floats()).map(color).collect();
        }
        POINTS => {
            let (points, colors) = (list(1), list(2));
            let mut shown = shown(world);
            if let Some(set) = shown.points.get_mut(&id) {
                set.places = vectors(points.floats()).collect();
                set.colors = vectors(colors.floats()).map(|c| c.extend(1.0)).collect();
            }
        }
        BONES => {
            let places = list(1);
            let bones = shown(world)
                .things
                .get(&id)
                .map(|thing| thing.bones.clone());
            for (bone, matrix) in bones.into_iter().flatten().zip(matrices(places.floats())) {
                if let Some(mut fixed) = world.get_mut::<FixedMatrix>(bone) {
                    fixed.0 = matrix;
                }
            }
        }
        NUMBERS => {
            let numbers = list(1);
            let handle = shown(world).materials.get(&id).copied();
            let mut all = world.resource_mut::<Assets<Material>>();
            if let Some(material) = handle.and_then(|handle| all.get_mut(handle)) {
                material.numbers.clear();
                let slots = numbers
                    .floats()
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .copied()
                    .map(Vec4::from_array);
                material.numbers.extend(slots);
            }
        }
        VISIBLE => {
            let flags = list(1);
            for (id, visible) in head.iter().zip(flags.whole()) {
                show(world, *id, *visible);
            }
        }
        _ => return Err("unknown kind of numbers".into()),
    }
    Ok(Data::Nil)
}

/// Positions, normals, places on images, colors, triangles, for characters the
/// bones of every vertex, how much each one counts, and where they begin, and
/// last what a shader of the page reads besides.
fn mesh_from(flags: u32, lists: &[Numbers]) -> Mesh {
    let floats = |index: usize| lists.get(index).map_or(&[][..], Numbers::floats);
    let whole = |index: usize| lists.get(index).map_or(&[][..], Numbers::whole);
    let positions = floats(0);
    let part = |list: &[f32], at: usize, or: f32| list.get(at).copied().unwrap_or(or);
    let colors = floats(3);
    let shade = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    let count = positions.len() / 3;
    let vertices = (0..count).map(|at| {
        let color = |c: usize| shade(part(colors, at * 4 + c, 1.0));
        Vertex {
            position: [0, 1, 2].map(|c| positions[at * 3 + c]),
            normal: [0, 1, 2].map(|c| part(floats(1), at * 3 + c, 0.0)),
            uv: [0, 1].map(|c| part(floats(2), at * 2 + c, 0.0)),
            color: [color(0), color(1), color(2), color(3)],
        }
    });
    let mut mesh = Mesh {
        vertices: vertices.collect(),
        // Whatever points at nothing would stop the graphics card.
        indices: whole(4)
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|corners| corners.iter().all(|corner| (*corner as usize) < count))
            .flatten()
            .copied()
            .collect(),
        ..Mesh::default()
    };
    if floats(1).is_empty() {
        smooth_normals(&mut mesh);
    }
    let binds = floats(7);
    if !binds.is_empty() {
        let weights = whole(5)
            .as_chunks::<4>()
            .0
            .iter()
            .zip(floats(6).as_chunks::<4>().0);
        let weights = weights.map(|(bones, weights)| BoneWeights {
            bones: [0, 1, 2, 3].map(|at| bones[at] as u16),
            weights: [0, 1, 2, 3].map(|at| (weights[at].clamp(0.0, 1.0) * 65535.0) as u16),
        });
        let mut weights: Vec<_> = weights.collect();
        let first = BoneWeights {
            bones: [0; 4],
            weights: [u16::MAX, 0, 0, 0],
        };
        weights.resize(count, first);
        let bones = matrices(binds).enumerate().map(|(at, bind)| Bone {
            name: bone_name(at),
            bind,
        });
        mesh.skin = Some(Skin {
            weights,
            bones: bones.collect(),
        });
    }
    let each = match count {
        0 => 0,
        _ => floats(8).len() / 4 / count,
    };
    let extras = floats(8).as_chunks::<4>().0;
    mesh.extras = extras[..each * count].to_vec();
    if flags & INSIDE_OUT != 0 {
        mesh.indices
            .as_chunks_mut::<3>()
            .0
            .iter_mut()
            .for_each(|c| c.swap(1, 2));
    }
    if flags & INSIDE_OUT != 0 && flags & KEEPS_NORMALS == 0 {
        for vertex in &mut mesh.vertices {
            vertex.normal = vertex.normal.map(|part| -part);
        }
    }
    match flags & FLAT != 0 && mesh.skin.is_none() {
        true => mesh.faceted(),
        false => mesh,
    }
}

/// Puts so many copies of a mesh next to each other in the list of its corners.
/// They only differ in what a shader reads for each of them, and in color.
fn copy_mesh(mesh: &mut Mesh, copies: u32, extras: &[f32], colors: &[f32]) {
    let copies = copies as usize;
    let count = mesh.vertices.len();
    let corners = std::mem::take(&mut mesh.indices);
    let shift = |copy: usize| corners.iter().map(move |at| at + (copy * count) as u32);
    mesh.indices = (0..copies).flat_map(shift).collect();
    mesh.vertices = mesh.vertices.repeat(copies);
    for (copy, color) in colors.as_chunks::<4>().0.iter().take(copies).enumerate() {
        let color = [0, 1, 2, 3].map(|c| (color[c].clamp(0.0, 1.0) * 255.0).round() as u8);
        for vertex in &mut mesh.vertices[copy * count..(copy + 1) * count] {
            vertex.color = color;
        }
    }
    if copies == 0 || count == 0 {
        mesh.extras.clear();
        return;
    }
    // Each number is given either for the corners or for the copies, and is
    // zero in the other list.
    let (each, own) = (mesh.extras.len() / count, extras.as_chunks::<4>().0);
    let usual = std::mem::take(&mut mesh.extras);
    mesh.extras = (0..copies * count * each)
        .map(|at| {
            let (corner, part) = (at / each, at % each);
            let (copy, corner) = (corner / count, corner % count);
            let (a, b) = (usual[corner * each + part], own.get(copy * each + part));
            std::array::from_fn(|k| a[k] + b.map_or(0.0, |b| b[k]))
        })
        .collect();
}

fn smooth_normals(mesh: &mut Mesh) {
    let mut normals = vec![Vec3::ZERO; mesh.vertices.len()];
    for corners in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = [0, 1, 2].map(|at| corners[at] as usize);
        let at = |index: usize| Vec3::from(mesh.vertices[index].position);
        let normal = (at(b) - at(a)).cross(at(c) - at(a));
        for corner in [a, b, c] {
            normals[corner] += normal;
        }
    }
    for (vertex, normal) in mesh.vertices.iter_mut().zip(normals) {
        vertex.normal = normal.normalize_or(Vec3::Y).into();
    }
}

fn set_image(
    world: &mut World,
    id: u32,
    (width, height, rgba): (u32, u32, Vec<u8>),
    nearest: bool,
) {
    let image = Image {
        width,
        height,
        rgba,
        nearest,
    };
    asset(world, images, id, image);
    // What a script draws shows exactly as it was drawn.
    if let Some(&handle) = shown(world).images.get(&id) {
        world
            .get_resource_or_insert_with(ImageCompression::default)
            .keep_exact(handle, true);
    }
}

fn bone_name(index: usize) -> String {
    format!("bone {index}")
}

fn place(world: &mut World, id: u32, matrix: Mat4) {
    let mut shown = shown(world);
    let Some(thing) = shown.things.get_mut(&id) else {
        return;
    };
    thing.matrix = matrix;
    let mut all = vec![(thing.entity, matrix)];
    let copies = thing.instances.iter().zip(&thing.places);
    all.extend(copies.map(|(copy, place)| (*copy, matrix * *place)));
    for (entity, matrix) in all {
        if let Some(mut fixed) = world.get_mut::<FixedMatrix>(entity) {
            fixed.0 = matrix;
        }
    }
}

fn instances(world: &mut World, id: u32, places: &[f32], colors: &[f32]) {
    let Some((
        holder,
        (renderer, shades, unseen, always, layers, order, turn),
        whole,
        mut entities,
    )) = shown(world).things.get_mut(&id).map(|thing| {
        let renderer = thing.renderer.filter(|_| thing.layers != 0);
        thing.places = matrices(places).collect();
        let entities = std::mem::take(&mut thing.instances);
        (
            thing.holder,
            (
                renderer,
                thing.shades,
                thing.unseen,
                thing.always,
                Layers(thing.layers),
                thing.order,
                thing.turn,
            ),
            thing.matrix,
            entities,
        )
    })
    else {
        return;
    };
    let count = places.len() / 16;
    for entity in entities.drain(count.min(entities.len())..) {
        world.despawn(entity);
    }
    for (at, matrix) in matrices(places).enumerate() {
        let matrix = whole * matrix;
        let tint = colors.get(at * 3..at * 3 + 3);
        let tint = Tint(tint.map_or(Vec4::ONE, |c| Vec3::from_slice(c).extend(1.0)));
        match entities.get(at) {
            Some(&entity) => {
                if let Ok(mut entity) = world.get_entity_mut(entity) {
                    entity.insert((FixedMatrix(matrix), tint));
                }
            }
            None => {
                let part = (
                    Generated,
                    AllTriangles,
                    FullShadow,
                    FixedMatrix(matrix),
                    tint,
                    DrawTurn(turn),
                );
                let mut made = world.spawn((part, ChildOf(holder)));
                if let Some(renderer) = renderer {
                    made.insert(renderer);
                }
                if !shades {
                    made.insert(NoShadow);
                }
                if unseen {
                    made.insert(OnlyShadow);
                }
                if always {
                    made.insert(AlwaysDrawn);
                }
                if layers != Layers::default() {
                    made.insert(layers);
                }
                if order != 0 {
                    made.insert(DrawOrder(order));
                }
                entities.push(made.id());
            }
        }
    }
    if let Some(thing) = shown(world).things.get_mut(&id) {
        thing.instances = entities;
    }
}

/// Reads the fields that JavaScript sent.
struct Fields<'a>(&'a BTreeMap<String, Data>);

impl Fields<'_> {
    fn number(&self, name: &str, or: f32) -> f32 {
        match self.0.get(name) {
            Some(Data::Number(value)) if value.is_finite() => *value as f32,
            _ => or,
        }
    }

    fn id(&self, name: &str) -> Option<u32> {
        match self.0.get(name) {
            Some(Data::Number(value)) => Some(*value as u32),
            _ => None,
        }
    }

    fn flag(&self, name: &str) -> bool {
        matches!(self.0.get(name), Some(Data::Bool(true)))
    }

    fn text(&self, name: &str) -> &str {
        match self.0.get(name) {
            Some(Data::Text(text)) => text,
            _ => "",
        }
    }

    fn vector(&self, name: &str) -> Vec3 {
        match self.0.get(name) {
            Some(Data::Vector(value)) if value.is_finite() => *value,
            _ => Vec3::ZERO,
        }
    }

    fn has(&self, name: &str) -> bool {
        !matches!(self.0.get(name), None | Some(Data::Nil))
    }

    fn numbers(&self, name: &str) -> Vec<f32> {
        let Some(Data::List(values)) = self.0.get(name) else {
            return Vec::new();
        };
        let number = |value: &Data| match value {
            Data::Number(value) => *value as f32,
            _ => 0.0,
        };
        values.iter().map(number).collect()
    }

    fn texts(&self, name: &str) -> Vec<String> {
        let Some(Data::List(values)) = self.0.get(name) else {
            return Vec::new();
        };
        let texts = values.iter().filter_map(|value| match value {
            Data::Text(text) => Some(text.to_string()),
            _ => None,
        });
        texts.collect()
    }

    fn matrix(&self, name: &str) -> Mat4 {
        matrices(&self.numbers(name))
            .next()
            .unwrap_or(Mat4::IDENTITY)
    }
}

pub(super) fn command(world: &mut World, data: &[Data]) -> Result<Data, String> {
    let [Data::Text(name), values @ ..] = data else {
        return Err("this needs a name".into());
    };
    shown(world);
    let nothing = BTreeMap::new();
    let fields = match values.first() {
        Some(Data::Map(fields)) => Fields(fields),
        _ => Fields(&nothing),
    };
    let ids = || {
        values.iter().filter_map(|value| match value {
            Data::Number(id) => Some(*id as u32),
            _ => None,
        })
    };
    match name.as_str() {
        "window" => return Ok(window(world)),
        "input" => return Ok(input(world)),
        "script" => {
            let text = |index: usize| match values.get(index) {
                Some(Data::Text(text)) => text.as_str(),
                _ => "",
            };
            return super::worker_script(world, text(0), text(1));
        }
        "lock" => {
            let on = matches!(values.first(), Some(Data::Bool(true)));
            world.resource_mut::<WindowState>().cursor_locked = on;
        }
        "fullscreen" => {
            let on = matches!(values.first(), Some(Data::Bool(true)));
            world.resource_mut::<WindowState>().fullscreen = on;
        }
        "thing" => make_thing(world, &fields)?,
        "material" => {
            let mut material = material(world, &fields);
            let id = fields.id("id").unwrap_or(0);
            let known = shown(world).materials.get(&id).copied();
            let all = world.resource::<Assets<Material>>();
            // Its numbers are only sent when they change.
            let before = known.and_then(|known| all.get(known));
            if let (Some(before), Some(_)) = (before, material.shader) {
                material.numbers = before.numbers.clone();
            }
            asset(world, materials, fields.id("id").unwrap_or(0), material);
        }
        "tint" => tint(world, values),
        "program" => return Ok(program(world, &fields)),
        "program_ahead" => return Ok(ahead::begin(world, &fields).into()),
        "scene" => scene(world, &fields),
        "over" => over(world, &fields),
        "target" => target(world, &fields)?,
        "picture" => draw_picture(world, &fields),
        "copy" => copy_screen(world, &fields),
        "pictures" => return Ok(waiting(world)),
        "cube" => return cube(world, &fields),
        "mirror" => return mirror::mirror(world, &fields),
        "free" => ids().for_each(|layer| free(world, layer)),
        "lights" => {
            if let Some(Data::Number(layer)) = values.first() {
                lights(world, *layer as u32, &values[1..]);
            }
        }
        "image" => return Ok(image(world, &fields)),
        "surface" => return surface(world, &fields),
        "masked" => return masked(world, &fields),
        "model" => return model(world, fields.text("file")),
        "forget things" => ids().for_each(|id| forget(world, id)),
        "forget meshes" => ids().for_each(|id| {
            let mut shown = shown(world);
            if let Some(handle) = shown.meshes.remove(&id) {
                shown.spare_meshes.push(handle);
                let mut meshes = world.resource_mut::<Assets<Mesh>>();
                meshes.set(handle, Mesh::default());
            }
        }),
        "forget images" => ids().for_each(|id| {
            let mut shown = shown(world);
            shown.skies.remove(&id);
            let camera = shown.pictures.remove(&id);
            if let Some(camera) = camera {
                world.despawn(camera);
            }
            let mut shown = self::shown(world);
            if let Some(handle) = shown.images.remove(&id) {
                // Images with a name belong to the project.
                if world.resource::<Assets<Image>>().name(handle).is_none() {
                    self::shown(world).spare_images.push(handle);
                    let mut images = world.resource_mut::<Assets<Image>>();
                    images.set(handle, Image::empty(false));
                }
            }
        }),
        "forget materials" => ids().for_each(|id| {
            let mut shown = shown(world);
            if let Some(handle) = shown.materials.remove(&id) {
                shown.spare_materials.push(handle);
            }
        }),
        "leave" => leave(world),
        _ => return Err(format!("there is no command `{name}`")),
    }
    Ok(Data::Nil)
}

/// How much can be done at once. Pages choose their quality by it.
fn cores() -> usize {
    use std::sync::OnceLock;
    static CORES: OnceLock<usize> = OnceLock::new();
    // Browsers do not say it here. Most devices have at least this many.
    const USUAL: usize = 8;
    *CORES.get_or_init(|| std::thread::available_parallelism().map_or(USUAL, |all| all.get()))
}

fn window(world: &World) -> Data {
    let window = world.resource::<WindowState>();
    let scale = window.scale_factor.max(0.1);
    map([
        ("width", (window.width as f32 / scale).round().into()),
        ("height", (window.height as f32 / scale).round().into()),
        ("scale", scale.into()),
        ("locked", window.cursor_held.into()),
        ("full", window.fullscreen.into()),
        ("touch", world.resource::<Input>().touch_device.into()),
        ("time", world.resource::<Time>().elapsed.into()),
        ("cores", (cores() as f32).into()),
    ])
}

/// What the player did in this frame. Places are in the pixels of pages.
fn input(world: &World) -> Data {
    let input = world.resource::<Input>();
    let scale = world.resource::<WindowState>().scale_factor.max(0.1);
    let keys = |keys: &mut dyn Iterator<Item = KeyCode>| {
        Data::List(keys.map(|key| format!("{key:?}").into()).collect())
    };
    let buttons = |test: &dyn Fn(MouseButton) -> bool| {
        let all = [MouseButton::Left, MouseButton::Middle, MouseButton::Right];
        let all = all.into_iter().enumerate().filter(|(_, one)| test(*one));
        Data::List(all.map(|(at, _)| Data::Number(at as f64)).collect())
    };
    let flat = |v: Vec2| Data::Vector((v / scale).extend(0.0));
    let fingers = input.fingers().iter().filter(|finger| !finger.taken);
    let fingers = fingers.map(|finger| {
        map([
            ("id", Data::Number((finger.id % (1 << 31)) as f64)),
            ("at", flat(finger.at)),
            ("moved", flat(finger.moved)),
            ("began", finger.began.into()),
            ("lifted", finger.lifted.into()),
        ])
    });
    map([
        ("down", keys(&mut input.keys_pressed())),
        ("up", keys(&mut input.keys_released())),
        ("pressed", buttons(&|one| input.mouse_pressed(one))),
        ("released", buttons(&|one| input.mouse_released(one))),
        ("held", buttons(&|one| input.mouse(one))),
        ("cursor", flat(input.cursor)),
        ("moved", flat(input.mouse_delta)),
        ("scroll", Data::Vector(input.scroll.extend(0.0))),
        ("shift", input.shift().into()),
        ("fingers", Data::List(fingers.collect())),
        ("touch", input.touch.into()),
    ])
}

fn make_thing(world: &mut World, fields: &Fields) -> Result<(), String> {
    let id = fields.id("id").ok_or("this needs an id")?;
    let color = fields.vector("color").extend(fields.number("opacity", 1.0));
    match fields.text("kind") {
        "lines" => shown(world).lines.entry(id).or_default().color = color,
        "points" => {
            let size = fields.number("size", 1.0);
            let shrinks = fields.flag("shrinks");
            let known = shown(world).points.get_mut(&id).map(|set| {
                (set.size, set.shrinks) = (size, shrinks);
            });
            if known.is_none() {
                let spare = shown(world).spare_meshes.pop();
                let mut meshes = world.resource_mut::<Assets<Mesh>>();
                let mesh = spare.unwrap_or_else(|| meshes.add(Mesh::default()));
                let set = PointSet {
                    places: Vec::new(),
                    colors: Vec::new(),
                    size,
                    shrinks,
                    mesh,
                };
                shown(world).points.insert(id, set);
            }
        }
        _ => {}
    }
    let known = shown(world);
    let material = fields
        .id("material")
        .and_then(|id| known.materials.get(&id));
    let mesh = match known.points.get(&id) {
        Some(set) => Some(set.mesh),
        None => {
            let mesh = fields.id("mesh");
            mesh.and_then(|id| known.meshes.get(&id)).copied()
        }
    };
    let renderer = match (mesh, material.copied()) {
        (Some(mesh), Some(material)) => Some(MeshRenderer { mesh, material }),
        _ => None,
    };
    let bones = fields.id("bones").unwrap_or(0) as usize;
    let instanced = fields.flag("instanced");
    let order = fields.number("order", 0.0) as i32;
    let turn = fields.id("turn").unwrap_or(0);
    let mut layers = Layers::FIRST;
    if let Some(thing) = shown(world).things.get_mut(&id) {
        thing.renderer = renderer;
        thing.shades = fields.flag("shades");
        thing.unseen = fields.flag("unseen");
        thing.always = fields.flag("always");
        (thing.order, thing.turn) = (order, turn);
        layers = thing.layers;
        let same = thing.bones.len() == bones;
        apply_renderer(world, id);
        if same {
            return Ok(());
        }
        forget(world, id);
    }
    let holder = world.spawn((Generated, Transform::default())).id();
    let matrix = fields.matrix("matrix");
    // Pages have simpler versions of their own, if any.
    let part = (
        Generated,
        AllTriangles,
        // As in three.js, where glass shades like everything else.
        FullShadow,
        FixedMatrix(matrix),
        ChildOf(holder),
    );
    let entity = world.spawn(part).id();
    let bone = |at| {
        let name = Name::new(bone_name(at));
        let part = (
            Generated,
            name,
            FixedMatrix(Mat4::IDENTITY),
            ChildOf(holder),
        );
        world.spawn(part).id()
    };
    let bones = (0..bones).map(bone).collect();
    let thing = Thing {
        holder,
        entity,
        renderer,
        layers,
        order,
        turn,
        shades: fields.flag("shades"),
        unseen: fields.flag("unseen"),
        always: fields.flag("always"),
        bones,
        instanced,
        instances: Vec::new(),
        places: Vec::new(),
        matrix,
    };
    shown(world).things.insert(id, thing);
    apply_renderer(world, id);
    Ok(())
}

fn apply_renderer(world: &mut World, id: u32) {
    let shown = shown(world);
    let Some(thing) = shown.things.get(&id) else {
        return;
    };
    let renderer = thing.renderer.filter(|_| thing.layers != 0);
    let (shades, layers) = (thing.shades, Layers(thing.layers));
    let (order, turn) = (thing.order, thing.turn);
    let (unseen, always) = (thing.unseen, thing.always);
    let mut entities = thing.instances.clone();
    if !thing.instanced {
        entities.push(thing.entity);
    }
    for entity in entities {
        let Ok(mut entity) = world.get_entity_mut(entity) else {
            continue;
        };
        match renderer {
            Some(renderer) => entity.insert(renderer),
            None => entity.remove::<MeshRenderer>(),
        };
        match shades {
            true => entity.remove::<NoShadow>(),
            false => entity.insert(NoShadow),
        };
        match unseen {
            true => entity.insert(OnlyShadow),
            false => entity.remove::<OnlyShadow>(),
        };
        match always {
            true => entity.insert(AlwaysDrawn),
            false => entity.remove::<AlwaysDrawn>(),
        };
        match layers == Layers::default() {
            true => entity.remove::<Layers>(),
            false => entity.insert(layers),
        };
        match order {
            0 => entity.remove::<DrawOrder>(),
            _ => entity.insert(DrawOrder(order)),
        };
        entity.insert(DrawTurn(turn));
    }
}

/// Says which drawings show a thing.
fn show(world: &mut World, id: u32, layers: u32) {
    if let Some(thing) = shown(world).things.get_mut(&id) {
        thing.layers = layers;
        apply_renderer(world, id);
    }
}

fn forget(world: &mut World, id: u32) {
    let mut shown = shown(world);
    shown.lines.remove(&id);
    if let Some(set) = shown.points.remove(&id) {
        shown.spare_meshes.push(set.mesh);
    }
    if let Some(thing) = shown.things.remove(&id) {
        // Everything else of it is below its holder.
        if let Ok(holder) = world.get_entity_mut(thing.holder) {
            holder.despawn();
        }
    }
}

fn material(world: &mut World, fields: &Fields) -> Material {
    let known = shown(world);
    let image = |name: &str| known.images.get(&fields.id(name)?).copied();
    let opacity = fields.number("opacity", 1.0);
    let color = fields.vector("color").extend(opacity);
    let mut made = match fields.text("kind") {
        "toon" => Material::toon(color),
        _ => Material::lit(color)
            .metallic_roughness(fields.number("metal", 0.0), fields.number("rough", 1.0)),
    };
    if fields.text("kind") == "toon" {
        // Two steps, and nothing besides the color.
        made.outline = Vec4::ZERO;
        (made.params.z, made.params.w) = (0.0, 0.0);
        made.color2 = Vec4::new(0.42, 0.42, 0.42, 0.0);
    }
    made.unlit = fields.text("kind") == "plain";
    made.tone_mapped = fields.flag("toned");
    made.emissive = fields.vector("glow");
    made.texture = image("map");
    if fields.text("kind") != "toon" {
        made.normal_texture = image("bumps");
        made.surface_texture = image("surface");
        made.emissive_texture = image("glow_map");
        if let Ok(scale) = <[f32; 2]>::try_from(fields.numbers("bump_scale")) {
            made.bump_scale = scale.into();
        }
    }
    made.double_sided = fields.flag("both_sides");
    let holes = fields.number("holes", 0.0);
    if holes > 0.0 {
        made.transparency = Transparency::Cutout(holes);
    } else if fields.flag("blend") {
        made.transparency = Transparency::Blend;
    }
    let uv = fields.numbers("uv");
    if let Ok([x, y, across, down, slant_x, slant_y]) = <[f32; 6]>::try_from(uv) {
        made.uv = Vec4::new(x, y, across, down);
        made.uv_slant = Vec2::new(slant_x, slant_y);
    }
    let shader = fields.id("program");
    made.shader = shader.and_then(|id| known.programs.get(&id)).copied();
    made.no_shadows = fields.flag("no_shadows");
    made.covers = fields.flag("covers");
    made.plain_shadow = fields.flag("plain_shadow");
    made.adds = fields.flag("adds");
    made.no_fog = fields.flag("no_fog");
    let ids = fields.numbers("picture_ids").into_iter();
    let named = fields.texts("picture_names").into_iter().zip(ids);
    let named = named.filter_map(|(name, id)| Some((name, *known.images.get(&(id as u32))?)));
    made.images = named.collect();
    made.on_top = fields.flag("on_top");
    made.cuts = planes(&fields.numbers("cuts"));
    if let [slope, steps] = fields.numbers("offset")[..] {
        made.depth_offset = Vec2::new(slope, steps);
    }
    made.stencil = stencil(&fields.numbers("stencil"));
    made
}

/// The numbers that three.js has for tests and changes are those of WebGL.
fn stencil(numbers: &[f32]) -> Option<Stencil> {
    let numbers = <[f32; 7]>::try_from(numbers).ok()?;
    let [test, reference, read, write, failed, hidden, shown] = numbers.map(|one| one as u32);
    let change = |number: u32| match number {
        0 => StencilChange::Zero,
        5386 => StencilChange::Invert,
        7681 => StencilChange::Replace,
        7682 => StencilChange::Increment,
        7683 => StencilChange::Decrement,
        34055 => StencilChange::IncrementWrap,
        34056 => StencilChange::DecrementWrap,
        _ => StencilChange::Keep,
    };
    Some(Stencil {
        test: match test {
            512 => StencilTest::Never,
            513 => StencilTest::Less,
            514 => StencilTest::Equal,
            515 => StencilTest::LessEqual,
            516 => StencilTest::Greater,
            517 => StencilTest::NotEqual,
            518 => StencilTest::GreaterEqual,
            _ => StencilTest::Always,
        },
        reference: reference as u8,
        read: read as u8,
        write: write as u8,
        failed: change(failed),
        hidden: change(hidden),
        shown: change(shown),
    })
}

/// Another color and opacity for a material that stays what it is otherwise.
fn tint(world: &mut World, values: &[Data]) {
    let numbers = values.iter().map(|value| match value {
        Data::Number(number) if number.is_finite() => *number,
        _ => 0.0,
    });
    let Ok([id, color @ ..]) = <[f64; 5]>::try_from(numbers.collect::<Vec<_>>()) else {
        return;
    };
    let Some(handle) = shown(world).materials.get(&(id as u32)).copied() else {
        return;
    };
    let mut all = world.resource_mut::<Assets<Material>>();
    if let Some(material) = all.get_mut(handle) {
        material.color = Vec4::from_array(color.map(|part| part as f32));
    }
}

/// What a shader is made from.
fn source(world: &World, fields: &Fields) -> ahead::Source {
    let names = fields.texts("pictures");
    let ways = fields.numbers("ways");
    let pictures = names.into_iter().zip(ways).map(|(name, ways)| {
        let ways = ways as u32;
        let has = |way: u32| ways & way != 0;
        Picture {
            name,
            // The usual ones say which one they are.
            at: has(USUAL | PLACED).then_some((ways >> PLACE_BITS) as usize),
            flipped: has(FLIPPED),
            data: has(IS_DATA),
            usual: has(USUAL),
            sharp: has(SHARP),
            from_screen: has(FROM_SCREEN),
            behind: has(BEHIND),
        }
    });
    ahead::Source {
        corners: fields.text("vertex").into(),
        pixels: fields.text("fragment").into(),
        pictures: pictures.collect(),
        copies: fields.flag("copies"),
        known: world.get_resource().cloned().unwrap_or_default(),
    }
}

/// Gets a shader of the page ready. Gives what its materials and shapes have to
/// bring, or what is wrong with it.
fn program(world: &mut World, fields: &Fields) -> Data {
    let (made, shader) = match ahead::take(world, fields) {
        Ok(made) => made,
        Err(problem) => return map([("problem", problem.into())]),
    };
    asset(world, programs, fields.id("id").unwrap_or(0), shader);
    let number = |value: usize| Data::Number(value as f64);
    let values = made.values.into_iter().map(|value| {
        map([
            ("name", value.name.into()),
            ("kind", value.kind.into()),
            ("count", number(value.count.unwrap_or(1))),
            ("slot", number(value.slot)),
        ])
    });
    let extras = made.extras.into_iter().map(|(name, at, size)| {
        map([
            ("name", name.into()),
            ("at", number(at)),
            ("size", number(size)),
        ])
    });
    map([
        ("values", Data::List(values.collect())),
        ("slots", number(made.slots)),
        ("extras", Data::List(extras.collect())),
        ("slow", reads_slowly(world).into()),
    ])
}

/// Makes [`program`] act as in a browser, for tests.
#[cfg(test)]
#[derive(Resource)]
pub(super) struct LikeBrowser;

/// Whether reading a shader takes so long that a picture has time for one only.
fn reads_slowly(_world: &World) -> bool {
    #[cfg(test)]
    if _world.contains_resource::<LikeBrowser>() {
        return true;
    }
    cfg!(target_arch = "wasm32")
}

/// Planes, four numbers for each.
fn planes(numbers: &[f32]) -> Vec<Vec4> {
    let planes = numbers
        .as_chunks::<4>()
        .0
        .iter()
        .copied()
        .map(Vec4::from_array);
    planes.filter(|plane| plane.is_finite()).collect()
}

/// The camera, the background, the fog and the light from everywhere.
fn scene(world: &mut World, fields: &Fields) {
    if shown(world).before.is_none() {
        let before = world.resource::<Environment>().clone();
        shown(world).before = Some(before);
    }
    // On top of what the scene of the engine shows.
    let camera = Camera {
        order: 1,
        ..camera_of(fields)
    };
    let place = FixedMatrix(fields.matrix("camera"));
    let known = shown(world).camera;
    match known.and_then(|known| world.get_entity_mut(known).ok()) {
        Some(mut entity) => {
            entity.insert((camera, place));
        }
        None => {
            let entity = world.spawn((Generated, camera, place)).id();
            shown(world).camera = Some(entity);
        }
    }
    let environment = world.resource::<Environment>().clone();
    let (environment, light) = surroundings(world, fields, environment);
    shown(world).edges = (environment.ambient_occlusion, environment.edge_blend);
    world.insert_resource(environment);
    world.insert_resource(light);
}

fn camera_of(fields: &Fields) -> Camera {
    let (near, far) = (fields.number("near", 0.1), fields.number("far", 2000.0));
    let projection = match fields.has("height") {
        true => Projection::Orthographic {
            height: fields.number("height", 10.0),
            near,
            far,
        },
        false => Projection::Perspective {
            fov_y: fields.number("fov", 0.9),
            near,
            far,
        },
    };
    let alpha = fields.number("alpha", 1.0);
    Camera {
        projection,
        order: 0,
        clear: Some(fields.vector("background").extend(alpha)),
        sky: fields.flag("sky"),
        near_plane: planes(&fields.numbers("near_plane")).first().copied(),
        on_window: false,
        pixels_per_meter: 0.0,
    }
}

/// The name of an image that is shown as the sky, which has to have one.
fn sky_name(world: &mut World, fields: &Fields) -> String {
    let Some(id) = fields.id("whole") else {
        return fields.text("picture").to_string();
    };
    let name = format!("sky of a page {id}");
    let Some(&handle) = shown(world).images.get(&id) else {
        return String::new();
    };
    let known = shown(world).skies.get(&id).copied();
    let mut images = world.resource_mut::<Assets<Image>>();
    let version = images.version(handle).unwrap_or(0);
    if known != Some(version) {
        if let Some(image) = images.get(handle).cloned() {
            images.add_named(name.clone(), image);
        }
        shown(world).skies.insert(id, version);
    }
    name
}

/// The background, the fog and the light from everywhere.
fn surroundings(
    world: &mut World,
    fields: &Fields,
    mut environment: Environment,
) -> (Environment, PlainLight) {
    let sky = fields.flag("sky");
    let picture = sky_name(world, fields);
    if fields.has("fog") {
        environment.horizon = fields.vector("fog").extend(1.0);
    } else if !sky {
        environment.horizon = fields.vector("background").extend(1.0);
        environment.sky = environment.horizon;
    }
    if fields.has("around") {
        // What smooth things mirror.
        environment.sky = fields.vector("around").extend(1.0);
        if !fields.has("fog") {
            let horizon = if fields.has("horizon") {
                "horizon"
            } else {
                "around"
            };
            environment.horizon = fields.vector(horizon).extend(1.0);
        }
    }
    environment.fog_density = fields.number("density", 0.0);
    environment.ambient = fields.number("mirrored", 0.0);
    environment.ambient_occlusion = fields.number("shade", 0.0);
    environment.ambient_occlusion_radius = fields.number("shade_radius", 0.25);
    environment.edge_blend = fields.number("edge_blend", 0.0);
    // Things in three.js mirror their surroundings, never each other.
    environment.reflections = false;
    environment.shadow_distance = fields.number("shadow_distance", 60.0);
    environment.look = Look {
        exposure: fields.number("exposure", 1.0),
        bloom: fields.number("bloom", 0.0),
        bloom_threshold: fields.number("bloom_from", 0.8),
        ..Look::preset(LookPreset::Plain)
    };
    environment.skybox.image = picture;
    environment.skybox.image_brightness = fields.number("sky_light", 1.0);
    let light = light_of(world, fields);
    (environment, light)
}

/// The image that smooth things mirror, or whether that is the picture of the sky.
fn picture_of(world: &mut World, fields: &Fields) -> MirroredPicture {
    let strength = fields.number("mirror_light", 1.0);
    let image = fields
        .id("mirror")
        .and_then(|id| shown(world).images.get(&id).copied());
    match image {
        Some(image) => MirroredPicture::Image(image, strength),
        None if fields.has("mirror_light") => MirroredPicture::Sky(strength),
        None => MirroredPicture::None,
    }
}

fn light_of(world: &mut World, fields: &Fields) -> PlainLight {
    let fog = match (fields.has("fog_far"), fields.flag("squared")) {
        (true, _) => FogShape::Between(
            fields.number("fog_near", 0.0),
            fields.number("fog_far", 1.0),
        ),
        (_, true) => FogShape::Squared,
        _ => FogShape::Usual,
    };
    PlainLight {
        above: fields.vector("above"),
        below: fields.vector("below"),
        fog,
        film: fields.flag("film"),
        mirrored: fields.has("lowest").then(|| MirroredColors {
            above: fields.vector("around"),
            middle: fields.vector("horizon"),
            below: fields.vector("lowest"),
            picture: picture_of(world, fields),
        }),
    }
}

/// Another camera on top of the first one, such as for what a player holds.
fn over(world: &mut World, fields: &Fields) {
    let Some(layer) = fields.id("layer") else {
        return;
    };
    let flat = camera_of(fields);
    let camera = Camera {
        order: fields.number("order", 2.0) as i32,
        clear: None,
        sky: false,
        // Mostly an interface, whose letters would be hard to read with few pixels.
        on_window: matches!(flat.projection, Projection::Orthographic { .. }),
        ..flat
    };
    let place = FixedMatrix(fields.matrix("camera"));
    let light = OwnLight(light_of(world, fields));
    let parts = (camera, place, Layers(layer), light);
    let known = shown(world).overlays.get(&layer).copied();
    match known.and_then(|known| world.get_entity_mut(known).ok()) {
        Some(mut entity) => {
            entity.insert(parts);
        }
        None => {
            let entity = world.spawn((Generated, parts)).id();
            shown(world).overlays.insert(layer, entity);
        }
    }
}

/// An image for a camera to draw into.
fn target(world: &mut World, fields: &Fields) -> Result<(), String> {
    let id = fields.id("id").ok_or("this needs an id")?;
    let image = asset(world, images, id, Image::empty(fields.flag("nearest")));
    let size = (
        fields.number("width", 1.0) as u32,
        fields.number("height", 1.0) as u32,
    );
    let camera = PictureCamera {
        camera: Camera::perspective(),
        image,
        size,
        drawing: Drawing::Done,
        surroundings: None,
        lines: Vec::new(),
    };
    let old = shown(world).pictures.remove(&id);
    if let Some(old) = old {
        world.despawn(old);
    }
    let entity = world.spawn((Generated, camera)).id();
    shown(world).pictures.insert(id, entity);
    Ok(())
}

/// Lets a camera draw into its image, once.
fn draw_picture(world: &mut World, fields: &Fields) {
    let id = fields.id("id").unwrap_or(0);
    let Some(entity) = shown(world).pictures.get(&id).copied() else {
        return;
    };
    let environment = world.resource::<Environment>().clone();
    let around = surroundings(world, fields, environment);
    let place = FixedMatrix(fields.matrix("camera"));
    let layers = Layers(fields.id("layer").unwrap_or(0));
    let Ok(mut entity) = world.get_entity_mut(entity) else {
        return;
    };
    entity.insert((place, layers));
    if let Some(mut picture) = entity.get_mut::<PictureCamera>() {
        picture.camera = camera_of(fields);
        picture.surroundings = Some(Box::new((around.0, Some(around.1))));
        picture.drawing = Drawing::Once;
    }
}

/// Lets an image become a copy of the screen, or of a part of it, as it is before the
/// camera with the given place in the order draws.
fn copy_screen(world: &mut World, fields: &Fields) {
    let id = fields.id("id").unwrap_or(0);
    let Some(entity) = shown(world).pictures.get(&id).copied() else {
        return;
    };
    let copy = ScreenCopy {
        before: fields.number("before", 2.0) as i32,
        corner: Vec2::new(fields.number("left", 0.0), fields.number("top", 0.0)),
        size: Vec2::new(fields.number("wide", 1.0), fields.number("high", 1.0)),
    };
    if let Ok(mut entity) = world.get_entity_mut(entity) {
        entity.insert(copy);
    }
}

/// The layers of all images that are not drawn yet.
fn waiting(world: &World) -> Data {
    let pictures = world.resource::<Shown>().pictures.values();
    let waiting = pictures.filter_map(|entity| {
        let picture = world.get::<PictureCamera>(*entity)?;
        let layers = world.get::<Layers>(*entity)?;
        (picture.drawing == Drawing::Once).then_some(Data::Number(layers.0.into()))
    });
    Data::List(waiting.collect())
}

/// Takes away what was there only for one drawing.
fn free(world: &mut World, layer: u32) {
    let mut shown = shown(world);
    let lights = shown.lights.remove(&layer).unwrap_or_default();
    let camera = shown.overlays.remove(&layer);
    for entity in lights.into_iter().chain(camera) {
        world.despawn(entity);
    }
}

/// The largest height of a sky that is made of six images.
const HIGHEST_SKY: u32 = 2048;

/// Makes one image of a whole sky from six, in the order right, left, above,
/// below, ahead and behind. Answers with its middle color.
fn cube(world: &mut World, fields: &Fields) -> Result<Data, String> {
    let id = fields.id("id").ok_or("this needs an id")?;
    let known = shown(world);
    let faces = fields.numbers("faces");
    let faces = faces.iter().map(|id| known.images.get(&(*id as u32)));
    let faces: Vec<Handle<Image>> = faces.flatten().copied().collect();
    let images = world.resource::<Assets<Image>>();
    let faces = faces.iter().filter_map(|face| images.get(*face));
    let faces: Vec<&Image> = faces.filter(|image| !image.is_empty()).collect();
    if faces.len() != 6 {
        return Ok(Data::Nil);
    }
    let height = (faces[0].height * 2).clamp(2, HIGHEST_SKY);
    let width = height * 2;
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    let mut sum = Vec3::ZERO;
    for y in 0..height {
        let (up, flat) =
            ((0.5 - (y as f32 + 0.5) / height as f32) * std::f32::consts::PI).sin_cos();
        for x in 0..width {
            let turn = ((x as f32 + 0.5) / width as f32 - 0.5) * std::f32::consts::TAU;
            // Images of cubes are painted as seen from outside.
            let way = Vec3::new(-turn.sin() * flat, up, -turn.cos() * flat);
            let color = color_of_cube(&faces, way);
            sum += Vec3::new(color.x, color.y, color.z).powf(2.2) * flat;
            rgba.extend(color.to_array().map(|c| (c * 255.0 + 0.5) as u8));
        }
    }
    let image = Image {
        width,
        height,
        rgba,
        nearest: false,
    };
    asset(world, self::images, id, image);
    let shares = (width * height) as f32 * std::f32::consts::FRAC_2_PI;
    Ok(Data::Vector(sum / shares))
}

fn color_of_cube(faces: &[&Image], way: Vec3) -> Vec4 {
    let far = way.abs();
    let (face, most, across, down) = if far.x >= far.y && far.x >= far.z {
        let side = way.x.signum();
        ((side < 0.0) as usize, far.x, -way.z * side, -way.y)
    } else if far.y >= far.z {
        let side = way.y.signum();
        (2 + (side < 0.0) as usize, far.y, way.x, way.z * side)
    } else {
        let side = way.z.signum();
        (4 + (side < 0.0) as usize, far.z, way.x * side, -way.y)
    };
    let image = faces[face];
    let size = Vec2::new(image.width as f32, image.height as f32);
    let at = (Vec2::new(across, down) / most * 0.5 + 0.5) * size - 0.5;
    let at = at.clamp(Vec2::ZERO, size - 1.0);
    let (low, part) = (at.floor(), at.fract());
    let pixel = |x: f32, y: f32| {
        let x = (x as u32).min(image.width - 1);
        let y = (y as u32).min(image.height - 1);
        let first = (y * image.width + x) as usize * 4;
        Vec4::from_array([0, 1, 2, 3].map(|k| f32::from(image.rgba[first + k]) / 255.0))
    };
    let row = |y: f32| pixel(low.x, y).lerp(pixel(low.x + 1.0, y), part.x);
    row(low.y).lerp(row(low.y + 1.0), part.y)
}

/// The first light is the sun if it shines from one side.
fn lights(world: &mut World, layer: u32, wanted: &[Data]) {
    let old = shown(world).lights.remove(&layer);
    for light in old.into_iter().flatten() {
        world.despawn(light);
    }
    for data in wanted {
        let Data::Map(fields) = data else {
            continue;
        };
        let fields = Fields(fields);
        let place = FixedMatrix(fields.matrix("matrix"));
        let (color, intensity) = (fields.vector("color"), fields.number("strength", 1.0));
        let mut entity = world.spawn((Generated, place, Layers(layer)));
        if fields.text("kind") == "sun" {
            entity.insert(DirectionalLight {
                color,
                intensity,
                shadows: fields.flag("shadows"),
            });
        } else {
            entity.insert(PointLight {
                color,
                intensity,
                range: fields.number("range", 100.0),
            });
        }
        if fields.text("kind") == "spot" {
            entity.insert(SpotCone {
                angle: fields.number("angle", 1.0),
                softness: fields.number("softness", 0.0),
            });
        }
        let entity = entity.id();
        shown(world).lights.entry(layer).or_default().push(entity);
    }
}

/// Files that a page names by an address below its own are in the project.
fn matching<'a>(names: impl Iterator<Item = &'a str> + Clone, wanted: &str) -> Option<&'a str> {
    // Parts of models have a `#` in their names.
    if let Some(name) = names.clone().find(|name| *name == wanted) {
        return Some(name);
    }
    let mut wanted = wanted.split(['?', '#']).next()?;
    while let Some(rest) = ["./", "../", "/"]
        .iter()
        .find_map(|s| wanted.strip_prefix(s))
    {
        wanted = rest;
    }
    let exact = names.clone().find(|name| *name == wanted);
    let below = || {
        let mut found = names.clone().filter(|name| {
            let start = name.strip_suffix(wanted);
            start.is_some_and(|start| start.ends_with('/'))
        });
        // Pages keep such files in folders that the project may not have.
        let first = found.next()?;
        found.next().is_none().then_some(first)
    };
    exact.or_else(below)
}

fn is_ready(world: &mut World, file: &str) -> bool {
    let Some(mut loading) = world.get_resource_mut::<Loading>() else {
        return true;
    };
    loading.hurry(file);
    loading.is_ready(file)
}

/// Uses an image of the project. Answers with its size as soon as it is loaded.
/// With `keep`, canvases can draw it from then on.
fn image(world: &mut World, fields: &Fields) -> Data {
    let state = |name: &str| map([("state", name.into())]);
    let images = world.resource::<Assets<Image>>();
    let name = matching(images.names().into_iter(), fields.text("file")).map(str::to_string);
    let Some(name) = name else {
        return state("missing");
    };
    if !is_ready(world, &name) {
        return state("loading");
    }
    let images = world.resource::<Assets<Image>>();
    let Some(handle) = images.find(&name) else {
        return state("missing");
    };
    let size = images.get(handle).map(|image| (image.width, image.height));
    let Some((width, height)) = size.filter(|size| size.0 > 0) else {
        return state("loading");
    };
    if let Some(id) = fields.id("id") {
        let nearest = fields.flag("nearest");
        let own = images.get(handle).filter(|image| image.nearest != nearest);
        match own.cloned() {
            // Others may still want the one of the project as it is.
            Some(mut image) => {
                image.nearest = nearest;
                asset(world, self::images, id, image);
            }
            None => {
                shown(world).images.insert(id, handle);
            }
        }
    }
    let picture = match fields.flag("keep") {
        true => {
            let image = world.resource::<Assets<Image>>().get(handle);
            image.map_or(Data::Nil, |image| {
                Data::Number(super::canvas::keep(image).into())
            })
        }
        false => Data::Nil,
    };
    map([
        ("state", "ready".into()),
        ("picture", picture),
        ("name", name.into()),
        ("width", (width as f32).into()),
        ("height", (height as f32).into()),
    ])
}

/// Puts images for shading, roughness and metal into the three colors of one,
/// which is how the engine reads them.
fn surface(world: &mut World, fields: &Fields) -> Result<Data, String> {
    let id = fields.id("id").ok_or("this needs an id")?;
    let known = shown(world);
    let handles = ["shading", "rough", "metal"].map(|name| {
        let id = fields.id(name)?;
        known.images.get(&id).copied()
    });
    let mut given = handles.iter().flatten();
    let Some(&first) = given.next() else {
        return Ok(Data::Nil);
    };
    if handles.iter().all(|handle| *handle == Some(first)) {
        shown(world).images.insert(id, first);
        return Ok(Data::Nil);
    }
    let images = world.resource::<Assets<Image>>();
    let parts = handles.map(|handle| images.get(handle?).filter(|image| !image.is_empty()));
    let size = |of: fn(&Image) -> u32| parts.iter().flatten().map(|image| of(image)).max();
    let (Some(width), Some(height)) = (size(|i| i.width), size(|i| i.height)) else {
        return Ok(Data::Nil);
    };
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let color = |channel: usize| {
                parts[channel].map_or(255, |image| {
                    let (x, y) = (x * image.width / width, y * image.height / height);
                    let at = (y * image.width + x) as usize * 4 + channel;
                    image.rgba.get(at).copied().unwrap_or(255)
                })
            };
            rgba.extend([color(0), color(1), color(2), 255]);
        }
    }
    let image = Image {
        width,
        height,
        rgba,
        nearest: false,
    };
    asset(world, self::images, id, image);
    Ok(Data::Nil)
}

/// An image whose opacity comes from the green of another one.
fn masked(world: &mut World, fields: &Fields) -> Result<Data, String> {
    let id = fields.id("id").ok_or("this needs an id")?;
    let known = shown(world);
    let [color, mask] = ["color", "mask"].map(|name| known.images.get(&fields.id(name)?).copied());
    let images = world.resource::<Assets<Image>>();
    let filled =
        |image: Option<Handle<Image>>| images.get(image?).filter(|image| !image.is_empty());
    let Some(mask) = filled(mask) else {
        return Ok(Data::Nil);
    };
    let color = filled(color);
    let width = color.map_or(0, |image| image.width).max(mask.width);
    let height = color.map_or(0, |image| image.height).max(mask.height);
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let at = |image: &Image| {
                let (x, y) = (x * image.width / width, y * image.height / height);
                let at = (y * image.width + x) as usize * 4;
                <[u8; 4]>::try_from(image.rgba.get(at..at + 4)?).ok()
            };
            let [red, green, blue, alpha] = color.and_then(at).unwrap_or([255; 4]);
            let [_, share, ..] = at(mask).unwrap_or([255; 4]);
            let alpha = (u32::from(alpha) * u32::from(share) / 255) as u8;
            rgba.extend([red, green, blue, alpha]);
        }
    }
    let nearest = color.unwrap_or(mask).nearest;
    let image = Image {
        width,
        height,
        rgba,
        nearest,
    };
    asset(world, self::images, id, image);
    Ok(Data::Nil)
}

/// The parts of a model or prefab, or nothing while it is still loading.
fn model(world: &mut World, wanted: &str) -> Result<Data, String> {
    let names = &world.resource::<Prefabs>().0;
    let names = names.keys().map(String::as_str);
    let Some(name) = matching(names, wanted).map(str::to_string) else {
        return Err(format!(
            "there is no model named `{wanted}` in the project. It can be a .glb or .gltf file"
        ));
    };
    if !is_ready(world, &name) {
        return Ok(Data::Nil);
    }
    // Made once and taken apart again, because only that knows what prefabs
    // inside of others become.
    let description = SceneEntity {
        name: Some(name.clone()),
        prefab: Some(name.clone()),
        ..SceneEntity::default()
    };
    let root = real_scene::spawn_one(world, &description).map_err(|problem| problem.to_string())?;
    let mut parts = Vec::new();
    let mut open = vec![(root, None)];
    let mut used: BTreeMap<String, Data> = BTreeMap::new();
    while let Some((entity, parent)) = open.pop() {
        let index = parts.len();
        let children = world.get::<Children>(entity);
        let children = children.into_iter().flatten().copied();
        // The last one is taken first.
        let children: Vec<Entity> = children.collect();
        open.extend(children.into_iter().rev().map(|child| (child, Some(index))));
        let transform = world.get::<Transform>(entity).copied().unwrap_or_default();
        let mut fields = vec![
            (
                "name",
                world
                    .get::<Name>(entity)
                    .map_or("", |name| name.as_str())
                    .into(),
            ),
            (
                "matrix",
                Data::List(
                    transform
                        .matrix()
                        .to_cols_array()
                        .into_iter()
                        .map(Data::from)
                        .collect(),
                ),
            ),
        ];
        if let Some(parent) = parent {
            fields.push(("parent", Data::Number(parent as f64)));
        }
        if let Some(renderer) = world.get::<MeshRenderer>(entity).copied() {
            let meshes = world.resource::<Assets<Mesh>>();
            if let Some(mesh) = meshes.name(renderer.mesh) {
                fields.push(("mesh", mesh.into()));
                let skin = meshes
                    .get(renderer.mesh)
                    .and_then(|mesh| mesh.skin.as_ref());
                if let Some(skin) = skin {
                    let bones = skin.bones.iter().map(|bone| bone.name.as_str().into());
                    fields.push(("bones", Data::List(bones.collect())));
                }
            }
            let materials = world.resource::<Assets<Material>>();
            let label = materials.name(renderer.material).unwrap_or("").to_string();
            if let Some(material) = materials.get(renderer.material) {
                let about = describe_material(world, material);
                used.entry(label.clone()).or_insert(about);
            }
            fields.push(("material", label.into()));
        }
        let fields = fields
            .into_iter()
            .map(|(name, value)| (name.to_string(), value));
        parts.push(Data::Map(fields.collect()));
    }
    world.despawn(root);
    let clips = world.resource::<Assets<AnimationClip>>();
    let start = format!("{name}#");
    let clips = clips
        .names()
        .into_iter()
        .filter(|clip| clip.starts_with(&start));
    let clips: Vec<Data> = clips
        .filter_map(|label| {
            let assets = world.resource::<Assets<AnimationClip>>();
            let clip = assets.get(assets.find(label)?)?;
            let nodes = clip.tracks.iter().map(|track| track.node.as_str().into());
            Some(map([
                ("file", label.into()),
                ("name", label[start.len()..].into()),
                ("duration", clip.duration.into()),
                ("nodes", Data::List(nodes.collect())),
            ]))
        })
        .collect();
    Ok(map([
        ("name", name.into()),
        ("parts", Data::List(parts)),
        ("materials", Data::Map(used)),
        ("clips", Data::List(clips)),
    ]))
}

fn describe_material(world: &World, material: &Material) -> Data {
    let images = world.resource::<Assets<Image>>();
    let image = |handle: Option<Handle<Image>>| {
        let name = handle.and_then(|handle| images.name(handle));
        name.map_or(Data::Nil, Data::from)
    };
    let (holes, blend) = match material.transparency {
        Transparency::Cutout(limit) => (limit, false),
        Transparency::Blend => (0.0, true),
        Transparency::None => (0.0, false),
    };
    map([
        ("color", material.color.truncate().into()),
        ("opacity", material.color.w.into()),
        ("glow", material.emissive.into()),
        ("metal", material.params.x.into()),
        ("rough", material.params.y.into()),
        ("map", image(material.texture)),
        ("bumps", image(material.normal_texture)),
        ("surface", image(material.surface_texture)),
        ("glow_map", image(material.emissive_texture)),
        ("holes", holes.into()),
        ("blend", blend.into()),
        ("both_sides", material.double_sided.into()),
        ("plain", material.unlit.into()),
    ])
}

/// Many numbers of a mesh or a movement. `part` says which.
pub(super) fn pull(world: &World, kind: &str, name: &str, part: usize) -> Result<Numbers, String> {
    if kind == "clip" {
        let clips = world.resource::<Assets<AnimationClip>>();
        let clip = clips.find(name).and_then(|clip| clips.get(clip));
        let track = clip.and_then(|clip| clip.tracks.get(part / 3));
        let keys = track.and_then(|track| match part % 3 {
            0 => track.translation.as_ref(),
            1 => track.rotation.as_ref(),
            _ => track.scale.as_ref(),
        });
        let Some(keys) = keys else {
            return Ok(Numbers::Floats(Vec::new()));
        };
        // How to get from key to key, how many there are, their times and what
        // the value is at each of them.
        let mut numbers = vec![keys.interpolation() as u8 as f32, keys.times().len() as f32];
        numbers.extend(keys.times());
        let size = if part % 3 == 1 { 4 } else { 3 };
        let values = keys.values().iter();
        numbers.extend(values.flat_map(|value| value.to_array().into_iter().take(size)));
        return Ok(Numbers::Floats(numbers));
    }
    if kind == "missing" {
        // Nothing before the first picture.
        let stats = world.get_resource::<FrameStats>();
        let stats = stats.map_or_else(Vec::new, |stats| {
            vec![stats.missing, stats.pictures, stats.preparing]
        });
        return Ok(Numbers::Whole(stats));
    }
    let meshes = world.resource::<Assets<Mesh>>();
    let mesh = meshes.find(name).and_then(|mesh| meshes.get(mesh));
    let mesh = mesh.ok_or_else(|| format!("there is no mesh named `{name}`"))?;
    let vertices = mesh.vertices.iter();
    let weights = mesh.skin.iter().flat_map(|skin| &skin.weights);
    Ok(match part {
        0 => Numbers::Floats(vertices.flat_map(|v| v.position).collect()),
        1 => Numbers::Floats(vertices.flat_map(|v| v.normal).collect()),
        2 => Numbers::Floats(vertices.flat_map(|v| v.uv).collect()),
        3 if mesh.vertices.iter().all(|v| v.color == [255; 4]) => Numbers::Floats(Vec::new()),
        3 => Numbers::Floats(
            vertices
                .flat_map(|v| v.color.map(|c| f32::from(c) / 255.0))
                .collect(),
        ),
        4 => Numbers::Whole(mesh.indices.clone()),
        5 => Numbers::Whole(weights.flat_map(|w| w.bones.map(u32::from)).collect()),
        6 => {
            let shares = |w: &BoneWeights| {
                let sum = w.weights.iter().map(|w| f32::from(*w)).sum::<f32>();
                w.weights.map(|w| f32::from(w) / sum.max(1.0))
            };
            Numbers::Floats(weights.flat_map(shares).collect())
        }
        _ => {
            let bones = mesh.skin.iter().flat_map(|skin| &skin.bones);
            Numbers::Floats(bones.flat_map(|bone| bone.bind.to_cols_array()).collect())
        }
    })
}

/// Takes everything away again, when the script or its scene is gone.
fn leave(world: &mut World) {
    let Some(old) = world.remove_resource::<Shown>() else {
        return;
    };
    for thing in old.things.values() {
        if let Ok(holder) = world.get_entity_mut(thing.holder) {
            holder.despawn();
        }
    }
    let cameras = old.overlays.into_values().chain(old.pictures.into_values());
    let lights = old.lights.into_values().flatten();
    for entity in lights.chain(cameras).chain(old.camera) {
        if let Ok(entity) = world.get_entity_mut(entity) {
            entity.despawn();
        }
    }
    let mut next = Shown {
        spare_meshes: old.spare_meshes,
        spare_images: old.spare_images,
        spare_materials: old.spare_materials,
        spare_programs: old.spare_programs,
        ..Shown::default()
    };
    next.spare_materials.extend(old.materials.into_values());
    next.spare_programs.extend(old.programs.into_values());
    let points = old.points.into_values().map(|set| set.mesh);
    let mut meshes = world.resource_mut::<Assets<Mesh>>();
    for mesh in old.meshes.into_values().chain(points) {
        meshes.set(mesh, Mesh::default());
        next.spare_meshes.push(mesh);
    }
    let mut images = world.resource_mut::<Assets<Image>>();
    for image in old.images.into_values() {
        if images.name(image).is_none() && !next.spare_images.contains(&image) {
            images.set(image, Image::empty(false));
            next.spare_images.push(image);
        }
    }
    world.insert_resource(next);
    world.remove_resource::<PlainLight>();
    // A new scene has brought its own already.
    if let Some(before) = old.before {
        let mut environment = world.resource_mut::<Environment>();
        if (environment.ambient_occlusion, environment.edge_blend) == old.edges {
            *environment = before;
        }
    }
}

/// What has to be drawn anew in every frame: lines, and points that turn to
/// the camera.
pub(super) fn draw(world: &mut World) {
    let Some(shown) = world.get_resource::<Shown>() else {
        return;
    };
    if shown.lines.is_empty() && shown.points.is_empty() {
        return;
    }
    let lines = lines_on(shown, Layers::FIRST);
    // Lines and points of images are only needed while one is drawn.
    let pictures = shown.pictures.values().filter_map(|&entity| {
        let picture = world.get::<PictureCamera>(entity)?;
        let layers = world.get::<Layers>(entity)?.0;
        let place = world.get::<FixedMatrix>(entity)?.0;
        let drawn = (place, picture.camera.projection, picture.size.1 as f32);
        (picture.drawing == Drawing::Once).then_some((entity, layers, drawn))
    });
    let pictures: Vec<_> = pictures.collect();
    let lines_of = |(entity, layers, _): &(Entity, u32, _)| (*entity, lines_on(shown, *layers));
    let picture_lines: Vec<_> = pictures.iter().map(lines_of).collect();
    let window = world.resource::<WindowState>();
    let height = window.height as f32 / window.scale_factor.max(0.1);
    let first = shown.camera.and_then(|camera| {
        let place = world.get::<FixedMatrix>(camera)?.0;
        let projection = world.get::<Camera>(camera)?.projection;
        Some((Layers::FIRST, (place, projection, height)))
    });
    // They can only face one camera. The screen comes first.
    let cameras = pictures.iter().map(|(_, layers, drawn)| (*layers, *drawn));
    let cameras: Vec<_> = first.into_iter().chain(cameras).collect();
    let mut made = Vec::new();
    for (id, set) in &shown.points {
        let Some(thing) = shown.things.get(id) else {
            continue;
        };
        let camera = cameras
            .iter()
            .find(|(layers, _)| thing.layers & layers != 0);
        if let Some((_, (camera, projection, height))) = camera {
            let mesh = point_mesh(set, thing.matrix, *camera, *projection, *height);
            made.push((set.mesh, mesh));
        }
    }
    world.resource_mut::<Lines>().0.extend(lines);
    for (entity, lines) in picture_lines {
        if let Some(mut picture) = world.get_mut::<PictureCamera>(entity) {
            picture.lines = lines;
        }
    }
    let mut meshes = world.resource_mut::<Assets<Mesh>>();
    for (handle, mesh) in made {
        meshes.set(handle, mesh);
    }
}

fn lines_on(shown: &Shown, layers: u32) -> Vec<Line> {
    let mut lines = Vec::new();
    for (id, set) in &shown.lines {
        let Some(thing) = shown.things.get(id) else {
            continue;
        };
        if thing.layers & layers == 0 {
            continue;
        }
        let color = |at: usize| set.color * set.colors.get(at).copied().unwrap_or(Vec4::ONE);
        for (at, ends) in set.points.as_chunks::<2>().0.iter().enumerate() {
            let place = |point| thing.matrix.transform_point3(point);
            lines.push(Line {
                from: place(ends[0]),
                to: place(ends[1]),
                color: color(at * 2),
            });
        }
    }
    lines
}

/// Squares that face the camera, in the space of the thing they belong to.
fn point_mesh(
    set: &PointSet,
    matrix: Mat4,
    camera: Mat4,
    projection: Projection,
    height: f32,
) -> Mesh {
    let back = matrix.inverse();
    let [right, up, toward] = [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| {
        let axis = camera.transform_vector3(axis).normalize_or(axis);
        back.transform_vector3(axis)
    });
    let eye = camera.w_axis.truncate();
    let ahead = -camera.z_axis.truncate().normalize_or(Vec3::Z);
    // How many meters a point of this size covers, as three.js counts it.
    let size = |place: Vec3| match projection {
        Projection::Perspective { fov_y, .. } => {
            let half = (fov_y / 2.0).tan();
            match set.shrinks {
                true => set.size * half,
                false => 2.0 * set.size * half * (place - eye).dot(ahead).max(0.0) / height,
            }
        }
        Projection::Orthographic { height: all, .. } => set.size * all / height,
    };
    let mut mesh = Mesh::default();
    mesh.vertices.reserve(set.places.len() * 4);
    mesh.indices.reserve(set.places.len() * 6);
    for (at, place) in set.places.iter().enumerate() {
        let half = size(matrix.transform_point3(*place)) / 2.0;
        let shade = set.colors.get(at).copied().unwrap_or(Vec4::ONE);
        let color = shade.to_array().map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8);
        let first = mesh.vertices.len() as u32;
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let corner = *place + (right * x + up * y) * half;
            // Its materials are made for images that stand on their head.
            let uv = Vec2::new(x * 0.5 + 0.5, y * 0.5 + 0.5);
            let vertex = Vertex::new(corner, toward, uv);
            mesh.vertices.push(Vertex { color, ..vertex });
        }
        mesh.indices
            .extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
    }
    mesh
}
