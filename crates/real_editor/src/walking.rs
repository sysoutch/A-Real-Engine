//! Shows where figures can walk: a colored layer on the ground, the ways that
//! agents take, and the links between places.

use std::time::{Duration, Instant};

use real_engine::prelude::*;
use real_engine::render::Vertex;
use real_nav::{Figure, LinkKind, Nav, NavAgent, NavBody, NavLink, NavObstacle, NavState};
use real_physics::{Collider, Dimension};

use crate::live::Live;

/// How often the scene is looked at again while it is edited.
const LOOK: Duration = Duration::from_millis(250);
/// How high the layer is above the ground, in meters.
const ABOVE: f32 = 0.05;

const GROUND: Vec4 = Vec4::new(0.0, 0.25, 0.85, 0.5);
const RIM: Vec4 = Vec4::new(0.05, 0.75, 1.0, 1.0);
const WAY: Vec4 = Vec4::new(1.0, 0.72, 0.0, 1.0);
/// Its end cannot be reached.
const NO_WAY: Vec4 = Vec4::new(1.0, 0.12, 0.08, 1.0);
const LINK: Vec4 = Vec4::new(1.0, 0.08, 0.6, 1.0);
const BLOCK: Vec4 = Vec4::new(1.0, 0.35, 0.05, 1.0);

/// The layer in one world. It is there as long as it is shown.
#[derive(Resource)]
struct Sheet {
    entity: Entity,
    mesh: Handle<Mesh>,
    /// Which mesh of the navigation it shows, and its version.
    shows: Option<(usize, u32)>,
    rims: Vec<Line>,
}

/// What the scene view shows about walking.
#[derive(Default)]
pub struct Walking {
    pub shown: bool,
    /// A way that the assistant asked for, and whether it leads to its end.
    pub way: Option<(Vec<Vec3>, bool)>,
    looked: Option<Instant>,
    /// How many square meters can be walked on, and for which figure.
    pub ground: Option<(f32, Figure)>,
    pub ready: bool,
}

/// Whether a world is flat and seen from above: all that is solid in it is.
fn is_flat(world: &mut World, two_d: bool) -> bool {
    let mut any = false;
    let mut solids = world.query_filtered::<Option<&Dimension>, With<Collider>>();
    let flat = solids.iter(world).all(|dimension| {
        any = true;
        dimension == Some(&Dimension::D2)
    });
    if any {
        flat
    } else {
        two_d
    }
}

/// The figure that the layer is for: that of a chosen agent, or the first one.
pub fn figure(world: &mut World, chosen: Option<Entity>, two_d: bool) -> Figure {
    let flat = is_flat(world, two_d);
    let agent = |world: &World, entity| {
        let agent = world.get::<NavAgent>(entity)?;
        let dimension = world.get::<Dimension>(entity);
        Some(agent.figure(dimension.map_or(flat, |own| *own == Dimension::D2)))
    };
    if let Some(figure) = chosen.and_then(|entity| agent(world, entity)) {
        return figure;
    }
    let mut agents = world.query_filtered::<Entity, With<NavAgent>>();
    let first = agents.iter(world).min();
    first
        .and_then(|entity| agent(world, entity))
        .unwrap_or_else(|| NavAgent::default().figure(flat))
}

/// Works out at once where figures can walk in a scene that is edited.
pub fn work_out(world: &mut World, figure: &Figure) -> usize {
    let index = world.resource_mut::<Nav>().mesh_for(figure);
    // What can move counts as a wall after it stood still for a while.
    for _ in 0..3 {
        real_runtime::look_at_scene(world);
    }
    world.resource_mut::<Nav>().finish();
    index
}

