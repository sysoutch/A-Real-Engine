use bevy_ecs::prelude::*;
use real_engine::glam::{BVec3, IVec2, Vec2, Vec3};
use real_engine::transform::Transform;
use serde::{Deserialize, Serialize};

/// Which simulation a body or collider belongs to. The two never interact.
///
/// In `D2` only X, Y and rotation about Z are simulated. `translation.z` stays
/// the draw layer and is never touched.
///
/// A collider below a [`RigidBody`] in the hierarchy uses the body's dimension.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Dimension {
    D2,
    #[default]
    D3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BodyKind {
    /// Moved by forces, gravity and contacts.
    #[default]
    Dynamic,
    /// Never moves on its own.
    Fixed,
    /// Moved by the game through `Transform` or [`Velocity`]. Pushes dynamic
    /// bodies and is not pushed back.
    Kinematic,
}

/// Makes an entity a physics body.
///
/// Changing `Transform` teleports dynamic bodies. Others sweep to the new position
/// within one step, so they push and carry things; add [`Teleport`] to jump
/// instead. Moves that are suddenly faster than 30 meters per second are taken for
/// a jump too. If the game moves a body in every frame and not in fixed steps, it
/// is drawn a moment later, so that it does so evenly together with what is on it.
///
/// When its parent moves a bit, a dynamic body or a character stays where it is, as
/// physics moves it already. If the parent jumps, it goes along.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform, Velocity, Dimension)]
#[serde(default)]
pub struct RigidBody {
    pub kind: BodyKind,
    pub gravity_scale: f32,
    pub linear_damping: f32,
    pub angular_damping: f32,
    /// Added to the mass computed from the colliders.
    pub additional_mass: f32,
    /// Stops fast bodies from passing through thin walls. Costs some speed.
    pub ccd: bool,
    /// World axes the body cannot rotate about. 2D only uses `z`.
    pub lock_rotation: BVec3,
    /// World axes the body cannot move along.
    pub lock_translation: BVec3,
    pub can_sleep: bool,
    /// Draw smoothly between fixed steps.
    pub interpolate: bool,
}

impl Default for RigidBody {
    fn default() -> Self {
        Self {
            kind: BodyKind::Dynamic,
            gravity_scale: 1.0,
            linear_damping: 0.0,
            angular_damping: 0.0,
            additional_mass: 0.0,
            ccd: false,
            lock_rotation: BVec3::FALSE,
            lock_translation: BVec3::FALSE,
            can_sleep: true,
            interpolate: true,
        }
    }
}

impl RigidBody {
    pub fn new(kind: BodyKind) -> Self {
        Self {
            kind,
            ..Self::default()
        }
    }

    pub fn dynamic() -> Self {
        Self::new(BodyKind::Dynamic)
    }

    pub fn fixed() -> Self {
        Self::new(BodyKind::Fixed)
    }

    pub fn kinematic() -> Self {
        Self::new(BodyKind::Kinematic)
    }

    pub fn with_gravity_scale(mut self, scale: f32) -> Self {
        self.gravity_scale = scale;
        self
    }

    pub fn with_damping(mut self, linear: f32, angular: f32) -> Self {
        self.linear_damping = linear;
        self.angular_damping = angular;
        self
    }

    pub fn with_ccd(mut self) -> Self {
        self.ccd = true;
        self
    }

    /// Keeps the body upright.
    pub fn with_locked_rotation(mut self) -> Self {
        self.lock_rotation = BVec3::TRUE;
        self
    }
}

/// Velocity in meters and radians per second. Written by the simulation for
/// dynamic bodies; set it to change how any body moves. 2D uses `linear.xy` and
/// `angular.z`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Velocity {
    pub linear: Vec3,
    pub angular: Vec3,
}

impl Velocity {
    pub fn linear(linear: Vec3) -> Self {
        Self {
            linear,
            angular: Vec3::ZERO,
        }
    }

    pub(crate) fn is_finite(&self) -> bool {
        self.linear.is_finite() && self.angular.is_finite()
    }
}

/// Forces on a dynamic body, in world space.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ExternalForces {
    /// Applied every step until changed.
    pub force: Vec3,
    /// Applied every step until changed.
    pub torque: Vec3,
    /// Applied once in the next step, then reset to zero.
    pub impulse: Vec3,
    /// Applied once in the next step, then reset to zero.
    pub torque_impulse: Vec3,
}

/// Add together with a new `Transform` to move a kinematic body without
/// sweeping through what lies between. Removed after the next step.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Teleport;

