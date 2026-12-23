//! Ground as part of a game: what is shown of it, and what changes it.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use bevy_ecs::prelude::*;
use real_engine::prelude::*;
use web_time::{Duration, Instant};

use crate::brush::{Brush, Form};
use crate::grass::{self, PATCH_COUNT};
use crate::mesher::{self, Shape, MARGIN, SKY_REACH};
use crate::volume::{Layer, Region, Volume, SIDE};

/// Ground made of volume. It stands around the object, which should not be
/// turned or stretched.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(Transform)]
pub struct Terrain {
    pub volume: Handle<Volume>,
    /// Usually one with [`Surface::Terrain`].
    pub material: Handle<Material>,
    /// What grows on green places, usually one with [`Surface::Grass`].
    pub grass: Option<Handle<Material>>,
    /// In meters.
    pub grass_height: f32,
    /// Blades on each square meter.
    pub grass_amount: f32,
    /// Things can stand on it and bump into it.
    pub solid: bool,
    pub friction: f32,
}

impl Terrain {
    pub const GRASS_HEIGHT: f32 = 0.42;
    pub const GRASS_AMOUNT: f32 = 45.0;
    pub const FRICTION: f32 = 0.8;

    pub fn new(volume: Handle<Volume>, material: Handle<Material>) -> Self {
        Self {
            volume,
            material,
            grass: None,
            grass_height: Self::GRASS_HEIGHT,
            grass_amount: Self::GRASS_AMOUNT,
            solid: true,
            friction: Self::FRICTION,
        }
    }

    pub fn with_grass(mut self, grass: Handle<Material>) -> Self {
        self.grass = Some(grass);
        self
    }
}

/// One block of ground, on an object below the one with the [`Terrain`]. It is
/// replaced whenever the shape changes.
#[derive(Component, Clone)]
pub struct TerrainPart {
    pub shape: Arc<Shape>,
    pub solid: bool,
    pub friction: f32,
}

/// How many versions of a block there are, from fine to simple.
const LEVELS: usize = 3;
/// How many cells become one in each of them.
const STEP: [i32; LEVELS] = [1, 2, 4];
/// From how many blocks away the next one is shown.
const LEVEL_FROM: [f32; LEVELS] = [0.0, 3.0, 7.0];
/// The same for grass: all of it, a part of it, nothing.
const GRASS_FROM: [f32; 2] = [2.0, 5.5];
/// In the distance, one of so many blades is left, and wider.
const GRASS_LEFT: usize = 4;
/// It has to get so much closer or further before anything is exchanged, so
/// that nothing goes back and forth.
const STAY: f32 = 0.15;
/// Light in caves may be a little late. This is how long is spent on it in each
/// picture, and how many pictures it waits after a change.
const LIGHT_FOR: Duration = Duration::from_millis(2);
const LIGHT_WAITS: u32 = 8;

#[derive(Default)]
struct Patch {
    shown: Option<(Entity, usize)>,
    /// With all blades, and with few.
    meshes: [Option<Handle<Mesh>>; 2],
    fingerprint: u64,
    is_empty: bool,
}

struct Part {
    entity: Entity,
    shape: Arc<Shape>,
    levels: [Option<Handle<Mesh>>; LEVELS],
    shown: usize,
    patches: [Patch; PATCH_COUNT],
}

/// What a [`Terrain`] looks like right now.
struct Shown {
    /// As long as nobody digs, this is the same as the asset.
    volume: Volume,
    /// As it was when the scene started, to know what was dug.
    start: Volume,
    version: Option<u64>,
    settings: Terrain,
    material_version: Option<u64>,
    /// Where it is in the world.
    matrix: Mat4,
    parts: HashMap<usize, Part>,
    changed: BTreeSet<usize>,
    dim: BTreeSet<usize>,
    waited: u32,
    dug: bool,
}

/// Taken out while it is worked on.
#[derive(Component)]
struct State(Option<Box<Shown>>);

