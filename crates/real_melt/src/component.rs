//! Things that melt as part of a game: what is shown of them, and what heats
//! them.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use bevy_ecs::prelude::*;
use real_engine::background::{each, Task, Worker};
use real_engine::cells::MeshPool;
use real_engine::prelude::*;
use real_engine::transform::world_matrix;
use serde::{Deserialize, Serialize};

use crate::body::Body;
use crate::heat::{Hit, Melt, Nature};
use crate::shape::{shape, Shape};

/// Heat melts it. Everything that this object and those below it show takes
/// part, except characters with bones and flat things without an inside.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct Meltable {
    /// How many cells the longest side is divided into. More make finer holes
    /// and take more time.
    pub detail: u32,
    /// Harder things melt more slowly. 1 is rock.
    pub hardness: f32,
    /// How quickly it gets cold again.
    pub cooling: f32,
    /// How quickly heat goes through it.
    pub spreading: f32,
    /// How much of it runs down.
    pub dripping: f32,
    /// The color where it broke open.
    pub inside: Vec4,
    /// How strong hot places shine.
    pub glow: f32,
    /// Things can fall into its holes and walk through them.
    pub solid: bool,
}

impl Meltable {
    pub const DETAIL: u32 = 64;
}

impl Default for Meltable {
    fn default() -> Self {
        Self {
            detail: Self::DETAIL,
            hardness: 1.0,
            cooling: 1.0,
            spreading: 1.0,
            dripping: 1.0,
            inside: srgb(0.42, 0.36, 0.33),
            glow: 1.0,
            solid: true,
        }
    }
}

/// One block of something that melts, on an object below the one with the mesh.
/// It comes when rock is gone for the first time and is replaced whenever the
/// shape changes.
#[derive(Component, Clone)]
pub struct MeltPart {
    pub shape: Arc<Shape>,
}

/// On the object with the [`Meltable`]: some of it is gone, so it no longer has
/// the shape it had.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Carved;

/// Small pieces that lost their hold in this frame, in the world.
#[derive(Resource, Debug, Clone, Default)]
pub struct Crumbs(pub Vec<Vec3>);

/// Heat along a line in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Heat {
    pub from: Vec3,
    pub to: Vec3,
    pub radius: f32,
    /// How much hotter it gets in the middle. Rock softens at 1.5, and nothing
    /// gets hotter than 3. For a beam, multiply it with the time that passed.
    pub heat: f32,
    /// Share of the heat at the end of the line.
    pub end: f32,
    /// Rock that is gone at once: 1 leaves a hole.
    pub melt: f32,
}

impl Heat {
    pub fn ball(at: Vec3, radius: f32, heat: f32) -> Self {
        Self {
            from: at,
            to: at,
            radius,
            heat,
            end: 1.0,
            melt: 0.0,
        }
    }
}

/// A place on something that melts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Found {
    /// The one with the [`Meltable`].
    pub entity: Entity,
    pub at: Vec3,
    pub normal: Vec3,
    pub distance: f32,
}

/// One step of the heat.
const STEP: f32 = 1.0 / 30.0;
/// How often what is solid follows, in seconds.
const SOLID_AFTER: f32 = 0.2;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    mesh: Handle<Mesh>,
    version: u64,
    cells: u32,
    /// The bits of its size in the world.
    scale: [u32; 3],
}

impl Key {
    fn scale(&self) -> Vec3 {
        Vec3::from(self.scale.map(f32::from_bits))
    }
}

struct Making {
    key: Key,
    mesh: Arc<Mesh>,
    made: Option<Arc<Body>>,
}

impl Task for Making {
    fn step(&mut self) -> bool {
        self.made = make_body(&self.key, &self.mesh);
        true
    }
}

