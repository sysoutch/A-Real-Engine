//! Riding horses and whatever else has a [`Mount`].

use real_engine::prelude::*;
use real_engine::transform::world_matrix;
use real_physics::{
    CharacterController, CharacterState, Collider, Dimension, Physics, PhysicsFilter, RigidBody,
    Teleport, Velocity,
};
use real_props::{Figure, FigureKind, HORSE_PLACES};
use serde::{Deserialize, Serialize};

use super::climb::body;
use super::{below, half_size};
use crate::limbs::{LimbState, Limbs, Target};

/// Lets characters ride this one, which needs a [`CharacterController`]. The velocity
/// that the rider's script sets then moves the animal, which has its own way of turning
/// and of getting faster.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct Mount {
    /// The fastest it gets, in meters per second.
    pub speed: f32,
    /// How many times as fast as its rider walks it goes.
    pub faster: f32,
    /// How fast it turns, in radians per second.
    pub turn: f32,
    /// How fast it goes up when it jumps. Zero for one that cannot.
    pub jump: f32,
    /// Where the rider sits, from the place of the object. Zero takes it from the horse.
    pub seat: Vec3,
}

impl Default for Mount {
    fn default() -> Self {
        Self {
            speed: 11.0,
            faster: 1.7,
            turn: 2.8,
            jump: 6.0,
            seat: Vec3::ZERO,
        }
    }
}

/// On a rider, until [`get_off`].
#[derive(Component, Debug, Clone)]
pub struct Riding {
    pub on: Entity,
    /// What the rider was made of, which has to wait on the ground.
    controller: CharacterController,
    body: Option<RigidBody>,
    collider: Option<Collider>,
    /// From the seat to the place of the rider.
    offset: Vec3,
    /// The velocity that the rider was given. Another one comes from a script.
    given: Vec3,
    speed: f32,
}

/// How fast an animal gets faster and slower, in meters per second and second.
const FASTER: f32 = 6.0;
const SLOWER: f32 = 10.0;
/// What a script adds to the speed upwards to jump.
const JUMP: f32 = 1.5;
/// How far beside the animal the rider gets off, from its middle.
const BESIDE: f32 = 1.05;

/// Where to sit, to hold on and to put the feet, and the object that moves them.
struct Seat {
    on: Entity,
    sit: Vec3,
    /// The right hand and the right foot.
    holds: Option<[Vec3; 2]>,
}

fn seat(world: &World, horse: Entity) -> Option<Seat> {
    let mount = world.get::<Mount>(horse)?;
    if mount.seat != Vec3::ZERO {
        return Some(Seat {
            on: horse,
            sit: mount.seat,
            holds: None,
        });
    }
    let parts = below(world, horse);
    let is_horse = |at: &&Entity| {
        let figure = world.get::<Figure>(**at);
        figure.is_some_and(|figure| figure.kind == FigureKind::Horse)
    };
    let figure = parts.iter().find(is_horse)?;
    let bone = below(world, *figure).into_iter().find(|&at| {
        let name = world.get::<Name>(at);
        name.is_some_and(|name| name.as_str() == "Body")
    })?;
    let middle = real_props::HORSE_BODY;
    let [sit, reins, stirrup] = HORSE_PLACES.map(|place| place - middle);
    Some(Seat {
        on: bone,
        sit,
        holds: Some([reins, stirrup]),
    })
}

/// Sits down on an animal. An error says what is missing.
pub fn ride(world: &mut World, rider: Entity, horse: Entity) -> Result<(), String> {
    if world.get::<Riding>(rider).is_some() {
        get_off(world, rider);
    }
    if world.get::<Mount>(horse).is_none() {
        return Err("only an object with a Mount component can be ridden".into());
    }
    if world.get::<CharacterController>(horse).is_none() {
        return Err("what is ridden needs a CharacterController".into());
    }
    let mut riders = world.query::<&Riding>();
    if riders.iter(world).any(|riding| riding.on == horse) {
        return Err("somebody already rides it".into());
    }
    if seat(world, horse).is_none() {
        return Err("the Mount needs a `seat`, because it is no horse made from numbers".into());
    }
    let Some(controller) = world.get::<CharacterController>(rider).copied() else {
        return Err("a rider needs a CharacterController".into());
    };
    let half = half_size(world, rider);
    let riding = Riding {
        on: horse,
        controller,
        body: world.get::<RigidBody>(rider).copied(),
        collider: world.get::<Collider>(rider).cloned(),
        offset: Vec3::Y * half.y * 0.27,
        given: Vec3::ZERO,
        speed: 0.0,
    };
    let mut entity = world.entity_mut(rider);
    entity.insert(riding);
    // The animal moves the rider now, and does not bump into them.
    entity.remove::<(CharacterController, Collider, RigidBody)>();
    if let Some(mut velocity) = entity.get_mut::<Velocity>() {
        *velocity = Velocity::default();
    }
    sit(world, false);
    Ok(())
}