/// Meshes are never taken away, so those of blocks that are gone are used again.
#[derive(Resource, Default)]
struct Spare {
    free: Vec<Handle<Mesh>>,
    used: HashMap<Entity, Vec<Handle<Mesh>>>,
}

pub fn plugin(app: &mut App) {
    app.world.init_resource::<Assets<Volume>>();
    app.world.init_resource::<Spare>();
    app.add_systems(Stage::PostUpdate, show.before(EngineSet::Transforms));
}

fn show(world: &mut World) {
    let mut cameras = world.query::<(&Camera, &GlobalTransform)>();
    let eyes = cameras.iter(world);
    let eye = eyes
        .filter(|(camera, _)| matches!(camera.projection, Projection::Perspective { .. }))
        .map(|(_, place)| place.0.w_axis.truncate())
        .next();
    refresh(world, eye);
}

/// Brings what is shown in line with the ground, seen from `eye`. Games do this
/// by themselves, tools call it before they draw. Says whether some of it is
/// left for the next time.
pub fn refresh(world: &mut World, eye: Option<Vec3>) -> bool {
    let mut all = world.query::<(Entity, &Terrain)>();
    let all: Vec<(Entity, Terrain)> = all.iter(world).map(|(e, t)| (e, *t)).collect();
    forget_gone(world);
    let mut is_busy = false;
    for (entity, terrain) in all {
        let Some(mut shown) = take(world, entity, &terrain) else {
            continue;
        };
        shown.follow(world, entity, &terrain);
        shown.build(world, entity);
        shown.light(world, eye);
        shown.choose(world, entity, eye);
        is_busy |= !shown.dim.is_empty();
        world.entity_mut(entity).insert(State(Some(shown)));
    }
    is_busy
}

/// Collects the meshes of ground that was removed.
fn forget_gone(world: &mut World) {
    let spare = world.resource::<Spare>();
    let owners: Vec<Entity> = spare.used.keys().copied().collect();
    for entity in owners {
        let known = world.get_entity(entity).ok();
        if known.is_some_and(|entity| entity.contains::<Terrain>()) {
            continue;
        }
        // The object may still be there without the component.
        let state = world.get_mut::<State>(entity).and_then(|mut s| s.0.take());
        for part in state
            .into_iter()
            .flat_map(|shown| shown.parts.into_values())
        {
            world.try_despawn(part.entity).ok();
        }
        if let Ok(mut entity) = world.get_entity_mut(entity) {
            entity.remove::<State>();
        }
        let used = world.resource_mut::<Spare>().used.remove(&entity);
        for mesh in used.unwrap_or_default() {
            world
                .resource_mut::<Assets<Mesh>>()
                .set(mesh, Mesh::default());
            world.resource_mut::<Spare>().free.push(mesh);
        }
    }
}

/// What is shown of an object, made from its asset the first time.
fn take(world: &mut World, entity: Entity, terrain: &Terrain) -> Option<Box<Shown>> {
    if let Some(mut state) = world.get_mut::<State>(entity) {
        return state.0.take();
    }
    let volume = world.resource::<Assets<Volume>>().get(terrain.volume)?;
    let volume = volume.clone();
    let blocks = 0..volume.content.len();
    let shown = Shown {
        version: world.resource::<Assets<Volume>>().version(terrain.volume),
        settings: *terrain,
        material_version: None,
        matrix: world_matrix(world, entity),
        parts: HashMap::new(),
        changed: blocks.collect(),
        dim: BTreeSet::new(),
        waited: 0,
        dug: false,
        start: volume.clone(),
        volume,
    };
    world
        .resource_mut::<Spare>()
        .used
        .entry(entity)
        .or_default();
    Some(Box::new(shown))
}