/// Which colliders can touch. Two colliders interact when each one's `mask`
/// includes one of the other's `memberships`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CollisionLayers {
    pub memberships: u32,
    pub mask: u32,
}

impl Default for CollisionLayers {
    fn default() -> Self {
        Self {
            memberships: 1,
            mask: u32::MAX,
        }
    }
}

impl CollisionLayers {
    pub fn new(memberships: u32, mask: u32) -> Self {
        Self { memberships, mask }
    }
}

/// Sizes are before the entity's scale. 2D ignores Z.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ColliderShape {
    /// Full size along each axis.
    Box { size: Vec3 },
    /// A circle in 2D.
    Sphere { radius: f32 },
    /// Upright along Y. `height` includes both round ends.
    Capsule { radius: f32, height: f32 },
    /// The convex hull around these points.
    Convex { points: Vec<Vec3> },
    /// Triangles, meant for level geometry. Hollow, so avoid it on dynamic bodies.
    Mesh {
        vertices: Vec<Vec3>,
        indices: Vec<[u32; 3]>,
    },
    /// Many convex hulls that belong together, such as the slopes of a level.
    Parts { parts: Vec<Vec<Vec3>> },
    /// Places of a grid that are filled, only in 2D. Nothing gets caught where
    /// two of them meet. Place (0, 0) goes from the middle to `size`.
    Cells {
        cells: Vec<IVec2>,
        /// Places that others fill, so that there is no edge to them either.
        border: Vec<IVec2>,
        size: Vec2,
    },
}

/// The physical shape of an entity.
///
/// On an entity with a [`RigidBody`], or below one in the hierarchy, it becomes
/// part of that body. Otherwise it is fixed level geometry.
#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[require(Transform, Dimension)]
#[serde(default)]
pub struct Collider {
    pub shape: ColliderShape,
    /// Center of the shape relative to the entity.
    pub offset: Vec3,
    pub friction: f32,
    /// Bounciness: 0 stops dead, 1 keeps all speed.
    pub restitution: f32,
    /// Mass per volume (per area in 2D).
    pub density: f32,
    /// Reports overlaps without blocking anything. Adds no mass.
    pub sensor: bool,
    /// Holds up only what comes from above, where above is where its own top is.
    /// Everything else passes through, so figures can jump onto it from below.
    pub one_way: bool,
    pub layers: CollisionLayers,
}

impl Default for Collider {
    fn default() -> Self {
        Self::new(ColliderShape::Box { size: Vec3::ONE })
    }
}

impl Collider {
    pub fn new(shape: ColliderShape) -> Self {
        Self {
            shape,
            offset: Vec3::ZERO,
            friction: 0.5,
            restitution: 0.0,
            density: 1.0,
            sensor: false,
            one_way: false,
            layers: CollisionLayers::default(),
        }
    }

    /// A box with the given full size.
    pub fn cuboid(size: Vec3) -> Self {
        Self::new(ColliderShape::Box { size })
    }

    /// A 2D box with the given full size.
    pub fn rect(size: Vec2) -> Self {
        Self::cuboid(size.extend(1.0))
    }

    pub fn sphere(radius: f32) -> Self {
        Self::new(ColliderShape::Sphere { radius })
    }

    /// The same shape as [`Collider::sphere`], for 2D code.
    pub fn circle(radius: f32) -> Self {
        Self::sphere(radius)
    }

    /// `height` includes both round ends.
    pub fn capsule(radius: f32, height: f32) -> Self {
        Self::new(ColliderShape::Capsule { radius, height })
    }

    pub fn convex(points: Vec<Vec3>) -> Self {
        Self::new(ColliderShape::Convex { points })
    }

    pub fn mesh(vertices: Vec<Vec3>, indices: Vec<[u32; 3]>) -> Self {
        Self::new(ColliderShape::Mesh { vertices, indices })
    }

    pub fn with_offset(mut self, offset: Vec3) -> Self {
        self.offset = offset;
        self
    }

    pub fn with_friction(mut self, friction: f32) -> Self {
        self.friction = friction;
        self
    }

    pub fn with_restitution(mut self, restitution: f32) -> Self {
        self.restitution = restitution;
        self
    }

    pub fn with_density(mut self, density: f32) -> Self {
        self.density = density;
        self
    }

    pub fn with_layers(mut self, memberships: u32, mask: u32) -> Self {
        self.layers = CollisionLayers::new(memberships, mask);
        self
    }

    /// Holds up only what comes from above.
    pub fn as_one_way(mut self) -> Self {
        self.one_way = true;
        self
    }

    pub fn as_sensor(mut self) -> Self {
        self.sensor = true;
        self
    }
}
