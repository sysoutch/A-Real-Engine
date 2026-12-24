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

use crate::data::{map, Data};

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
    ("engine:three/loaders.js", include_str!("three/loaders.js")),
    ("engine:three/addons.js", include_str!("three/addons.js")),
    ("engine:three/page.js", include_str!("three/page.js")),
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

const FLAT: u32 = 1;
const INSIDE_OUT: u32 = 2;

/// Something that is shown.
struct Thing {
    /// Has no place of its own. Bones are found by name below it.
    holder: Entity,
    entity: Entity,
    renderer: Option<MeshRenderer>,
    visible: bool,
    bones: Vec<Entity>,
    /// Casts a shadow.
    shades: bool,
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
    // Assets are never removed, so what is not needed any more is used again.
    spare_meshes: Vec<Handle<Mesh>>,
    spare_images: Vec<Handle<Image>>,
    spare_materials: Vec<Handle<Material>>,
    things: HashMap<u32, Thing>,
    lines: HashMap<u32, LineSet>,
    points: HashMap<u32, PointSet>,
    camera: Option<Entity>,
    lights: Vec<Entity>,
    /// What the scene had before.
    before: Option<Environment>,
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

fn vectors(values: &[f32]) -> impl Iterator<Item = Vec3> + '_ {
    values.chunks_exact(3).map(Vec3::from_slice)
}

fn matrices(values: &[f32]) -> impl Iterator<Item = Mat4> + '_ {
    values.chunks_exact(16).map(Mat4::from_cols_slice)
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
            let mesh = mesh_from(head.get(1).copied().unwrap_or(0), &lists[1..]);
            asset(world, meshes, id, mesh);
        }
        IMAGE => {
            let &[_, width, height, nearest, glows] = head else {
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
            let mut image = Image {
                width,
                height,
                rgba: rgba.clone(),
                nearest: nearest != 0,
            };
            if glows != 0 {
                clear_dark(&mut image);
            }
            asset(world, images, id, image);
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
        VISIBLE => {
            let flags = list(1);
            for (id, visible) in head.iter().zip(flags.whole()) {
                show(world, *id, *visible != 0);
            }
        }
        _ => return Err("unknown kind of numbers".into()),
    }
    Ok(Data::Nil)
}

/// Images that only add light have a black ground. Here black becomes clear.
fn clear_dark(image: &mut Image) {
    for pixel in image.rgba.chunks_exact_mut(4) {
        let most = pixel[..3].iter().copied().max().unwrap_or(0);
        for color in &mut pixel[..3] {
            *color = (u32::from(*color) * 255 / u32::from(most.max(1))) as u8;
        }
        pixel[3] = (u32::from(pixel[3]) * u32::from(most) / 255) as u8;
    }
}

/// Positions, normals, places on images, colors, triangles, and for characters
/// the bones of every vertex, how much each one counts, and where they begin.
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
            .chunks_exact(3)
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
        let weights = whole(5).chunks_exact(4).zip(floats(6).chunks_exact(4));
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
    if flags & INSIDE_OUT != 0 {
        mesh.indices.chunks_exact_mut(3).for_each(|c| c.swap(1, 2));
        for vertex in &mut mesh.vertices {
            vertex.normal = vertex.normal.map(|part| -part);
        }
    }
    match flags & FLAT != 0 && mesh.skin.is_none() {
        true => mesh.faceted(),
        false => mesh,
    }
}

