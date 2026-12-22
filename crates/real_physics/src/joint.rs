use bevy_ecs::prelude::*;
use real_engine::glam::Vec3;
use serde::{Deserialize, Serialize};

/// Connects two bodies. Put it on one of them or on an entity of its own, which
/// allows several joints per body. Removing the component or either body
/// removes the joint.
///
/// The relative rotation of the bodies when the joint is created is its rest
/// pose: fixed and prismatic joints keep it, revolute angles are measured from it.
///
/// Saved entity ids are only valid after remapping, which
/// `Component::map_entities` does.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Joint {
    #[entities]
    pub a: Entity,
    #[entities]
    pub b: Entity,
    /// Attachment point in the local space of `a`, not affected by scale.
    #[serde(default)]
    pub anchor_a: Vec3,
    /// Attachment point in the local space of `b`, not affected by scale.
    #[serde(default)]
    pub anchor_b: Vec3,
    /// Whether the two bodies still collide with each other.
    #[serde(default)]
    pub contacts: bool,
    pub kind: JointKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum JointKind {
    /// Glues the bodies together.
    Fixed,
    /// A hinge. `axis` is in the local space of `a`; 2D always turns about Z.
    Revolute {
        axis: Vec3,
        /// Smallest and largest angle in radians.
        limits: Option<[f32; 2]>,
        motor: Option<JointMotor>,
    },
    /// A slider along `axis`, in the local space of `a`.
    Prismatic {
        axis: Vec3,
        /// Smallest and largest distance in meters.
        limits: Option<[f32; 2]>,
        motor: Option<JointMotor>,
    },
    /// A ball socket. The same as an unlimited `Revolute` in 2D.
    Spherical,
    /// Pulls the anchors towards `rest_length` apart.
    Spring {
        rest_length: f32,
        stiffness: f32,
        damping: f32,
    },
}

/// Drives a revolute (radians) or prismatic (meters) joint. For constant speed
/// set `target_velocity` and `damping`; to hold a position set
/// `target_position`, `stiffness` and `damping`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct JointMotor {
    pub target_position: f32,
    pub target_velocity: f32,
    pub stiffness: f32,
    pub damping: f32,
    pub max_force: f32,
}

impl Default for JointMotor {
    fn default() -> Self {
        Self {
            target_position: 0.0,
            target_velocity: 0.0,
            stiffness: 0.0,
            damping: 0.0,
            max_force: f32::MAX,
        }
    }
}

impl JointMotor {
    pub fn velocity(target_velocity: f32, damping: f32) -> Self {
        Self {
            target_velocity,
            damping,
            ..Self::default()
        }
    }

    pub fn position(target_position: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            target_position,
            stiffness,
            damping,
            ..Self::default()
        }
    }
}

impl Joint {
    pub fn new(a: Entity, b: Entity, kind: JointKind) -> Self {
        Self {
            a,
            b,
            anchor_a: Vec3::ZERO,
            anchor_b: Vec3::ZERO,
            contacts: false,
            kind,
        }
    }

    pub fn fixed(a: Entity, b: Entity) -> Self {
        Self::new(a, b, JointKind::Fixed)
    }

    pub fn revolute(a: Entity, b: Entity, axis: Vec3) -> Self {
        Self::new(
            a,
            b,
            JointKind::Revolute {
                axis,
                limits: None,
                motor: None,
            },
        )
    }

    pub fn prismatic(a: Entity, b: Entity, axis: Vec3) -> Self {
        Self::new(
            a,
            b,
            JointKind::Prismatic {
                axis,
                limits: None,
                motor: None,
            },
        )
    }

    pub fn spherical(a: Entity, b: Entity) -> Self {
        Self::new(a, b, JointKind::Spherical)
    }

    pub fn spring(a: Entity, b: Entity, rest_length: f32, stiffness: f32, damping: f32) -> Self {
        Self::new(
            a,
            b,
            JointKind::Spring {
                rest_length,
                stiffness,
                damping,
            },
        )
    }

    pub fn with_anchors(mut self, anchor_a: Vec3, anchor_b: Vec3) -> Self {
        self.anchor_a = anchor_a;
        self.anchor_b = anchor_b;
        self
    }

    /// Only affects revolute and prismatic joints.
    pub fn with_limits(mut self, min: f32, max: f32) -> Self {
        if let JointKind::Revolute { limits, .. } | JointKind::Prismatic { limits, .. } =
            &mut self.kind
        {
            *limits = Some([min, max]);
        }
        self
    }

    /// Only affects revolute and prismatic joints.
    pub fn with_motor(mut self, new: JointMotor) -> Self {
        if let JointKind::Revolute { motor, .. } | JointKind::Prismatic { motor, .. } =
            &mut self.kind
        {
            *motor = Some(new);
        }
        self
    }
}
