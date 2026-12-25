use bevy_ecs::prelude::*;
use real_engine::glam::Vec3;
use serde::{Deserialize, Serialize};

use crate::components::RigidBody;

/// A walking character for 2D platformers and 3D games. Needs a [`Collider`]
/// (a capsule works best); its body is always treated as kinematic.
///
/// Set `Velocity::linear` in `FixedUpdate`: the horizontal part every step, and
/// the vertical part once to jump. Gravity, scaled by
/// `RigidBody::gravity_scale`, is added for you, and the vertical part is
/// cleared on landing or when hitting a ceiling. Read [`CharacterState`] for
/// the result.
///
/// [`Collider`]: crate::Collider
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(RigidBody = RigidBody::kinematic(), CharacterState)]
#[serde(default)]
pub struct CharacterController {
    pub up: Vec3,
    /// Steepest slope that can be climbed or stood on, in radians.
    pub max_slope: f32,
    /// Highest step walked up without jumping. Zero turns stepping off.
    pub step_height: f32,
    /// Free width a step needs on top.
    pub step_width: f32,
    /// How far to reach down to stay on the ground when walking downhill.
    pub snap_distance: f32,
    /// Gap kept to other colliders, which avoids getting stuck.
    pub skin: f32,
    /// Mass used when pushing dynamic bodies. Zero turns pushing off.
    pub push_mass: f32,
    /// Falls through everything that only holds up what comes from above, see
    /// [`Collider::one_way`](crate::Collider::one_way).
    pub fall_through: bool,
}

impl Default for CharacterController {
    fn default() -> Self {
        Self {
            up: Vec3::Y,
            max_slope: 50_f32.to_radians(),
            step_height: 0.3,
            step_width: 0.1,
            snap_distance: 0.2,
            skin: 0.02,
            push_mass: 70.0,
            fall_through: false,
        }
    }
}

/// What a [`CharacterController`] did in the last fixed step.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct CharacterState {
    /// Standing on something not steeper than `max_slope`.
    pub grounded: bool,
    /// The collider stood on.
    pub ground: Option<Entity>,
    /// Zero while not grounded.
    pub ground_normal: Vec3,
    /// The velocity left after collisions, together with that of the ground.
    pub velocity: Vec3,
    /// How fast the ground goes that it stands on. In the air, the speed it kept
    /// from a platform. Take it from `velocity` to know how fast it walks.
    pub ground_velocity: Vec3,
}
