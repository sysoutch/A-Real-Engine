//! Airplanes that fly: wings only carry as well as the air flows over them. So a
//! plane needs speed to take off, stalls when its nose is too high, and turns
//! by leaning to a side.
//!
//! That each wing has its own lift, drag and stall comes from the
//! Airplane_Tutorial by Ivan Pensionerov and the Aircraft-Physics it is based
//! on. Here the wings are tuned by what a plane does and not by their shape,
//! and there is help for those who never flew.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy_ecs::prelude::*;
use real_engine::glam::{Quat, Vec3};
use real_engine::time::Time;
use serde::{Deserialize, Serialize};

use crate::components::{Dimension, RigidBody, Velocity};
use crate::query::Physics;
use crate::systems::PhysicsSettings;
use crate::wheels::{
    finite, hold, smooth, CarWheel, Contact, Feeler, Motion, WheelState, USUAL_GRAVITY,
};

/// Makes a [`RigidBody`] with a collider fly like an airplane. It flies to
/// negative Z, or to positive X in a 2D game seen from the side.
/// [`PlaneControls`] says what the pilot does, and [`PlaneState`] what the plane
/// does.
///
/// All sizes are in meters and all speeds in meters per second.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(RigidBody, PlaneControls, PlaneState)]
#[serde(default)]
pub struct PlanePhysics {
    /// With full throttle, neither climbing nor falling.
    pub top_speed: f32,
    /// Slower than this the wings cannot carry the plane. With flaps it may be a
    /// little slower.
    pub stall_speed: f32,
    /// How much faster the engine makes it in each second, at first.
    pub acceleration: f32,
    /// How steeply the air may meet the wings, in radians, before they stall.
    pub stall_angle: f32,
    /// How quickly the nose goes up and down, in radians per second.
    pub pitch: f32,
    /// How quickly it rolls to a side.
    pub roll: f32,
    /// How far the rudder turns the nose out of the wind, in radians.
    pub yaw: f32,
    /// How many times its own weight the wings carry in tight turns.
    pub load: f32,
    /// How much more the wings carry with the flaps out.
    pub flaps: f32,
    /// How much the plane helps the pilot, from 0 to 1. It gets level by itself,
    /// keeps its height in turns and does not let its wings stall.
    pub help: f32,
    /// How far it leans, climbs and dives at most, in radians. 0 has no limit,
    /// for loops and rolls.
    pub limit: f32,
    /// How much slower the brakes make it in each second, on the ground.
    pub braking: f32,
    /// How far the wheels go up and down.
    pub travel: f32,
    /// From the main wheels to the small one.
    pub wheel_base: f32,
    /// Between the main wheels.
    pub wheel_gap: f32,
    pub wheel_radius: f32,
    /// The small wheel is at the tail and not below the nose.
    pub tail_wheel: bool,
    /// How high the object is above the ground when the plane stands.
    pub ride_height: f32,
}

impl Default for PlanePhysics {
    fn default() -> Self {
        Self {
            top_speed: 42.0,
            stall_speed: 13.0,
            acceleration: 9.0,
            stall_angle: 0.3,
            pitch: 1.5,
            roll: 2.4,
            yaw: 0.22,
            load: 5.0,
            flaps: 0.5,
            help: 0.8,
            limit: 1.1,
            braking: 8.0,
            travel: 0.18,
            wheel_base: 2.4,
            wheel_gap: 2.0,
            wheel_radius: 0.24,
            tail_wheel: false,
            ride_height: 1.2,
        }
    }
}

/// What the pilot does. It stays that way until it is changed.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct PlaneControls {
    /// From 0 to 1.
    pub throttle: f32,
    /// From -1, nose down, to 1, nose up.
    pub pitch: f32,
    /// From -1, left, to 1, right.
    pub roll: f32,
    /// The rudder, from -1, left, to 1, right. On the ground it steers, and so
    /// does `roll`.
    pub yaw: f32,
    /// From 0, in, to 1, out.
    pub flaps: f32,
    pub brake: bool,
}

