//! Prints and dust below the feet of whoever walks. Both take their color from
//! the ground: white powder on snow, bits of grass in a meadow, drops in water.

pub(crate) mod effects;
pub(crate) mod ground;

use std::collections::{HashMap, VecDeque};

use real_engine::prelude::*;
use real_engine::transform::{world_matrix, Generated};
use real_physics::{CharacterState, Collider, ColliderShape, Dimension};
use serde::{Deserialize, Serialize};

use effects::{Look, Looks};
use ground::{Below, Boxes};

pub use ground::StepGround;

/// Leaves footprints and dust while its object walks, runs, jumps and lands.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct Footsteps {
    /// Whether feet leave prints. Never on dry stone and wood, and not in 2D.
    pub prints: bool,
    /// How much dust there is. Zero is none, 1 is usual.
    pub dust: f32,
    /// The length of a shoe, in meters.
    pub size: f32,
    /// From one print to the next.
    pub stride: f32,
    /// How far apart left and right are.
    pub apart: f32,
    /// How far below the object its feet are. Zero takes it from the collider.
    pub below: f32,
    /// Seconds until a print is gone.
    pub lasts: f32,
}

impl Default for Footsteps {
    fn default() -> Self {
        Self {
            prints: true,
            dust: 1.0,
            size: 0.42,
            stride: 0.8,
            apart: 0.3,
            below: 0.0,
            lasts: 14.0,
        }
    }
}

/// One footprint.
#[derive(Component)]
pub(crate) struct Print {
    look: Look,
    age: f32,
    lasts: f32,
    /// How far it faded, in steps that many prints share.
    faded: u32,
}

/// So many prints are there at most. The oldest make room.
const MOST_PRINTS: usize = 240;
const FADES: u32 = 8;
/// Longer ways between two pictures are no walking.
const JUMP: f32 = 2.0;
/// So many steps leave water on dry ground.
const WET: u32 = 9;

#[derive(Default)]
struct Walker {
    last: Vec3,
    /// What it stands on, and where that was.
    on: Option<(Entity, Mat4)>,
    travelled: f32,
    left: bool,
    wet: u32,
    grounded: bool,
    in_air: f32,
    /// How fast it fell.
    falling: f32,
    seen: bool,
}

#[derive(Resource, Default)]
struct Steps {
    walkers: HashMap<Entity, Walker>,
    prints: VecDeque<Entity>,
    looks: Looks,
    boxes: Boxes,
}

/// Part of [`crate::plugin`]. For games that put together their own.
pub fn plugin(app: &mut App) {
    app.world.init_resource::<Steps>();
    app.add_systems(Stage::Update, (walk, fade).chain());
}

/// From the object down to its soles.
fn below(world: &World, entity: Entity, steps: &Footsteps) -> f32 {
    if steps.below > 0.0 {
        return steps.below;
    }
    let Some(collider) = world.get::<Collider>(entity) else {
        return 0.0;
    };
    let half = match &collider.shape {
        ColliderShape::Box { size } => size.y * 0.5,
        ColliderShape::Sphere { radius } => *radius,
        ColliderShape::Capsule { height, .. } => height * 0.5,
        _ => 0.0,
    };
    let scale = world.get::<Transform>(entity).map_or(1.0, |it| it.scale.y);
    (half - collider.offset.y) * scale
}

fn walk(world: &mut World) {
    let mut all = world.query::<(Entity, &Footsteps)>();
    let all: Vec<(Entity, Footsteps)> = all.iter(world).map(|(at, steps)| (at, *steps)).collect();
    world.resource_scope(|world, mut state: Mut<Steps>| {
        let delta = world.resource::<Time>().delta;
        for walker in state.walkers.values_mut() {
            walker.seen = false;
        }
        if delta > 0.0 {
            for (entity, steps) in all {
                step(world, &mut state, entity, &steps, delta);
            }
        }
        state
            .walkers
            .retain(|_, walker| walker.seen || delta <= 0.0);
    });
}

