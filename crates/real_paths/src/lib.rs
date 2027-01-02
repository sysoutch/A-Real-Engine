//! Paths and roads that lie on the ground along a few points.
//!
//! A [`Pathway`] cuts its surface out of the ground's own triangles, so it lies
//! on hills and on the large facets of the low-poly look alike. It has a version
//! for both looks: painted earth, stones and concrete for the stylized one, and
//! real stones and slabs in plain colors for the other. Stones, grass, snow and
//! more can lie along its sides, and white lines on a road.

mod drape;
mod shape;

use std::collections::HashMap;

use bevy_ecs::prelude::*;
use real_engine::cells::MeshPool;
use real_engine::prelude::*;
use real_engine::transform::world_matrix;
use serde::{Deserialize, Serialize};

use drape::{Ground, Reach};
use shape::{Line, Place};

pub use shape::plain_color;

/// What lies along both sides of a [`Pathway`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PathSide {
    #[default]
    None,
    Stones,
    Cobblestones,
    Grass,
    Dirt,
    Snow,
    Ice,
    /// Red and white stones in the bends, as beside a race track.
    Curbs,
}

impl PathSide {
    pub fn edge(self) -> Option<PathEdge> {
        Some(match self {
            Self::None | Self::Curbs => return None,
            Self::Stones => PathEdge::Stones,
            Self::Cobblestones => PathEdge::Cobblestones,
            Self::Grass => PathEdge::Grass,
            Self::Dirt => PathEdge::Dirt,
            Self::Snow => PathEdge::Snow,
            Self::Ice => PathEdge::Ice,
        })
    }
}

/// White lines painted on a road.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum RoadLines {
    #[default]
    None,
    /// Dashes in the middle.
    Middle,
    MiddleAndSides,
}

/// A path or a road along a few points. It lies on whatever ground is below or
/// above its line, and follows when the ground, the points or the object move.
#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct Pathway {
    /// The middle of the path, as seen from its object. Only two or more make
    /// a path.
    pub points: Vec<Vec3>,
    /// In meters.
    pub width: f32,
    pub surface: Road,
    pub sides: PathSide,
    pub lines: RoadLines,
    /// Goes around bends, or else straight from point to point.
    pub smooth: bool,
    /// Leads from the last point back to the first.
    pub closed: bool,
    /// How uneven its borders are. Usual is 1. Asphalt and concrete are always
    /// straight.
    pub uneven: f32,
    /// Of earth, and of what is between cobblestones.
    pub color: Vec3,
    /// Without it the path stays where its points are, such as on a bridge.
    pub on_ground: bool,
    /// Where paths cross, the one with the higher number lies on top.
    pub layer: i32,
    /// Another number gives other stones and borders.
    pub seed: u32,
}

impl Default for Pathway {
    fn default() -> Self {
        Self {
            points: vec![
                Vec3::new(-6.0, 0.0, 0.0),
                Vec3::new(-2.0, 0.0, 1.2),
                Vec3::new(2.0, 0.0, -1.2),
                Vec3::new(6.0, 0.0, 0.0),
            ],
            width: 2.0,
            surface: Road::Earth,
            sides: PathSide::None,
            lines: RoadLines::None,
            smooth: true,
            closed: false,
            uneven: 1.0,
            color: Vec3::new(0.147, 0.074, 0.024),
            on_ground: true,
            layer: 0,
            seed: 1,
        }
    }
}

impl Pathway {
    pub fn new(points: impl IntoIterator<Item = Vec3>) -> Self {
        Self {
            points: points.into_iter().collect(),
            ..Self::default()
        }
    }

    /// Places along the middle of the path, about `apart` meters from each other, and
    /// which way it goes there, as X and Z. For things that stand beside it.
    pub fn along(&self, apart: f32) -> Vec<(Vec3, Vec2)> {
        let Some(line) = Line::new(self, Mat4::IDENTITY) else {
            return Vec::new();
        };
        let count = (line.length() / apart.max(0.1)).round().max(1.0) as u32;
        // A closed path has no end that is not also its start.
        let last = if self.closed { count } else { count + 1 };
        (0..last)
            .map(|step| line.length() * step as f32 / count as f32)
            .map(|far| (line.at(far), line.way(far)))
            .collect()
    }