/// Where the wheels are, for planes whose wheels are somewhere else than
/// [`PlanePhysics`] says: left, right, and the small one.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct PlaneWheels(pub [CarWheel; 3]);

/// What a plane does right now.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct PlaneState {
    /// How fast it flies through the air, in meters per second.
    pub speed: f32,
    /// How fast it gets higher. Below zero when it sinks.
    pub climb: f32,
    /// How far the wings have lost the air, from 0 to 1.
    pub stalled: f32,
    /// How many times its weight the wings carry.
    pub load: f32,
    /// How many wheels touch the ground.
    pub grounded: u8,
    /// How far it leans to the right, in radians.
    pub bank: f32,
    /// Where throttle, rudders and flaps are. They need a moment to follow.
    pub throttle: f32,
    pub pitch: f32,
    pub roll: f32,
    pub yaw: f32,
    pub flaps: f32,
    /// How far a 2D plane has turned around its own length, in radians. It flies
    /// to the left upside down otherwise.
    pub over: f32,
    /// How far the wheels are steered, in radians. Right is positive.
    pub steered: f32,
    pub wheels: [WheelState; 3],
}

/// So much faster than its slowest, a plane obeys in full.
const OBEYS: f32 = 1.6;
/// How quickly it points where the pilot wants, by second, and how calmly.
const NOSE: f32 = 5.0;
const FIN: f32 = 3.5;
const CALM: f32 = 0.85;
const WINGS: f32 = 7.0;
/// How far from the middle a wing carries, by the way of one second at the
/// slowest speed.
const ARM: f32 = 0.18;
/// How quickly rudders and the engine follow, by second.
const RUDDERS: f32 = 6.0;
const ENGINE: f32 = 1.2;
const FLAPS: f32 = 0.8;
/// The part of its push that an engine loses at top speed.
const THINNER: f32 = 0.4;
/// The drag of wings that carry, by what they carry, and of flaps.
const CARRIES: f32 = 0.09;
const FLAPS_DRAG: f32 = 1.2;
/// The part of the stall angle that a plane uses by itself with full help, and
/// that the pilot may use then.
const SAFE: [f32; 2] = [0.6, 0.92];
/// Without help, more than the wings bear.
const UNSAFE: f32 = 1.7;
/// Wings carry less and less from the stall angle on, up to this many times it.
const STALLS: [f32; 2] = [1.0, 1.5];
/// How much a stalled wing still carries, as a flat board does.
const BOARD: f32 = 0.7;
/// How a plane that slides to a side leans away.
const LEANS_AWAY: f32 = 1.2;
/// How quickly it gets level by itself, by second.
const LEVELS: f32 = 1.4;
const HOLDS_PATH: f32 = 0.5;
/// With this much less than full help, a plane still keeps its height at any speed.
const TRIMS: f32 = 1.25;
/// How far the small wheel turns, and the speed at which it does so by half.
const STEERS: f32 = 0.6;
const STEERS_LESS: f32 = 9.0;
/// How well the tires hold.
const GRIP: f32 = 1.1;
/// How much slower it gets by rolling, in each second.
const ROLLING: f32 = 0.25;
/// Slower than this, a plane without throttle holds itself in place.
const STANDS: f32 = 0.5;
/// How hard and how calm the springs of the wheels are.
const STIFF: f32 = 1.6;
const DAMPING: f32 = 0.7;
/// How quickly a 2D plane turns its wheels down, in radians per second.
const TURNS_OVER: f32 = 6.0;

/// Which way the plane points, in the world.
#[derive(Clone, Copy)]
struct Frame {
    ahead: Vec3,
    up: Vec3,
    right: Vec3,
}

impl Frame {
    /// `over` is whether a 2D plane has its wheels where its body has its back.
    fn new(dimension: Dimension, rotation: Quat, over: bool) -> Self {
        let (ahead, up) = match dimension {
            Dimension::D2 if over => (Vec3::X, Vec3::NEG_Y),
            Dimension::D2 => (Vec3::X, Vec3::Y),
            Dimension::D3 => (Vec3::NEG_Z, Vec3::Y),
        };
        let (ahead, up) = (rotation * ahead, rotation * up);
        let right = ahead.cross(up);
        Self { ahead, up, right }
    }
}