fn step(world: &mut World, state: &mut Steps, entity: Entity, steps: &Footsteps, delta: f32) {
    let foot = world_matrix(world, entity).w_axis.truncate();
    let foot = foot - Vec3::Y * below(world, entity, steps);
    let flat = world.get::<Dimension>(entity) == Some(&Dimension::D2);
    let character = world.get::<CharacterState>(entity).copied();
    let walker = state.walkers.entry(entity).or_insert_with(|| Walker {
        last: foot,
        grounded: true,
        ..Walker::default()
    });
    walker.seen = true;
    // Whoever is carried does not walk.
    let mut carried = Vec3::ZERO;
    if let Some((ground, before)) = walker.on {
        match world.get_entity(ground).is_ok() {
            true => {
                let now = world_matrix(world, ground);
                carried = (now * before.inverse()).transform_point3(walker.last) - walker.last;
                walker.on = Some((ground, now));
            }
            false => walker.on = None,
        }
    }
    let moved = foot - std::mem::replace(&mut walker.last, foot) - carried;
    if !moved.is_finite() || moved.length() > JUMP {
        walker.travelled = 0.0;
        return;
    }
    let across = if flat {
        moved.with_y(0.0).with_z(0.0)
    } else {
        moved.with_y(0.0)
    };
    let speed = across.length() / delta;
    let rising = moved.y / delta;
    let grounded = match character {
        Some(character) => character.grounded,
        // Nobody says, so it stands while it neither falls nor jumps.
        None => rising.abs() < 1.5 + speed,
    };
    let was = std::mem::replace(&mut walker.grounded, grounded);
    let landed = grounded && !was && walker.in_air > 0.12;
    let jumped = !grounded && was && rising > 1.5;
    let fell = walker.falling;
    if grounded {
        (walker.in_air, walker.falling) = (0.0, 0.0);
    } else {
        walker.in_air += delta;
        walker.falling = -rising;
        if !jumped {
            return;
        }
    }
    walker.travelled += across.length();
    let stride = steps.stride.max(0.1);
    let is_step = grounded && walker.travelled >= stride;
    if !(is_step || jumped || (landed && fell > 1.5)) {
        return;
    }
    if is_step {
        walker.travelled = (walker.travelled - stride).min(stride);
        walker.left = !walker.left;
    }
    let way = across.normalize_or(Vec3::NEG_Z);
    let right = way.cross(Vec3::Y);
    let side = if walker.left { -0.5 } else { 0.5 } * steps.apart;
    let place = match (flat, landed || jumped) {
        (false, false) => foot + right * side,
        _ => foot,
    };
    let below = match flat {
        true => ground::below_2d(world, place, entity),
        false => ground::below(world, &mut state.boxes, place, entity),
    };
    let Some(below) = below else {
        return;
    };
    let walker = state.walkers.entry(entity).or_default();
    if walker.on.is_none_or(|(ground, _)| ground != below.entity) {
        walker.on = Some((below.entity, world_matrix(world, below.entity)));
    }
    if below.kind == StepGround::Water {
        walker.wet = WET;
    }
    let strength = match (landed, jumped) {
        (true, _) => (fell / 5.0).clamp(0.6, 1.8),
        (_, true) => 0.6,
        // Who walks slowly raises little.
        _ => ((speed - 1.0) / 6.0).clamp(0.0, 0.7),
    };
    effects::puff(world, &below, strength * steps.dust, way * speed, flat);

    if flat || !steps.prints || !grounded {
        return;
    }
    let wet = walker.wet;
    walker.wet = walker.wet.saturating_sub(1);
    let left = walker.left;
    if landed && !is_step {
        for side in [-0.5, 0.5] {
            let at = below.point + right * side * steps.apart;
            print(
                world,
                state,
                &Below { point: at, ..below },
                steps,
                way,
                side < 0.0,
                wet,
            );
        }
        return;
    }
    // Real trails are pressed into snow that lies still.
    let presses = world
        .get::<SnowTrail>(entity)
        .is_some_and(|trail| trail.active);
    if !(presses && below.deep && below.kind == StepGround::Snow) {
        print(world, state, &below, steps, way, left, wet);
    }
}

fn print(
    world: &mut World,
    state: &mut Steps,
    below: &Below,
    steps: &Footsteps,
    way: Vec3,
    left: bool,
    wet: u32,
) {
    let Some(look) = Look::on(below, wet as f32 / WET as f32) else {
        return;
    };
    let normal = below.normal;
    let ahead = (way - normal * way.dot(normal)).normalize_or(Vec3::NEG_Z);
    let turn = Mat4::from_cols(
        ahead.cross(normal).extend(0.0),
        normal.extend(0.0),
        (-ahead).extend(0.0),
        (below.point + normal * 0.014).extend(1.0),
    );
    let parent = world_matrix(world, below.entity);
    if parent.determinant().abs() < 1e-9 {
        return;
    }
    let size = Mat4::from_scale(Vec3::splat(steps.size.max(0.02)));
    let (scale, rotation, translation) =
        (parent.inverse() * turn * size).to_scale_rotation_translation();
    let renderer = state.looks.renderer(world, look, 0, left);
    let shown = world.spawn((
        Generated,
        Print {
            look,
            age: 0.0,
            lasts: steps.lasts.max(0.1),
            faded: 0,
        },
        renderer,
        Transform {
            translation,
            rotation,
            scale,
        },
        // It goes along with ground that moves.
        ChildOf(below.entity),
    ));
    state.prints.push_back(shown.id());
    while state.prints.len() > MOST_PRINTS {
        if let Some(oldest) = state.prints.pop_front() {
            world.try_despawn(oldest).ok();
        }
    }
}

fn fade(world: &mut World) {
    let delta = world.resource::<Time>().delta;
    world.resource_scope(|world, mut state: Mut<Steps>| {
        let state = &mut *state;
        state.prints.retain(|&entity| {
            let Some(mut print) = world.get_mut::<Print>(entity) else {
                return false;
            };
            print.age += delta;
            let part = print.age / print.lasts;
            // It stays for a while before it fades.
            let faded = ((part - 0.5).max(0.0) * 2.0 * FADES as f32) as u32;
            if part >= 1.0 {
                world.try_despawn(entity).ok();
                return false;
            }
            if faded != print.faded {
                print.faded = faded;
                let look = print.look;
                let material = state.looks.material(world, look, faded);
                if let Some(mut renderer) = world.get_mut::<MeshRenderer>(entity) {
                    renderer.material = material;
                }
            }
            true
        });
    });
}

#[cfg(test)]
mod tests;