fn smooth_normals(mesh: &mut Mesh) {
    let mut normals = vec![Vec3::ZERO; mesh.vertices.len()];
    for corners in mesh.indices.chunks_exact(3) {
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
    let Some((holder, (renderer, shades), whole, mut entities)) =
        shown(world).things.get_mut(&id).map(|thing| {
            let renderer = thing.renderer.filter(|_| thing.visible);
            thing.places = matrices(places).collect();
            let entities = std::mem::take(&mut thing.instances);
            (
                thing.holder,
                (renderer, thing.shades),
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
                let mut made = world.spawn((Generated, FixedMatrix(matrix), tint, ChildOf(holder)));
                if let Some(renderer) = renderer {
                    made.insert(renderer);
                }
                if !shades {
                    made.insert(NoShadow);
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
        "lock" => {
            let on = matches!(values.first(), Some(Data::Bool(true)));
            world.resource_mut::<WindowState>().cursor_locked = on;
        }
        "thing" => make_thing(world, &fields)?,
        "material" => {
            let material = material(world, &fields);
            asset(world, materials, fields.id("id").unwrap_or(0), material);
        }
        "scene" => scene(world, &fields),
        "lights" => lights(world, values),
        "image" => return Ok(image(world, &fields)),
        "surface" => return surface(world, &fields),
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

fn window(world: &World) -> Data {
    let window = world.resource::<WindowState>();
    let scale = window.scale_factor.max(0.1);
    map([
        ("width", (window.width as f32 / scale).round().into()),
        ("height", (window.height as f32 / scale).round().into()),
        ("scale", scale.into()),
        ("locked", window.cursor_held.into()),
        ("touch", world.resource::<Input>().touch_device.into()),
        ("time", world.resource::<Time>().elapsed.into()),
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
    if let Some(thing) = shown(world).things.get_mut(&id) {
        thing.renderer = renderer;
        thing.shades = fields.flag("shades");
        let same = thing.bones.len() == bones;
        apply_renderer(world, id);
        if same {
            return Ok(());
        }
        forget(world, id);
    }
    let holder = world.spawn((Generated, Transform::default())).id();
    let matrix = fields.matrix("matrix");
    let part = (Generated, FixedMatrix(matrix), ChildOf(holder));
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
        visible: true,
        shades: fields.flag("shades"),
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
    let renderer = thing.renderer.filter(|_| thing.visible);
    let shades = thing.shades;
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
    }
}

/// Shows or hides a thing.
fn show(world: &mut World, id: u32, visible: bool) {
    if let Some(thing) = shown(world).things.get_mut(&id) {
        thing.visible = visible;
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
    made.emissive = fields.vector("glow");
    made.texture = image("map");
    if fields.text("kind") != "toon" {
        made.normal_texture = image("bumps");
        made.surface_texture = image("surface");
        made.emissive_texture = image("glow_map");
        made.params.w = fields.number("bump_strength", 1.0);
    }
    made.double_sided = fields.flag("both_sides");
    let holes = fields.number("holes", 0.0);
    if holes > 0.0 {
        made.transparency = Transparency::Cutout(holes);
    } else if fields.flag("blend") {
        made.transparency = Transparency::Blend;
    }
    let uv = fields.numbers("uv");
    if let Ok(uv) = <[f32; 4]>::try_from(uv) {
        made.uv = uv.into();
    }
    made
}

/// The camera, the background, the fog and the light from everywhere.
fn scene(world: &mut World, fields: &Fields) {
    if shown(world).before.is_none() {
        let before = world.resource::<Environment>().clone();
        shown(world).before = Some(before);
    }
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
    let sky = fields.flag("sky");
    let camera = Camera {
        projection,
        // On top of what the scene of the engine shows.
        order: 1,
        clear: Some(fields.vector("background").extend(1.0)),
        sky,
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

    let picture = fields.text("picture").to_string();
    let mut environment = world.resource_mut::<Environment>();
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
    environment.ambient_occlusion = 0.0;
    environment.edge_blend = 0.0;
    environment.shadow_distance = fields.number("shadow_distance", 60.0);
    environment.look = Look {
        exposure: fields.number("exposure", 1.0),
        bloom: fields.number("bloom", 0.0),
        bloom_threshold: fields.number("bloom_from", 0.8),
        ..Look::preset(LookPreset::Plain)
    };
    environment.skybox.image = picture;
    let fog = match (fields.has("fog_far"), fields.flag("squared")) {
        (true, _) => FogShape::Between(
            fields.number("fog_near", 0.0),
            fields.number("fog_far", 1.0),
        ),
        (_, true) => FogShape::Squared,
        _ => FogShape::Usual,
    };
    world.insert_resource(PlainLight {
        above: fields.vector("above"),
        below: fields.vector("below"),
        fog,
        film: fields.flag("film"),
    });
}

/// The first light is the sun if it shines from one side.
fn lights(world: &mut World, wanted: &[Data]) {
    for light in std::mem::take(&mut shown(world).lights) {
        world.despawn(light);
    }
    for data in wanted {
        let Data::Map(fields) = data else {
            continue;
        };
        let fields = Fields(fields);
        let place = FixedMatrix(fields.matrix("matrix"));
        let (color, intensity) = (fields.vector("color"), fields.number("strength", 1.0));
        let mut entity = world.spawn((Generated, place));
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
        shown(world).lights.push(entity);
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
        let (nearest, glows) = (fields.flag("nearest"), fields.flag("glows"));
        let own = images
            .get(handle)
            .filter(|image| image.nearest != nearest || glows);
        match own.cloned() {
            // Others may still want the one of the project as it is.
            Some(mut image) => {
                image.nearest = nearest;
                if glows {
                    clear_dark(&mut image);
                }
                asset(world, self::images, id, image);
            }
            None => {
                shown(world).images.insert(id, handle);
            }
        }
    }
    map([
        ("state", "ready".into()),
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
    for entity in old.lights.into_iter().chain(old.camera) {
        if let Ok(entity) = world.get_entity_mut(entity) {
            entity.despawn();
        }
    }
    let mut next = Shown {
        spare_meshes: old.spare_meshes,
        spare_images: old.spare_images,
        spare_materials: old.spare_materials,
        ..Shown::default()
    };
    next.spare_materials.extend(old.materials.into_values());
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
        if environment.ambient_occlusion == 0.0 && environment.edge_blend == 0.0 {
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
    let mut lines = Vec::new();
    for (id, set) in &shown.lines {
        let Some(thing) = shown.things.get(id).filter(|thing| thing.visible) else {
            continue;
        };
        let color = |at: usize| set.color * set.colors.get(at).copied().unwrap_or(Vec4::ONE);
        for (at, ends) in set.points.chunks_exact(2).enumerate() {
            let place = |point| thing.matrix.transform_point3(point);
            lines.push(Line {
                from: place(ends[0]),
                to: place(ends[1]),
                color: color(at * 2),
            });
        }
    }
    let camera = shown.camera.and_then(|camera| {
        let place = world.get::<FixedMatrix>(camera)?.0;
        Some((place, *world.get::<Camera>(camera)?))
    });
    let height = world.resource::<WindowState>();
    let height = height.height as f32 / height.scale_factor.max(0.1);
    let mut made = Vec::new();
    if let Some((camera, about)) = camera {
        for (id, set) in &shown.points {
            if let Some(thing) = shown.things.get(id).filter(|thing| thing.visible) {
                let mesh = point_mesh(set, thing.matrix, camera, about.projection, height);
                made.push((set.mesh, mesh));
            }
        }
    }
    world.resource_mut::<Lines>().0.extend(lines);
    let mut meshes = world.resource_mut::<Assets<Mesh>>();
    for (handle, mesh) in made {
        meshes.set(handle, mesh);
    }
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