/// How much a wing carries whose angle to the air is `part` of the stall angle.
/// The most is 1. Also tells how much of the wing still has air along it.
fn carries(part: f32, stall: f32) -> (f32, f32) {
    let holds = 1.0 - smooth(STALLS[0], STALLS[1], part.abs());
    let soft = 0.75;
    let line = match part.abs() {
        low if low < soft => part,
        // It bends over to its highest point.
        high => part.signum() * (soft + (1.0 - soft) * ((high - soft) / (1.0 - soft)).tanh()),
    };
    let board = BOARD * (2.0 * part * stall).clamp(-PI, PI).sin();
    (holds * line + (1.0 - holds) * board, holds)
}

/// Moves a value to another one with a steady speed.
fn follow(value: &mut f32, wanted: f32, most: f32) {
    *value += (wanted - *value).clamp(-most, most);
}

impl PlanePhysics {
    fn wheels(&self, dimension: Dimension) -> [CarWheel; 3] {
        let radius = self.wheel_radius.max(0.01);
        // The weight is between the wheels, close to the large ones.
        let (main, small) = match self.tail_wheel {
            true => (0.2, -0.8),
            false => (-0.2, 0.8),
        };
        [(-0.5, main), (0.5, main), (0.0, small)].map(|(right, ahead)| {
            let (right, ahead) = (right * self.wheel_gap, ahead * self.wheel_base);
            let down = radius - self.ride_height;
            let place = match dimension {
                Dimension::D2 => Vec3::new(ahead, down, 0.0),
                Dimension::D3 => Vec3::new(right, down, -ahead),
            };
            CarWheel { place, radius }
        })
    }
}

type PlaneParts<'a> = (
    Entity,
    &'a PlanePhysics,
    &'a PlaneControls,
    &'a mut PlaneState,
    &'a mut Velocity,
    &'a mut RigidBody,
    &'a Dimension,
    Option<&'a PlaneWheels>,
);

pub(crate) fn fly(
    mut physics: ResMut<Physics>,
    settings: Res<PhysicsSettings>,
    time: Res<Time>,
    mut planes: Query<PlaneParts>,
) {
    let dt = time.fixed_delta;
    for (entity, plane, controls, mut state, mut velocity, mut body, dimension, wheels) in
        &mut planes
    {
        if body.can_sleep {
            body.can_sleep = false;
        }
        let Some(mass) = physics.body_mass(entity, *dimension) else {
            continue;
        };
        let gravity = match dimension {
            Dimension::D2 => settings.gravity_2d.extend(0.0),
            Dimension::D3 => settings.gravity_3d,
        } * body.gravity_scale;
        let side = |value: f32| finite(value).clamp(-1.0, 1.0);
        let step = Step {
            feeler: Feeler {
                physics: &physics,
                entity,
                dimension: *dimension,
                dt,
            },
            plane,
            controls: PlaneControls {
                throttle: finite(controls.throttle).clamp(0.0, 1.0),
                pitch: side(controls.pitch),
                roll: side(controls.roll),
                yaw: side(controls.yaw),
                flaps: finite(controls.flaps).clamp(0.0, 1.0),
                brake: controls.brake,
            },
            wheels: wheels.map_or_else(|| plane.wheels(*dimension), |wheels| wheels.0),
            gravity,
            dt,
        };
        let motion = Motion {
            velocity: *velocity,
            mass,
            impulse: Vec3::ZERO,
            twist: Vec3::ZERO,
            kick: Velocity::default(),
        };
        let after = step.run(motion, &mut state);
        if after.kick.is_finite() && after.kick != Velocity::default() {
            velocity.linear += after.kick.linear;
            velocity.angular += after.kick.angular;
        }
        let (force, torque) = (after.impulse / dt, after.twist / dt);
        if force.is_finite() && torque.is_finite() {
            physics.push_in_step(entity, *dimension, force, torque);
        }
    }
}