impl Walking {
    /// Brings the layer up to date. Says whether it is still being worked out.
    pub fn refresh(
        &mut self,
        live: &mut Live,
        editing: bool,
        chosen: Option<Entity>,
        camera: Vec3,
        two_d: bool,
    ) -> bool {
        let world = &mut live.app.world;
        if !self.shown {
            if let Some(sheet) = world.remove_resource::<Sheet>() {
                world.try_despawn(sheet.entity).ok();
            }
            self.looked = None;
            self.ground = None;
            return false;
        }
        let figure = figure(world, chosen, two_d);
        let index = world.resource_mut::<Nav>().mesh_for(&figure);
        if editing {
            if self.looked.is_none_or(|looked| looked.elapsed() > LOOK) {
                self.looked = Some(Instant::now());
                real_runtime::look_at_scene(world);
            }
            world.resource_mut::<Nav>().work(&[camera]);
        }
        if world.get_resource::<Sheet>().is_none() {
            let sheet = Self::sheet(world);
            world.insert_resource(sheet);
        }
        world.resource_scope(|world, mut sheet: Mut<Sheet>| {
            // Another scene takes everything of the last one along.
            if world.get_entity(sheet.entity).is_err() {
                *sheet = Self::sheet(world);
            }
            let layer = flat_layer(world);
            let nav = world.resource::<Nav>();
            let ground = nav.mesh(index);
            self.ready = nav.is_ready();
            self.ground = Some((ground.ground(), figure));
            let shows = Some((index, ground.version()));
            if sheet.shows == shows {
                return;
            }
            sheet.shows = shows;
            let (up, layer) = match figure.flat {
                true => (Vec3::ZERO, layer),
                false => (Vec3::Y * ABOVE, 0.0),
            };
            let normal = if figure.flat { Vec3::Z } else { Vec3::Y };
            let mut mesh = Mesh::default();
            ground.quads(layer, |quad| {
                let first = mesh.vertices.len() as u32;
                let corner = |at: Vec3| Vertex::new(at + up, normal, Vec2::ZERO);
                mesh.vertices.extend(quad.map(corner));
                mesh.indices
                    .extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
            });
            sheet.rims.clear();
            ground.rims(layer, |from, to| {
                sheet.rims.push(Line {
                    from: from + up,
                    to: to + up,
                    color: RIM,
                });
            });
            let handle = sheet.mesh;
            world.resource_mut::<Assets<Mesh>>().set(handle, mesh);
        });
        !self.ready
    }

    fn sheet(world: &mut World) -> Sheet {
        let mesh = world.resource_mut::<Assets<Mesh>>().add(Mesh::default());
        let material = world.resource_mut::<Assets<Material>>().add(Material {
            unlit: true,
            double_sided: true,
            transparency: Transparency::Blend,
            ..Material::lit(GROUND)
        });
        let entity = world
            .spawn((
                Generated,
                Transform::default(),
                MeshRenderer { mesh, material },
                NoShadow,
                Layers(LAYER),
                // Over glass and water, which are on the ground too.
                DrawOrder(1000),
            ))
            .id();
        Sheet {
            entity,
            mesh,
            shows: None,
            rims: Vec::new(),
        }
    }

    /// The lines about walking: everything if the layer is shown, otherwise only
    /// what belongs to the chosen objects.
    pub fn lines(&self, live: &mut Live, chosen: &[Entity], editing: bool, lines: &mut Vec<Line>) {
        let world = &mut live.app.world;
        let mut agents = world.query_filtered::<Entity, With<NavAgent>>();
        let agents: Vec<Entity> = agents
            .iter(world)
            .filter(|entity| self.shown || chosen.contains(entity))
            .collect();
        if editing && !agents.is_empty() {
            real_runtime::stand_in_scene(world);
        }
        if let Some(sheet) = world.get_resource::<Sheet>() {
            lines.extend(&sheet.rims);
        }
        for entity in agents {
            show_agent(world, entity, lines);
        }
        let flat = is_flat(world, false);
        let mut links = world.query::<(Entity, &NavLink, &GlobalTransform)>();
        for (entity, link, place) in links.iter(world) {
            if self.shown || chosen.contains(&entity) {
                show_link(link, place.0, flat, lines);
            }
        }
        let mut blocks = world.query::<(Entity, &NavObstacle, &GlobalTransform)>();
        for (entity, block, place) in blocks.iter(world) {
            if block.size != Vec3::ZERO && (self.shown || chosen.contains(&entity)) {
                show_box(block.size, place.0, lines);
            }
        }
        if let Some((way, complete)) = &self.way {
            let color = if *complete { WAY } else { NO_WAY };
            show_way(way, flat, color, lines);
        }
    }
}

/// The bit of the layer. Only the scene view sees it.
pub const LAYER: u32 = 1 << 31;

/// In front of everything in a flat world.
fn flat_layer(world: &mut World) -> f32 {
    let mut sprites = world.query_filtered::<&GlobalTransform, With<Sprite>>();
    let front = sprites.iter(world).map(|place| place.0.w_axis.z);
    front.fold(0.0, f32::max) + ABOVE
}

fn push(lines: &mut Vec<Line>, from: Vec3, to: Vec3, color: Vec4) {
    lines.push(Line { from, to, color });
}

