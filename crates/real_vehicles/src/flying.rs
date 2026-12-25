//! Moves the parts of airplanes: propellers, rudders, flaps and wheels.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy_ecs::prelude::*;
use real_engine::prelude::*;
use real_engine::transform::world_matrix;

use crate::{Airplane, DrivenWheel, MovingKind, VehiclePart};

/// What an [`Airplane`] does, for those that something else flies. Without it, it
/// follows how the plane moves.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct Flown {
    /// From 0 to 1, for the propeller.
    pub throttle: f32,
    /// From -1 to 1: nose up, to the right, nose to the right.
    pub pitch: f32,
    pub roll: f32,
    pub yaw: f32,
    /// From 0 to 1.
    pub flaps: f32,
    /// How far the plane is turned around its own length, in radians.
    pub over: f32,
    /// How far the small wheel is turned to the left, in radians.
    pub steered: f32,
    /// Wheels that go in are out, or on their way.
    pub wheels_out: bool,
    /// Left, right, and the small one.
    pub wheels: [DrivenWheel; 3],
}

/// Where a part is while the plane is level and nothing moves.
#[derive(Component, Clone, Copy)]
pub(crate) struct Rest(pub Transform);

/// How the whole plane stands when it is only put somewhere.
#[derive(Component, Clone, Copy)]
pub(crate) struct Stands {
    pub place: Transform,
    /// Its wheels go in.
    pub folds: bool,
}

/// How a plane went on since the last picture.
#[derive(Component)]
pub(crate) struct Flying {
    before: Option<Vec3>,
    speed: f32,
    turned: f32,
    spins: f32,
    rolled: f32,
    /// How far the wheels are out.
    out: f32,
}

impl Default for Flying {
    fn default() -> Self {
        Self {
            before: None,
            speed: 0.0,
            turned: 0.0,
            spins: 0.0,
            rolled: 0.0,
            out: 1.0,
        }
    }
}

/// Parts that are not shown are this small. Nothing has no direction.
pub(crate) const HIDDEN: f32 = 1e-3;
/// Longer ways between two pictures are no flight.
const JUMP: f32 = 30.0;
/// The propeller at full throttle and while it idles, in radians per second. A
/// real one is faster, but would seem to stand still or go backwards.
const SPINS: f32 = 34.0;
const IDLES: f32 = 9.0;
/// How quickly it speeds up and comes to a stop, by second.
const SPINS_UP: f32 = 2.0;
/// The part of its full speed at which one no longer sees the blades alone.
const BLURS: f32 = 0.35;
/// How far flaps and rudders turn, in radians.
const FLAPS: f32 = 0.65;
const RUDDERS: f32 = 0.42;
/// Seconds until the wheels are in.
const FOLDS: f32 = 1.4;
/// A plane that nobody flies takes its wheels in at this speed.
const FAST: f32 = 16.0;