fn world_matrix(world: &World, entity: Entity) -> Mat4 {
    let own = |entity| {
        world
            .get::<Transform>(entity)
            .map_or(Mat4::IDENTITY, |own| own.matrix())
    };
    let mut matrix = own(entity);
    let mut current = entity;
    while let Some(parent) = world.get::<ChildOf>(current) {
        current = parent.parent();
        matrix = own(current) * matrix;
    }
    matrix
}

/// Puts a mesh into a place that is free or already belongs to it.
fn put(world: &mut World, owner: Entity, place: &mut Option<Handle<Mesh>>, mesh: Mesh) {
    if place.is_none() {
        *place = world.resource_mut::<Spare>().free.pop();
        if let Some(mesh) = *place {
            keep(world, owner, mesh);
        }
    }
    let mut meshes = world.resource_mut::<Assets<Mesh>>();
    match *place {
        Some(place) => meshes.set(place, mesh),
        None => {
            let made = meshes.add(mesh);
            *place = Some(made);
            keep(world, owner, made);
        }
    }
}

fn keep(world: &mut World, owner: Entity, mesh: Handle<Mesh>) {
    let mut spare = world.resource_mut::<Spare>();
    spare.used.entry(owner).or_default().push(mesh);
}

/// Gives back meshes that show something old, or belong to nothing any more.
fn give_back(world: &mut World, owner: Entity, place: &mut Option<Handle<Mesh>>) {
    let Some(mesh) = place.take() else {
        return;
    };
    world
        .resource_mut::<Assets<Mesh>>()
        .set(mesh, Mesh::default());
    let mut spare = world.resource_mut::<Spare>();
    if let Some(used) = spare.used.get_mut(&owner) {
        used.retain(|other| *other != mesh);
    }
    spare.free.push(mesh);
}

/// The level for something so many blocks away, when `now` is shown.
fn level_for(far: f32, from: &[f32], now: usize) -> usize {
    let level = |far: f32| from.iter().filter(|from| far >= **from).count();
    let (near, away) = (level(far * (1.0 - STAY)), level(far * (1.0 + STAY)));
    now.clamp(near, away)
}

