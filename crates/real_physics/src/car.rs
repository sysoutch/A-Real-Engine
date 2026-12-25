//! Cars that drive: springs hold the body over four wheels, and the ground only
//! holds a wheel as well as the car presses it down. So a car leans, slides when
//! it is too fast for a corner, and drifts with the handbrake.
//!
//! There is no motor and no gears. The idea of an arcade car that is simple to
//! tune comes from ArcadeCarPhysics by Sergey Makeev.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy_ecs::prelude::*;
use real_engine::glam::{Quat, Vec3};
use real_engine::time::Time;
use serde::{Deserialize, Serialize};

use crate::components::{Dimension, RigidBody, Velocity};
use crate::query::{BodyMass, Physics, PhysicsFilter};
use crate::systems::PhysicsSettings;

/// Which wheels push the car.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DrivenWheels {
    /// Calm: it slides over its front wheels.
    Front,
    /// Lively: much throttle in a corner turns the back out.
    #[default]
    Back,
    All,
}

/// Makes a [`RigidBody`] with a collider drive like a car. It drives to negative
/// Z, or to positive Y in a 2D game seen from above. [`CarControls`] says what
/// the driver does, and [`CarState`] what the car does.
///
/// The collider is only the body of the car. It has to end above the ground, as
/// the wheels hold it up. All sizes are in meters and all speeds in meters per
/// second.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(RigidBody, CarControls, CarState)]
#[serde(default)]
pub struct CarPhysics {
    pub top_speed: f32,
    pub reverse_speed: f32,
    /// How much faster it gets in each second, at first.
    pub acceleration: f32,
    /// How much slower it gets in each second with the brakes on.
    pub braking: f32,
    pub driven: DrivenWheels,
    /// How far the front wheels turn to each side, in radians. The faster the
    /// car, the less they turn, as far as the grip allows.
    pub steering: f32,
    /// How well the tires hold. About 1 is a real car, 2 a game.
    pub grip: f32,
    /// The part of the grip that is left once a tire slides.
    pub slide: f32,
    /// The part of the grip that the back wheels keep with the handbrake on.
    pub drift: f32,
    /// How much the car steers against a slide by itself, from 0 to 1.
    pub help: f32,
    /// Presses the car down at top speed, in meters per second squared.
    pub downforce: f32,
    /// How far the wheels go up and down from where they rest.
    pub travel: f32,
    /// Hard springs move less. 1 is a soft car for the road.
    pub stiffness: f32,
    /// How quickly the springs come to rest.
    pub damping: f32,
    /// How much the body leans in corners. Too much, and the car falls over.
    pub lean: f32,
    /// From the front to the back wheels.
    pub wheel_base: f32,
    /// From the left to the right wheels.
    pub wheel_gap: f32,
    pub wheel_radius: f32,
    /// How high the object is above the ground when the car stands.
    pub ride_height: f32,
}

impl Default for CarPhysics {
    fn default() -> Self {
        Self {
            top_speed: 22.0,
            reverse_speed: 7.0,
            acceleration: 9.0,
            braking: 16.0,
            driven: DrivenWheels::Back,
            steering: 0.6,
            grip: 1.7,
            slide: 0.75,
            drift: 0.4,
            help: 0.6,
            downforce: 4.0,
            travel: 0.14,
            stiffness: 1.5,
            damping: 0.6,
            lean: 0.35,
            wheel_base: 2.2,
            wheel_gap: 1.4,
            wheel_radius: 0.3,
            ride_height: 0.5,
        }
    }
}

/// What the driver does. It stays that way until it is changed.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct CarControls {
    /// From -1 to 1. Backwards is the brake while the car still goes ahead.
    pub throttle: f32,
    /// From -1, left, to 1, right.
    pub steer: f32,
    pub handbrake: bool,
}

/// Where the wheels are, for cars whose wheels are not in a plain rectangle.
/// Front left, front right, back left, back right.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CarWheels(pub [CarWheel; 4]);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarWheel {
    /// The middle of the wheel when the car stands, seen from the body.
    pub place: Vec3,
    pub radius: f32,
}