fn make_body(key: &Key, mesh: &Mesh) -> Option<Arc<Body>> {
    let scale = key.scale();
    let mut mesh = Mesh {
        vertices: mesh.vertices.clone(),
        indices: mesh.indices.clone(),
        ..Default::default()
    };
    for vertex in &mut mesh.vertices {
        vertex.position = (Vec3::from(vertex.position) * scale).into();
        let normal = Vec3::from(vertex.normal) / scale;
        vertex.normal = normal.normalize_or(Vec3::Y).into();
    }
    Body::new(&mesh, key.cells).map(Arc::new)
}

/// The usual material, the color inside and the glow.
type Look = (Handle<Material>, [u32; 5]);

/// What is needed once for all things that look the same.
#[derive(Resource, Default)]
struct Shared {
    /// `None` for what has no inside.
    bodies: HashMap<Key, Option<Arc<Body>>>,
    asked: HashSet<Key>,
    worker: Worker<Making>,
    /// What melts looks like, with the version that it was made from.
    materials: HashMap<Look, (Handle<Material>, Option<u64>)>,
    /// Shown in place of the mesh of what melts.
    nothing: Option<Handle<Mesh>>,
}

struct Part {
    entity: Entity,
    mesh: Option<Handle<Mesh>>,
    shape: Arc<Shape>,
}

struct Melting {
    melt: Melt,
    parts: HashMap<usize, Part>,
    material: Handle<Material>,
    has_image: bool,
    clock: f32,
    solid_clock: f32,
    /// Blocks that are not solid yet the way they look.
    solid: BTreeSet<usize>,
    is_solid: bool,
}

/// One mesh of something that melts.
struct Piece {
    owner: Entity,
    key: Key,
    melting: Option<Melting>,
}

/// Taken out while it is worked on.
#[derive(Component)]
struct State(Option<Box<Piece>>);

/// Shows a block of something that melts.
#[derive(Component)]
struct IsPart;

type Pool = MeshPool<Meltable>;

/// In `PostUpdate`: heat spreads and shapes change. Heat that comes before it
/// counts in the same frame.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeltSet;

pub fn plugin(app: &mut App) {
    app.world.init_resource::<Shared>();
    app.world.init_resource::<Pool>();
    app.world.init_resource::<Crumbs>();
    let step = go_on.in_set(MeltSet).before(EngineSet::Transforms);
    app.add_systems(Stage::PostUpdate, step);
}

/// The meshes of a thing, with their objects.
fn meshes_of(world: &World, owner: Entity) -> Vec<Entity> {
    let mut found = Vec::new();
    let mut open = vec![owner];
    while let Some(entity) = open.pop() {
        let Ok(object) = world.get_entity(entity) else {
            continue;
        };
        let is_other = object.contains::<Meltable>() || object.contains::<IsPart>();
        if entity != owner && is_other {
            continue;
        }
        if object.contains::<MeshRenderer>() {
            found.push(entity);
        }
        open.extend(object.get::<Children>().into_iter().flatten().copied());
    }
    found
}

/// The size of an object in the world. One that is only a little different is
/// the same: turning things leaves small errors.
fn scale_of(world: &World, entity: Entity) -> Vec3 {
    let matrix = world_matrix(world, entity);
    let size = |axis: Vec4| axis.truncate().length();
    let scale = Vec3::new(
        size(matrix.x_axis),
        size(matrix.y_axis),
        size(matrix.z_axis),
    );
    (scale * 1024.0).round().max(Vec3::ONE) / 1024.0
}

/// Turns places on a mesh, in meters, into places in the world.
fn frame_of(world: &World, entity: Entity, key: &Key) -> Mat4 {
    world_matrix(world, entity) * Mat4::from_scale(1.0 / key.scale())
}

fn key_of(world: &World, entity: Entity, mesh: Handle<Mesh>, detail: u32) -> Option<Key> {
    let meshes = world.resource::<Assets<Mesh>>();
    let shape = meshes.get(mesh)?;
    if shape.indices.is_empty() || shape.skin.is_some() {
        return None;
    }
    let share = match world.get_resource::<Quality>().map(|quality| quality.level) {
        Some(QualityLevel::Lowest) => 0.55,
        Some(QualityLevel::Low) => 0.65,
        Some(QualityLevel::Medium) => 0.82,
        _ => 1.0,
    };
    Some(Key {
        mesh,
        version: meshes.version(mesh)?,
        cells: (detail as f32 * share).round() as u32,
        scale: scale_of(world, entity).to_array().map(f32::to_bits),
    })
}