impl Shown {
    fn blocks_in(&self, region: Region) -> impl Iterator<Item = usize> + '_ {
        let blocks = Region {
            low: region.low >> 5,
            high: region.high >> 5,
        };
        blocks
            .iter()
            .filter_map(|block| self.volume.block_index(block))
    }

    fn touch(&mut self, region: Region) {
        let shapes: Vec<_> = self.blocks_in(region.grown(MARGIN)).collect();
        let lights: Vec<_> = self.blocks_in(region.grown(SKY_REACH)).collect();
        self.changed.extend(shapes);
        self.dim.extend(lights);
        self.waited = 0;
    }

    /// Where a block's first sample is.
    fn low_of(&self, block: usize) -> Vec3 {
        self.volume.place(self.volume.block_at(block) * SIDE)
    }

    /// Takes over what changed about the object and its assets.
    fn follow(&mut self, world: &mut World, entity: Entity, terrain: &Terrain) {
        let volumes = world.resource::<Assets<Volume>>();
        let version = volumes.version(terrain.volume);
        if version != self.version || terrain.volume != self.settings.volume {
            self.version = version;
            if let Some(volume) = volumes.get(terrain.volume).cloned() {
                match volume.is_alike(&self.volume) {
                    true => {
                        for region in volume.differences(&self.volume) {
                            self.touch(region);
                        }
                    }
                    false => {
                        for part in std::mem::take(&mut self.parts).into_values() {
                            drop_part(world, entity, part);
                        }
                        self.changed = (0..volume.content.len()).collect();
                        self.dim.clear();
                    }
                }
                self.start = volume.clone();
                self.volume = volume;
                self.dug = false;
            }
        }
        let materials = world.resource::<Assets<Material>>();
        let material_version = materials.version(terrain.material);
        let matrix = world_matrix(world, entity);
        let grows_anew = material_version != self.material_version
            || matrix != self.matrix
            || (terrain.grass_height, terrain.grass_amount, terrain.grass)
                != (
                    self.settings.grass_height,
                    self.settings.grass_amount,
                    self.settings.grass,
                );
        self.material_version = material_version;
        self.matrix = matrix;
        let before = std::mem::replace(&mut self.settings, *terrain);
        if (before.solid, before.friction, before.material)
            != (terrain.solid, terrain.friction, terrain.material)
        {
            for part in self.parts.values() {
                let mut entity = world.entity_mut(part.entity);
                entity.insert(TerrainPart {
                    shape: part.shape.clone(),
                    solid: terrain.solid,
                    friction: terrain.friction,
                });
                if let Some(mut renderer) = entity.get_mut::<MeshRenderer>() {
                    renderer.material = terrain.material;
                }
            }
        }
        if grows_anew {
            let blocks: Vec<usize> = self.parts.keys().copied().collect();
            for block in blocks {
                self.plant(world, entity, block);
            }
        }
    }

    /// Makes the blocks that changed anew. All at once, because a gap would open
    /// between a new one and an old one.
    fn build(&mut self, world: &mut World, entity: Entity) {
        if self.changed.is_empty() {
            return;
        }
        let blocks: Vec<usize> = std::mem::take(&mut self.changed).into_iter().collect();
        let volume = &self.volume;
        let shapes = crate::threads::each(blocks.len(), |index| {
            mesher::shape(volume, volume.block_at(blocks[index]))
        });
        for (block, shape) in blocks.into_iter().zip(shapes) {
            self.dim.remove(&block);
            if shape.is_empty() {
                if let Some(part) = self.parts.remove(&block) {
                    drop_part(world, entity, part);
                }
                continue;
            }
            let shape = Arc::new(shape);
            let solid = TerrainPart {
                shape: shape.clone(),
                solid: self.settings.solid,
                friction: self.settings.friction,
            };
            match self.parts.get_mut(&block) {
                Some(part) => {
                    part.shape = shape;
                    world.entity_mut(part.entity).insert(solid);
                }
                None => {
                    let place = Transform::from_translation(self.low_of(block));
                    let part = world.spawn((Generated, solid, place, ChildOf(entity))).id();
                    let part = Part {
                        entity: part,
                        shape,
                        levels: [None; LEVELS],
                        shown: 0,
                        patches: Default::default(),
                    };
                    self.parts.insert(block, part);
                }
            }
            self.show_anew(world, entity, block);
            self.plant(world, entity, block);
        }
    }

    /// Sends the level that is shown again. The others are made when they are
    /// needed.
    fn show_anew(&mut self, world: &mut World, owner: Entity, block: usize) {
        let material = self.settings.material;
        let Some(part) = self.parts.get_mut(&block) else {
            return;
        };
        for level in 0..LEVELS {
            if level != part.shown {
                give_back(world, owner, &mut part.levels[level]);
            }
        }
        let mesh = match part.shown {
            0 => part.shape.mesh(),
            level => part.shape.simpler(STEP[level]),
        };
        put(world, owner, &mut part.levels[part.shown], mesh);
        if let Some(mesh) = part.levels[part.shown] {
            world
                .entity_mut(part.entity)
                .insert(MeshRenderer { mesh, material });
        }
    }

    /// Grows the grass of a block, as far as it changed.
    fn plant(&mut self, world: &mut World, owner: Entity, block: usize) {
        let low = self.low_of(block);
        let Terrain {
            grass,
            grass_height,
            grass_amount,
            material,
            ..
        } = self.settings;
        let Some(part) = self.parts.get_mut(&block) else {
            return;
        };
        let roots = match grass.is_some() && grass_amount > 0.0 && grass_height > 0.0 {
            true => {
                let materials = world.resource::<Assets<Material>>();
                let usual = Material::terrain();
                let material = materials.get(material).unwrap_or(&usual);
                let low = self.matrix.transform_point3(low);
                let amount = grass_amount.min(400.0);
                grass::roots(&part.shape, material, low, self.volume.cell(), amount)
            }
            false => Default::default(),
        };
        for (patch, roots) in part.patches.iter_mut().zip(roots) {
            let fingerprint = grass::fingerprint(&roots) ^ grass_height.to_bits() as u64;
            patch.is_empty = roots.is_empty();
            if fingerprint == patch.fingerprint && !roots.is_empty() {
                continue;
            }
            patch.fingerprint = fingerprint;
            if patch.is_empty {
                for mesh in &mut patch.meshes {
                    give_back(world, owner, mesh);
                }
                continue;
            }
            put(
                world,
                owner,
                &mut patch.meshes[0],
                grass::mesh(&roots, grass_height),
            );
            let few = roots.iter().step_by(GRASS_LEFT);
            let few = few.map(|(place, size)| (*place, size * 1.35)).collect();
            put(
                world,
                owner,
                &mut patch.meshes[1],
                grass::mesh(&few, grass_height),
            );
        }
    }

    /// Finds anew how much of the sky blocks near a change see, a few at a time.
    fn light(&mut self, world: &mut World, eye: Option<Vec3>) {
        if self.dim.is_empty() {
            return;
        }
        self.waited += 1;
        if self.waited < LIGHT_WAITS {
            return;
        }
        let eye = self
            .matrix
            .inverse()
            .transform_point3(eye.unwrap_or_default());
        let half = Vec3::splat(SIDE as f32 * self.volume.cell() * 0.5);
        let mut waiting: Vec<usize> = self.dim.iter().copied().collect();
        waiting.sort_by(|a, b| {
            let far = |block: usize| (self.low_of(block) + half).distance_squared(eye);
            far(*a).total_cmp(&far(*b))
        });
        let started = Instant::now();
        for block in waiting {
            self.dim.remove(&block);
            let at = self.volume.block_at(block);
            let Some(part) = self.parts.get_mut(&block) else {
                continue;
            };
            let mut shape = Shape::clone(&part.shape);
            if shape.light(&self.volume, at) {
                part.shape = Arc::new(shape);
                let owner = world.get::<ChildOf>(part.entity).map(ChildOf::parent);
                if let Some(owner) = owner {
                    self.show_anew(world, owner, block);
                }
            }
            if started.elapsed() > LIGHT_FOR {
                return;
            }
        }
    }

    /// Shows simple versions of what is far away.
    fn choose(&mut self, world: &mut World, owner: Entity, eye: Option<Vec3>) {
        let wide = SIDE as f32 * self.volume.cell();
        let reach = world.resource::<Quality>().detail_reach().max(0.1);
        let eye = eye.map(|eye| self.matrix.inverse().transform_point3(eye));
        let far = |low: Vec3, size: Vec3| match eye {
            Some(eye) => (eye - eye.clamp(low, low + size)).length() / wide / reach,
            None => 0.0,
        };
        let lows: Vec<(usize, Vec3)> = self
            .parts
            .keys()
            .map(|at| (*at, self.low_of(*at)))
            .collect();
        let material = self.settings.material;
        for (block, low) in lows {
            let Some(part) = self.parts.get_mut(&block) else {
                continue;
            };
            let level = level_for(far(low, Vec3::splat(wide)), &LEVEL_FROM[1..], part.shown);
            if level != part.shown {
                part.shown = level;
                if part.levels[level].is_none() {
                    let mesh = match level {
                        0 => part.shape.mesh(),
                        _ => part.shape.simpler(STEP[level]),
                    };
                    put(world, owner, &mut part.levels[level], mesh);
                }
                if let Some(mesh) = part.levels[level] {
                    world
                        .entity_mut(part.entity)
                        .insert(MeshRenderer { mesh, material });
                }
            }
            for (index, patch) in part.patches.iter_mut().enumerate() {
                let side = wide / grass::PATCHES as f32;
                let index = index as i32;
                let corner = Vec3::new(
                    (index % grass::PATCHES) as f32 * side,
                    0.0,
                    (index / grass::PATCHES) as f32 * side,
                );
                let away = far(low + corner, Vec3::new(side, wide, side));
                let now = patch.shown.map_or(GRASS_FROM.len(), |(_, level)| level);
                let level = level_for(away, &GRASS_FROM, now);
                let wanted = match (patch.is_empty, self.settings.grass) {
                    (false, Some(material)) => patch
                        .meshes
                        .get(level)
                        .copied()
                        .flatten()
                        .map(|mesh| MeshRenderer { mesh, material }),
                    _ => None,
                };
                match (wanted, patch.shown) {
                    (None, None) => {}
                    (None, Some((entity, _))) => {
                        world.try_despawn(entity).ok();
                        patch.shown = None;
                    }
                    (Some(renderer), Some((entity, shown))) => {
                        let old = world.get::<MeshRenderer>(entity).copied();
                        let same = old.is_some_and(|old| {
                            (old.mesh, old.material) == (renderer.mesh, renderer.material)
                        });
                        if shown != level || !same {
                            world.entity_mut(entity).insert(renderer);
                            patch.shown = Some((entity, level));
                        }
                    }
                    (Some(renderer), None) => {
                        let blades = (Generated, renderer, ChildOf(part.entity));
                        patch.shown = Some((world.spawn(blades).id(), level));
                    }
                }
            }
        }
    }
}