/// What a car does right now.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct CarState {
    /// Meters per second ahead, below zero when it backs up.
    pub speed: f32,
    /// How far the front wheels are turned, in radians. Right is positive.
    pub steered: f32,
    /// How much the tires slide, from 0 to 1.
    pub sliding: f32,
    /// How many wheels touch the ground.
    pub grounded: u8,
    pub wheels: [WheelState; 4],
    /// How loose the back wheels are from the handbrake, from 0 to 1.
    loose: f32,
    /// Seconds in the air, and lying on its side or roof.
    in_air: f32,
    fallen: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WheelState {
    pub grounded: bool,
    /// How far it is above its place at rest, or below it.
    pub lift: f32,
    /// How far it has rolled, in radians.
    pub rolled: f32,
    /// How much it slides, from 0 to 1.
    pub sliding: f32,
    /// Where it touches the ground, and which way the ground faces there.
    pub point: Vec3,
    pub normal: Vec3,
    /// What it stands on.
    pub ground: Option<Entity>,
}

/// Used where there is none, as in a 2D game seen from above.
const USUAL_GRAVITY: f32 = 9.81;
/// The ground is felt under the middle of a wheel and this part of its radius
/// ahead and behind, so that it rolls over edges.
const FEELERS: [f32; 3] = [0.0, 0.7, -0.7];
/// Steeper ground is a wall. This is the cosine of its slope.
const STEEPEST: f32 = 0.5;
/// How often the wheels are looked at in each step until they agree.
const ROUNDS: usize = 4;
/// Without throttle a car slows down by so much each second.
const ROLLING: f32 = 1.6;
/// Slower than this, a car without throttle holds itself in place.
const STANDS: f32 = 0.6;
/// The angle between where a tire points and where it goes, at which it starts
/// to slide, and at which it slides in full.
const SLIDES: [f32; 2] = [0.14, 0.42];
/// How much a wheel slides that spins or stands still.
const SPINS: f32 = 0.7;
/// Seconds until the back wheels hold again after the handbrake.
const HOLDS_AGAIN: f32 = 0.6;
/// Radians per second.
const STEERS: f32 = 4.5;
/// How much more the wheels turn than what the grip allows. A little slide is
/// what makes a corner fun.
const TOO_MUCH: f32 = 1.25;
/// The angle of a drift from which the car helps to catch it, and from which it
/// does so with all it can. How quickly it stops turning then, by second.
const WIDE: [f32; 2] = [0.3, 0.9];
const CATCHES: f32 = 30.0;
/// How quickly a car turns to where it goes at the end of a drift, by second.
const STRAIGHTENS: f32 = 3.5;
/// How strongly a car turns upright in the air, and how slow that makes it.
const UPRIGHT: f32 = 14.0;
const UPRIGHT_SLOW: f32 = 3.0;
/// How long a car lies before it jumps back onto its wheels, and how high.
const LIES: f32 = 1.5;
const JUMP: f32 = 1.2;

/// Which way the car points, in the world.
#[derive(Clone, Copy)]
struct Frame {
    ahead: Vec3,
    up: Vec3,
    right: Vec3,
}

impl Frame {
    fn new(dimension: Dimension, rotation: Quat) -> Self {
        let (ahead, up) = match dimension {
            Dimension::D2 => (Vec3::Y, Vec3::Z),
            Dimension::D3 => (Vec3::NEG_Z, Vec3::Y),
        };
        let (ahead, up) = (rotation * ahead, rotation * up);
        let right = ahead.cross(up);
        Self { ahead, up, right }
    }
}

/// How the body moves while the wheels push it.
struct Motion {
    velocity: Velocity,
    mass: BodyMass,
    /// All pushes of this step together, and how they turn the body.
    impulse: Vec3,
    twist: Vec3,
    /// What is changed right away instead.
    kick: Velocity,
}

