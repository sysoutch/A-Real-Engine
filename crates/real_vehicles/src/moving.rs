//! Wheels that roll and steer, and ships that rock on waves.

use std::f32::consts::PI;

use bevy_ecs::prelude::*;
use real_engine::prelude::*;
use real_engine::render::Surface;
use real_engine::transform::world_matrix;

use crate::{Car, Ship, VehiclePart};

/// The turn of a wheel that is steered and has rolled so far, both in radians.
pub(crate) fn wheel_turn(left: bool, steered: f32, rolled: f32) -> Quat {
    let outward = if left { PI } else { 0.0 };
    Quat::from_rotation_y(steered) * Quat::from_rotation_x(-rolled) * Quat::from_rotation_y(outward)
}

/// How the wheels of a [`Car`] stand, for cars that something else drives. Without
/// it they follow how the car moves.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct Driven {
    /// How far the front wheels are turned to the left, in radians.
    pub steered: f32,
    /// Front left, front right, back left, back right.
    pub wheels: [DrivenWheel; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DrivenWheel {
    /// How far it is above its usual place, in the size of the car.
    pub lift: f32,
    /// How far it has rolled, in radians.
    pub rolled: f32,
}

/// How a car went on since the last picture.
#[derive(Component, Default)]
pub(crate) struct Rolled {
    before: Option<Mat4>,
    steered: f32,
    way: f32,
}

/// Longer ways between two pictures are no driving.
const JUMP: f32 = 8.0;
/// Wheels turn to the side this far at most.
const MOST_STEERED: f32 = 0.55;

pub(crate) fn roll(world: &mut World) {
    let delta = world.resource::<Time>().delta;
    if delta <= 0.0 {
        return;
    }
    let mut cars = world.query_filtered::<Entity, With<Car>>();
    let cars: Vec<Entity> = cars.iter(world).collect();
    for car in cars {
        let now = world_matrix(world, car);
        let parts: Vec<(Entity, VehiclePart)> = world
            .get::<Children>(car)
            .into_iter()
            .flatten()
            .filter_map(|child| Some((*child, *world.get::<VehiclePart>(*child)?)))
            .collect();
        let base = parts.iter().find_map(|(_, part)| match part {
            VehiclePart::Wheel { base, .. } => Some(*base),
            _ => None,
        });
        let driven = world.get::<Driven>(car).copied();
        let mut entity = world.entity_mut(car);
        if !entity.contains::<Rolled>() {
            entity.insert(Rolled::default());
        }
        let Some(mut rolled) = entity.get_mut::<Rolled>() else {
            continue;
        };
        let before = rolled.before.replace(now).unwrap_or(now);
        let ahead = -now.z_axis.truncate().normalize_or(Vec3::Z);
        let moved = (now.w_axis - before.w_axis).truncate();
        if moved.length() > JUMP {
            continue;
        }
        // A car that was made smaller has smaller wheels.
        let scale = now.z_axis.truncate().length().max(1e-4);
        let way = moved.dot(ahead) / scale;
        rolled.way += way;
        // The way it turned tells how the front wheels must have stood.
        let old = -before.z_axis.truncate().normalize_or(Vec3::Z);
        let turned = old
            .cross(ahead)
            .dot(now.y_axis.truncate().normalize_or(Vec3::Y));
        let wanted = match way.abs() > 0.002 {
            true => (turned * base.unwrap_or(2.0) / way).atan(),
            false if turned.abs() < 1e-4 => rolled.steered * 0.9,
            false => rolled.steered,
        };
        let wanted = wanted.clamp(-MOST_STEERED, MOST_STEERED);
        rolled.steered += (wanted - rolled.steered) * (1.0 - (-delta * 10.0).exp());
        let way = rolled.way;
        let steered = driven.map_or(rolled.steered, |driven| driven.steered);
        for (part, kind) in parts {
            let Some(mut place) = world.get_mut::<Transform>(part) else {
                continue;
            };
            match kind {
                VehiclePart::Wheel {
                    front,
                    left,
                    radius,
                    ..
                } => {
                    let steered = if front { steered } else { 0.0 };
                    let mut turns = (way / radius) % (PI * 2.0);
                    if let Some(driven) = driven {
                        let wheel = driven.wheels[!front as usize * 2 + !left as usize];
                        place.translation.y = radius + wheel.lift;
                        turns = wheel.rolled;
                    } else if place.translation.y != radius {
                        // Physics drove it before.
                        place.translation.y = radius;
                    }
                    place.rotation = wheel_turn(left, steered, turns);
                }
                VehiclePart::Steering => {
                    let lean = Quat::from_rotation_x(-0.55);
                    place.rotation = lean * Quat::from_rotation_z(steered * 2.2);
                }
                _ => {}
            }
        }
    }
}

/// Ships go up and down with the water below them and lean with its waves.
pub(crate) fn rock(
    time: Res<Time>,
    materials: Res<Assets<Material>>,
    waters: Query<(&MeshRenderer, &GlobalTransform)>,
    ships: Query<(&Ship, &GlobalTransform, &Children)>,
    mut parts: Query<(&VehiclePart, &mut Transform)>,
) {
    let elapsed = time.elapsed as f32;
    for (ship, place, children) in &ships {
        let matrix = place.0;
        let middle = matrix.w_axis.truncate();
        let water = waters
            .iter()
            .filter_map(|(shown, at)| {
                let material = materials.get(shown.material)?;
                let high = at.0.w_axis.y;
                let is_near = material.surface == Surface::Water && (high - middle.y).abs() < 3.0;
                is_near.then_some((material, (high - middle.y).abs()))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let height = |local: Vec3| {
            let at = matrix.transform_point3(local);
            match water {
                Some((water, _)) => water.wave_height(Vec2::new(at.x, at.z), elapsed),
                // Without water, as on a calm sea.
                None => 0.06 * (elapsed * 0.9 + at.x * 0.15 + at.z * 0.11).sin(),
            }
        };
        let (long, wide) = (ship.length * 0.36, ship.width * 0.5);
        let ends = [height(Vec3::NEG_Z * long), height(Vec3::Z * long)];
        let sides = [height(Vec3::NEG_X * wide), height(Vec3::X * wide)];
        let up = (ends[0] + ends[1] + sides[0] + sides[1]) * 0.25;
        // A hull is slow to follow, and small waves only lap at it.
        let pitch = ((ends[0] - ends[1]) / (2.0 * long)).atan() * 0.8;
        let roll = ((sides[1] - sides[0]) / (2.0 * wide)).atan() * 0.45;
        // It leans a little on its own too.
        let slow = 0.014 * (elapsed * 0.7).sin();
        for child in children {
            if let Ok((VehiclePart::Body, mut body)) = parts.get_mut(*child) {
                body.translation.y = up * ship.rocking;
                body.rotation = Quat::from_rotation_x(pitch * ship.rocking)
                    * Quat::from_rotation_z((roll + slow) * ship.rocking);
            }
        }
    }
}
