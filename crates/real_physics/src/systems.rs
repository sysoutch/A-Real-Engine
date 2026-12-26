use bevy_ecs::prelude::*;
use bevy_ecs::system::SystemParam;
use rapier3d::math::Pose3;
use real_engine::glam::{Mat4, Quat, Vec2, Vec3};
use real_engine::time::Time;
use real_engine::transform::Transform;
use serde::{Deserialize, Serialize};

use crate::character::{CharacterController, CharacterState};
use crate::components::{Collider, Dimension, ExternalForces, RigidBody, Teleport, Velocity};
use crate::events::{CollisionStarted, CollisionStopped, Contact, TriggerStarted, TriggerStopped};
use crate::joint::Joint;
use crate::query::Physics;

/// World-wide settings.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PhysicsSettings {
    /// Set to zero for a top-down game.
    pub gravity_2d: Vec2,
    pub gravity_3d: Vec3,
}

impl Default for PhysicsSettings {
    fn default() -> Self {
        Self {
            gravity_2d: Vec2::new(0.0, -9.81),
            gravity_3d: Vec3::new(0.0, -9.81, 0.0),
        }
    }
}

/// The game world as the simulations see it.
#[derive(SystemParam)]
pub(crate) struct Ecs<'w, 's> {
    pub transforms: Query<'w, 's, &'static mut Transform>,
    pub parents: Query<'w, 's, &'static ChildOf>,
    pub bodies: Query<'w, 's, (Entity, Ref<'static, RigidBody>, &'static Dimension)>,
    pub colliders: Query<'w, 's, (Entity, Ref<'static, Collider>, &'static Dimension)>,
    pub joints: Query<'w, 's, (Entity, Ref<'static, Joint>)>,
    pub velocities: Query<'w, 's, &'static mut Velocity>,
    pub forces: Query<'w, 's, &'static mut ExternalForces>,
    pub characters: Query<
        'w,
        's,
        (
            Entity,
            &'static CharacterController,
            &'static mut CharacterState,
        ),
    >,
    pub teleports: Query<'w, 's, Entity, With<Teleport>>,
}

/// Where an entity is, both in the world and relative to its parent.
pub(crate) struct Placement {
    pub pose: Pose3,
    pub scale: Vec3,
    pub local: Transform,
    pub parent: Option<Mat4>,
}

impl Ecs<'_, '_> {
    /// World matrix of the parent, and how deep the entity is in the hierarchy.
    pub fn parent_matrix(&self, entity: Entity) -> (Option<Mat4>, u32) {
        let mut matrix = Mat4::IDENTITY;
        let mut depth = 0;
        let mut current = entity;
        while let Ok(child_of) = self.parents.get(current) {
            current = child_of.parent();
            depth += 1;
            if let Ok(transform) = self.transforms.get(current) {
                matrix = transform.matrix() * matrix;
            }
        }
        ((depth > 0).then_some(matrix), depth)
    }

    /// `None` without a usable `Transform`.
    pub fn placement(&self, entity: Entity) -> Option<Placement> {
        let local = *self.transforms.get(entity).ok()?;
        let (parent, _) = self.parent_matrix(entity);
        let (scale, rotation, translation) = match parent {
            Some(parent) => (parent * local.matrix()).to_scale_rotation_translation(),
            None => (local.scale, local.rotation, local.translation),
        };
        let usable = translation.is_finite() && rotation.is_finite() && scale.is_finite();
        usable.then(|| Placement {
            pose: Pose3::from_parts(translation, normalize(rotation)),
            scale,
            local,
            parent,
        })
    }

    /// The closest body at or above `entity`.
    pub fn body_above(&self, entity: Entity) -> Option<(Entity, Dimension)> {
        let mut current = entity;
        loop {
            if let Ok((body, _, dimension)) = self.bodies.get(current) {
                return Some((body, *dimension));
            }
            current = self.parents.get(current).ok()?.parent();
        }
    }