    /// Within what can be made.
    fn sound(&self) -> Self {
        let mut path = self.clone();
        path.width = path.width.clamp(0.2, 60.0);
        path.uneven = path.uneven.clamp(0.0, 3.0);
        path.color = path.color.clamp(Vec3::ZERO, Vec3::ONE);
        path
    }
}

/// Marks what a [`Pathway`] is shown with, on objects below it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathPart {
    Surface,
    Sides,
    Lines,
}

const PARTS: [PathPart; 3] = [PathPart::Surface, PathPart::Sides, PathPart::Lines];

type Pool = MeshPool<Pathway>;

/// How many pictures pass before the ground is looked at again.
const LOOK: u32 = 12;
/// Something that moved so often while the game runs is no ground.
const RESTLESS: u8 = 3;
/// Smaller things are not taken for ground unless they look like it.
const FLOOR: f32 = 4.0;

#[derive(Clone, PartialEq)]
struct Source {
    entity: Entity,
    /// For both looks. None for [`FineGround`], where the mesh that is shown
    /// changes with the distance.
    meshes: Option<[Handle<Mesh>; 2]>,
    versions: [Option<u64>; 2],
    matrix: Mat4,
}

/// The object below the path, and its meshes for both looks.
type ShownPart = (Entity, [Option<Handle<Mesh>>; 2]);

/// Two corners, and none around what is no ground.
type Around = Option<(Vec3, Vec3)>;

struct Laid {
    path: Pathway,
    matrix: Mat4,
    /// The order among all paths decides which lies on top.
    order: usize,
    /// How high above others it lies, for both looks.
    lifts: [f32; 2],
    sources: Vec<Source>,
    places: Places,
    /// Whether it is switched off, and then the ground knows nothing of it.
    off: bool,
    /// Where its middle runs on the ground, and how far it reaches to its sides.
    middle: Vec<Vec3>,
    half: f32,
    shown: [Option<ShownPart>; PARTS.len()],
}

impl Laid {
    /// Tells the ground where the path is.
    fn tell(&self, world: &mut World, path: Entity) {
        let (middle, half) = match self.off {
            true => (Vec::new(), 0.0),
            false => (self.middle.clone(), self.half),
        };
        world.resource_mut::<PathPlaces>().set(path, middle, half);
    }
}

/// Where the points of a path are in the world, for tools that move them.
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// On the ground, in the order of [`Pathway::points`].
    pub points: Vec<Vec3>,
    /// In the middle between each of them and the next.
    pub between: Vec<Vec3>,
    pub closed: bool,
    /// How far the path reaches beyond its ends, with some room.
    pub beyond: f32,
}

/// The points of a path that was laid already.
pub fn places(world: &World, path: Entity) -> Option<&Places> {
    let laid = world.get_resource::<AllLaid>()?.paths.get(&path)?;
    Some(&laid.places)
}

/// What was laid so far.
#[derive(Resource, Default)]
struct AllLaid {
    paths: HashMap<Entity, Laid>,
    materials: Vec<(MaterialKey, Handle<Material>)>,
    waited: u32,
    moved: HashMap<Entity, (Mat4, u8)>,
    /// The boxes around meshes, by their versions.
    boxes: HashMap<Handle<Mesh>, (Option<u64>, Around)>,
    fine_boxes: HashMap<Entity, (u64, Around)>,
}

#[derive(Clone, Copy, PartialEq)]
enum MaterialKey {
    Surface(Road, Vec3),
    Plain,
    Side(PathEdge),
    Curbs,
    Lines,
}

pub fn plugin(app: &mut App) {
    app.world.init_resource::<Pool>();
    app.world.init_resource::<AllLaid>();
    app.add_systems(Stage::PostUpdate, follow.before(EngineSet::Transforms));
}

fn follow(world: &mut World) {
    lay_all(world, false);
}

/// Lays every path that is new or changed, or whose ground did. Games do this
/// by themselves, tools call it before they draw.
pub fn refresh(world: &mut World) {
    lay_all(world, true);
}