/// A line that is some centimeters wide, seen from everywhere.
fn band(lines: &mut Vec<Line>, from: Vec3, to: Vec3, color: Vec4) {
    let along = (to - from).normalize_or_zero();
    let (side, up) = along.any_orthonormal_pair();
    if along == Vec3::ZERO {
        return;
    }
    for step in -2..=2 {
        for across in [side, up] {
            let aside = across * step as f32 * 0.014;
            push(lines, from + aside, to + aside, color);
        }
    }
}

fn ring(middle: Vec3, radius: f32, flat: bool, color: Vec4, lines: &mut Vec<Line>) {
    const STEPS: i32 = 28;
    let at = |step: i32| {
        let turn = Vec2::from_angle(step as f32 / STEPS as f32 * std::f32::consts::TAU) * radius;
        middle
            + match flat {
                true => turn.extend(0.0),
                false => Vec3::new(turn.x, 0.0, turn.y),
            }
    };
    for step in 0..STEPS {
        push(lines, at(step), at(step + 1), color);
    }
}

/// A line above the ground, with a ring at its end.
fn show_way(way: &[Vec3], flat: bool, color: Vec4, lines: &mut Vec<Line>) {
    let up = if flat { Vec3::Z * 0.1 } else { Vec3::Y * 0.12 };
    for pair in way.windows(2) {
        band(lines, pair[0] + up, pair[1] + up, color);
    }
    if let Some(end) = way.last() {
        ring(*end + up, 0.25, flat, color, lines);
    }
}

/// How much room an agent takes, and its way.
fn show_agent(world: &World, entity: Entity, lines: &mut Vec<Line>) {
    let (Some(agent), Some(place)) = (world.get::<NavAgent>(entity), world.get(entity)) else {
        return;
    };
    let place = GlobalTransform::translation(place);
    let body = world.get::<NavBody>(entity).copied().unwrap_or_default();
    let feet = if body.flat {
        place
    } else {
        place - Vec3::Y * body.feet
    };
    ring(feet, agent.radius, body.flat, RIM, lines);
    if !body.flat {
        let head = feet + Vec3::Y * agent.height;
        ring(head, agent.radius, false, RIM, lines);
        for side in [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z] {
            let side = side * agent.radius;
            push(lines, feet + side, head + side, RIM);
        }
    }
    if let Some(state) = world
        .get::<NavState>(entity)
        .filter(|state| state.is_walking())
    {
        let mut way = vec![feet];
        way.extend(state.way());
        if way.len() > 1 {
            let color = if state.is_reachable() { WAY } else { NO_WAY };
            show_way(&way, body.flat, color, lines);
        }
    }
}

/// The course of a link, with a ring at both ends and an arrow at those that
/// it leads to.
fn show_link(link: &NavLink, place: Mat4, flat: bool, lines: &mut Vec<Line>) {
    let from = place.w_axis.truncate();
    let to = place.transform_point3(link.to);
    let course = link.course(from, to, flat);
    for pair in course.windows(2) {
        band(lines, pair[0], pair[1], LINK);
    }
    ring(from, 0.3, flat, LINK, lines);
    ring(to, 0.3, flat, LINK, lines);
    let mut arrow = |end: Vec3, before: Vec3| {
        let along = (end - before).normalize_or_zero();
        let up = if flat { Vec3::Z } else { Vec3::Y };
        let side = along.cross(up).try_normalize().unwrap_or(Vec3::X);
        for side in [side, -side] {
            band(lines, end, end - along * 0.35 + side * 0.18, LINK);
        }
    };
    let count = course.len();
    arrow(course[count - 1], course[count - 2]);
    if link.both_ways {
        arrow(course[0], course[1]);
    }
    if link.kind == LinkKind::Climb && !flat {
        // Rungs, so that it looks like a ladder.
        let (low, high) = if from.y <= to.y {
            (from, to)
        } else {
            (to, from)
        };
        let across = Vec3::new(high.x - low.x, 0.0, high.z - low.z);
        let side = across.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X) * 0.25;
        for rung in 1..((high.y - low.y) / 0.35) as i32 {
            let at = low + Vec3::Y * rung as f32 * 0.35;
            band(lines, at - side, at + side, LINK);
        }
    }
}

fn show_box(size: Vec3, place: Mat4, lines: &mut Vec<Line>) {
    let corner = |index: usize| {
        let half = |bit: usize| if index >> bit & 1 == 0 { -0.5 } else { 0.5 };
        place.transform_point3(size * Vec3::new(half(0), half(1), half(2)))
    };
    for index in 0..8 {
        for bit in [1, 2, 4] {
            if index & bit == 0 {
                push(lines, corner(index), corner(index | bit), BLOCK);
            }
        }
    }
}