impl Motion {
    fn at(&self, place: Vec3) -> Vec3 {
        self.velocity.linear + self.velocity.angular.cross(place - self.mass.center)
    }

    fn push(&mut self, place: Vec3, impulse: Vec3) {
        self.velocity.linear += impulse * self.mass.inverse;
        let turn = (place - self.mass.center).cross(impulse);
        self.velocity.angular += self.mass.inverse_inertia * turn;
        self.impulse += impulse;
        self.twist += turn;
    }

    fn kick(&mut self, linear: Vec3, angular: Vec3) {
        self.velocity.linear += linear;
        self.velocity.angular += angular;
        self.kick.linear += linear;
        self.kick.angular += angular;
    }

    fn mass(&self) -> f32 {
        1.0 / self.mass.inverse.max_element().max(1e-9)
    }

    /// The mass that a push in this direction has to move.
    fn mass_at(&self, place: Vec3, direction: Vec3) -> f32 {
        let turn = (place - self.mass.center).cross(direction);
        let moved = self.mass.inverse.dot(direction * direction)
            + turn.dot(self.mass.inverse_inertia * turn);
        1.0 / moved.max(1e-9)
    }
}

/// A wheel on the ground, for one step.
struct Contact {
    index: usize,
    /// Where the tire pushes the body. Lower than the middle of the car, so
    /// that it leans, but not as low as the ground, or it would fall over.
    place: Vec3,
    ahead: Vec3,
    side: Vec3,
    /// How the ground moves there.
    ground: Vec3,
    /// How much it can hold in this step.
    hold: f32,
    /// How much the brakes can do in this step.
    brake: f32,
    /// What the wheel did so far.
    pushed: f32,
    along: f32,
    across: f32,
}

impl CarPhysics {
    /// The middle of the wheels at rest.
    fn wheels(&self, dimension: Dimension) -> [CarWheel; 4] {
        let radius = self.wheel_radius.max(0.01);
        [(-1.0, 1.0), (1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|(right, ahead)| {
            let (x, z) = (right * self.wheel_gap * 0.5, ahead * self.wheel_base * 0.5);
            let place = match dimension {
                Dimension::D2 => Vec3::new(x, z, 0.0),
                Dimension::D3 => Vec3::new(x, radius - self.ride_height, -z),
            };
            CarWheel { place, radius }
        })
    }

    fn drives(&self, wheel: usize) -> bool {
        match self.driven {
            DrivenWheels::Front => wheel < 2,
            DrivenWheels::Back => wheel >= 2,
            DrivenWheels::All => true,
        }
    }
}

/// Ackermann: the inner wheel is on a smaller circle, so it turns further.
fn turned(steered: f32, base: f32, right: f32) -> f32 {
    let tangent = steered.tan();
    (base * tangent).atan2(base - tangent * right)
}

fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

type CarParts<'a> = (
    Entity,
    &'a CarPhysics,
    &'a CarControls,
    &'a mut CarState,
    &'a mut Velocity,
    &'a mut RigidBody,
    &'a Dimension,
    Option<&'a CarWheels>,
);