pub(crate) fn fly(world: &mut World) {
    let delta = world.resource::<Time>().delta;
    if delta <= 0.0 {
        return;
    }
    let mut planes = world.query_filtered::<Entity, With<Airplane>>();
    let planes: Vec<Entity> = planes.iter(world).collect();
    for plane in planes {
        let matrix = world_matrix(world, plane);
        let place = matrix.w_axis.truncate();
        let size = matrix.z_axis.truncate().length().max(1e-4);
        let ahead = -matrix.z_axis.truncate().normalize_or(Vec3::Z);
        let flown = world.get::<Flown>(plane).copied();
        let Some(stands) = world.get::<Stands>(plane).copied() else {
            continue;
        };
        let mut entity = world.entity_mut(plane);
        if !entity.contains::<Flying>() {
            entity.insert(Flying::default());
        }
        let Some(mut now) = entity.get_mut::<Flying>() else {
            continue;
        };
        let moved = place - now.before.replace(place).unwrap_or(place);
        if moved.length() < JUMP {
            let speed = moved.dot(ahead) / delta;
            now.speed += (speed - now.speed) * (1.0 - (-delta * 8.0).exp());
            now.rolled += moved.dot(ahead) / size;
        }
        let (speed, rolled) = (now.speed, now.rolled);
        let is_fast = speed > FAST;
        // One that something else moves flies as well as it can.
        let does = flown.unwrap_or(Flown {
            throttle: (speed / FAST).clamp(0.0, 1.0),
            wheels_out: !is_fast,
            ..Default::default()
        });
        let runs = match flown.is_some() || speed > 0.5 {
            true => IDLES + (SPINS - IDLES) * does.throttle.clamp(0.0, 1.0),
            false => 0.0,
        };
        now.spins += (runs - now.spins) * (1.0 - (-delta * SPINS_UP).exp());
        now.turned = (now.turned + now.spins * delta) % TAU;
        let out = if does.wheels_out || !stands.folds {
            1.0
        } else {
            0.0
        };
        now.out += (out - now.out).clamp(-delta / FOLDS, delta / FOLDS);
        let (turned, fast, out) = (now.turned, now.spins / SPINS, now.out);

        // It stands on all wheels, or lies level in the air.
        let level = match flown {
            Some(_) => 1.0,
            None => (speed / FAST * 2.0).clamp(0.0, 1.0),
        };
        let mut whole = Transform {
            translation: stands.place.translation * (1.0 - level),
            rotation: stands.place.rotation.slerp(Quat::IDENTITY, level),
            scale: Vec3::ONE,
        };
        if does.over != 0.0 {
            whole.rotation = Quat::from_rotation_z(-does.over) * whole.rotation;
        }
        let parts: Vec<(Entity, VehiclePart, Transform)> = world
            .get::<Children>(plane)
            .into_iter()
            .flatten()
            .filter_map(|child| {
                let rest = world.get::<Rest>(*child)?.0;
                Some((*child, *world.get::<VehiclePart>(*child)?, rest))
            })
            .collect();
        for (part, kind, rest) in parts {
            let own = match kind {
                VehiclePart::Propeller => turn(rest, Quat::from_rotation_z(-turned)),
                VehiclePart::PropellerBlur => {
                    let shown = ((fast - BLURS) / 0.2).clamp(HIDDEN, 1.0);
                    rest.with_scale(Vec3::splat(shown))
                }
                VehiclePart::Rudder { kind, axis } => {
                    let angle = match kind {
                        MovingKind::Flap => does.flaps * FLAPS,
                        MovingKind::Aileron { left: true } => does.roll * RUDDERS,
                        MovingKind::Aileron { .. } => -does.roll * RUDDERS,
                        MovingKind::Elevator => -does.pitch * RUDDERS,
                        MovingKind::Rudder => does.yaw * RUDDERS,
                    };
                    turn(rest, Quat::from_axis_angle(axis, angle))
                }
                VehiclePart::Leg { index } => {
                    let mut place = turn(rest, folded(index, out) * steered(index, &does));
                    place.translation.y += does.wheels[index].lift;
                    place.with_scale(Vec3::splat(shown(out)))
                }
                VehiclePart::AirplaneWheel {
                    index,
                    radius,
                    hinge,
                } => {
                    let fold = folded(index, out);
                    let turns = match flown {
                        Some(flown) => flown.wheels[index].rolled,
                        None => rolled / radius,
                    };
                    let turns = Quat::from_rotation_x(-turns % TAU);
                    Transform {
                        translation: hinge
                            + fold * (rest.translation - hinge)
                            + Vec3::Y * does.wheels[index].lift,
                        rotation: fold * steered(index, &does) * turns,
                        scale: Vec3::splat(shown(out)),
                    }
                }
                _ => rest,
            };
            let own = joined(&whole, &own);
            if let Some(mut place) = world.get_mut::<Transform>(part) {
                if *place != own {
                    *place = own;
                }
            }
        }
    }
}

/// What is inside of something else, seen from outside of both.
pub(crate) fn joined(outer: &Transform, inner: &Transform) -> Transform {
    Transform {
        translation: outer.translation + outer.rotation * inner.translation,
        rotation: outer.rotation * inner.rotation,
        scale: inner.scale,
    }
}

fn turn(rest: Transform, turn: Quat) -> Transform {
    Transform {
        rotation: rest.rotation * turn,
        ..rest
    }
}

/// Wheels that are in cannot be seen.
fn shown(out: f32) -> f32 {
    (out / 0.12).clamp(HIDDEN, 1.0)
}

fn steered(index: usize, does: &Flown) -> Quat {
    Quat::from_rotation_y(if index == 2 { does.steered } else { 0.0 })
}

/// The large wheels fold to the middle, the small one to the back.
fn folded(index: usize, out: f32) -> Quat {
    let part = (1.0 - out).clamp(0.0, 1.0);
    let turn = part * part * (3.0 - 2.0 * part) * FRAC_PI_2;
    match index {
        0 => Quat::from_rotation_z(turn),
        1 => Quat::from_rotation_z(-turn),
        _ => Quat::from_rotation_x(-turn),
    }
}
