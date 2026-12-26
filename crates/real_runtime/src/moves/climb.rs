//! Characters that climb ladders, walls and ropes.

use real_animation::AnimationPlayer;
use real_engine::prelude::*;
use real_engine::transform::world_matrix;
use real_physics::{
    CharacterController, CharacterState, Dimension, Physics, PhysicsFilter, PhysicsHit, Velocity,
};
use serde::{Deserialize, Serialize};

use super::{below, fall, half_size};
use crate::limbs::{LimbState, Limbs, Target};

/// Lets a character climb what has [`Climbable`]. Walking against it climbs up,
/// walking away from it climbs down, and jumping lets go.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform, ClimbState)]
#[serde(default)]
pub struct Climbing {
    /// Meters per second.
    pub speed: f32,
    /// How far from its side it gets hold of something.
    pub reach: f32,
}

impl Default for Climbing {
    fn default() -> Self {
        Self {
            speed: 2.0,
            reach: 0.3,
        }
    }
}

/// Something with a collider that characters with [`Climbing`] can climb.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct Climbable {
    /// From one rung to the next, in meters. Hands and feet hold on to those. Zero for a
    /// wall with holds everywhere.
    pub rungs: f32,
    /// Whether one can also climb to the sides.
    pub sideways: bool,
}

