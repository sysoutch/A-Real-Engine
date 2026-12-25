//! Joins pathfinding with physics: what is solid is in the way, and bodies go
//! where their agents want to.

mod script;

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use bevy_ecs::system::SystemParam;
use real_engine::prelude::*;
use real_nav::{
    Nav, NavAgent, NavBlocks, NavBody, NavLink, NavObstacle, NavSet, NavState, Obstacle, Obstacles,
    Shape, Solid,
};
use real_physics::{
    BodyKind, CharacterController, Collider, ColliderShape, Dimension, PhysicsSet, RigidBody,
    Surface, Teleport, Velocity,
};
use real_scene::{Hint, Registry};
use real_terrain::TerrainPart;

use crate::MeshCollider;

/// How often it looks for changes, in seconds.
const LOOK: f64 = 0.1;
/// How long something has to stand still before ways lead around it.
const REST: f64 = 0.4;
/// Smaller moves and turns do not count, in meters and radians.
const MOVED: f32 = 0.02;
const TURNED: f32 = 0.02;
/// What jumps from place to place is not that fast, in meters per second.
const MOST_SPEED: f32 = 30.0;
/// Over how many seconds speeds are smoothed.
const SMOOTH: f32 = 0.08;
/// From this many triangles on, it finds out which part of a shape changed.
const LARGE: usize = 64;

pub(crate) fn plugin(app: &mut App) {
    app.add_plugin(real_nav::plugin);
    app.world.init_resource::<Surroundings>();
    app.world.init_resource::<script::Dice>();
    app.add_plugin(script::plugin);
    register(&mut app.world.resource_mut());
    app.add_systems(
        Stage::FixedPost,
        (
            stand.before(NavSet::Think),
            drive.after(NavSet::Think).before(PhysicsSet::Drive),
        ),
    );
    app.add_systems(
        Stage::PostUpdate,
        look.after(EngineSet::Transforms).before(NavSet::Work),
    );
}

fn register(registry: &mut Registry) {
    registry
        .register::<NavAgent>("NavAgent")
        .register::<NavLink>("NavLink")
        .register::<NavObstacle>("NavObstacle")
        .hint("NavAgent.speed", Hint::Range(0.0, 12.0))
        .hint("NavAgent.turning", Hint::Angle)
        .hint("NavAgent.slope", Hint::Angle)
        .hint("NavAgent.radius", Hint::Range(0.05, 3.0))
        .hint("NavAgent.height", Hint::Range(0.1, 6.0))
        .hint("NavAgent.step", Hint::Range(0.0, 1.5));
}

/// What was found out about something solid.
#[derive(Clone)]
struct Thing {
    /// Another number for every other shape.
    version: u64,
    scale: Vec3,
    flat: bool,
    shape: Arc<Shape>,
    /// The box around its shape: the middle and half its size.
    middle: Vec3,
    half: Vec3,
    /// Round things are as wide in every direction.
    round: bool,
    /// Where it is, and since when.
    place: Mat4,
    since: f64,
    /// Whether ways lead around it now.
    is_wall: bool,
    /// Where its middle was in the last frame, and how fast it goes.
    last: Option<Vec3>,
    velocity: Vec3,
    seen: u64,
}

