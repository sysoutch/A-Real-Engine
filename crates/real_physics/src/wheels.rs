//! What everything on wheels has in common: how pushes move a body, where the
//! ground is under a wheel, and what a tire holds.

use bevy_ecs::prelude::*;
use real_engine::glam::Vec3;

use crate::components::{Dimension, Velocity};
use crate::query::{BodyMass, Physics, PhysicsFilter};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CarWheel {
    /// The middle of the wheel when the car stands, seen from the body.
    pub place: Vec3,
    pub radius: f32,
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
pub(crate) const USUAL_GRAVITY: f32 = 9.81;
/// The ground is felt under the middle of a wheel and this part of its radius
/// ahead and behind, so that it rolls over edges.
const FEELERS: [f32; 3] = [0.0, 0.7, -0.7];
/// Steeper ground is a wall. This is the cosine of its slope.
const STEEPEST: f32 = 0.5;
/// How often the wheels are looked at in each step until they agree.
const ROUNDS: usize = 4;
/// How the body moves while the wheels push it.
pub(crate) struct Motion {
    pub velocity: Velocity,
    pub mass: BodyMass,
    /// All pushes of this step together, and how they turn the body.
    pub impulse: Vec3,
    pub twist: Vec3,
    /// What is changed right away instead.
    pub kick: Velocity,
}

impl Motion {
    pub fn at(&self, place: Vec3) -> Vec3 {
        self.velocity.linear + self.velocity.angular.cross(place - self.mass.center)
    }

    pub fn push(&mut self, place: Vec3, impulse: Vec3) {
        self.velocity.linear += impulse * self.mass.inverse;
        let turn = (place - self.mass.center).cross(impulse);
        self.velocity.angular += self.mass.inverse_inertia * turn;
        self.impulse += impulse;
        self.twist += turn;
    }

    pub fn kick(&mut self, linear: Vec3, angular: Vec3) {
        self.velocity.linear += linear;
        self.velocity.angular += angular;
        self.kick.linear += linear;
        self.kick.angular += angular;
    }

    pub fn mass(&self) -> f32 {
        1.0 / self.mass.inverse.max_element().max(1e-9)
    }

    /// The mass that a push in this direction has to move.
    pub fn mass_at(&self, place: Vec3, direction: Vec3) -> f32 {
        let turn = (place - self.mass.center).cross(direction);
        let moved = self.mass.inverse.dot(direction * direction)
            + turn.dot(self.mass.inverse_inertia * turn);
        1.0 / moved.max(1e-9)
    }
}

/// A wheel on the ground, for one step.
pub(crate) struct Contact {
    pub index: usize,
    /// Where the tire pushes the body. Lower than the middle of the car, so
    /// that it leans, but not as low as the ground, or it would fall over.
    pub place: Vec3,
    pub ahead: Vec3,
    pub side: Vec3,
    /// How the ground moves there.
    pub ground: Vec3,
    /// How much it can hold in this step.
    pub hold: f32,
    /// How much the brakes can do in this step.
    pub brake: f32,
    /// What the wheel did so far.
    pub pushed: f32,
    pub along: f32,
    pub across: f32,
}

pub(crate) fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

pub(crate) fn finite(value: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

/// Finds the ground for the wheels of one body.
pub(crate) struct Feeler<'a> {
    pub physics: &'a Physics,
    pub entity: Entity,
    pub dimension: Dimension,
    pub dt: f32,
}

impl Feeler<'_> {
    /// Looks for the ground under a wheel.
    pub fn feel(
        &self,
        motion: &Motion,
        [ahead, up]: [Vec3; 2],
        wheel: &CarWheel,
        travel: f32,
        state: &mut WheelState,
    ) {
        let middle = motion.mass.place + motion.mass.rotation * wheel.place;
        let top = middle + up * travel;
        let filter = PhysicsFilter::default().excluding(self.entity);
        let mut found = None;
        for feeler in FEELERS {
            // The rim is higher there than under the middle.
            let rim = wheel.radius * (1.0 - feeler * feeler).sqrt();
            let from = top + ahead * feeler * wheel.radius;
            let reach = travel * 2.0 + rim;
            let hit = self
                .physics
                .raycast(self.dimension, from, -up, reach, filter);
            let Some(hit) = hit.filter(|hit| hit.normal.dot(up) > STEEPEST) else {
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
    pub fn moving(&self, wheel: &WheelState) -> Vec3 {
        wheel.ground.map_or(Vec3::ZERO, |ground| {
            self.physics
                .velocity_at(ground, self.dimension, wheel.point)
        })
    }
}

/// Lets the tires brake and hold against sliding, all of them together.
pub(crate) fn hold(motion: &mut Motion, contacts: &mut [Contact]) {
    for _ in 0..ROUNDS {
        for contact in contacts.iter_mut() {
            let slip = motion.at(contact.place) - contact.ground;
            let needed = -slip.dot(contact.ahead) * motion.mass_at(contact.place, contact.ahead);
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
}