/// The shape of a mesh in cells, made at once if it has to be.
fn body_of(world: &mut World, key: Key) -> Option<Arc<Body>> {
    if let Some(known) = world.resource::<Shared>().bodies.get(&key) {
        return known.clone();
    }
    let mesh = world.resource::<Assets<Mesh>>().get(key.mesh)?;
    let made = make_body(&key, mesh);
    let mut shared = world.resource_mut::<Shared>();
    shared.bodies.insert(key, made.clone());
    made
}

/// The material that something gets when it melts.
fn material_of(world: &mut World, usual: Handle<Material>, look: &Meltable) -> Handle<Material> {
    let version = world.resource::<Assets<Material>>().version(usual);
    let inside = look.inside.to_array();
    let values = [inside[0], inside[1], inside[2], inside[3], look.glow];
    let key = (usual, values.map(f32::to_bits));
    let known = world.resource::<Shared>().materials.get(&key).copied();
    if let Some((made, from)) = known {
        if from == version {
            return made;
        }
    }
    let mut materials = world.resource_mut::<Assets<Material>>();
    let plain = Material::lit(Vec4::ONE);
    let material = materials.get(usual).unwrap_or(&plain);
    let material = material.melting(look.inside, look.glow);
    let made = match known {
        Some((made, _)) => {
            materials.set(made, material);
            made
        }
        None => materials.add(material),
    };
    let mut shared = world.resource_mut::<Shared>();
    shared.materials.insert(key, (made, version));
    made
}

fn all(world: &mut World) -> Vec<(Entity, Meltable)> {
    let mut query = world.query::<(Entity, &Meltable)>();
    query.iter(world).map(|(e, m)| (e, *m)).collect()
}

fn go_on(world: &mut World) {
    let delta = world.resource::<Time>().delta;
    let things = all(world);
    if things.is_empty() && world.resource::<Pool>().owners().is_empty() {
        let mut shared = world.resource_mut::<Shared>();
        if !shared.bodies.is_empty() {
            shared.bodies.clear();
        }
        return;
    }
    world.resource_mut::<Crumbs>().0.clear();
    prepare(world, &things);
    for (owner, meltable) in things {
        let is_carved = world.get::<Carved>(owner).is_some();
        for entity in meshes_of(world, owner) {
            let state = world.get_mut::<State>(entity);
            let Some(mut piece) = state.and_then(|mut state| state.0.take()) else {
                continue;
            };
            if is_carved && meltable.solid && piece.melting.is_none() {
                // The thing as a whole is no longer solid the way it was.
                piece.start(world, entity, &meltable);
            }
            if piece.melting.is_some() {
                piece.go_on(world, entity, &meltable, delta);
            }
            if let Some(mut state) = world.get_mut::<State>(entity) {
                state.0 = Some(piece);
            }
        }
    }
}

/// Gets everything ready that would take long at the first hit, and notices
/// what is new or gone.
fn prepare(world: &mut World, things: &[(Entity, Meltable)]) {
    let finished = world.resource_mut::<Shared>().worker.collect(4.0);
    for done in finished {
        let mut shared = world.resource_mut::<Shared>();
        shared.asked.remove(&done.task.key);
        let made = done.task.made.filter(|_| !done.broken);
        shared.bodies.entry(done.task.key).or_insert(made);
    }
    let mut there = HashSet::new();
    for (owner, meltable) in things {
        for entity in meshes_of(world, *owner) {
            there.insert(entity);
            follow(world, entity, *owner, meltable);
        }
    }
    let mut states = world.query_filtered::<Entity, With<State>>();
    let gone: Vec<Entity> = states
        .iter(world)
        .filter(|entity| !there.contains(entity))
        .collect();
    for entity in gone {
        if let Some(mut state) = world.get_mut::<State>(entity) {
            if let Some(piece) = state.0.take() {
                piece.end(world, entity);
            }
        }
        world.entity_mut(entity).remove::<State>();
    }
    for owner in world.resource::<Pool>().owners() {
        if world.get::<State>(owner).is_none() {
            Pool::release(world, owner);
        }
    }
}