fn drop_part(world: &mut World, owner: Entity, mut part: Part) {
    world.try_despawn(part.entity).ok();
    for level in &mut part.levels {
        give_back(world, owner, level);
    }
    for mesh in part.patches.iter_mut().flat_map(|patch| &mut patch.meshes) {
        give_back(world, owner, mesh);
    }
}

// ------------------------------------------------------- for games and scripts

/// Calls `work` with every ground in the world, and the matrix from the world
/// into it.
fn each(world: &mut World, mut work: impl FnMut(&mut Shown, Mat4)) {
    let mut all = world.query::<(Entity, &Terrain)>();
    let all: Vec<(Entity, Terrain)> = all.iter(world).map(|(e, t)| (e, *t)).collect();
    for (entity, terrain) in all {
        if let Some(mut shown) = take(world, entity, &terrain) {
            shown.matrix = world_matrix(world, entity);
            let inverse = shown.matrix.inverse();
            work(&mut shown, inverse);
            world.entity_mut(entity).insert(State(Some(shown)));
        }
    }
}

fn into(form: &Form, matrix: Mat4) -> Form {
    let place = |at| matrix.transform_point3(at);
    match *form {
        Form::Ball { at, radius } => Form::Ball {
            at: place(at),
            radius,
        },
        Form::Tunnel { from, to, radius } => Form::Tunnel {
            from: place(from),
            to: place(to),
            radius,
        },
        Form::Box { at, size } => Form::Box {
            at: place(at),
            size,
        },
    }
}