pub(crate) fn drive(
    mut physics: ResMut<Physics>,
    settings: Res<PhysicsSettings>,
    time: Res<Time>,
    mut cars: Query<CarParts>,
) {
    for (entity, car, controls, mut state, mut velocity, mut body, dimension, wheels) in &mut cars {
        // The springs work all the time, so a car must not fall asleep on them.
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
        let wheels = wheels.map_or_else(|| car.wheels(*dimension), |wheels| wheels.0);
        let step = Step {
            physics: &physics,
            entity,
            dimension: *dimension,
            car,
            controls: CarControls {
                throttle: finite(controls.throttle).clamp(-1.0, 1.0),
                steer: finite(controls.steer).clamp(-1.0, 1.0),
                handbrake: controls.handbrake,
            },
            wheels,
            gravity,
            dt: time.fixed_delta,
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
        // Over the whole step, as gravity does. All at once would move a car
        // that stands on a slope a little in each step.
        let (force, torque) = (after.impulse, after.twist);
        let (force, torque) = (force / time.fixed_delta, torque / time.fixed_delta);
        if force.is_finite() && torque.is_finite() {
            physics.push_in_step(entity, *dimension, force, torque);
        }
    }
}

fn finite(value: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

struct Step<'a> {
    physics: &'a Physics,
    entity: Entity,
    dimension: Dimension,
    car: &'a CarPhysics,
    controls: CarControls,
    wheels: [CarWheel; 4],
    gravity: Vec3,
    dt: f32,
}

impl Step<'_> {
    fn run(&self, mut motion: Motion, state: &mut CarState) -> Motion {
        let (car, dt) = (self.car, self.dt);
        let frame = Frame::new(self.dimension, motion.mass.rotation);
        let speed = motion.velocity.linear.dot(frame.ahead);
        state.speed = speed;
        state.loose = match self.controls.handbrake && speed.abs() > 1.0 {
            true => 1.0,
            false => (state.loose - dt / HOLDS_AGAIN).max(0.0),
        };
        self.steer(&motion, frame, state);

        // What gravity will do in this step is part of what the wheels hold.
        motion.velocity.linear += self.gravity * dt;
        let loads = self.springs(&mut motion, frame, state);
        state.grounded = state.wheels.iter().filter(|wheel| wheel.grounded).count() as u8;
        if state.grounded > 0 {
            state.in_air = 0.0;
            let fast = (speed.abs() / car.top_speed.max(0.1)).min(1.5);
            if self.dimension == Dimension::D3 {
                let mass = motion.mass();
                let press = car.downforce * fast * fast * mass * dt;
                motion.push(motion.mass.center, -frame.up * press);
            }
            self.tires(&mut motion, frame, state, loads);
            self.catch(&mut motion, frame, state);
        } else {
            state.in_air += dt;
            state.sliding = 0.0;
        }
        self.stay_upright(&mut motion, frame, state);
        self.roll(&motion, frame, state);
        motion
    }

    /// Turns the front wheels. How far depends on the speed: more than the grip
    /// allows would only make the car slide.
    fn steer(&self, motion: &Motion, frame: Frame, state: &mut CarState) {
        let car = self.car;
        let most = car.steering.clamp(0.0, 1.2);
        let speed = state.speed;
        let holds = car.grip * USUAL_GRAVITY * TOO_MUCH;
        let base = self.base();
        let useful = (base * holds / (speed * speed).max(0.01)).atan().min(most);
        let mut wanted = self.controls.steer * useful;
        if speed > 3.0 && state.grounded > 0 {
            // Where the car goes in a slide is where the wheels should point.
            let aside = motion.velocity.linear.dot(frame.right).atan2(speed);
            let slides = smooth(0.05, 0.2, aside.abs());
            wanted += aside * slides * car.help.clamp(0.0, 1.0);
        }
        let change = STEERS * self.dt;
        let wanted = wanted.clamp(-most, most);
        state.steered += (wanted - state.steered).clamp(-change, change);
    }

    /// From the front to the back wheels.
    fn base(&self) -> f32 {
        let [front, _, back, _] = self.wheels.map(|wheel| wheel.place);
        front.distance(Vec3::new(front.x, back.y, back.z)).max(0.1)
    }

    /// Finds the ground and lets the springs push. Gives how much each wheel
    /// presses on the ground, as a force.
    fn springs(&self, motion: &mut Motion, frame: Frame, state: &mut CarState) -> [f32; 4] {
        let car = self.car;
        let mass = motion.mass();
        let gravity = match self.gravity.length() {
            still if still < 0.01 => USUAL_GRAVITY,
            pull => pull,
        };
        let weight = mass * gravity;
        if self.dimension == Dimension::D2 {
            for (wheel, state) in self.wheels.iter().zip(&mut state.wheels) {
                state.grounded = true;
                state.normal = frame.up;
                state.point = motion.mass.place + motion.mass.rotation * wheel.place;
            }
            return [weight * 0.25; 4];
        }

        let travel = car.travel.max(0.01);
        for (wheel, state) in self.wheels.iter().zip(&mut state.wheels) {
            self.feel(motion, frame, wheel, travel, state);
        }
        // Those closer to the middle of the weight carry more of it.
        let middle = motion.mass.rotation.inverse() * (motion.mass.center - motion.mass.place);
        let front = (self.wheels[0].place.z - middle.z).abs();
        let back = (self.wheels[2].place.z - middle.z).abs();
        let part = |own: f32, other: f32| other / (own + other).max(0.01) * 0.5;
        let shares = [part(front, back), part(back, front)];

        let mut loads = [0.0; 4];
        for (index, state_of) in state.wheels.iter().enumerate() {
            if !state_of.grounded {
                continue;
            }
            let rests = weight * shares[index / 2];
            let hard = car.stiffness.max(0.1) / travel;
            let slow = 2.0 * car.damping.max(0.0) * (hard / gravity).sqrt();
            let closing = -(motion.at(state_of.point) - self.moving(state_of)).dot(state_of.normal);
            // The bar between both wheels of an axle keeps the car level.
            let other = &state.wheels[index ^ 1];
            let bar = 0.5 * hard * (state_of.lift - other.lift);
            // At the end of the spring there is rubber.
            let end = (state_of.lift - travel * 0.8).max(0.0) * hard * 8.0;
            let load = 1.0 + hard * state_of.lift + slow * closing + bar + end;
            loads[index] = rests * load.clamp(0.0, 8.0);
        }
        for (load, state) in loads.iter().zip(&state.wheels) {
            if *load > 0.0 {
                motion.push(state.point, state.normal * load * self.dt);
            }
        }
        loads
    }

    /// Looks for the ground under a wheel.
    fn feel(
        &self,
        motion: &Motion,
        frame: Frame,
        wheel: &CarWheel,
        travel: f32,
        state: &mut WheelState,
    ) {
        let middle = motion.mass.place + motion.mass.rotation * wheel.place;
        let top = middle + frame.up * travel;
        let filter = PhysicsFilter::default().excluding(self.entity);
        let mut found = None;
        for feeler in FEELERS {
            // The rim is higher there than under the middle.
            let rim = wheel.radius * (1.0 - feeler * feeler).sqrt();
            let from = top + frame.ahead * feeler * wheel.radius;
            let reach = travel * 2.0 + rim;
            let hit = self
                .physics
                .raycast(self.dimension, from, -frame.up, reach, filter);
            let Some(hit) = hit.filter(|hit| hit.normal.dot(frame.up) > STEEPEST) else {
                continue;
            };
            let lift = reach - hit.distance - travel;
            if found.is_none_or(|(highest, _)| lift > highest + 1e-4) {
                found = Some((lift, hit));
            }
        }
        state.grounded = found.is_some();
        match found {
            Some((lift, hit)) => {
                state.lift = lift.min(travel);
                state.point = hit.point;
                state.normal = hit.normal;
                state.ground = Some(hit.entity);
            }
            None => {
                state.lift += (-travel - state.lift) * (1.0 - (-self.dt * 12.0).exp());
                state.ground = None;
                state.sliding = 0.0;
            }
        }
    }

    /// How the ground below a wheel moves, for cars on ships and lifts.
    fn moving(&self, wheel: &WheelState) -> Vec3 {
        wheel.ground.map_or(Vec3::ZERO, |ground| {
            self.physics
                .velocity_at(ground, self.dimension, wheel.point)
        })
    }

    /// Lets the tires hold, push and brake.
    fn tires(&self, motion: &mut Motion, frame: Frame, state: &mut CarState, loads: [f32; 4]) {
        let (car, dt, controls) = (self.car, self.dt, self.controls);
        let mass = motion.mass();
        let speed = state.speed;
        let throttle = controls.throttle;
        // Against the way it goes, the throttle is a brake.
        let brakes = throttle * speed < 0.0 && speed.abs() > 0.5;
        let stands = throttle == 0.0 && speed.abs() < STANDS;
        let top = match throttle < 0.0 {
            true => car.reverse_speed,
            false => car.top_speed,
        };
        let push = match brakes || top <= 0.0 {
            true => 0.0,
            false => {
                let near = (speed.abs() / top).min(1.0);
                car.acceleration * throttle * (1.0 - near.powi(3))
            }
        };
        let push = push * if controls.handbrake { 0.6 } else { 1.0 };
        let pushing = (0..4)
            .filter(|&wheel| car.drives(wheel) && state.wheels[wheel].grounded)
            .count();
        let slows = match (brakes || stands, throttle == 0.0) {
            (true, _) => car.braking,
            (_, true) => ROLLING,
            _ => 0.0,
        };

        let mut contacts: Vec<Contact> = Vec::with_capacity(4);
        for (index, wheel) in self.wheels.iter().enumerate() {
            let now = state.wheels[index];
            if !now.grounded {
                continue;
            }
            let is_front = index < 2;
            let points = match is_front {
                true => {
                    let angle = turned(state.steered, self.base(), wheel.place.x);
                    Quat::from_axis_angle(frame.up, -angle) * frame.ahead
                }
                false => frame.ahead,
            };
            let side = points.cross(now.normal).normalize_or(frame.right);
            let ahead = now.normal.cross(side);
            let ground = self.moving(&now);
            let depth = (motion.mass.center - now.point).dot(frame.up);
            let place = now.point + frame.up * depth * (1.0 - car.lean.clamp(0.0, 1.0));

            let slip = motion.at(place) - ground;
            let across = slip.dot(side).abs().atan2(slip.dot(ahead).abs().max(2.0));
            let slides = smooth(SLIDES[0], SLIDES[1], across);
            let mut grip = car.grip.max(0.0) * (1.0 + (car.slide.clamp(0.0, 1.0) - 1.0) * slides);
            let mut brake = slows * mass * 0.25;
            if !is_front {
                grip *= 1.0 + (car.drift.clamp(0.0, 1.0) - 1.0) * state.loose;
                if controls.handbrake {
                    // With throttle, the wheels spin instead of standing still.
                    brake = brake.max(loads[index] * if throttle > 0.1 { 0.15 } else { 1.0 });
                }
            }
            let hold = grip * loads[index] * dt;
            let pushes = car.drives(index) && pushing > 0;
            let pushed = match pushes {
                true => (push * mass * dt / pushing as f32).clamp(-hold, hold),
                false => 0.0,
            };
            motion.push(place, ahead * pushed);
            contacts.push(Contact {
                index,
                place,
                ahead,
                side,
                ground,
                hold,
                brake: (brake * dt).min(hold),
                pushed,
                along: 0.0,
                across: 0.0,
            });
            // Wheels also slide when they spin or stand still.
            let asked = (push * mass * dt / pushing.max(1) as f32).abs() * pushes as u8 as f32;
            let asked = asked.max(if speed.abs() > 3.0 { brake * dt } else { 0.0 });
            let spins = smooth(1.25, 2.4, asked / hold.max(1e-6)) * SPINS;
            state.wheels[index].sliding = slides.max(spins);
        }
        for _ in 0..ROUNDS {
            for contact in &mut contacts {
                let slip = motion.at(contact.place) - contact.ground;
                let needed =
                    -slip.dot(contact.ahead) * motion.mass_at(contact.place, contact.ahead);
                let along = (contact.along + needed).clamp(-contact.brake, contact.brake);
                motion.push(contact.place, contact.ahead * (along - contact.along));
                contact.along = along;

                // What goes into speed is missing in the corner, though not all
                // of it: that would be hard to drive.
                let used = (contact.along + contact.pushed) * 0.7;
                let left = (contact.hold * contact.hold - used * used).max(0.0).sqrt();
                let slip = motion.at(contact.place) - contact.ground;
                let needed = -slip.dot(contact.side) * motion.mass_at(contact.place, contact.side);
                let across = (contact.across + needed).clamp(-left, left);
                motion.push(contact.place, contact.side * (across - contact.across));
                contact.across = across;
            }
        }
        state.sliding = contacts
            .iter()
            .map(|contact| state.wheels[contact.index].sliding)
            .fold(0.0, f32::max)
            * smooth(1.0, 4.0, motion.velocity.linear.length());
    }

    /// A drift that gets too wide turns no further, or the car would spin around.
    /// It ends when the driver no longer steers into it.
    fn catch(&self, motion: &mut Motion, frame: Frame, state: &CarState) {
        let along = motion.velocity.linear;
        let along = along - frame.up * along.dot(frame.up);
        if along.length() < 4.0 {
            return;
        }
        let aside = along.dot(frame.right).atan2(along.dot(frame.ahead));
        let spin = motion.velocity.angular.dot(frame.up);
        if aside * spin > 0.0 {
            let too_wide = smooth(WIDE[0], WIDE[1], aside.abs()) * self.car.help.clamp(0.0, 1.0);
            let slower = (CATCHES * too_wide * self.dt).min(1.0);
            motion.kick(Vec3::ZERO, -frame.up * spin * slower);
        }
        let steers_in = -self.controls.steer * aside.signum();
        if steers_in < 0.1 && aside.abs() < FRAC_PI_2 {
            let slides = smooth(0.05, 0.2, aside.abs()) * (1.0 - state.loose);
            let help = self.car.help.clamp(0.0, 1.0) * slides;
            let spin = motion.velocity.angular.dot(frame.up);
            let missing = -aside * STRAIGHTENS - spin;
            motion.kick(
                Vec3::ZERO,
                frame.up * missing * (help * 8.0 * self.dt).min(1.0),
            );
        }
    }

    /// Turns the car onto its wheels in the air, and picks it up when it lies.
    fn stay_upright(&self, motion: &mut Motion, frame: Frame, state: &mut CarState) {
        let up = -self.gravity.normalize_or_zero();
        if self.dimension == Dimension::D2 || up == Vec3::ZERO {
            return;
        }
        let dt = self.dt;
        let level = frame.up.dot(up);
        if state.grounded == 0 && state.in_air > 0.1 {
            // On its roof, any way up is as good as the other.
            let axis = match frame.up.cross(up) {
                none if none.length() < 0.05 && level < 0.0 => frame.ahead,
                axis => axis,
            };
            let angular = motion.velocity.angular;
            let tumbles = angular - up * angular.dot(up);
            let slower = tumbles * (UPRIGHT_SLOW * dt).min(1.0);
            motion.kick(Vec3::ZERO, axis * UPRIGHT * dt - slower);
        }
        let lies = level < 0.4 && motion.velocity.linear.length() < 2.0;
        state.fallen = if lies { state.fallen + dt } else { 0.0 };
        if state.fallen > LIES {
            state.fallen = 0.0;
            let jump = up * (2.0 * self.gravity.length() * JUMP).sqrt();
            let axis = frame.up.cross(up).normalize_or(frame.ahead);
            let turn = axis * level.clamp(-1.0, 1.0).acos().max(FRAC_PI_2);
            motion.kick(jump, turn - motion.velocity.angular);
        }
    }

    /// Lets the wheels roll with the ground below them.
    fn roll(&self, motion: &Motion, frame: Frame, state: &mut CarState) {
        for (index, wheel) in self.wheels.iter().enumerate() {
            if index >= 2 && self.controls.handbrake && self.controls.throttle <= 0.1 {
                continue;
            }
            let now = &mut state.wheels[index];
            let way = match now.grounded {
                true => motion.at(now.point).dot(frame.ahead),
                false => state.speed,
            };
            now.rolled =
                (now.rolled + way / wheel.radius.max(0.01) * self.dt + PI).rem_euclid(TAU) - PI;
        }
    }
}