/// Brings what is known about a mesh in line with its object.
fn follow(world: &mut World, entity: Entity, owner: Entity, meltable: &Meltable) {
    let Some(renderer) = world.get::<MeshRenderer>(entity).copied() else {
        return;
    };
    let nothing = world.resource::<Shared>().nothing;
    if let Some(state) = world.get::<State>(entity) {
        let melting = state.0.as_ref().filter(|piece| piece.melting.is_some());
        // Until its first picture it still has its own.
        let is_own = |mesh| Some(renderer.mesh) == nothing || renderer.mesh == mesh;
        if melting.is_some_and(|piece| is_own(piece.key.mesh)) {
            return;
        }
        let is_melting = melting.is_some();
        if is_melting {
            // Somebody gave it another mesh.
            let piece = world.get_mut::<State>(entity).and_then(|mut s| s.0.take());
            if let Some(piece) = piece {
                piece.end(world, entity);
            }
            world.entity_mut(entity).insert(renderer);
        }
    }
    let Some(key) = key_of(world, entity, renderer.mesh, meltable.detail) else {
        return;
    };
    let known = world
        .get::<State>(entity)
        .and_then(|state| state.0.as_ref());
    if known.is_some_and(|piece| piece.key == key && piece.owner == owner) {
        return;
    }
    let piece = Piece {
        owner,
        key,
        melting: None,
    };
    world
        .entity_mut(entity)
        .insert(State(Some(Box::new(piece))));
    material_of(world, renderer.material, meltable);
    let mesh = world.resource::<Assets<Mesh>>().get_shared(key.mesh);
    let mut shared = world.resource_mut::<Shared>();
    if shared.bodies.contains_key(&key) || !shared.asked.insert(key) {
        return;
    }
    if let Some(mesh) = mesh {
        let made = None;
        shared.worker.add(Making { key, mesh, made });
    }
}

impl Piece {
    /// Goes over from the usual mesh to one that can change. Says whether that
    /// is possible.
    fn start(&mut self, world: &mut World, entity: Entity, meltable: &Meltable) -> bool {
        if self.melting.is_some() {
            return true;
        }
        let Some(body) = body_of(world, self.key) else {
            return false;
        };
        let Some(renderer) = world.get::<MeshRenderer>(entity).copied() else {
            return false;
        };
        let materials = world.resource::<Assets<Material>>();
        let has_image = materials.get(renderer.material).is_some_and(|material| {
            let images = [
                material.texture,
                material.normal_texture,
                material.surface_texture,
                material.emissive_texture,
            ];
            images.iter().any(Option::is_some)
        });
        let seed = (entity.index_u32() % 1000) as f32 * 7.31;
        let mut melt = Melt::new(body, seed);
        melt.changed.extend(0..melt.block_count());
        self.melting = Some(Melting {
            melt,
            parts: HashMap::new(),
            material: material_of(world, renderer.material, meltable),
            has_image,
            clock: 0.0,
            solid_clock: 0.0,
            solid: BTreeSet::new(),
            is_solid: false,
        });
        world.resource_mut::<Pool>().add_owner(entity);
        true
    }

    /// Shows the usual mesh again.
    fn end(self, world: &mut World, entity: Entity) {
        let Some(melting) = self.melting else {
            return;
        };
        for part in melting.parts.into_values() {
            world.try_despawn(part.entity).ok();
        }
        Pool::release(world, entity);
        if let Some(mut renderer) = world.get_mut::<MeshRenderer>(entity) {
            renderer.mesh = self.key.mesh;
        }
    }

