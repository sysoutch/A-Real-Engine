//! 2D and 3D physics for Real Engine, built on Rapier.
//!
//! ```
//! use real_engine::prelude::*;
//! use real_physics::prelude::*;
//!
//! let mut app = App::new();
//! app.add_plugin(real_physics::plugin);
//! // Level geometry needs no body.
//! app.world.spawn((
//!     Transform::from_xyz(0.0, -0.5, 0.0),
//!     Collider::cuboid(Vec3::new(20.0, 1.0, 20.0)),
//! ));
//! app.world.spawn((
//!     Transform::from_xyz(0.0, 5.0, 0.0),
//!     RigidBody::dynamic(),
//!     Collider::sphere(0.5),
//! ));
//! // The same in 2D.
//! app.world.spawn((
//!     Transform::from_xyz(0.0, 5.0, 0.0),
//!     Dimension::D2,
//!     RigidBody::dynamic(),
//!     Collider::rect(Vec2::ONE),
//! ));
//! app.tick(1.0 / 60.0);
//! ```
//!
//! # When to read and write `Transform`
//!
//! In `FixedUpdate` it is the simulated pose. In `Update` it is the smooth pose
//! that is drawn, which is what a following camera needs. Move kinematic bodies
//! in `FixedUpdate`. In `Update` works too, but they are then drawn a moment later.

mod car;
mod character;
mod components;
mod dim2;
mod dim3;
mod events;
mod grid;
mod grid2d;
mod joint;
mod plane;
mod query;
mod surface;
mod systems;
mod walk2d;
mod wheels;

pub use car::{CarControls, CarPhysics, CarState, CarWheels, DrivenWheels};
pub use character::{CharacterController, CharacterState};
pub use components::{
    BodyKind, Collider, ColliderShape, CollisionLayers, Dimension, ExternalForces, RigidBody,
    Teleport, Velocity,
};
pub use events::{CollisionStarted, CollisionStopped, TriggerStarted, TriggerStopped};
pub use joint::{Joint, JointKind, JointMotor};
pub use plane::{PlaneControls, PlanePhysics, PlaneState, PlaneWheels};
pub use query::{Physics, PhysicsFilter, PhysicsHit};
pub use surface::Surface;
pub use systems::PhysicsSettings;
pub use wheels::{CarWheel, WheelState};

pub mod prelude {
    pub use crate::*;
}

use bevy_ecs::prelude::*;
use real_engine::app::{App, EngineSet, Stage};

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PhysicsSet {
    /// In `FixedPost`, before the step: wheels push their cars, and
    /// wings carry their planes.
    Drive,
    /// In `FixedPost`: runs the simulation and sends collision messages.
    Step,
    /// In `PreUpdate`: moves `Transform` to the pose that is drawn.
    Interpolate,
    /// In `PostUpdate`, before transforms: does the same for what the game moves
    /// in every frame. Whatever moves bodies in `PostUpdate` has to come before.
    Show,
}

pub fn plugin(app: &mut App) {
    app.world.init_resource::<Physics>();
    app.world.add_observer(systems::forget);
    app.world.init_resource::<PhysicsSettings>();
    app.world.init_resource::<Messages<CollisionStarted>>();
    app.world.init_resource::<Messages<CollisionStopped>>();
    app.world.init_resource::<Messages<TriggerStarted>>();
    app.world.init_resource::<Messages<TriggerStopped>>();

    app.add_systems(
        Stage::FixedPost,
        (
            (car::drive, plane::fly).in_set(PhysicsSet::Drive),
            systems::step.in_set(PhysicsSet::Step),
        )
            .chain(),
    );
    app.add_systems(
        Stage::PreUpdate,
        systems::interpolate.in_set(PhysicsSet::Interpolate),
    );
    app.add_systems(
        Stage::PostUpdate,
        (
            systems::show
                .in_set(PhysicsSet::Show)
                .before(EngineSet::Transforms),
            systems::restore.after(EngineSet::Transforms),
        ),
    );
}
