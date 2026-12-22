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
//! In `FixedUpdate` it is the simulated pose. In `Update`, systems ordered
//! `.after(PhysicsSet::Interpolate)` see the smooth pose that is drawn, which
//! is what a following camera needs. Move kinematic bodies in `FixedUpdate`.

mod character;
mod components;
mod dim2;
mod dim3;
mod events;
mod joint;
mod query;
mod systems;
mod walk2d;

pub use character::{CharacterController, CharacterState};
pub use components::{
    BodyKind, Collider, ColliderShape, CollisionLayers, Dimension, ExternalForces, RigidBody,
    Teleport, Velocity,
};
pub use events::{CollisionStarted, CollisionStopped, TriggerStarted, TriggerStopped};
pub use joint::{Joint, JointKind, JointMotor};
pub use query::{Physics, PhysicsFilter, PhysicsHit};
pub use systems::PhysicsSettings;

pub mod prelude {
    pub use crate::*;
}

use bevy_ecs::prelude::*;
use bevy_ecs::schedule::{InternedSystemSet, Schedules};
use real_engine::app::{App, Stage};

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PhysicsSet {
    /// In `FixedPost`: runs the simulation and sends collision messages.
    Step,
    /// In `Update`: moves `Transform` to the pose that is drawn.
    Interpolate,
}

pub fn plugin(app: &mut App) {
    app.world.init_resource::<Physics>();
    app.world.init_resource::<PhysicsSettings>();
    app.world.init_resource::<Messages<CollisionStarted>>();
    app.world.init_resource::<Messages<CollisionStopped>>();
    app.world.init_resource::<Messages<TriggerStarted>>();
    app.world.init_resource::<Messages<TriggerStopped>>();

    app.add_systems(Stage::FixedPost, systems::step.in_set(PhysicsSet::Step));
    app.add_systems(
        Stage::Update,
        systems::interpolate.in_set(PhysicsSet::Interpolate),
    );
    let mut restore = systems::restore.into_configs();
    let propagation = transform_propagation(app);
    if propagation.is_empty() {
        log::warn!("transform propagation not found; physics objects may not move smoothly");
    }
    for set in propagation {
        restore = restore.after(set);
    }
    app.add_systems(Stage::PostUpdate, restore);
}

/// The engine's transform propagation is private, so find it by looking: `App`
/// adds it before any plugin can run.
fn transform_propagation(app: &App) -> Vec<InternedSystemSet> {
    let schedules = app.world.resource::<Schedules>();
    let Some(schedule) = schedules.get(Stage::PostUpdate) else {
        return Vec::new();
    };
    schedule
        .graph()
        .systems
        .iter()
        .filter(|(_, system, _)| system.name().to_string().contains("propagate_transforms"))
        .flat_map(|(_, system, _)| system.default_system_sets())
        .collect()
}