    /// Pose relative to `body`, in meters, and world scale of a collider at or
    /// below it.
    pub fn collider_placement(
        &self,
        entity: Entity,
        body: Entity,
        offset: Vec3,
    ) -> Option<(Pose3, Vec3)> {
        let body_scale = self.placement(body)?.scale;
        let mut matrix = Mat4::IDENTITY;
        let mut current = entity;
        while current != body {
            if let Ok(transform) = self.transforms.get(current) {
                matrix = transform.matrix() * matrix;
            }
            current = self.parents.get(current).ok()?.parent();
        }
        let center = body_scale * matrix.transform_point3(offset);
        let (scale, rotation, _) = matrix.to_scale_rotation_translation();
        let scale = scale * body_scale;
        let usable = center.is_finite() && rotation.is_finite() && scale.is_finite();
        usable.then(|| (Pose3::from_parts(center, normalize(rotation)), scale))
    }
}

fn normalize(rotation: Quat) -> Quat {
    if rotation.is_normalized() {
        rotation
    } else {
        let normalized = rotation.normalize();
        if normalized.is_finite() {
            normalized
        } else {
            Quat::IDENTITY
        }
    }
}

#[derive(SystemParam)]
pub(crate) struct Outbox<'w, 's> {
    collision_started: ResMut<'w, Messages<CollisionStarted>>,
    collision_stopped: ResMut<'w, Messages<CollisionStopped>>,
    trigger_started: ResMut<'w, Messages<TriggerStarted>>,
    trigger_stopped: ResMut<'w, Messages<TriggerStopped>>,
    last_frame: Local<'s, u64>,
}

impl Outbox<'_, '_> {
    /// Drops old messages, at most once per frame. That way neither `Update`
    /// misses messages in frames with many steps, nor `FixedUpdate` in frames
    /// without one.
    fn expire(&mut self, frame: u64) {
        if *self.last_frame != frame {
            *self.last_frame = frame;
            self.collision_started.update();
            self.collision_stopped.update();
            self.trigger_started.update();
            self.trigger_stopped.update();
        }
    }

    fn send(&mut self, contact: Contact) {
        match contact {
            Contact::CollisionStarted(message) => {
                self.collision_started.write(message);
            }
            Contact::CollisionStopped(message) => {
                self.collision_stopped.write(message);
            }
            Contact::TriggerStarted(message) => {
                self.trigger_started.write(message);
            }
            Contact::TriggerStopped(message) => {
                self.trigger_stopped.write(message);
            }
        }
    }
}

/// Runs one fixed step.
pub(crate) fn step(
    mut physics: ResMut<Physics>,
    settings: Res<PhysicsSettings>,
    time: Res<Time>,
    mut ecs: Ecs,
    mut outbox: Outbox,
    mut commands: Commands,
) {
    outbox.expire(time.frame);
    let physics = &mut *physics;
    let dt = time.fixed_delta;
    let mut send = |contact| outbox.send(contact);
    let gravity_2d = settings.gravity_2d.extend(0.0);
    physics.d2.step(&mut ecs, gravity_2d, dt, &mut send);
    physics
        .d3
        .step(&mut ecs, settings.gravity_3d, dt, &mut send);
    for entity in &ecs.teleports {
        commands.entity(entity).try_remove::<Teleport>();
    }
}

/// Shows bodies between their last two simulated poses.
pub(crate) fn interpolate(mut physics: ResMut<Physics>, time: Res<Time>, mut ecs: Ecs) {
    let alpha = time.fixed_alpha();
    physics.d2.write_transforms(&mut ecs, alpha);
    physics.d3.write_transforms(&mut ecs, alpha);
}

/// Shows what the game moved in this frame between simulated poses too.
pub(crate) fn show(mut physics: ResMut<Physics>, time: Res<Time>, mut ecs: Ecs) {
    let (delta, alpha, dt) = (time.delta, time.fixed_alpha(), time.fixed_delta);
    physics.d2.show(&mut ecs, delta, alpha, dt);
    physics.d3.show(&mut ecs, delta, alpha, dt);
}

/// Puts the simulated poses back once `GlobalTransform` holds the interpolated
/// ones, so that `FixedUpdate` works with the real state.
pub(crate) fn restore(mut physics: ResMut<Physics>, mut ecs: Ecs) {
    physics.d2.restore(&mut ecs);
    physics.d3.restore(&mut ecs);
}

/// Games move between two steps too, and must not meet what is not there any more.
pub(crate) fn forget(gone: On<Remove<Collider>>, physics: Option<ResMut<Physics>>) {
    if let Some(mut physics) = physics {
        physics.d2.forget(gone.entity);
        physics.d3.forget(gone.entity);
    }
}