/// Those that are switched off are laid too, so that nothing stops when they are
/// switched on. They only meet each other, and what they lie on may be off as well.
fn lay_all(world: &mut World, is_tool: bool) {
    let mut all = world.query_filtered::<(Entity, &Pathway, Has<Disabled>), Allow<Disabled>>();
    let mut paths: Vec<(Entity, bool)> = all
        .iter(world)
        .map(|(entity, _, is_off)| (entity, is_off))
        .collect();
    let mut state = std::mem::take(&mut *world.resource_mut::<AllLaid>());
    if !paths.is_empty() || !state.paths.is_empty() {
        paths.sort_unstable();
        forget_gone(world, &mut state, &paths);
        state.waited += 1;
        let looks = is_tool || state.waited >= LOOK;
        if looks {
            state.waited = 0;
        }
        for off in [false, true] {
            let group = paths.iter().filter(|(_, is_off)| *is_off == off);
            let group: Vec<Entity> = group.map(|(entity, _)| *entity).collect();
            if !group.is_empty() {
                lay_group(world, &mut state, &group, off, looks, is_tool);
            }
        }
    }
    *world.resource_mut::<AllLaid>() = state;
}

fn lay_group(
    world: &mut World,
    state: &mut AllLaid,
    paths: &[Entity],
    off: bool,
    mut looks: bool,
    is_tool: bool,
) {
    // Nothing shows a path that is off, so the ground keeps its grass there.
    for path in paths {
        if let Some(laid) = state.paths.get_mut(path).filter(|laid| laid.off != off) {
            laid.off = off;
            laid.tell(world, *path);
        }
    }
    let matrices: Vec<Mat4> = paths
        .iter()
        .map(|path| world_matrix(world, *path))
        .collect();
    let changed: Vec<bool> = paths
        .iter()
        .enumerate()
        .map(|(order, entity)| {
            let path = world.get::<Pathway>(*entity);
            state.paths.get(entity).is_none_or(|laid| {
                Some(&laid.path) != path || laid.matrix != matrices[order] || laid.order != order
            })
        })
        .collect();
    let news = changed.contains(&true);
    looks |= news;
    if !looks {
        return;
    }
    let grounds = grounds(world, state, off, is_tool);
    let lines: Vec<Option<(Pathway, Line)>> = paths
        .iter()
        .zip(&matrices)
        .map(|(entity, matrix)| {
            let path = world.get::<Pathway>(*entity)?.sound();
            let line = Line::new(&path, *matrix)?;
            Some((path, line))
        })
        .collect();
    let lifts = lifts(&lines);
    for (order, entity) in paths.iter().enumerate() {
        let near = match &lines[order] {
            Some((path, line)) if path.on_ground => {
                let reach = Reach::new(&line.flat(), path.width * 0.5 + 1.0);
                let sources: Vec<Source> = grounds
                    .iter()
                    .filter(|(_, low, high)| reach.touches(*low, *high))
                    .map(|(source, ..)| source.clone())
                    .collect();
                Some((reach, sources))
            }
            _ => None,
        };
        let sources = near.as_ref().map_or(Vec::new(), |near| near.1.clone());
        let same_ground = (state.paths.get(entity)).is_some_and(|laid| laid.sources == sources);
        // Its sides keep clear of the others, which may have changed.
        let has_sides = matches!(&lines[order], Some((path, _)) if path.sides != PathSide::None);
        let same_lift = (state.paths.get(entity)).is_some_and(|laid| laid.lifts == lifts[order]);
        if !changed[order] && same_ground && same_lift && !(news && has_sides) {
            continue;
        }
        let mut laid = state.paths.remove(entity).unwrap_or_else(|| {
            world.resource_mut::<Pool>().add_owner(*entity);
            Laid {
                path: Pathway::default(),
                matrix: Mat4::IDENTITY,
                order,
                lifts: [0.0; 2],
                sources: Vec::new(),
                places: Places::default(),
                off,
                middle: Vec::new(),
                half: 0.0,
                shown: Default::default(),
            }
        });
        laid.matrix = matrices[order];
        laid.order = order;
        laid.lifts = lifts[order];
        laid.sources = sources;
        if let Some(path) = world.get::<Pathway>(*entity) {
            laid.path = path.clone();
        }
        lay(
            world,
            state,
            *entity,
            &mut laid,
            (order, lifts[order]),
            &lines,
            near,
        );
        state.paths.insert(*entity, laid);
    }
}