    fn go_on(&mut self, world: &mut World, entity: Entity, meltable: &Meltable, delta: f32) {
        let owner = self.owner;
        let Some(melting) = &mut self.melting else {
            return;
        };
        let (scale, matrix) = (self.key.scale(), frame_of(world, entity, &self.key));
        let mut has_stepped = false;
        if melting.melt.is_hot() {
            let nature = nature_of(meltable);
            melting.clock += delta;
            let down = matrix.transpose().transform_vector3(Vec3::NEG_Y);
            melting.melt.set_down(down);
            for _ in 0..2 {
                if melting.clock >= STEP {
                    melting.clock -= STEP;
                    melting.melt.step(STEP, &nature);
                    has_stepped = true;
                }
            }
            // A slow computer gets slower heat, not even slower pictures.
            melting.clock = melting.clock.min(STEP);
        }
        // One picture for the heat, the next for the shape.
        let is_first = melting.parts.is_empty();
        if is_first || !has_stepped || delta > STEP * 0.7 {
            melting.show(world, entity, scale);
        }
        melting.solid_clock += delta;
        let is_due = melting.solid_clock > SOLID_AFTER || !melting.melt.is_hot();
        if !is_due || melting.solid.is_empty() {
            return;
        }
        melting.solid_clock = 0.0;
        let grid = melting.melt.body.grid;
        let crumbs = melting.melt.drop_crumbs().into_iter();
        let crumbs = crumbs.map(|at| matrix.transform_point3(grid.place(at)));
        world.resource_mut::<Crumbs>().0.extend(crumbs);
        melting.make_solid(world, owner);
    }
}

fn nature_of(meltable: &Meltable) -> Nature {
    Nature {
        hardness: meltable.hardness,
        cooling: meltable.cooling,
        spreading: meltable.spreading,
        dripping: meltable.dripping,
    }
}

impl Melting {
    /// Shows what changed.
    fn show(&mut self, world: &mut World, entity: Entity, scale: Vec3) {
        let changed = std::mem::take(&mut self.melt.changed);
        let mut warm = std::mem::take(&mut self.melt.warm);
        if changed.is_empty() && warm.is_empty() {
            return;
        }
        let is_first = self.parts.is_empty();
        let blocks: Vec<usize> = changed.into_iter().collect();
        let (melt, has_image) = (&self.melt, self.has_image);
        let shapes = each(blocks.len(), |index| shape(melt, blocks[index], has_image));
        for (block, shape) in blocks.into_iter().zip(shapes) {
            warm.remove(&block);
            let was_there = self.parts.contains_key(&block);
            if was_there || !shape.is_empty() {
                self.solid.insert(block);
            }
            if shape.is_empty() {
                if let Some(mut part) = self.parts.remove(&block) {
                    Pool::give_back(world, entity, &mut part.mesh);
                    world.try_despawn(part.entity).ok();
                }
                continue;
            }
            let shape = Arc::new(shape);
            let part = self.parts.entry(block).or_insert_with(|| {
                let place = Transform::default().with_scale(1.0 / scale);
                Part {
                    entity: world
                        .spawn((IsPart, Generated, place, ChildOf(entity)))
                        .id(),
                    mesh: None,
                    shape: shape.clone(),
                }
            });
            part.shape = shape;
            send(world, entity, part, self.material);
        }
        for block in warm {
            if let Some(part) = self.parts.get_mut(&block) {
                Arc::make_mut(&mut part.shape).warm(&self.melt);
                send(world, entity, part, self.material);
            }
        }
        if is_first {
            let known = world.resource::<Shared>().nothing;
            let nothing = known.unwrap_or_else(|| {
                let mut meshes = world.resource_mut::<Assets<Mesh>>();
                let made = meshes.add(Mesh::default());
                world.resource_mut::<Shared>().nothing = Some(made);
                made
            });
            if let Some(mut renderer) = world.get_mut::<MeshRenderer>(entity) {
                renderer.mesh = nothing;
            }
        }
    }