struct Step<'a> {
    feeler: Feeler<'a>,
    plane: &'a PlanePhysics,
    controls: PlaneControls,
    wheels: [CarWheel; 3],
    gravity: Vec3,
    dt: f32,
}

/// How the air meets the plane.
struct Air {
    speed: f32,
    /// Where it flies to.
    way: Vec3,
    /// How far the air comes from below, in radians, and how far the plane
    /// slides to the right.
    angle: f32,
    aside: f32,
    /// How much the wings could carry, in times of its weight.
    lift: f32,
    /// How well the plane obeys, about 0 to 1.
    obeys: f32,
}

impl Step<'_> {
    fn run(&self, mut motion: Motion, state: &mut PlaneState) -> Motion {
        let (plane, dt) = (self.plane, self.dt);
        for (value, wanted, speed) in [
            (&mut state.throttle, self.controls.throttle, ENGINE),
            (&mut state.pitch, self.controls.pitch, RUDDERS),
            (&mut state.roll, self.controls.roll, RUDDERS),
            (&mut state.yaw, self.controls.yaw, RUDDERS),
            (&mut state.flaps, self.controls.flaps, FLAPS),
        ] {
            follow(value, wanted, speed * dt);
        }
        let frame = self.frame(&motion, state);
        let sky = -self.gravity.normalize_or_zero();
        let velocity = motion.velocity.linear;
        let speed = velocity.length();
        let stall_speed = plane.stall_speed.max(0.5);
        let [ahead, up, right] =
            [frame.ahead, frame.up, frame.right].map(|axis| velocity.dot(axis));
        let still = speed < 0.05;
        let air = Air {
            speed,
            way: velocity.normalize_or(frame.ahead),
            angle: if still { 0.0 } else { (-up).atan2(ahead) },
            aside: if still { 0.0 } else { (right / speed).asin() },
            lift: (speed / stall_speed).powi(2),
            obeys: (speed / (stall_speed * OBEYS)).powi(2).min(1.3),
        };
        state.speed = speed;
        state.climb = velocity.dot(sky);
        state.bank = (-frame.right.dot(sky)).atan2(frame.up.dot(sky));

        let before = motion.velocity.linear;
        self.push(&mut motion, frame, state);
        let lift = self.carry(&mut motion, frame, &air, state);
        // How its path bends is how the nose has to turn along with it.
        let bends = match state.grounded > 0 {
            true => Vec3::ZERO,
            false => (motion.velocity.linear - before) / dt + self.gravity,
        };
        self.turn(&mut motion, frame, &air, state, sky, bends);
        state.load = lift;

        motion.velocity.linear += self.gravity * dt;
        self.roll_along(&mut motion, frame, state);
        motion
    }

    /// The frame of the plane. In 2D its wheels turn down again after half a loop.
    fn frame(&self, motion: &Motion, state: &mut PlaneState) -> Frame {
        let dimension = self.feeler.dimension;
        if dimension == Dimension::D3 {
            return Frame::new(dimension, motion.mass.rotation, false);
        }
        let ahead = motion.mass.rotation * Vec3::X;
        // Not in a loop, and not while it flies straight up or down.
        let wanted = match ahead.x {
            _ if self.controls.pitch.abs() > 0.3 && state.over > FRAC_PI_2 => PI,
            _ if self.controls.pitch.abs() > 0.3 => 0.0,
            left if left < -0.3 => PI,
            right if right > 0.3 => 0.0,
            _ if state.over > FRAC_PI_2 => PI,
            _ => 0.0,
        };
        follow(&mut state.over, wanted, TURNS_OVER * self.dt);
        Frame::new(dimension, motion.mass.rotation, state.over > FRAC_PI_2)
    }

    /// The engine.
    fn push(&self, motion: &mut Motion, frame: Frame, state: &PlaneState) {
        let plane = self.plane;
        let fast = motion.velocity.linear.dot(frame.ahead) / plane.top_speed.max(1.0);
        let push = plane.acceleration * state.throttle * (1.0 - THINNER * fast.clamp(0.0, 2.0));
        let impulse = frame.ahead * push * motion.mass() * self.dt;
        motion.push(motion.mass.center, impulse);
    }

    /// How strongly things fall, also where nothing does.
    fn weight(&self) -> f32 {
        match self.gravity.length() {
            none if none < 0.01 => USUAL_GRAVITY,
            pull => pull,
        }
    }

    /// Lift and drag. Gives how many times its weight the wings carry.
    fn carry(&self, motion: &mut Motion, frame: Frame, air: &Air, state: &mut PlaneState) -> f32 {
        let plane = self.plane;
        let stall = plane.stall_angle.max(0.05);
        let (part, holds) = carries(air.angle / stall, stall);
        let part = part + plane.flaps * state.flaps * holds;
        let most = plane.load.max(1.0) * 1.2;
        let lift = (air.lift * part).clamp(-most, most);
        let gone = 1.0 - holds;
        // Rolling on the ground is no stall.
        let flies = if state.grounded > 0 { 0.0 } else { 1.0 };
        let slow = 1.0 - smooth(0.75, 0.95, air.speed / plane.stall_speed.max(0.5));
        follow(&mut state.stalled, gone.max(slow) * flies, self.dt * 4.0);

        // At top speed the drag is what the engine still pushes.
        let top = plane.top_speed.max(1.0);
        let fast = air.speed / top;
        let still = plane.acceleration * (1.0 - THINNER) * fast * fast;
        let still = still * (1.0 + FLAPS_DRAG * state.flaps);
        let weight = self.weight();
        let steep = air.angle.sin().abs();
        let drag = still
            + (CARRIES * lift.abs() * part.abs()
                + gone * air.lift * steep * steep
                + 0.3 * air.lift * air.aside.sin().powi(2))
                * weight;
        // It never does more than stop the plane.
        let drag = drag.min(air.speed / self.dt * 0.5);

        let up = frame.right.cross(air.way).normalize_or(frame.up);
        let aside = -air.aside.sin() * (air.lift * 0.35).min(1.5);
        let all = up * lift * weight - air.way * drag + frame.right * aside * weight;
        let impulse = all * motion.mass() * self.dt;
        motion.push(motion.mass.center, impulse);
        lift
    }

    /// Rudders and tail turn the plane.
    fn turn(
        &self,
        motion: &mut Motion,
        frame: Frame,
        air: &Air,
        state: &PlaneState,
        sky: Vec3,
        bends: Vec3,
    ) {
        let (plane, dt) = (self.plane, self.dt);
        let help = plane.help.clamp(0.0, 1.0);
        let stall = plane.stall_angle.max(0.05);
        let speed = air.speed.max(3.0);
        let spin = motion.velocity.angular;
        let nose_up = spin.dot(frame.right);
        let rolls = spin.dot(frame.ahead);
        let turns_right = -spin.dot(frame.up);
        // The air also slows any turning.
        let obeys = air.obeys.max(0.02);

        let wanted = self.wanted_angle(frame, air, state, sky);
        let path = bends.dot(frame.up) / speed;
        let off = (wanted - air.angle).clamp(-0.8, 0.8);
        let up = NOSE * NOSE * obeys * off - 2.0 * CALM * NOSE * obeys.sqrt() * (nose_up - path);

        let (mut roll, mut right) = (0.0, 0.0);
        if self.feeler.dimension == Dimension::D3 {
            // The nose turns into the wind, or a little out of it.
            let rudder = -state.yaw * plane.yaw;
            let path = bends.dot(frame.right) / speed;
            let off = (air.aside - rudder).clamp(-0.8, 0.8);
            right =
                FIN * FIN * obeys * off - 2.0 * CALM * FIN * obeys.sqrt() * (turns_right - path);

            let wanted = self.wanted_roll(frame, air, state, sky, help);
            // Each wing meets the air differently in a roll. With too much of it,
            // the lower wing stalls first, and the plane spins.
            let arm = ARM * plane.stall_speed.max(0.5);
            let change = (wanted - rolls) * arm / speed;
            let carry = |angle: f32| carries(angle / stall, stall).0 * stall;
            let more = carry(air.angle + change) - carry(air.angle - change);
            roll = (WINGS * obeys).min(0.5 / dt) * more * speed / (2.0 * arm);
        }
        // On its wheels the ground says how it stands.
        if state.grounded > 0 {
            roll = 0.0;
        }
        let kick = frame.right * up + frame.ahead * roll - frame.up * right;
        motion.kick(Vec3::ZERO, kick * dt);
    }

    /// The angle to the air that lets the path bend as the pilot wants it.
    fn wanted_angle(&self, frame: Frame, air: &Air, state: &PlaneState, sky: Vec3) -> f32 {
        let plane = self.plane;
        let weight = self.weight();
        let help = plane.help.clamp(0.0, 1.0);
        let stall = plane.stall_angle.max(0.05);
        let lift_way = frame.right.cross(air.way).normalize_or(frame.up);
        let level = lift_way.dot(sky);
        let climbs = air.way.dot(sky).clamp(-1.0, 1.0);
        // What it takes to go on straight, also when it leans.
        let steep = (1.0 - climbs * climbs).sqrt();
        let straight = match level > 0.0 {
            true => (steep * steep / level.max(0.35)).min(2.5),
            false => 0.0,
        };
        // A plane without help is trimmed for one speed.
        let trimmed = (air.speed / (plane.top_speed * 0.7).max(1.0)).powi(2);
        let mut load = straight + (trimmed - straight) * (1.0 - help * TRIMS).max(0.0);
        let by_turn = air.speed / weight;
        let most = plane.load.min(plane.pitch * by_turn);
        load += state.pitch * if state.pitch > 0.0 { most } else { most * 0.6 };
        // Back to level flight, and never steeper than the limit.
        let climb = climbs.asin();
        if state.pitch.abs() < 0.05 {
            load -= climb * HOLDS_PATH * help * by_turn;
        }
        let limit = match self.feeler.dimension {
            // It could never turn around.
            Dimension::D2 => 0.0,
            Dimension::D3 => plane.limit,
        };
        if limit > 0.0 && help > 0.0 && level > 0.0 {
            let room = |to: f32| straight + (to - climb) * 2.0 * by_turn;
            load = load.clamp(room(-limit).min(0.0), room(limit * 0.7).max(0.0));
        }
        if state.grounded > 0 && state.pitch < 0.05 {
            // It takes off when the pilot wants to.
            load = load.min(0.25);
        }
        // Gentle when nobody pulls, so that it does not get too slow.
        let safe = SAFE[0] + (SAFE[1] - SAFE[0]) * state.pitch.max(0.0);
        let most = UNSAFE + (safe - UNSAFE) * help;
        let part = load / air.lift.max(0.05) - plane.flaps * state.flaps;
        part.clamp(-most, most) * stall
    }

    fn wanted_roll(
        &self,
        frame: Frame,
        air: &Air,
        state: &PlaneState,
        sky: Vec3,
        help: f32,
    ) -> f32 {
        let plane = self.plane;
        let mut wanted =
            state.roll * plane.roll * (air.speed / (plane.stall_speed * OBEYS)).min(1.2);
        wanted -= air.aside * LEANS_AWAY * (1.0 - help * 0.5);
        // Straight up or down there is no level.
        let level = 1.0 - frame.ahead.dot(sky).powi(2);
        if sky != Vec3::ZERO && help > 0.0 {
            if state.roll.abs() < 0.05 {
                wanted -= (state.bank * LEVELS).clamp(-1.2, 1.2) * help * level;
            }
            if plane.limit > 0.0 {
                let room = |to: f32| (to - state.bank) * 4.0;
                let limited = wanted.clamp(room(-plane.limit), room(plane.limit));
                wanted += (limited - wanted) * level;
            }
        }
        wanted.clamp(-6.0, 6.0)
    }

    /// The wheels, on the ground.
    fn roll_along(&self, motion: &mut Motion, frame: Frame, state: &mut PlaneState) {
        let (plane, dt) = (self.plane, self.dt);
        let travel = plane.travel.max(0.01);
        let flat = self.feeler.dimension == Dimension::D2;
        let along = motion.velocity.linear.dot(frame.ahead);
        let most = STEERS / (1.0 + (along / STEERS_LESS).powi(2));
        let steer = (self.controls.yaw + self.controls.roll).clamp(-1.0, 1.0) * most;
        follow(&mut state.steered, steer, 3.0 * dt);

        let turn = motion.mass.rotation;
        let places = self.wheels.map(|wheel| {
            let mut place = wheel.place;
            // The wheels of a 2D plane are below it, also when it flies left.
            if flat && state.over > FRAC_PI_2 {
                place.y = -place.y;
            }
            CarWheel { place, ..wheel }
        });
        for (wheel, now) in places.iter().zip(&mut state.wheels) {
            self.feeler
                .feel(motion, [frame.ahead, frame.up], wheel, travel, now);
        }
        state.grounded = state.wheels.iter().filter(|wheel| wheel.grounded).count() as u8;

        // The large wheels carry most, by how close they are to the weight.
        let middle = turn.inverse() * (motion.mass.center - motion.mass.place);
        let long = |place: Vec3| (turn * (place - middle)).dot(frame.ahead);
        let (main, small) = (long(places[0].place).abs(), long(places[2].place).abs());
        let on_small = (main / (main + small).max(0.01)).clamp(0.08, 0.5);
        let shares = [(1.0 - on_small) * 0.5, (1.0 - on_small) * 0.5, on_small];
        let mass = motion.mass();
        let gravity = self.weight();
        let hard = STIFF / travel;
        let slow = 2.0 * DAMPING * (hard / gravity).sqrt();
        let mut contacts: Vec<Contact> = Vec::with_capacity(3);
        let stands = self.controls.throttle == 0.0 && along.abs() < STANDS;
        for (index, now) in state.wheels.iter_mut().enumerate() {
            if !now.grounded {
                continue;
            }
            let ground = self.feeler.moving(now);
            let closing = -(motion.at(now.point) - ground).dot(now.normal);
            let end = (now.lift - travel * 0.7).max(0.0) * hard * 8.0;
            let load = (1.0 + hard * now.lift + slow * closing + end).clamp(0.0, 9.0);
            let load = load * mass * gravity * shares[index];
            motion.push(now.point, now.normal * load * dt);

            let steered = match index {
                2 if plane.tail_wheel => state.steered,
                2 => -state.steered,
                _ => 0.0,
            };
            let points = Quat::from_axis_angle(frame.up, steered) * frame.ahead;
            let side = points.cross(now.normal).normalize_or(frame.right);
            let ahead = now.normal.cross(side);
            let held = GRIP * load * dt;
            let brakes = match self.controls.brake || stands {
                true => plane.braking,
                false => ROLLING,
            };
            // Lower than the weight, but not as low as the ground, or the plane
            // would fall on its nose.
            let depth = (motion.mass.center - now.point).dot(frame.up);
            let slip = (motion.at(now.point) - ground).dot(side).abs();
            now.sliding = smooth(1.0, 4.0, slip);
            contacts.push(Contact {
                index,
                place: now.point + frame.up * depth * 0.7,
                ahead,
                side: if flat { Vec3::ZERO } else { side },
                ground,
                hold: held,
                brake: (brakes * mass * dt * shares[index]).min(held),
                pushed: 0.0,
                along: 0.0,
                across: 0.0,
            });
        }
        hold(motion, &mut contacts);
        for (wheel, now) in places.iter().zip(&mut state.wheels) {
            if now.grounded {
                let way = motion.at(now.point).dot(frame.ahead);
                now.rolled =
                    (now.rolled + way / wheel.radius.max(0.01) * dt + PI).rem_euclid(TAU) - PI;
            }
        }
    }
}