/// How high each path has to lie to be seen where it crosses others, for both
/// looks. Most lie right on the ground.
fn lifts(lines: &[Option<(Pathway, Line)>]) -> Vec<[f32; 2]> {
    let mut lifts = vec![[0.0f32; 2]; lines.len()];
    let mut below: Vec<usize> = Vec::new();
    let mut order: Vec<usize> = (0..lines.len()).collect();
    order.sort_by_key(|index| lines[*index].as_ref().map(|(path, _)| path.layer));
    for index in order {
        let Some((path, line)) = &lines[index] else {
            continue;
        };
        for &other in &below {
            let Some((under, lower)) = &lines[other] else {
                continue;
            };
            let apart = (path.width + under.width) * 0.5;
            if path.on_ground != under.on_ground || !line.meets(lower, apart) {
                continue;
            }
            let below = lifts[other];
            for (look, lift) in lifts[index].iter_mut().enumerate() {
                let top = below[look] + shape::thickness(under, look == 1) - 0.012;
                *lift = lift.max(top);
            }
        }
        below.push(index);
    }
    lifts
}

fn ground_or_line<'a>(path: &Pathway, ground: &'a Ground, inverse: Mat4, lift: f32) -> Place<'a> {
    Place {
        ground: (path.on_ground && !ground.is_empty()).then_some(ground),
        inverse,
        lift,
    }
}

fn forget_gone(world: &mut World, state: &mut AllLaid, paths: &[(Entity, bool)]) {
    let gone: Vec<Entity> = state
        .paths
        .keys()
        .copied()
        .filter(|entity| paths.iter().all(|(path, _)| path != entity))
        .collect();
    for entity in gone {
        let laid = state.paths.remove(&entity);
        for (part, _) in laid.into_iter().flat_map(|laid| laid.shown).flatten() {
            world.try_despawn(part).ok();
        }
        Pool::release(world, entity);
        world
            .resource_mut::<PathPlaces>()
            .set(entity, Vec::new(), 0.0);
    }
}

