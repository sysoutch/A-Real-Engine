//! Read these with `MessageReader` in any stage. They stay available until the
//! first fixed step two frames later, so no reader that runs regularly misses one.
//!
//! The entities are the ones holding the colliders, which may have been
//! despawned by the time a "stopped" message arrives. `Physics::body_of` gives
//! the body of a collider that still exists.

use bevy_ecs::prelude::*;

/// Two solid colliders started touching.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollisionStarted {
    pub a: Entity,
    pub b: Entity,
}

/// Two solid colliders stopped touching.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollisionStopped {
    pub a: Entity,
    pub b: Entity,
}

/// Something entered a sensor. Two sensors overlapping are reported once.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriggerStarted {
    pub sensor: Entity,
    pub other: Entity,
}

/// Something left a sensor.
#[derive(Message, Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriggerStopped {
    pub sensor: Entity,
    pub other: Entity,
}

/// What a simulation reports, before it is sorted into messages.
pub(crate) enum Contact {
    CollisionStarted(CollisionStarted),
    CollisionStopped(CollisionStopped),
    TriggerStarted(TriggerStarted),
    TriggerStopped(TriggerStopped),
}