impl Default for Climbable {
    fn default() -> Self {
        Self {
            rungs: 0.0,
            sideways: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
enum Doing {
    #[default]
    Nothing,
    /// Holds on to something whose surface points here.
    Holds { on: Entity, normal: Vec3 },
    /// Pulls itself up over the edge, which is this high.
    PullsUp { normal: Vec3, edge: f32, left: f32 },
}

/// Where a hand or a foot holds on.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Hold {
    from: Vec3,
    to: Vec3,
    /// From 0 to 1 on its way there.
    moved: f32,
    known: bool,
}

#[derive(Component, Debug, Clone, Default)]
pub struct ClimbState {
    doing: Doing,
    /// Where it went in the last step.
    went: Vec3,
    /// Seconds until it may take hold again.
    waits: f32,
    holds: [Hold; 4],
    holding: bool,
}

impl ClimbState {
    pub fn climbs(&self) -> bool {
        self.doing != Doing::Nothing
    }

    /// How fast, in any direction. Below zero on the way down.
    pub fn speed(&self) -> f32 {
        let speed = if self.climbs() {
            self.went.length()
        } else {
            0.0
        };
        if self.went.y < -0.01 {
            -speed
        } else {
            speed
        }
    }

    fn normal(&self) -> Option<Vec3> {
        match self.doing {
            Doing::Nothing => None,
            Doing::Holds { normal, .. } | Doing::PullsUp { normal, .. } => Some(normal),
        }
    }
}

/// Walls lean at most this much.
const STEEP: f32 = 0.55;
/// How directly one has to walk against something to take hold of it.
const AGAINST: f32 = 0.6;
/// Between the character and what it climbs.
const GAP: f32 = 0.06;
/// Jumping off.
const OFF: f32 = 4.5;
const OFF_UP: f32 = 4.0;
const WAITS: f32 = 0.4;
/// What a script adds to the speed upwards to jump.
const JUMP: f32 = 1.5;
/// Seconds after which pulling up is given up.
const PATIENCE: f32 = 1.6;
const SLOWLY: f32 = 0.1;

pub(super) fn climb(world: &mut World) {
    let mut all = world
        .query_filtered::<(Entity, &Climbing, Option<&Dimension>), With<CharacterController>>();
    let all: Vec<(Entity, Climbing)> = all
        .iter(world)
        .filter(|(.., dimension)| dimension != &Some(&Dimension::D2))
        .map(|(entity, climbing, _)| (entity, *climbing))
        .collect();
    let delta = world.resource::<Time>().fixed_delta;
    for (entity, climbing) in all {
        let Some(mut state) = world.get_mut::<ClimbState>(entity) else {
            continue;
        };
        let mut state = std::mem::take(&mut *state);
        one(world, entity, &climbing, &mut state, delta);
        if let Some(mut own) = world.get_mut::<ClimbState>(entity) {
            *own = state;
        }
    }
}

/// The wall in front of a place, if it can be climbed.
fn wall(world: &World, entity: Entity, from: Vec3, way: Vec3, far: f32) -> Option<PhysicsHit> {
    let filter = PhysicsFilter {
        exclude: Some(entity),
        ..Default::default()
    };
    let physics = world.resource::<Physics>();
    let hit = physics.raycast(Dimension::D3, from, way, far, filter)?;
    let steep = hit.normal.y.abs() < STEEP && hit.normal.length() > 0.5;
    (steep && climbable(world, hit.entity).is_some()).then_some(hit)
}

/// The component may be on the object that a collider belongs to.
fn climbable(world: &World, entity: Entity) -> Option<Climbable> {
    let mut above = std::iter::successors(Some(entity), |&at| {
        world.get::<ChildOf>(at).map(|parent| parent.parent())
    });
    above.find_map(|at| world.get::<Climbable>(at).copied())
}

/// How high the ground behind the edge of a wall is.
fn edge(world: &World, entity: Entity, place: Vec3, normal: Vec3, half: Vec2) -> Option<f32> {
    let filter = PhysicsFilter {
        exclude: Some(entity),
        ..Default::default()
    };
    let over = place - normal * (half.x * 2.0 + GAP) + Vec3::Y * half.y;
    let physics = world.resource::<Physics>();
    let far = half.y * 2.0;
    let hit = physics.raycast(Dimension::D3, over, Vec3::NEG_Y, far, filter)?;
    (hit.normal.y > 0.7).then_some(hit.point.y)
}

fn one(world: &mut World, entity: Entity, climbing: &Climbing, state: &mut ClimbState, delta: f32) {
    state.waits = (state.waits - delta).max(0.0);
    let Some(place) = world.get::<Transform>(entity).map(|it| it.translation) else {
        return;
    };
    let Some(want) = world.get::<Velocity>(entity).map(|it| it.linear) else {
        return;
    };
    let half = half_size(world, entity);
    let grounded = world
        .get::<CharacterState>(entity)
        .is_some_and(|state| state.grounded);
    let flat = want.with_y(0.0);
    let ahead = flat.normalize_or_zero();
    let chest = place + Vec3::Y * half.y * 0.35;
    let shins = place - Vec3::Y * half.y * 0.7;
    let near = half.x + climbing.reach;

    let velocity = match state.doing {
        Doing::Nothing => {
            if state.waits > 0.0 || flat.length() < SLOWLY {
                return;
            }
            let Some(hit) = wall(world, entity, chest, ahead, near) else {
                return;
            };
            let normal = hit.normal.with_y(0.0).normalize_or_zero();
            if ahead.dot(-normal) < AGAINST {
                return;
            }
            state.doing = Doing::Holds {
                on: hit.entity,
                normal,
            };
            Vec3::ZERO
        }
        Doing::Holds { normal, .. } => {
            // A script that jumps sets a speed of its own.
            if want.y - state.went.y > JUMP {
                state.doing = Doing::Nothing;
                state.waits = WAITS;
                state.went = Vec3::ZERO;
                set(world, entity, normal * OFF + Vec3::Y * OFF_UP);
                return;
            }
            let far = near + half.x;
            let upper = wall(world, entity, chest, -normal, far);
            let lower = wall(world, entity, shins, -normal, far);
            let into = match flat.length() > SLOWLY {
                true => ahead.dot(-normal),
                false => 0.0,
            };
            let Some(hit) = upper.or(lower) else {
                state.doing = Doing::Nothing;
                return;
            };
            if upper.is_none() && into > 0.0 {
                if let Some(edge) = edge(world, entity, place, normal, half) {
                    state.doing = Doing::PullsUp {
                        normal,
                        edge,
                        left: PATIENCE,
                    };
                }
            }
            if grounded && into < -0.3 {
                state.doing = Doing::Nothing;
                state.waits = WAITS;
                return;
            }
            let own = climbable(world, hit.entity).unwrap_or_default();
            let now = hit.normal.with_y(0.0).normalize_or(normal);
            if let Doing::Holds { on, normal } = &mut state.doing {
                *on = hit.entity;
                *normal = normal.lerp(now, 0.3).normalize_or(now);
            }
            let across = Vec3::Y.cross(now);
            let mut aside = if own.sideways { ahead.dot(across) } else { 0.0 };
            if flat.length() < SLOWLY || into.abs() > 0.9 {
                aside = 0.0;
            }
            // Never past the side of the wall.
            if aside != 0.0 {
                let next = chest + across * aside.signum() * half.x * 0.6;
                if wall(world, entity, next, -now, far).is_none() {
                    aside = 0.0;
                }
            }
            // At the upper end without room behind it, it stays.
            let mut up = if into.abs() < 0.25 { 0.0 } else { into };
            if upper.is_none() && matches!(state.doing, Doing::Holds { .. }) {
                up = up.min(0.0);
            }
            let away = hit.distance - half.x - GAP;
            (Vec3::Y * up + across * aside * 0.8) * climbing.speed - now * away * 8.0
        }
        Doing::PullsUp { normal, edge, left } => {
            let feet = place.y - half.y;
            let left = left - delta;
            let below = shins.with_y(edge - 0.1);
            let is_over = feet >= edge - 0.02
                && wall(world, entity, below, -normal, near).is_none()
                && grounded;
            if left <= 0.0 || is_over || ahead.dot(normal) > 0.5 {
                state.doing = Doing::Nothing;
                state.waits = WAITS;
                state.went = Vec3::ZERO;
                return;
            }
            state.doing = Doing::PullsUp { normal, edge, left };
            if feet < edge + 0.04 {
                Vec3::Y * climbing.speed * 1.3
            } else {
                -normal * climbing.speed * 1.2
            }
        }
    };
    state.went = velocity;
    let fall = match state.doing {
        // The step beyond the edge is down to the ground.
        Doing::PullsUp { edge, .. } if place.y - half.y >= edge + 0.04 => Vec3::ZERO,
        _ => fall(world, entity, delta),
    };
    set(world, entity, velocity - fall);
}

fn set(world: &mut World, entity: Entity, velocity: Vec3) {
    if let Some(mut own) = world.get_mut::<Velocity>(entity) {
        own.linear = velocity;
    }
}

/// The part of a character that turns: what it shows, directly below it.
pub(super) fn body(world: &World, entity: Entity) -> Option<Entity> {
    let shows = |top: Entity| {
        let mut open = vec![top];
        while let Some(at) = open.pop() {
            if world.get::<AnimationPlayer>(at).is_some() {
                return true;
            }
            open.extend(world.get::<Children>(at).into_iter().flatten());
        }
        false
    };
    let mut children = world.get::<Children>(entity)?.iter();
    children.find(|child| shows(*child))
}

fn climbers(world: &mut World) -> Vec<(Entity, Option<Vec3>)> {
    let mut all = world.query::<(Entity, &ClimbState)>();
    let all = all.iter(world);
    all.filter(|(_, state)| state.climbs() || state.holding)
        .map(|(entity, state)| (entity, state.normal()))
        .collect()
}

/// Whoever climbs looks at the wall, wherever a script turned it.
pub(super) fn face(world: &mut World) {
    for (entity, normal) in climbers(world) {
        let (Some(normal), Some(body)) = (normal, body(world, entity)) else {
            continue;
        };
        let (_, above, _) = world_matrix(world, entity).to_scale_rotation_translation();
        let turn = Quat::from_rotation_y(f32::atan2(normal.x, normal.z));
        if let Some(mut place) = world.get_mut::<Transform>(body) {
            place.rotation = (above.inverse() * turn).normalize();
        }
    }
}

/// Name, to the right, and up from the middle of the character, all as parts of
/// how large it is.
const LIMBS: [(&str, f32, f32); 4] = [
    ("Hand left", -0.42, 0.62),
    ("Hand right", 0.42, 0.62),
    ("Foot left", -0.26, -0.72),
    ("Foot right", 0.26, -0.72),
];
/// Hands go up this far at once, in parts of how tall it is.
const STEP: f32 = 0.42;
/// How long a hand is on its way, in seconds.
const GRAB: f32 = 0.2;

/// Hands and feet hold on to rungs or to the wall, one after the other.
pub(super) fn hold(world: &mut World) {
    let delta = world.resource::<Time>().delta;
    for (entity, normal) in climbers(world) {
        let limbs = below(world, entity)
            .into_iter()
            .find(|&at| world.get::<Limbs>(at).is_some());
        let Some(limbs) = limbs else {
            continue;
        };
        let Some(mut state) = world.get::<ClimbState>(entity).cloned() else {
            continue;
        };
        let on = match state.doing {
            Doing::Holds { on, .. } => Some(on),
            _ => None,
        };
        let (Some(normal), Some(on)) = (normal, on) else {
            if let Some(mut hands) = world.get_mut::<LimbState>(limbs) {
                for (part, ..) in LIMBS {
                    hands.let_go(Some(part));
                }
            }
            state.holding = false;
            state.holds = Default::default();
            if let Some(mut own) = world.get_mut::<ClimbState>(entity) {
                *own = state;
            }
            continue;
        };
        let half = half_size(world, entity);
        let middle = world_matrix(world, entity).w_axis.truncate();
        let across = Vec3::Y.cross(normal);
        let rungs = climbable(world, on).map_or(0.0, |it| it.rungs);
        let foot_of_wall = lowest(world, on);
        for (index, (part, side, up)) in LIMBS.into_iter().enumerate() {
            let step = match rungs > 0.0 {
                // The left and the right hand use every second rung.
                true => rungs * (half.y * STEP * 2.0 / rungs / 2.0).round().max(1.0) * 2.0,
                false => half.y * STEP * 2.0,
            };
            // Left hand and right foot move together.
            let turn = if index == 0 || index == 3 { 0.0 } else { 0.5 };
            let base = middle.y + up * half.y - foot_of_wall;
            let height = ((base / step - turn).round() + turn) * step + foot_of_wall;
            let along = middle.dot(across);
            let grid = half.x * 1.3;
            let shift = match rungs > 0.0 {
                true => 0.0,
                false => ((along / grid - turn).round() + turn) * grid - along,
            };
            let from = middle + across * (side * half.x + shift * 0.6);
            let from = from.with_y(height) + normal * 0.05;
            let far = half.x * 2.0 + 0.4;
            let place = match wall(world, entity, from, -normal, far) {
                Some(hit) => hit.point + normal * 0.02,
                None => from - normal * (half.x + GAP),
            };
            let hold = &mut state.holds[index];
            if !hold.known {
                *hold = Hold {
                    from: place,
                    to: place,
                    moved: 1.0,
                    known: true,
                };
            }
            if hold.to.distance(place) > step * 0.3 {
                hold.from = hold.now(normal);
                hold.to = place;
                hold.moved = 0.0;
            }
            hold.moved = (hold.moved + delta / GRAB).min(1.0);
            let now = hold.now(normal);
            if let Some(mut hands) = world.get_mut::<LimbState>(limbs) {
                hands.reach(part, Target::Place(now), 1.0, 0.15);
            }
        }
        state.holding = true;
        if let Some(mut own) = world.get_mut::<ClimbState>(entity) {
            *own = state;
        }
    }
}

impl Hold {
    /// On the way, a hand goes a little away from the wall.
    fn now(&self, normal: Vec3) -> Vec3 {
        let part = self.moved * self.moved * (3.0 - 2.0 * self.moved);
        let off = (self.moved * std::f32::consts::PI).sin() * 0.1;
        self.from.lerp(self.to, part) + normal * off
    }
}

/// Rungs are counted from where the object is, so that they fit its model.
fn lowest(world: &World, on: Entity) -> f32 {
    world_matrix(world, on).w_axis.y
}