/// Everything that a path can lie on, with the box around it.
fn grounds(
    world: &mut World,
    state: &mut AllLaid,
    with_off: bool,
    is_tool: bool,
) -> Vec<(Source, Vec3, Vec3)> {
    let mut all = world.query_filtered::<(
        Entity,
        &MeshRenderer,
        Option<&LowPoly>,
        Option<&FineGround>,
        Has<Disabled>,
    ), (Without<PathPart>, Allow<Disabled>)>();
    let meshes = world.resource::<Assets<Mesh>>();
    let materials = world.resource::<Assets<Material>>();
    let simpler = world.resource::<SimpleMeshes>();
    let mut found = Vec::new();
    for (entity, shown, low_poly, fine, is_off) in all.iter(world) {
        if is_off && !with_off {
            continue;
        }
        // What one sees through, such as tire marks, lies on the ground itself.
        let solid = |it: &&Material| it.transparency != Transparency::Blend;
        let Some(surface) = (materials.get(shown.material).filter(solid)).map(|it| it.surface)
        else {
            continue;
        };
        let is_ground = matches!(
            surface,
            Surface::Ground | Surface::SnowIce | Surface::Rock | Surface::Terrain
        );
        if !is_ground && surface != Surface::Lit {
            continue;
        }
        let simple = low_poly.map(|low| low.mesh);
        let simple = simple
            .or_else(|| simpler.get(shown.mesh))
            .unwrap_or(shown.mesh);
        let versions = match fine {
            Some(fine) => [Some(fine.version); 2],
            None => [meshes.version(shown.mesh), meshes.version(simple)],
        };
        found.push((
            is_ground,
            Source {
                entity,
                meshes: fine.is_none().then_some([shown.mesh, simple]),
                versions,
                matrix: world_matrix(world, entity),
            },
        ));
    }
    let mut grounds = Vec::new();
    for (is_ground, source) in found {
        if !is_tool {
            let (matrix, times) = state
                .moved
                .entry(source.entity)
                .or_insert((source.matrix, 0));
            if *matrix != source.matrix {
                (*matrix, *times) = (source.matrix, times.saturating_add(1));
            }
            if *times >= RESTLESS {
                continue;
            }
        }
        let around = match source.meshes {
            None => {
                let Some(fine) = world.get::<FineGround>(source.entity) else {
                    continue;
                };
                let known = state.fine_boxes.get(&source.entity);
                match known.filter(|(version, _)| *version == fine.version) {
                    Some((_, around)) => *around,
                    None => {
                        let around = box_around(&fine.mesh());
                        let kept = (fine.version, around);
                        state.fine_boxes.insert(source.entity, kept);
                        around
                    }
                }
            }
            Some([full, _]) => {
                let version = source.versions[0];
                match state
                    .boxes
                    .get(&full)
                    .filter(|(known, _)| *known == version)
                {
                    Some((_, around)) => *around,
                    None => {
                        let mesh = world.resource::<Assets<Mesh>>().get(full);
                        let around = mesh.and_then(box_around);
                        state.boxes.insert(full, (version, around));
                        around
                    }
                }
            }
        };
        let Some((from, to)) = around else {
            continue;
        };
        let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for corner in 0..8 {
            let pick = |bit: u32, low: f32, high: f32| if corner & bit == 0 { low } else { high };
            let at = Vec3::new(
                pick(1, from.x, to.x),
                pick(2, from.y, to.y),
                pick(4, from.z, to.z),
            );
            let at = source.matrix.transform_point3(at);
            (low, high) = (low.min(at), high.max(at));
        }
        let size = high - low;
        if !is_ground && (size.x < FLOOR || size.z < FLOOR) {
            continue;
        }
        grounds.push((source, low, high));
    }
    grounds.sort_unstable_by_key(|(source, ..)| source.entity);
    grounds
}

/// The corners of the box around a mesh. Characters and empty ones are no
/// ground.
fn box_around(mesh: &Mesh) -> Around {
    if mesh.skin.is_some() || mesh.vertices.is_empty() {
        return None;
    }
    let places = || mesh.vertices.iter().map(|it| Vec3::from(it.position));
    let low = places().fold(Vec3::INFINITY, Vec3::min);
    Some((low, places().fold(Vec3::NEG_INFINITY, Vec3::max)))
}

fn material(state: &mut AllLaid, world: &mut World, key: MaterialKey) -> Handle<Material> {
    if let Some((_, made)) = state.materials.iter().find(|(other, _)| *other == key) {
        return *made;
    }
    // Everywhere path, wherever on the mesh.
    let earth = |color: Vec3| {
        let mut material = Material::ground()
            .with_path(PathShape::Straight, 100.0)
            .over_ground();
        material.color2 = color.extend(material.color2.w);
        material
    };
    let made = match key {
        MaterialKey::Surface(road, color) => earth(color).with_road(road),
        MaterialKey::Plain => earth(Vec3::ONE),
        MaterialKey::Side(PathEdge::Grass) => {
            // Nearer to the green of turf than a meadow of its own.
            let mut grass = Material::grass();
            grass.color = srgb(0.50, 0.74, 0.24);
            grass.extra.x = 0.15;
            grass
        }
        MaterialKey::Side(edge) => edge.material(),
        MaterialKey::Curbs => Material::lit(Vec4::ONE),
        MaterialKey::Lines => {
            let mut material = earth(Vec3::splat(0.72));
            material.params.y = 0.2;
            material
        }
    };
    let made = world.resource_mut::<Assets<Material>>().add(made);
    state.materials.push((key, made));
    made
}