/// Gets off on the side that has room.
pub fn get_off(world: &mut World, rider: Entity) {
    let Some(riding) = world.entity_mut(rider).take::<Riding>() else {
        return;
    };
    if let Some(collider) = &riding.collider {
        world.entity_mut(rider).insert(collider.clone());
    }
    let half = half_size(world, rider);
    if world.get::<Transform>(riding.on).is_some() {
        let place = world_matrix(world, riding.on);
        let (_, turn, at) = place.to_scale_rotation_translation();
        let filter = PhysicsFilter {
            exclude: Some(riding.on),
            ..Default::default()
        };
        let physics = world.resource::<Physics>();
        let from = at + Vec3::Y * half.y;
        let free = |way: &Vec3| {
            let way = turn * *way;
            let far = BESIDE + half.x;
            let hit = physics.raycast(Dimension::D3, from, way, far, filter);
            hit.is_none()
        };
        // People get on and off on the left.
        let ways = [Vec3::NEG_X, Vec3::X, Vec3::Z];
        let way = ways.into_iter().find(free).unwrap_or(Vec3::NEG_X);
        let beside = from + turn * way * BESIDE + Vec3::Y * 0.05;
        if let Some(mut own) = world.get_mut::<Transform>(rider) {
            own.translation = beside;
        }
        if let Some(mut velocity) = world.get_mut::<Velocity>(riding.on) {
            velocity.linear *= Vec3::Y;
        }
    }
    let mut entity = world.entity_mut(rider);
    if let Some(body) = riding.body {
        entity.insert(body);
    }
    entity.insert((riding.controller, Velocity::default(), Teleport));
    let limbs = limbs(world, rider);
    if let Some(mut hands) = limbs.and_then(|limbs| world.get_mut::<LimbState>(limbs)) {
        hands.let_go(None);
    }
}

fn limbs(world: &World, rider: Entity) -> Option<Entity> {
    let mut parts = below(world, rider).into_iter();
    parts.find(|&at| world.get::<Limbs>(at).is_some())
}

fn riders(world: &mut World) -> Vec<Entity> {
    let mut all = world.query_filtered::<Entity, With<Riding>>();
    all.iter(world).collect()
}