/// Whether there is any ground made of volume.
pub fn has_terrain(world: &mut World) -> bool {
    world.query::<&Terrain>().iter(world).next().is_some()
}

/// Takes a piece out of the ground, given in the world. `rough`, from 0 to 1,
/// makes the walls uneven. Gives how much ground went away, in cubic meters.
pub fn dig(world: &mut World, form: &Form, rough: f32) -> f32 {
    let mut amount = 0.0;
    each(world, |shown, matrix| {
        if let Some(change) = shown.volume.dig(&into(form, matrix), rough) {
            amount += change.amount;
            shown.dug = true;
            shown.touch(change.region);
        }
    });
    amount
}

/// Adds a piece made of `layer`. Gives how much ground was added, in cubic
/// meters.
pub fn add(world: &mut World, form: &Form, rough: f32, layer: Layer) -> f32 {
    let mut amount = 0.0;
    each(world, |shown, matrix| {
        if let Some(change) = shown.volume.fill(&into(form, matrix), rough, layer) {
            amount += change.amount;
            shown.dug = true;
            shown.touch(change.region);
        }
    });
    amount
}

/// One moment with a soft brush, `seconds` long. Its place is in the world.
pub fn brush(world: &mut World, brush: &Brush, seconds: f32) {
    each(world, |shown, matrix| {
        let level = matrix.transform_point3(brush.at.with_y(brush.level)).y;
        let own = Brush {
            at: matrix.transform_point3(brush.at),
            level,
            ..*brush
        };
        if let Some(region) = shown.volume.brush(&own, seconds) {
            shown.dug = true;
            shown.touch(region);
        }
    });
}