fn lay(
    world: &mut World,
    state: &mut AllLaid,
    entity: Entity,
    laid: &mut Laid,
    (order, lifts): (usize, [f32; 2]),
    lines: &[Option<(Pathway, Line)>],
    near: Option<(Reach, Vec<Source>)>,
) {
    let mut parts: [Option<([Mesh; 2], [MaterialKey; 2])>; PARTS.len()] = Default::default();
    let mut middle = Vec::new();
    let mut half = 0.0;
    laid.places = Places::default();
    if let Some((path, line)) = &lines[order] {
        let mut grounds = [Ground::default(), Ground::default()];
        if let Some((reach, sources)) = &near {
            for source in sources {
                let fine = world.get::<FineGround>(source.entity).map(FineGround::mesh);
                let meshes = world.resource::<Assets<Mesh>>();
                for (look, ground) in grounds.iter_mut().enumerate() {
                    let kept = source.meshes.and_then(|both| meshes.get(both[look]));
                    if let Some(mesh) = kept.or(fine.as_ref()) {
                        ground.add(mesh, source.matrix, reach);
                    }
                }
            }
        }
        let inverse = laid.matrix.inverse();
        let [full, simple] = grounds.each_ref();
        let places = [
            ground_or_line(path, full, inverse, lifts[0]),
            ground_or_line(path, simple, inverse, lifts[1]),
        ];
        laid.places = line.places(path, laid.matrix, &places[0]);
        parts[0] = Some((
            [
                shape::surface(path, line, &places[0]),
                shape::simple_surface(path, line, &places[1]),
            ],
            [
                MaterialKey::Surface(path.surface, path.color),
                MaterialKey::Plain,
            ],
        ));
        let taken = |at: Vec2| {
            let others = lines
                .iter()
                .enumerate()
                .filter(|(other, _)| *other != order);
            others.flat_map(|(_, other)| other).any(|(other, line)| {
                other.on_ground == path.on_ground && line.distance(at) < other.width * 0.5 + 0.1
            })
        };
        if path.sides == PathSide::Curbs {
            let made = places
                .each_ref()
                .map(|place| shape::curbs(path, line, place, taken));
            parts[1] = Some((made, [MaterialKey::Curbs; 2]));
        }
        if let Some(edge) = path.sides.edge() {
            let made = [false, true].map(|simple| {
                shape::edges(path, edge, line, &places[simple as usize], simple, taken)
            });
            parts[1] = Some((made, [MaterialKey::Side(edge); 2]));
        }
        let painted = [0, 1].map(|look| shape::lines(path, line, &places[look], look == 1));
        if let [Some(full), Some(simple)] = painted {
            parts[2] = Some(([full, simple], [MaterialKey::Lines; 2]));
        }
        if path.on_ground {
            half = path.width * 0.5 + 0.05;
            if path.sides == PathSide::Curbs {
                half += shape::CURB_WIDTH;
            }
            middle = line.on(&places[0]);
        }
    }
    (laid.middle, laid.half) = (middle, half);
    laid.tell(world, entity);
    for (index, part) in parts.into_iter().enumerate() {
        let has_some = |part: &([Mesh; 2], _)| part.0.iter().any(|mesh| !mesh.indices.is_empty());
        let Some((made, keys)) = part.filter(has_some) else {
            if let Some((shown, mut meshes)) = laid.shown[index].take() {
                world.try_despawn(shown).ok();
                for mesh in &mut meshes {
                    Pool::give_back(world, entity, mesh);
                }
            }
            continue;
        };
        let known = laid.shown[index].filter(|(shown, _)| world.get_entity(*shown).is_ok());
        let (shown, mut meshes) = known.unwrap_or_else(|| {
            let shown = world.spawn((Generated, PARTS[index], ChildOf(entity))).id();
            (shown, [None; 2])
        });
        for (place, mesh) in meshes.iter_mut().zip(made) {
            Pool::put(world, entity, place, mesh);
        }
        let [full, simple] = keys.map(|key| material(state, world, key));
        if PARTS[index] == PathPart::Lines || keys[0] == MaterialKey::Curbs {
            // Too thin to melt into the road, and painted with hard borders.
            world.entity_mut(shown).insert(EdgeBlend { amount: 0.0 });
        }
        if let [Some(mesh), Some(low)] = meshes {
            world.entity_mut(shown).insert((
                MeshRenderer {
                    mesh,
                    material: full,
                },
                LowPoly {
                    mesh: low,
                    material: simple,
                    distance: 0.0,
                },
            ));
        }
        laid.shown[index] = Some((shown, meshes));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Hills of large facets, and what a path on them is shown with.
    fn shown(path: Pathway) -> (App, Entity) {
        let mut app = App::new();
        app.add_plugin(plugin);
        let hills = |x: f32, z: f32| (x * 0.5).sin() * 1.1 + (z * 0.4).cos() * 0.7;
        let mesh = Mesh::terrain(40.0, 14, hills);
        let mesh = app.world.resource_mut::<Assets<Mesh>>().add(mesh);
        let mut materials = app.world.resource_mut::<Assets<Material>>();
        let material = materials.add(Material::ground());
        app.world.spawn(MeshRenderer { mesh, material });
        let path = app.world.spawn((path, Transform::from_xyz(1.0, 0.0, 2.0)));
        let path = path.id();
        app.tick(0.02);
        (app, path)
    }

    fn meshes(app: &mut App) -> Vec<(PathPart, [Mesh; 2])> {
        let mut parts = app.world.query::<(&PathPart, &MeshRenderer, &LowPoly)>();
        let all = app.world.resource::<Assets<Mesh>>();
        parts
            .iter(&app.world)
            .map(|(part, full, low)| {
                let meshes = [full.mesh, low.mesh].map(|mesh| all.get(mesh).unwrap().clone());
                (*part, meshes)
            })
            .collect()
    }

    fn area(mesh: &Mesh) -> f32 {
        let corner = |index: &u32| Vec3::from(mesh.vertices[*index as usize].position);
        mesh.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|three| {
                let [a, b, c] = [0, 1, 2].map(|index| corner(&three[index]));
                (b - a).cross(c - a).y.max(0.0) * 0.5
            })
            .sum()
    }

    #[test]
    fn every_kind_of_path_is_made_for_both_looks() {
        for surface in Road::ALL {
            for closed in [false, true] {
                let path = Pathway {
                    surface,
                    closed,
                    sides: PathSide::Stones,
                    lines: RoadLines::MiddleAndSides,
                    ..Pathway::default()
                };
                let (mut app, _) = shown(path);
                let parts = meshes(&mut app);
                assert_eq!(parts.len(), 3, "{surface:?}");
                for (part, both) in parts {
                    for mesh in both {
                        assert!(!mesh.indices.is_empty(), "{surface:?} {part:?}");
                        for vertex in &mesh.vertices {
                            let numbers = vertex.position.iter().chain(&vertex.normal);
                            assert!(numbers.into_iter().all(|number| number.is_finite()));
                        }
                        if part == PathPart::Surface && !closed {
                            // About as wide and long as wanted.
                            let area = area(&mesh);
                            assert!((20.0..60.0).contains(&area), "{surface:?} {area}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_tight_bend_has_no_holes() {
        // Small stones, and a road that is wide for its bend.
        for (width, large, surface) in [(2.4, 1.0, Road::Cobblestones), (8.0, 2.2, Road::Asphalt)] {
            let points = [
                [-6.0, 0.0],
                [-2.0, 0.0],
                [1.0, 4.0],
                [3.0, -1.0],
                [6.0, 0.0],
            ];
            let path = Pathway {
                width,
                uneven: 0.0,
                surface,
                on_ground: false,
                ..Pathway::new(points.map(|[x, z]| Vec3::new(x, 0.0, z) * large))
            };
            let (mut app, _) = shown(path);
            let both = meshes(&mut app).remove(0).1;
            for mesh in both {
                let corner = |index: &u32| {
                    let at = mesh.vertices[*index as usize].position;
                    Vec2::new(at[0], at[2])
                };
                let covers = |at: Vec2| {
                    mesh.indices.as_chunks::<3>().0.iter().any(|three| {
                        let [a, b, c] = [0, 1, 2].map(|index| corner(&three[index]));
                        let sides = [(a, b), (b, c), (c, a)];
                        let sides = sides.map(|(a, b)| (b - a).perp_dot(at - a));
                        sides.iter().all(|side| *side >= -1e-4)
                            || sides.iter().all(|side| *side <= 1e-4)
                    })
                };
                // All around the bend at the third point.
                for step in 0..4000 {
                    let turn = Vec2::from_angle(step as f32 * 2.4);
                    let at =
                        Vec2::new(1.0, 4.0) * large + turn * (step as f32 / 4000.0) * width * 0.4;
                    assert!(covers(at), "{at}");
                }
            }
        }
    }

    #[test]
    fn it_follows_its_points_and_leaves_nothing_behind() {
        let (mut app, path) = shown(Pathway::default());
        // Tire marks lie on a road, and are no ground for it.
        let plate = Mesh::cuboid(Vec3::new(9.0, 0.02, 9.0));
        let mesh = app.world.resource_mut::<Assets<Mesh>>().add(plate);
        let mut material = Material::lit(Vec4::ONE);
        material.transparency = Transparency::Blend;
        let material = app.world.resource_mut::<Assets<Material>>().add(material);
        app.world.spawn((
            MeshRenderer { mesh, material },
            Transform::from_xyz(1.0, 6.0, 2.0),
        ));
        for _ in 0..2 * LOOK {
            app.tick(0.02);
        }
        let highest = |mesh: &Mesh| {
            let places = mesh.vertices.iter().map(|it| it.position[1]);
            places.fold(f32::NEG_INFINITY, f32::max)
        };
        assert!(highest(&meshes(&mut app)[0].1[0]) < 3.0);
        let before = area(&meshes(&mut app)[0].1[0]);
        assert!(app
            .world
            .resource::<PathPlaces>()
            .covers(Vec3::new(1.0, 0.5, 2.0)));
        let mut edited = app.world.get_mut::<Pathway>(path).unwrap();
        edited.points.push(Vec3::new(14.0, 0.0, 0.0));
        app.tick(0.02);
        assert!(area(&meshes(&mut app)[0].1[0]) > before + 8.0);
        app.world.entity_mut(path).remove::<Pathway>();
        app.tick(0.02);
        assert!(meshes(&mut app).is_empty());
        assert!(!app
            .world
            .resource::<PathPlaces>()
            .covers(Vec3::new(1.0, 0.5, 2.0)));
    }

    #[test]
    fn curbs_stand_only_in_bends_and_do_not_cross_themselves() {
        let path = |points: &[[f32; 2]], closed| Pathway {
            sides: PathSide::Curbs,
            closed,
            width: 8.0,
            on_ground: false,
            ..Pathway::new(points.iter().map(|[x, z]| Vec3::new(*x, 0.0, *z)))
        };
        let made = |path: &Pathway| {
            let line = Line::new(path, Mat4::IDENTITY).expect("a line");
            let place = Place {
                ground: None,
                inverse: Mat4::IDENTITY,
                lift: 0.0,
            };
            shape::curbs(path, &line, &place, |_| false)
        };
        let straight = made(&path(&[[0.0, 0.0], [20.0, 0.0], [40.0, 0.0]], false));
        assert!(straight.indices.is_empty(), "no curbs where nobody turns");
        let ring = path(&[[0.0, 0.0], [30.0, 0.0], [30.0, 20.0], [0.0, 20.0]], true);
        let line = Line::new(&ring, Mat4::IDENTITY).expect("a line");
        let bend = made(&ring);
        assert!(!bend.indices.is_empty());
        // So tight that the strip on the inside would fold.
        let tight = path(&[[0.0, 0.0], [12.0, 0.0], [12.0, 3.0], [0.0, 9.0]], true);
        let inside = Line::new(&tight, Mat4::IDENTITY).expect("a line");
        for (mesh, line) in [(bend, line), (made(&tight), inside)] {
            for corner in &mesh.vertices {
                let far = line.distance(Vec2::new(corner.position[0], corner.position[2]));
                assert!(far > 3.94, "{far} meters from the middle is on the road");
            }
        }
    }
}