/// Where the shape of something comes from.
enum Source<'a> {
    Collider(Ref<'a, Collider>),
    Ground(Ref<'a, TerrainPart>),
    /// Seen, but not made solid yet.
    Mesh(&'a Mesh, u64),
    /// Only the box of a [`NavObstacle`].
    Nothing,
}

impl Source<'_> {
    fn version(&self) -> u64 {
        match self {
            Source::Collider(collider) => collider.last_changed().get() as u64,
            Source::Ground(part) => part.last_changed().get() as u64,
            Source::Mesh(_, version) => *version,
            Source::Nothing => 0,
        }
    }

    fn surface(&self, scale: Vec3, dimension: Dimension) -> Option<Surface> {
        let scaled = |vertices: &[real_engine::render::Vertex], indices: &[u32]| {
            let points = vertices
                .iter()
                .map(|vertex| Vec3::from(vertex.position) * scale);
            let mut triangles = indices.as_chunks::<3>().0.to_vec();
            if scale.x * scale.y * scale.z < 0.0 {
                triangles
                    .iter_mut()
                    .for_each(|triangle| triangle.swap(1, 2));
            }
            (points.collect(), triangles)
        };
        match self {
            Source::Collider(collider) if collider.sensor => None,
            Source::Collider(collider) => collider.surface(scale, dimension),
            Source::Ground(part) => part
                .solid
                .then(|| scaled(&part.shape.vertices, &part.shape.indices)),
            Source::Mesh(mesh, _) => Some(scaled(&mesh.vertices, &mesh.indices)),
            Source::Nothing => None,
        }
    }

    fn is_round(&self, flat: bool) -> bool {
        let Source::Collider(collider) = self else {
            return false;
        };
        match collider.shape {
            ColliderShape::Sphere { .. } => true,
            ColliderShape::Capsule { .. } => !flat,
            _ => false,
        }
    }
}

/// Everything solid that pathfinding knows about.
#[derive(Resource, Default)]
pub struct Surroundings {
    things: HashMap<Entity, Thing>,
    looked: Option<f64>,
    round: u64,
    /// What moves, or is never a wall.
    moving: HashSet<Entity>,
}

type SolidThing = (
    Entity,
    &'static GlobalTransform,
    Option<Ref<'static, Collider>>,
    Option<&'static Dimension>,
    Option<Ref<'static, TerrainPart>>,
    Option<&'static NavObstacle>,
);

type MaySolid = Or<(With<Collider>, With<TerrainPart>, With<NavObstacle>)>;
type Walks = Or<(With<NavAgent>, With<CharacterController>)>;

#[derive(SystemParam)]
pub(crate) struct Solids<'w, 's> {
    all: Query<'w, 's, SolidThing, MaySolid>,
    parents: Query<'w, 's, &'static ChildOf>,
    bodies: Query<'w, 's, (&'static RigidBody, Option<&'static Dimension>)>,
    walkers: Query<'w, 's, (), Walks>,
    agents: Query<'w, 's, (), With<NavAgent>>,
    obstacles: Query<'w, 's, &'static NavObstacle>,
    places: Query<'w, 's, (&'static GlobalTransform, Option<&'static Dimension>)>,
}

/// What is drawn and turns solid when the game plays.
#[derive(SystemParam)]
struct Seen<'w, 's> {
    solid: Query<'w, 's, (Entity, &'static MeshCollider)>,
    children: Query<'w, 's, &'static Children>,
    shown: Query<'w, 's, &'static MeshRenderer, Without<Collider>>,
    meshes: Res<'w, Assets<Mesh>>,
}

impl Seen<'_, '_> {
    fn meshes(&self) -> impl Iterator<Item = (Entity, &Mesh, u64)> {
        let solid = self.solid.iter().filter(|(_, settings)| !settings.sensor);
        let below = solid.flat_map(|(root, _)| {
            std::iter::once(root).chain(self.children.iter_descendants(root))
        });
        below.filter_map(|entity| {
            let shown = self.shown.get(entity).ok()?;
            let mesh = self.meshes.get(shown.mesh)?;
            let mut hasher = DefaultHasher::new();
            (shown.mesh, mesh.vertices.len(), mesh.indices.len()).hash(&mut hasher);
            Some((entity, mesh, hasher.finish()))
        })
    }
}

/// How something is in the way.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// Never moves.
    Fixed,
    /// A wall whenever it stands still, at once or only after a while.
    Still { at_once: bool },
    /// Never a wall.
    Avoid,
}

impl Solids<'_, '_> {
    /// How it is in the way, and whether it lives in 2D. `None` if it is not.
    fn way(&self, entity: Entity, own: Option<&Dimension>) -> Option<(Way, bool)> {
        let above = || std::iter::once(entity).chain(self.parents.iter_ancestors(entity));
        if above().any(|object| self.agents.contains(object)) {
            return None;
        }
        let body = above().find_map(|object| self.bodies.get(object).ok());
        let dimension = body.and_then(|(_, dimension)| dimension).or(own);
        let flat = dimension == Some(&Dimension::D2);
        let blocks = above().find_map(|object| self.obstacles.get(object).ok());
        let is_character = above().any(|object| self.walkers.contains(object));
        let kind = body.map(|(body, _)| body.kind);
        // Dynamic things have to come to rest first.
        let at_once = kind != Some(BodyKind::Dynamic) && !is_character;
        let way = match blocks.map(|obstacle| obstacle.blocks) {
            Some(NavBlocks::Nothing) => return None,
            Some(NavBlocks::Avoid) => Way::Avoid,
            Some(NavBlocks::Wall) => Way::Still { at_once },
            None if is_character => Way::Avoid,
            // Whatever cannot fall over is a figure as well.
            None if body.is_some_and(|(body, _)| {
                body.kind == BodyKind::Dynamic
                    && match flat {
                        true => body.lock_rotation.z,
                        false => body.lock_rotation.all(),
                    }
            }) =>
            {
                Way::Avoid
            }
            None if kind == Some(BodyKind::Fixed) => Way::Fixed,
            None => Way::Still { at_once },
        };
        Some((way, flat))
    }
}

impl Thing {
    fn new(source: &Source, size: Vec3, scale: Vec3, flat: bool) -> Option<Self> {
        let dimension = if flat { Dimension::D2 } else { Dimension::D3 };
        let has_size = size.max_element() > 0.0;
        let (points, triangles) = match has_size {
            true => Collider::cuboid(size).surface(scale, dimension)?,
            false => source.surface(scale, dimension)?,
        };
        let shape = Shape::new(points, triangles);
        let (low, high) = shape.bounds()?;
        Some(Self {
            version: source.version(),
            scale,
            flat,
            shape: Arc::new(shape),
            middle: (low + high) * 0.5,
            half: (high - low) * 0.5,
            round: !has_size && source.is_round(flat),
            place: Mat4::IDENTITY,
            since: 0.0,
            is_wall: false,
            last: None,
            velocity: Vec3::ZERO,
            seen: 0,
        })
    }

    fn solid(&self) -> Solid {
        Solid {
            shape: self.shape.clone(),
            place: self.place,
        }
    }

    /// How agents see it while it moves.
    fn obstacle(&self, object: Entity, place: Mat4) -> Obstacle {
        let middle = place.transform_point3(self.middle);
        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        let mut sides = [0, 1, 2].map(|axis| place.transform_vector3(axes[axis] * self.half[axis]));
        let up = if self.flat { Vec3::Z } else { Vec3::Y };
        let height = sides.iter().map(|side| side.dot(up).abs()).sum();
        // The one that points up says nothing about how wide it is.
        sides.sort_by(|a, b| {
            let steep = |side: &Vec3| side.normalize_or_zero().dot(up).abs();
            steep(a).total_cmp(&steep(b))
        });
        let [a, b, _] = sides.map(|side| side - up * side.dot(up));
        let radius = if self.round {
            a.length().max(b.length())
        } else {
            0.0
        };
        Obstacle {
            object,
            middle,
            sides: if self.round { [Vec3::ZERO; 2] } else { [a, b] },
            radius,
            height,
            velocity: self.velocity,
            flat: self.flat,
        }
    }
}

fn has_moved(from: &Mat4, to: &Mat4) -> bool {
    let turned = |axis: Vec3| {
        let (a, b) = (from.transform_vector3(axis), to.transform_vector3(axis));
        a.distance_squared(b) > TURNED * TURNED
    };
    from.w_axis.distance_squared(to.w_axis) > MOVED * MOVED || turned(Vec3::X) || turned(Vec3::Y)
}

impl Surroundings {
    /// Tells `nav` what changed. `seen` is what is not made solid before the
    /// game plays, for the editor.
    fn gather(&mut self, nav: &mut Nav, solids: &Solids, seen: Option<&Seen>, now: f64) {
        self.round += 1;
        for (entity, place, collider, own, part, obstacle) in &solids.all {
            let source = match (collider, part) {
                (Some(collider), _) => Source::Collider(collider),
                (_, Some(part)) => Source::Ground(part),
                _ => Source::Nothing,
            };
            let size = obstacle.map_or(Vec3::ZERO, |obstacle| obstacle.size);
            self.consider(nav, solids, entity, place, own, &source, size, now);
        }
        for (entity, mesh, version) in seen.into_iter().flat_map(Seen::meshes) {
            let Ok((place, own)) = solids.places.get(entity) else {
                continue;
            };
            let source = Source::Mesh(mesh, version);
            self.consider(nav, solids, entity, place, own, &source, Vec3::ZERO, now);
        }
        let round = self.round;
        self.things.retain(|entity, thing| {
            let stays = thing.seen == round;
            if !stays && thing.is_wall {
                nav.remove_solid(entity.to_bits());
            }
            stays
        });
        let things = &self.things;
        self.moving.retain(|entity| things.contains_key(entity));
    }

    #[allow(clippy::too_many_arguments)]
    fn consider(
        &mut self,
        nav: &mut Nav,
        solids: &Solids,
        entity: Entity,
        place: &GlobalTransform,
        own: Option<&Dimension>,
        source: &Source,
        size: Vec3,
        now: f64,
    ) {
        let Some((way, flat)) = solids.way(entity, own) else {
            return;
        };
        let (place, scale) = placed(place, flat);
        if !place.is_finite() {
            return;
        }
        let known = self.things.get(&entity);
        let half = size * scale.abs() * 0.5;
        let is_same = known.is_some_and(|known| {
            known.version == source.version()
                && known.flat == flat
                && known.scale.abs_diff_eq(scale, 1e-4)
                && (size.max_element() <= 0.0 || known.half.abs_diff_eq(half, 1e-3))
        });
        if !is_same {
            let Some(mut thing) = Thing::new(source, size, scale, flat) else {
                return;
            };
            // Whatever is there from the beginning is a wall at once.
            thing.place = place;
            thing.since = match way {
                Way::Still { at_once: false } => now,
                _ => f64::MIN,
            };
            if let Some(old) = known {
                thing.since = old.since;
                if old.is_wall {
                    let stays = old.flat == flat && !has_moved(&old.place, &place);
                    if stays {
                        thing.place = old.place;
                        replace(nav, entity, old, &thing);
                    } else {
                        nav.remove_solid(entity.to_bits());
                    }
                    thing.is_wall = stays;
                }
            }
            self.things.insert(entity, thing);
        }
        let thing = self.things.get_mut(&entity).expect("added above");
        thing.seen = self.round;
        if has_moved(&thing.place, &place) {
            (thing.place, thing.since) = (place, now);
            if std::mem::take(&mut thing.is_wall) {
                nav.remove_solid(entity.to_bits());
            }
        }
        let is_wall = match way {
            Way::Fixed => true,
            Way::Still { .. } => now - thing.since >= REST,
            Way::Avoid => false,
        };
        if is_wall && !thing.is_wall {
            nav.set_solid(entity.to_bits(), thing.solid(), flat);
        } else if !is_wall && thing.is_wall {
            nav.remove_solid(entity.to_bits());
        }
        thing.is_wall = is_wall;
        match is_wall {
            true => self.moving.remove(&entity),
            false => self.moving.insert(entity),
        };
    }

    /// Where everything is that moves, and how fast it goes.
    fn follow(&mut self, solids: &Solids, dt: f32) -> Vec<Obstacle> {
        let mut found = Vec::new();
        for entity in &self.moving {
            let (Some(thing), Ok((place, _))) =
                (self.things.get_mut(entity), solids.places.get(*entity))
            else {
                continue;
            };
            let (place, _) = placed(place, thing.flat);
            let middle = place.transform_point3(thing.middle);
            if !middle.is_finite() {
                continue;
            }
            // Not everything that moves has a speed that physics knows about.
            if let Some(last) = thing.last.filter(|_| dt > 0.0) {
                let speed = ((middle - last) / dt).clamp_length_max(MOST_SPEED);
                let part = 1.0 - (-dt / SMOOTH).exp();
                thing.velocity = thing.velocity.lerp(speed, part);
            }
            thing.last = Some(middle);
            found.push(thing.obstacle(*entity, place));
        }
        found
    }
}

/// Where something is without its scale, and its scale.
fn placed(place: &GlobalTransform, flat: bool) -> (Mat4, Vec3) {
    let (scale, rotation, middle) = place.0.to_scale_rotation_translation();
    // The layer of a flat world says nothing about where something is.
    let middle = if flat { middle.with_z(0.0) } else { middle };
    (Mat4::from_rotation_translation(rotation, middle), scale)
}

/// Swaps the shape of something. Of a large one, like ground that is dug, only
/// the part around what is different counts as changed.
fn replace(nav: &mut Nav, entity: Entity, old: &Thing, new: &Thing) {
    let id = entity.to_bits();
    if old.shape.len() >= LARGE && old.scale == new.scale {
        match old.shape.difference(&new.shape) {
            None => {}
            Some((low, high)) => {
                let corners = (0..8).map(|index| {
                    let pick = |bit: usize| if index >> bit & 1 == 0 { low } else { high };
                    new.place
                        .transform_point3(Vec3::new(pick(0).x, pick(1).y, pick(2).z))
                });
                let (low, high) = corners.fold((Vec3::MAX, Vec3::MIN), |(low, high), corner| {
                    (low.min(corner), high.max(corner))
                });
                nav.change_solid(id, new.solid(), new.flat, low, high);
            }
        }
    } else {
        nav.set_solid(id, new.solid(), new.flat);
    }
}

/// Finds out what is solid and what moves.
fn look(
    mut nav: ResMut<Nav>,
    mut around: ResMut<Surroundings>,
    mut obstacles: ResMut<Obstacles>,
    solids: Solids,
    time: Res<Time>,
) {
    if !nav.is_used() && solids.agents.is_empty() {
        return;
    }
    nav.begin();
    let now = time.elapsed;
    // Time can begin anew.
    if around
        .looked
        .is_none_or(|last| now - last >= LOOK || now < last)
    {
        around.looked = Some(now);
        around.gather(&mut nav, &solids, None, now);
    }
    obstacles.0 = around.follow(&solids, time.delta);
}

/// Whether the world is one that is seen from above or from the side.
fn is_flat(world: &mut World) -> bool {
    let mut solids = world.query_filtered::<&Dimension, With<Collider>>();
    let mut any = false;
    solids.iter(world).all(|dimension| {
        any = true;
        *dimension == Dimension::D2
    }) && any
}

/// Finds out what is solid for whoever asks before there is an agent.
fn look_once(world: &mut World) {
    if world.resource::<Surroundings>().looked.is_none() {
        // In the first frame nothing has its place yet.
        real_engine::transform::update_places(world);
        let looked = world.run_system_cached(
            |mut nav: ResMut<Nav>,
             mut around: ResMut<Surroundings>,
             solids: Solids,
             time: Res<Time>| {
                nav.begin();
                around.looked = Some(time.elapsed);
                around.gather(&mut nav, &solids, None, time.elapsed);
            },
        );
        if let Err(error) = looked {
            log::error!("could not look at what is solid: {error}");
        }
    }
}

/// Works out where figures can walk in a world that does not play, as the
/// editor shows it. What is solid only when it stands still becomes so with the
/// second call.
pub fn look_at_scene(world: &mut World) {
    let looked = world.run_system_cached(
        |mut nav: ResMut<Nav>, mut around: ResMut<Surroundings>, solids: Solids, seen: Seen| {
            nav.begin();
            // There is no time in such a world, so every look is a second.
            let now = around.looked.unwrap_or(0.0) + 1.0;
            around.looked = Some(now);
            around.gather(&mut nav, &solids, Some(&seen), now);
        },
    );
    let linked = world.run_system_cached(real_nav::find_links);
    if let Err(error) = looked.and(linked) {
        log::error!("could not look at what is solid: {error}");
    }
}

/// Finds out how agents stand on the ground in a world that does not play.
pub fn stand_in_scene(world: &mut World) {
    if let Err(error) = world.run_system_cached(stand) {
        log::error!("could not look at the agents: {error}");
    }
}

type Standing = (
    &'static NavAgent,
    &'static mut NavBody,
    &'static Transform,
    Option<&'static Dimension>,
    Option<&'static RigidBody>,
    Option<&'static Collider>,
    Option<&'static MeshRenderer>,
);

/// Finds out how agents stand on the ground.
fn stand(
    mut agents: Query<Standing>,
    solids: Query<&Dimension, With<Collider>>,
    meshes: Res<Assets<Mesh>>,
    mut known: Local<HashMap<Handle<Mesh>, f32>>,
) {
    // Without a body of its own, an agent lives where everything else does.
    let mut world_is_flat = None;
    for (_, mut body, place, dimension, moved, collider, shown) in &mut agents {
        let flat = match dimension {
            Some(dimension) => *dimension == Dimension::D2,
            None => *world_is_flat.get_or_insert_with(|| {
                let mut any = false;
                solids.iter().all(|dimension| {
                    any = true;
                    *dimension == Dimension::D2
                }) && any
            }),
        };
        let mut shown = || {
            let shown = shown?.mesh;
            let mesh = meshes.get(shown).filter(|mesh| !mesh.vertices.is_empty())?;
            let heights = mesh.vertices.iter().map(|vertex| vertex.position[1]);
            let least = || heights.fold(f32::MAX, f32::min);
            Some(*known.entry(shown).or_insert_with(least))
        };
        let feet = match collider.filter(|collider| !collider.sensor) {
            _ if flat => 0.0,
            Some(collider) => lowest(collider),
            None => shown().unwrap_or(0.0),
        };
        let now = NavBody {
            feet: -feet * place.scale.y,
            flat,
            driven: moved.is_some(),
            going: body.going,
        };
        if *body != now {
            *body = now;
        }
    }
}

/// How low a collider reaches, before scale.
fn lowest(collider: &Collider) -> f32 {
    let least = |points: &[Vec3]| points.iter().map(|point| point.y).fold(f32::MAX, f32::min);
    let low = match &collider.shape {
        ColliderShape::Box { size } => -size.y * 0.5,
        ColliderShape::Sphere { radius } => -radius,
        ColliderShape::Capsule { radius, height } => -(height * 0.5).max(*radius),
        ColliderShape::Convex { points } => least(points),
        ColliderShape::Mesh { vertices, .. } => least(vertices),
        ColliderShape::Parts { parts } => parts
            .iter()
            .map(|part| least(part))
            .fold(f32::MAX, f32::min),
        ColliderShape::Cells { cells, size, .. } => {
            let rows = cells.iter().map(|at| at.y as f32 * size.y);
            rows.fold(f32::MAX, f32::min)
        }
    };
    low + collider.offset.y
}

type Driven = (
    Entity,
    &'static NavAgent,
    &'static NavState,
    &'static mut NavBody,
    &'static mut Velocity,
    &'static mut Transform,
    &'static RigidBody,
    Has<CharacterController>,
    Option<&'static ChildOf>,
);

/// Gives bodies the speed that their agents decided on.
fn drive(
    mut commands: Commands,
    mut nav: ResMut<Nav>,
    mut agents: Query<Driven>,
    mut left: Query<(&mut NavBody, &mut Velocity), Without<NavAgent>>,
    places: Query<&GlobalTransform>,
    time: Res<Time>,
) {
    // Whoever is no agent any more does not go on for ever.
    for (mut body, mut velocity) in &mut left {
        if std::mem::take(&mut body.going) {
            velocity.linear = Vec3::ZERO;
        }
    }
    for (entity, agent, state, mut body, mut velocity, mut place, rigid, walks, parent) in
        &mut agents
    {
        let above = parent.and_then(|parent| places.get(parent.parent()).ok());
        let above = above.map_or(Mat4::IDENTITY, |place| place.0);
        let feet = Vec3::Y * if body.flat { 0.0 } else { body.feet };
        if let Some(held) = state.held_at() {
            // Physics would let it fall from a ladder.
            let mut to = above.inverse().transform_point3(held + feet);
            if body.flat {
                to.z = place.translation.z;
            }
            place.translation = to;
            velocity.linear = Vec3::ZERO;
            body.going = true;
            commands.entity(entity).insert(Teleport);
            continue;
        }
        let wanted = state.velocity();
        let goes = wanted != Vec3::ZERO || state.is_walking();
        if !goes && !body.going {
            continue;
        }
        body.going = goes;
        if !walks && rigid.kind == BodyKind::Kinematic {
            // Physics sweeps it to its new place. It would not look at its
            // speed when it also turns.
            velocity.linear = Vec3::ZERO;
            let here = above.transform_point3(place.translation) - feet;
            let mut next = here + wanted * time.fixed_delta;
            if !body.flat {
                // Nothing else keeps it on the ground.
                let ground = nav.nearest(&agent.figure(false), next, agent.radius * 2.0 + 0.5);
                let up = ground.map_or(0.0, |ground| ground.y - here.y);
                let most = agent.speed.max(1.0) * 2.0 * time.fixed_delta;
                next.y = here.y + up.clamp(-most, most);
            }
            let next = above.inverse().transform_point3(next + feet);
            if next.is_finite() && next != place.translation {
                place.translation = next;
            }
            continue;
        }
        velocity.linear.x = wanted.x;
        match body.flat {
            true => velocity.linear.y = wanted.y,
            false => velocity.linear.z = wanted.z,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use real_nav::Goal;
    use real_scene::Scene;
    use real_script::{Data, ScriptApi};

    fn game(entities: &str) -> App {
        real_engine::show_log();
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(crate::plugin);
        let scene = format!("(version: 1, entities: [{entities}])");
        real_scene::spawn(&mut app.world, &Scene::from_ron(&scene).unwrap()).unwrap();
        app
    }

    fn call(app: &mut App, name: &str, values: &[Data]) -> Data {
        let api = app.world.resource::<ScriptApi>().clone();
        let item = api.items().iter().find(|item| item.name == name);
        (item.expect(name).run)(&mut app.world, values).expect(name)
    }

    fn wait(app: &mut App, seconds: f32) {
        for _ in 0..(seconds * 60.0) as u32 {
            app.tick(1.0 / 60.0);
            app.world.resource_mut::<Nav>().finish();
        }
    }

    fn named(app: &mut App, name: &str) -> Entity {
        let mut names = app.world.query::<(Entity, &Name)>();
        let found = names.iter(&app.world).find(|(_, one)| one.as_str() == name);
        found.expect(name).0
    }

    fn place(app: &App, entity: Entity) -> Vec3 {
        app.world.get::<Transform>(entity).unwrap().translation
    }

    fn send(app: &mut App, entity: Entity, to: Vec3) {
        app.world
            .get_mut::<NavState>(entity)
            .unwrap()
            .walk_to(Goal::Place(to));
    }

    const FLOOR: &str = r#"(components: {"Transform": (translation: (0, -0.5, 0)), "Collider": (shape: Box(size: (24, 1, 24)))}),"#;
    /// A figure with physics.
    const GUARD: &str = r#"(name: Some("Guard"), components: {
        "Transform": (translation: (-6, 1, 0)), "CharacterController": (), "NavAgent": (),
        "Collider": (shape: Capsule(radius: 0.4, height: 1.8)),
    }),"#;

    #[test]
    fn characters_walk_through_doors_when_they_open() {
        let mut app = game(&format!(
            r#"{FLOOR}{GUARD}
            (components: {{"Transform": (translation: (0, 1.5, -6.5)), "Collider": (shape: Box(size: (1, 3, 11)))}}),
            (components: {{"Transform": (translation: (0, 1.5, 6.5)), "Collider": (shape: Box(size: (1, 3, 11)))}}),
            (name: Some("Door"), components: {{
                "Transform": (translation: (0, 1.5, 0)), "RigidBody": (kind: Kinematic),
                "Collider": (shape: Box(size: (0.4, 3, 2))),
            }}),"#
        ));
        let (guard, door) = (named(&mut app, "Guard"), named(&mut app, "Door"));
        let goal = Vec3::new(6.0, 0.0, 0.0);
        send(&mut app, guard, goal);
        wait(&mut app, 3.0);
        let state = app.world.get::<NavState>(guard).unwrap();
        assert!(!state.is_reachable() && !state.has_arrived());
        assert!(
            (-1.2..-0.4).contains(&place(&app, guard).x),
            "{}",
            place(&app, guard)
        );
        // It stands on the ground, and not in it.
        assert!(
            (place(&app, guard).y - 0.9).abs() < 0.06,
            "{}",
            place(&app, guard)
        );
        for _ in 0..60 {
            app.world.get_mut::<Transform>(door).unwrap().translation.y += 0.05;
            wait(&mut app, 0.02);
        }
        wait(&mut app, 4.0);
        assert!(app.world.get::<NavState>(guard).unwrap().has_arrived());
        assert!(place(&app, guard).distance(goal.with_y(0.9)) < 0.35);
        // Then it stands still, and scripts can push it.
        app.world.get_mut::<Velocity>(guard).unwrap().linear = Vec3::X * 3.0;
        app.tick(1.0 / 60.0);
        assert!(app.world.get::<Velocity>(guard).unwrap().linear.x > 2.0);
    }

    #[test]
    fn tunnels_that_are_dug_are_ways() {
        let mut app = game(&format!(r#"(components: {{"Terrain": ()}}),{GUARD}"#));
        let guard = named(&mut app, "Guard");
        app.tick(1.0 / 60.0);
        for step in -9..=9 {
            let at = Vec3::new(0.0, 1.0, step as f32 * 2.0);
            call(
                &mut app,
                "terrain.add",
                &[at.into(), 4.0.into(), "rock".into(), 0.0.into()],
            );
        }
        let goal = Vec3::new(7.0, 0.0, 0.0);
        send(&mut app, guard, goal);
        wait(&mut app, 4.0);
        assert!(!app.world.get::<NavState>(guard).unwrap().is_reachable());
        let ends = [Vec3::new(-6.0, 1.4, 0.0), Vec3::new(6.0, 1.4, 0.0)].map(Data::from);
        call(
            &mut app,
            "terrain.tunnel",
            &[ends[0].clone(), ends[1].clone(), 1.6.into(), 0.0.into()],
        );
        wait(&mut app, 7.0);
        let state = app.world.get::<NavState>(guard).unwrap();
        assert!(state.has_arrived(), "{} {state:?}", place(&app, guard));
    }

    #[test]
    fn flat_worlds_are_walked_through_too() {
        let mut app = game(
            r#"(components: {"Dimension": D2, "Transform": (translation: (0, 1, 0)), "Collider": (shape: Box(size: (1, 6, 1)))}),
            (name: Some("Bug"), components: {
                "Transform": (translation: (-4, 0, 3)), "Dimension": D2, "NavAgent": (turning: 0),
                "RigidBody": (gravity_scale: 0), "Collider": (shape: Sphere(radius: 0.4)),
            }),"#,
        );
        let bug = named(&mut app, "Bug");
        send(&mut app, bug, Vec3::new(4.0, 0.0, 0.0));
        let mut lowest = 0.0_f32;
        for _ in 0..50 {
            wait(&mut app, 0.1);
            lowest = lowest.min(place(&app, bug).y);
        }
        assert!(app.world.get::<NavState>(bug).unwrap().has_arrived());
        assert!((-2.8..-2.2).contains(&lowest), "{lowest}");
        assert!(place(&app, bug).distance(Vec3::new(4.0, 0.0, 3.0)) < 0.35);
    }

    #[test]
    fn crates_block_ways_only_at_rest_and_scripts_ask_for_them() {
        let mut app = game(&format!(
            r#"{FLOOR}
            (name: Some("Crate"), components: {{
                "Transform": (translation: (0, 4, 0)), "RigidBody": (),
                "Collider": (shape: Box(size: (2, 2, 2))),
            }}),
            (name: Some("Ghost"), components: {{
                "Transform": (translation: (0, 1, 5)), "Collider": (shape: Box(size: (8, 2, 1))),
                "NavObstacle": (blocks: Nothing),
            }}),"#
        ));
        app.tick(1.0 / 60.0);
        let length = |app: &mut App, z: f32| {
            let ends = [Vec3::new(-5.0, 0.0, z), Vec3::new(5.0, 0.0, z)].map(Data::from);
            let Data::Map(way) = call(app, "nav.path", &ends) else {
                panic!("there is a way");
            };
            let Some(Data::Number(length)) = way.get("length") else {
                panic!("{way:?}");
            };
            *length
        };
        assert!((length(&mut app, 0.0) - 10.0).abs() < 0.01);
        wait(&mut app, 2.5);
        assert!(length(&mut app, 0.0) > 10.3);
        assert!((length(&mut app, 5.0) - 10.0).abs() < 0.01);
        let stopped = call(
            &mut app,
            "nav.ray",
            &[Vec3::new(-5.0, 0.0, 0.0).into(), Vec3::ZERO.into()],
        );
        assert!(
            matches!(stopped, Data::Vector(end) if (end.x + 1.4).abs() < 0.2),
            "{stopped:?}"
        );
        let near = call(
            &mut app,
            "nav.nearest",
            &[Vec3::new(0.0, 0.0, 0.0).into(), 0.5.into()],
        );
        assert!(matches!(near, Data::Nil), "{near:?}");
        let some = call(
            &mut app,
            "nav.random",
            &[Vec3::new(-5.0, 0.0, 0.0).into(), 4.0.into()],
        );
        assert!(matches!(some, Data::Vector(_)));
    }

    #[test]
    fn scripts_send_figures_and_hear_when_they_arrive() {
        let walls = |z: f32| {
            format!(
                r#"(components: {{"Transform": (translation: (0, 1.5, {z})), "Collider": (shape: Box(size: (1, 3, 6)))}}),"#
            )
        };
        for (file, script) in [
            (
                "walk.lua",
                r#"local Walk = {}
                function Walk:start() self.entity:walk_to(vec(5, 0, 0), 0.5) end
                function Walk:on_arrive()
                    self.entity:stop_walking()
                    self.entity.name = "there " .. tostring(self.entity:walk_state().walking)
                end
                return Walk"#,
            ),
            (
                "walk.js",
                r#"export default class Walk extends Script {
                    start() { this.entity.walkTo(find("Goal"), 0.5); }
                    onArrive() {
                        const { arrived, goal } = this.entity.walkState();
                        this.entity.name = `there ${!(arrived && goal.x === 5)}`;
                    }
                }"#,
            ),
        ] {
            let mut app = game(&format!(
                r#"{FLOOR}{}(name: Some("Goal"), components: {{"Transform": (translation: (5, 0, 0))}}),
                (name: Some("Walker"), components: {{
                    "Transform": (translation: (-5, 0, 0)), "Scripts": [(file: "{file}")],
                }}),"#,
                walls(0.0)
            ));
            let mut files = app.world.resource_mut::<real_script::ScriptFiles>();
            files.set(file, script);
            let walker = named(&mut app, "Walker");
            wait(&mut app, 5.0);
            assert_eq!(
                app.world.get::<Name>(walker).unwrap().as_str(),
                "there false"
            );
            assert!(place(&app, walker).distance(Vec3::X * 5.0) < 0.7);
        }
    }

    #[test]
    fn the_editor_sees_the_same_ground_without_playing() {
        let mut app = game(
            r#"(components: {"Terrain": ()}),
            (components: {
                "Transform": (translation: (0, 1, 0)), "MeshRenderer": (mesh: "cube"), "MeshCollider": (),
            }),"#,
        );
        real_terrain::refresh(&mut app.world, None);
        app.update_transforms();
        look_at_scene(&mut app.world);
        let mut nav = app.world.resource_mut::<Nav>();
        let figure = real_nav::Figure::default();
        nav.mesh_for(&figure);
        nav.finish();
        assert!(nav.mesh(0).ground() > 800.0, "{}", nav.mesh(0).ground());
        assert!(nav
            .nearest(&figure, Vec3::new(0.0, 0.0, 0.0), 0.5)
            .is_none());
    }
}