/// Before the step: the animal goes where its rider wants.
pub(super) fn steer(world: &mut World) {
    let delta = world.resource::<Time>().fixed_delta;
    for rider in riders(world) {
        let Some(riding) = world.get::<Riding>(rider).cloned() else {
            continue;
        };
        let horse = riding.on;
        let mount = world.get::<Mount>(horse).copied();
        let place = world.get::<Transform>(horse).copied();
        let (Some(mount), Some(place)) = (mount, place) else {
            // It is gone.
            get_off(world, rider);
            continue;
        };
        let asked = world
            .get::<Velocity>(rider)
            .map_or(Vec3::ZERO, |it| it.linear);
        let new = asked - riding.given;
        let want = match new.with_y(0.0).length() > 1e-3 {
            true => asked.with_y(0.0),
            false => Vec3::ZERO,
        };
        let state = world.get::<CharacterState>(horse);
        let grounded = state.is_some_and(|state| state.grounded);
        // What is left after running into something.
        let moved = state.map_or(Vec3::ZERO, |state| state.velocity - state.ground_velocity);
        let ahead = (place.rotation * Vec3::NEG_Z)
            .with_y(0.0)
            .normalize_or(Vec3::NEG_Z);
        let mut speed = riding.speed.min(moved.dot(ahead).max(0.0) + 1.0);
        let mut yaw = f32::atan2(-ahead.x, -ahead.z);
        let mut target = (want.length() * mount.faster).min(mount.speed);
        if want.length() > 0.05 {
            let wish = f32::atan2(-want.x, -want.z);
            let around = (wish - yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            // Wide turns when it is fast, and slowly around a corner.
            let most = mount.turn * (1.0 - 0.45 * (speed / mount.speed.max(0.1)).min(1.0));
            yaw += around.clamp(-most * delta, most * delta);
            target *= around.cos().max(0.18);
        }
        let step = (target - speed).clamp(-SLOWER * delta, FASTER * delta);
        speed = (speed + step).max(0.0);
        let turn = Quat::from_rotation_y(yaw);
        if let Some(mut own) = world.get_mut::<Transform>(horse) {
            own.rotation = turn;
        }
        if let Some(mut velocity) = world.get_mut::<Velocity>(horse) {
            let mut up = velocity.linear.y;
            if new.y > JUMP && grounded && mount.jump > 0.0 {
                up = mount.jump;
            }
            velocity.linear = (turn * Vec3::NEG_Z * speed).with_y(up);
        }
        if let Some(mut own) = world.get_mut::<Riding>(rider) {
            own.speed = speed;
        }
    }
}

/// After the step: the rider is told how fast it goes, as if it were them.
pub(super) fn carry(world: &mut World) {
    for rider in riders(world) {
        let Some(horse) = world.get::<Riding>(rider).map(|riding| riding.on) else {
            continue;
        };
        let velocity = world.get::<Velocity>(horse).map(|it| it.linear);
        let state = world.get::<CharacterState>(horse).copied();
        if let Some(velocity) = velocity {
            if let Some(mut own) = world.get_mut::<Velocity>(rider) {
                own.linear = velocity;
            }
            if let Some(mut own) = world.get_mut::<Riding>(rider) {
                own.given = velocity;
            }
        }
        if let (Some(state), Some(mut own)) = (state, world.get_mut::<CharacterState>(rider)) {
            *own = state;
        }
    }
    sit(world, false);
}

pub(super) fn follow(world: &mut World) {
    sit(world, false);
}

/// After animations: exactly on the saddle, with the hands on the reins.
pub(super) fn settle(world: &mut World) {
    sit(world, true);
}

fn sit(world: &mut World, exactly: bool) {
    for rider in riders(world) {
        let Some(riding) = world.get::<Riding>(rider).cloned() else {
            continue;
        };
        let Some(seat) = seat(world, riding.on) else {
            continue;
        };
        let matrix = world_matrix(world, seat.on);
        let at = matrix.transform_point3(seat.sit);
        if let Some(mut own) = world.get_mut::<Transform>(rider) {
            own.translation = at + riding.offset;
        }
        let Some(body) = body(world, rider).filter(|_| exactly) else {
            continue;
        };
        let (_, turn, _) = world_matrix(world, riding.on).to_scale_rotation_translation();
        let (_, above, _) = world_matrix(world, rider).to_scale_rotation_translation();
        if let Some(mut own) = world.get_mut::<Transform>(body) {
            own.rotation = (above.inverse() * turn).normalize();
        }
        let hips = below(world, body).into_iter().find(|&at| {
            let name = world.get::<Name>(at);
            name.is_some_and(|name| name.as_str().to_lowercase().ends_with("hips"))
        });
        if let Some(hips) = hips {
            let off = at - world_matrix(world, hips).w_axis.truncate();
            if let Some(mut own) = world.get_mut::<Transform>(rider) {
                own.translation += off;
                let offset = own.translation - at;
                if let Some(mut riding) = world.get_mut::<Riding>(rider) {
                    riding.offset = offset;
                }
            }
        }
        let (Some(limbs), Some([hand, foot])) = (limbs(world, rider), seat.holds) else {
            continue;
        };
        if let Some(mut state) = world.get_mut::<LimbState>(limbs) {
            let left = Vec3::new(-1.0, 1.0, 1.0);
            for (part, place) in [
                ("Hand right", hand),
                ("Hand left", hand * left),
                ("Foot right", foot),
                ("Foot left", foot * left),
            ] {
                state.reach(part, Target::Object(seat.on, place), 1.0, 0.2);
            }
        }
    }
}