    /// Tells the physics about the shape, once some of the rock is gone.
    fn make_solid(&mut self, world: &mut World, owner: Entity) {
        if !self.is_solid && world.get::<Carved>(owner).is_none() {
            if self.melt.gone() <= 0.0 {
                self.solid.clear();
                return;
            }
            world.entity_mut(owner).insert(Carved);
        }
        let blocks = std::mem::take(&mut self.solid);
        let first = !std::mem::replace(&mut self.is_solid, true);
        for (block, part) in &self.parts {
            if first || blocks.contains(block) {
                let shape = part.shape.clone();
                world.entity_mut(part.entity).insert(MeltPart { shape });
            }
        }
    }
}

fn send(world: &mut World, owner: Entity, part: &mut Part, material: Handle<Material>) {
    let had = part.mesh;
    Pool::put(world, owner, &mut part.mesh, part.shape.mesh());
    if had != part.mesh {
        if let Some(mesh) = part.mesh {
            let renderer = MeshRenderer { mesh, material };
            world.entity_mut(part.entity).insert(renderer);
        }
    }
}

// ------------------------------------------------------- for games and scripts

/// Calls `work` with every mesh that can melt, and what turns places on it into
/// places in the world. Only those below `only`, if there is one.
fn visit(
    world: &mut World,
    only: Option<Entity>,
    mut work: impl FnMut(&mut World, Entity, &Meltable, &mut Piece, Mat4),
) {
    for (owner, meltable) in all(world) {
        if only.is_some_and(|only| only != owner) {
            continue;
        }
        for entity in meshes_of(world, owner) {
            follow(world, entity, owner, &meltable);
            let state = world.get_mut::<State>(entity);
            let Some(mut piece) = state.and_then(|mut state| state.0.take()) else {
                continue;
            };
            let matrix = frame_of(world, entity, &piece.key);
            work(world, entity, &meltable, &mut piece, matrix);
            if let Some(mut state) = world.get_mut::<State>(entity) {
                state.0 = Some(piece);
            }
        }
    }
}

/// Whether a line comes near the mesh at all, without knowing its inside.
fn may_reach(world: &World, piece: &Piece, matrix: Mat4, from: Vec3, to: Vec3, room: f32) -> bool {
    if let Some(known) = world.resource::<Shared>().bodies.get(&piece.key) {
        let Some(body) = known else {
            return false;
        };
        let grid = &body.grid;
        let half = (grid.size - 1).as_vec3() * 0.5;
        let middle = matrix.transform_point3(grid.place(half));
        let way = to - from;
        let along = (middle - from).dot(way) / way.length_squared().max(1e-9);
        let near = from + way * along.clamp(0.0, 1.0);
        return near.distance(middle) <= half.length() * grid.cell + room;
    }
    true
}

/// Heats everything along a line. Says whether it reached something that can
/// melt.
pub fn heat(world: &mut World, heat: &Heat) -> bool {
    let mut has_hit = false;
    let is_fine = heat.from.is_finite() && heat.to.is_finite() && heat.radius > 0.0;
    if !is_fine || !(heat.heat + heat.melt).is_finite() {
        return false;
    }
    visit(world, None, |world, entity, meltable, piece, matrix| {
        if !may_reach(world, piece, matrix, heat.from, heat.to, heat.radius) {
            return;
        }
        let Some(body) = body_of(world, piece.key) else {
            return;
        };
        let into = matrix.inverse();
        let (from, to) = (
            into.transform_point3(heat.from),
            into.transform_point3(heat.to),
        );
        let density = match &piece.melting {
            Some(melting) => &melting.melt.density,
            None => &body.depth,
        };
        if !body.is_near(density, from, to, heat.radius) || !piece.start(world, entity, meltable) {
            return;
        }
        if let Some(melting) = &mut piece.melting {
            let hit = Hit {
                from,
                to,
                radius: heat.radius,
                heat: heat.heat.max(0.0),
                end: heat.end,
                melt: heat.melt.max(0.0),
            };
            melting.melt.add(&hit, &nature_of(meltable));
            has_hit = true;
        }
    });
    has_hit
}