/// Changes what the surface is made of around a place.
pub fn paint(world: &mut World, at: Vec3, radius: f32, layer: Layer) {
    each(world, |shown, matrix| {
        let at = matrix.transform_point3(at);
        if let Some(region) = shown.volume.paint(at, radius, layer) {
            shown.dug = true;
            shown.touch(region);
        }
    });
}

/// How deep inside of the ground a place is, in meters. Negative outside, and
/// only exact close to the surface. `None` without any ground.
pub fn depth_at(world: &mut World, at: Vec3) -> Option<f32> {
    let mut deepest: Option<f32> = None;
    each(world, |shown, matrix| {
        let depth = shown.volume.depth_at(matrix.transform_point3(at));
        deepest = Some(deepest.map_or(depth, |other| other.max(depth)));
    });
    deepest
}

pub fn is_solid(world: &mut World, at: Vec3) -> bool {
    depth_at(world, at).is_some_and(|depth| depth > 0.0)
}

/// What was painted or left behind there. `None` where no ground is.
pub fn layer_at(world: &mut World, at: Vec3) -> Option<Layer> {
    let mut found = None;
    each(world, |shown, matrix| {
        let at = matrix.transform_point3(at);
        // Whoever asks stands on it, so a little above counts too.
        let near = at - Vec3::Y * shown.volume.cell();
        if found.is_none() && (shown.volume.is_solid(at) || shown.volume.is_solid(near)) {
            found = Some(shown.volume.layer_at(at));
        }
    });
    found
}

/// The height of the first floor below a place.
pub fn floor_below(world: &mut World, at: Vec3) -> Option<f32> {
    let mut highest: Option<f32> = None;
    each(world, |shown, matrix| {
        let own = matrix.transform_point3(at);
        if let Some(floor) = shown.volume.floor_below(own) {
            let floor = shown.matrix.transform_point3(own.with_y(floor)).y;
            highest = Some(highest.map_or(floor, |other| other.max(floor)));
        }
    });
    highest
}

/// Everything that was dug, added and painted since the scene started, as text
/// for a saved game. Several grounds are on lines of their own.
pub fn changes(world: &mut World) -> String {
    let mut lines = Vec::new();
    each(world, |shown, _| {
        lines.push(match shown.dug {
            true => shown.volume.changes_since(&shown.start),
            false => String::new(),
        });
    });
    match lines.iter().all(String::is_empty) {
        true => String::new(),
        false => lines.join("\n"),
    }
}

/// Brings back what [`changes`] gave. The scene has to be the same one.
pub fn restore(world: &mut World, saved: &str) -> Result<(), String> {
    let mut lines = saved.split('\n');
    let mut problem = None;
    each(world, |shown, _| {
        let line = lines.next().unwrap_or_default();
        match shown.start.with_changes(line.trim()) {
            Ok(volume) => {
                for region in volume.differences(&shown.volume) {
                    shown.touch(region);
                }
                shown.dug = !line.is_empty();
                shown.volume = volume;
            }
            Err(error) => problem = Some(error),
        }
    });
    problem.map_or(Ok(()), Err)
}

/// Makes the ground as it was when the scene started.
pub fn forget_changes(world: &mut World) {
    restore(world, "").expect("nothing can be read as nothing");
}