/// The first thing on a line that can melt, seen through its holes.
pub fn ray(world: &mut World, from: Vec3, way: Vec3, far: f32) -> Option<Found> {
    let way = way.try_normalize()?;
    let mut nearest: Option<Found> = None;
    visit(world, None, |world, _, _, piece, matrix| {
        let far = nearest.map_or(far, |found| found.distance);
        if !may_reach(world, piece, matrix, from, from + way * far, 0.0) {
            return;
        }
        let Some(body) = body_of(world, piece.key) else {
            return;
        };
        let into = matrix.inverse();
        let grid = &body.grid;
        let start = grid.cells_at(into.transform_point3(from));
        let own = into.transform_vector3(way).normalize_or(Vec3::Y);
        let density = match &piece.melting {
            Some(melting) => &melting.melt.density,
            None => &body.depth,
        };
        if let Some((distance, normal)) = body.ray(density, start, own, far / grid.cell) {
            let distance = distance * grid.cell;
            if distance < far {
                nearest = Some(Found {
                    entity: piece.owner,
                    at: from + way * distance,
                    normal: matrix.transform_vector3(normal).normalize_or(-way),
                    distance,
                });
            }
        }
    });
    nearest
}

/// The thing with the [`Meltable`] that an object belongs to.
pub fn owner_of(world: &World, object: Entity) -> Option<Entity> {
    let above = |entity: &Entity| world.get::<ChildOf>(*entity).map(ChildOf::parent);
    let mut chain = std::iter::successors(Some(object), above);
    chain.find(|entity| world.get::<Meltable>(*entity).is_some())
}

/// How hot things are around a place: 0 is cold, rock softens at 1.5, and 3 is
/// white hot.
pub fn temperature(world: &mut World, at: Vec3) -> f32 {
    let mut hottest = 0.0f32;
    visit(world, None, |_, _, _, piece, matrix| {
        if let Some(melting) = &piece.melting {
            let grid = &melting.melt.body.grid;
            let at = grid.cells_at(matrix.inverse().transform_point3(at));
            let high = (grid.size - 1).as_vec3();
            if at.cmpge(Vec3::ZERO).all() && at.cmple(high).all() {
                hottest = hottest.max(grid.sample(&melting.melt.heat, at));
            }
        }
    });
    hottest
}

/// Share of a thing that is gone, from 0 to 1.
pub fn gone(world: &mut World, thing: Entity) -> f32 {
    let (mut gone, mut whole) = (0.0, 0.0);
    visit(world, Some(thing), |world, _, _, piece, _| {
        if let Some(body) = body_of(world, piece.key) {
            let size = body.inside as f32 * body.grid.cell.powi(3);
            whole += size;
            if let Some(melting) = &piece.melting {
                gone += melting.melt.gone() * size;
            }
        }
    });
    gone / f32::max(whole, 1e-9)
}

/// Whether some of a thing is still hot. `None` asks about everything.
pub fn is_hot(world: &mut World, thing: Option<Entity>) -> bool {
    let mut is_hot = false;
    visit(world, thing, |_, _, _, piece, _| {
        let melting = piece.melting.as_ref();
        is_hot |= melting.is_some_and(|melting| melting.melt.is_hot());
    });
    is_hot
}

/// Makes things whole and cold again. `None` stands for everything.
pub fn restore(world: &mut World, thing: Option<Entity>) {
    visit(world, thing, |world, entity, _, piece, _| {
        let (owner, key) = (piece.owner, piece.key);
        let fresh = Piece {
            owner,
            key,
            melting: None,
        };
        std::mem::replace(piece, fresh).end(world, entity);
        world.entity_mut(owner).remove::<Carved>();
    });
}
