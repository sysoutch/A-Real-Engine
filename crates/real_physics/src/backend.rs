//! One simulation. Compiled twice: `super` is `dim2` or `dim3`, which provide
//! the matching Rapier crate and the conversions that differ.

use std::collections::HashMap;
use std::sync::Mutex;

use bevy_ecs::change_detection::DetectChanges;
use bevy_ecs::entity::{Entity, EntityHashMap};
use real_engine::glam::{Mat4, Quat, Vec3};
use real_engine::transform::Transform;

use super::rapier::control::{CharacterAutostep, CharacterLength, KinematicCharacterController};
use super::rapier::math::{Pose, Pose3, Rotation, Vector};
use super::rapier::parry::query::{
    DefaultQueryDispatcher, PersistentQueryDispatcher, ShapeCastOptions,
};
use super::rapier::prelude::{
    ActiveCollisionTypes, ActiveEvents, Collider as RapierCollider, ColliderBuilder,
    ColliderHandle, ColliderSet, CollisionEvent, ContactManifold, ContactPair, EventHandler,
    GenericJoint, GenericJointBuilder, Group, ImpulseJointHandle, InteractionGroups,
    InteractionTestMode, JointAxesMask, JointAxis, LockedAxes, MotorModel, PhysicsWorld,
    QueryFilter, QueryPipeline, Ray, RigidBody as RapierBody, RigidBodyActivation,
    RigidBodyBuilder, RigidBodyHandle, RigidBodySet, RigidBodyType, Shape, SharedShape,
    SoftBodySet, SoftBodyTearEvent,
};
use super::{
    angular, angular3, cuboid, joint_rotation, mesh, pose, pose3, vector, vector3, walk, DIMENSION,
    VALID_AXES,
};
use crate::components::{BodyKind, Collider, ColliderShape, Dimension, RigidBody, Velocity};
use crate::events::{CollisionStarted, CollisionStopped, Contact, TriggerStarted, TriggerStopped};
use crate::joint::{Joint, JointKind, JointMotor};
use crate::query::{PhysicsFilter, PhysicsHit};
use crate::systems::{Ecs, Placement};

/// Rapier needs finite distances.
const MAX_DISTANCE: f32 = 1.0e6;
/// How far beyond its skin a character still counts as standing on something.
const GROUND_REACH: f32 = 0.03;

struct BodyEntry {
    handle: RigidBodyHandle,
    settings: RigidBody,
    /// `settings.kind`, except for characters.
    kind: BodyKind,
    character: bool,
    /// The two poses rendering interpolates between.
    previous: Pose3,
    current: Pose3,
    /// The world pose, local transform and parent matrix last read from or
    /// written to the ECS. Anything else found there is a change by the game.
    written: Pose3,
    local: Transform,
    parent: Option<Mat4>,
    /// Last velocity exchanged with the ECS.
    velocity: Option<Velocity>,
    force: Vec3,
    torque: Vec3,
    additional_mass: f32,
    /// A kinematic body that got a target pose this step.
    driven: bool,
    /// The step this entry was last found in the ECS.
    seen: u64,
}

impl BodyEntry {
    /// Whether the game changed the translation and rotation.
    fn edits(&self, local: &Transform, parent: Option<Mat4>) -> (bool, bool) {
        let parent_moved = parent != self.parent;
        let (new, old) = (local.translation, self.local.translation);
        let moved = match DIMENSION {
            Dimension::D2 => new.truncate() != old.truncate(),
            Dimension::D3 => new != old,
        };
        (
            parent_moved || moved,
            parent_moved || local.rotation != self.local.rotation,
        )
    }
}

struct ColliderEntry {
    /// `None` when the shape is unusable.
    handle: Option<ColliderHandle>,
    body: RigidBodyHandle,
    pose: Pose3,
    scale: Vec3,
    seen: u64,
}

struct JointEntry {
    handle: ImpulseJointHandle,
    bodies: (RigidBodyHandle, RigidBodyHandle),
    /// Rotation of `a` seen from `b` when the joint was made.
    rest: Rotation,
    seen: u64,
}

/// Leads from a Rapier collider back to the ECS.
#[derive(Clone, Copy)]
struct Owner {
    entity: Entity,
    body: Entity,
    sensor: bool,
    memberships: u32,
}

#[derive(Default)]
pub(crate) struct Simulation {
    world: PhysicsWorld,
    bodies: EntityHashMap<BodyEntry>,
    colliders: EntityHashMap<ColliderEntry>,
    joints: EntityHashMap<JointEntry>,
    owners: HashMap<ColliderHandle, Owner>,
    /// Colliders to forget once the step has reported their last events.
    removed: Vec<ColliderHandle>,
    /// Colliders and bodies whose place in the query tree is out of date.
    moved_colliders: Vec<ColliderHandle>,
    moved_bodies: Vec<RigidBodyHandle>,
    /// Bodies whose mass may have changed.
    reweigh: Vec<Entity>,
    writes: Vec<PendingWrite>,
    stamp: u64,
}

struct PendingWrite {
    depth: u32,
    entity: Entity,
    translation: bool,
    rotation: bool,
}

#[derive(Default)]
struct Collector(Mutex<Vec<CollisionEvent>>);

impl EventHandler for Collector {
    fn handle_collision_event(
        &self,
        _: &RigidBodySet,
        _: &ColliderSet,
        event: CollisionEvent,
        _: Option<&ContactPair>,
    ) {
        self.0.lock().unwrap().push(event);
    }

    fn handle_contact_force_event(
        &self,
        _: f32,
        _: &RigidBodySet,
        _: &ColliderSet,
        _: &ContactPair,
        _: f32,
    ) {
    }

    fn handle_soft_body_tear_event(&self, _: &SoftBodySet, _: &SoftBodyTearEvent) {}
}

// Stepping.
impl Simulation {
    pub fn step(&mut self, ecs: &mut Ecs, gravity: Vec3, dt: f32, send: &mut impl FnMut(Contact)) {
        self.stamp += 1;
        self.sync_bodies(ecs);
        self.sync_colliders(ecs);
        self.remove_stale();
        if self.bodies.is_empty() && self.removed.is_empty() {
            return;
        }
        self.sync_joints(ecs);
        self.update_masses();
        self.refresh_query_tree();
        self.sync_motion(ecs, dt);
        self.move_characters(ecs, gravity, dt);

        let gravity = vector(gravity);
        if self.world.gravity != gravity {
            self.world.gravity = gravity;
            self.world.wake_up_all(true);
        }
        self.world.integration_parameters.dt = dt;
        let collector = Collector::default();
        self.world.step_with_events(&(), &collector);

        for event in collector.0.into_inner().unwrap() {
            if let Some(contact) = self.contact(event) {
                send(contact);
            }
        }
        for handle in self.removed.drain(..) {
            self.owners.remove(&handle);
        }
        self.read_back(ecs);
        self.write_transforms(ecs, 1.0);
    }

    fn sync_bodies(&mut self, ecs: &Ecs) {
        for (entity, body, dimension) in &ecs.bodies {
            if *dimension == DIMENSION {
                self.sync_body(entity, *body, body.is_changed(), ecs);
            }
        }
    }

    fn sync_body(&mut self, entity: Entity, settings: RigidBody, changed: bool, ecs: &Ecs) {
        let character = ecs.characters.contains(entity);
        let kind = if character {
            BodyKind::Kinematic
        } else {
            settings.kind
        };
        let placement = ecs.placement(entity);

        let Some(entry) = self.bodies.get_mut(&entity) else {
            if let Some(placement) = placement {
                self.add_body(entity, settings, kind, character, placement);
            }
            return;
        };
        entry.seen = self.stamp;
        entry.previous = entry.current;
        entry.driven = false;

        if changed || entry.kind != kind || entry.settings != settings {
            apply_body_settings(&mut self.world.bodies[entry.handle], &settings, kind);
            if entry.kind != kind {
                entry.velocity = None;
            }
            entry.settings = settings;
            entry.kind = kind;
            self.reweigh.push(entity);
        }
        entry.character = character;

        // An unusable transform leaves the body where it was.
        let Some(placement) = placement else { return };
        let (moved, turned) = entry.edits(&placement.local, placement.parent);
        if !moved && !turned {
            return;
        }
        // The untouched half may hold an interpolated value, so take that from
        // the simulation.
        let mut target = entry.current;
        if moved {
            target.translation = placement.pose.translation;
        }
        if turned {
            target.rotation = placement.pose.rotation;
        }
        entry.local = placement.local;
        entry.parent = placement.parent;
        entry.written = target;

        let body = &mut self.world.bodies[entry.handle];
        if kind == BodyKind::Kinematic && !character && !ecs.teleports.contains(entity) {
            body.set_next_kinematic_position(pose(target));
            entry.driven = true;
        } else {
            body.set_position(pose(target), true);
            entry.current = target;
            if moved {
                entry.previous.translation = target.translation;
            }
            if turned {
                entry.previous.rotation = target.rotation;
            }
            self.moved_bodies.push(entry.handle);
        }
    }

    fn add_body(
        &mut self,
        entity: Entity,
        settings: RigidBody,
        kind: BodyKind,
        character: bool,
        placement: Placement,
    ) {
        let mut body = RigidBodyBuilder::new(body_type(kind))
            .pose(pose(placement.pose))
            .build();
        apply_body_settings(&mut body, &settings, kind);
        let handle = self.world.insert_body(body);
        self.reweigh.push(entity);
        self.bodies.insert(
            entity,
            BodyEntry {
                handle,
                settings,
                kind,
                character,
                previous: placement.pose,
                current: placement.pose,
                written: placement.pose,
                local: placement.local,
                parent: placement.parent,
                velocity: None,
                force: Vec3::ZERO,
                torque: Vec3::ZERO,
                additional_mass: 0.0,
                driven: false,
                seen: self.stamp,
            },
        );
    }

    fn sync_colliders(&mut self, ecs: &Ecs) {
        for (entity, collider, dimension) in &ecs.colliders {
            let body = ecs.body_above(entity);
            if body.map_or(*dimension, |(_, dimension)| dimension) != DIMENSION {
                continue;
            }
            // Without a body it is level geometry, which gets a fixed one.
            let body = body.map(|(body, _)| body).unwrap_or_else(|| {
                self.sync_body(entity, RigidBody::fixed(), false, ecs);
                entity
            });
            let Some(body_handle) = self.bodies.get(&body).map(|entry| entry.handle) else {
                continue;
            };
            let Some((pose, scale)) = ecs.collider_placement(entity, body, collider.offset) else {
                // Unusable for now; keep what is there.
                if let Some(entry) = self.colliders.get_mut(&entity) {
                    entry.seen = self.stamp;
                }
                continue;
            };
            self.sync_collider(
                entity,
                &collider,
                collider.is_changed(),
                (body, body_handle),
                pose,
                scale,
            );
        }
    }

    fn sync_collider(
        &mut self,
        entity: Entity,
        collider: &Collider,
        changed: bool,
        (body, body_handle): (Entity, RigidBodyHandle),
        local_pose: Pose3,
        scale: Vec3,
    ) {
        if let Some(entry) = self.colliders.get_mut(&entity) {
            if entry.body == body_handle {
                entry.seen = self.stamp;
                let reshape = changed || entry.scale != scale;
                if !reshape && entry.pose == local_pose {
                    return;
                }
                // An unusable shape is not worth retrying until it changes.
                if !reshape && entry.handle.is_none() {
                    return;
                }
                if let Some(handle) = entry.handle {
                    let shape = if reshape {
                        build_shape(&collider.shape, scale)
                    } else {
                        Some(self.world.colliders[handle].shared_shape().clone())
                    };
                    if let Some(shape) = shape {
                        let target = &mut self.world.colliders[handle];
                        if reshape {
                            target.set_shape(shape);
                            apply_collider_settings(target, collider);
                        }
                        target.set_position_wrt_parent(pose(local_pose));
                        entry.pose = local_pose;
                        entry.scale = scale;
                        self.owners.insert(handle, owner(entity, body, collider));
                        self.moved_colliders.push(handle);
                        self.reweigh.push(body);
                        return;
                    }
                }
            }
            self.remove_collider(entity);
        }

        let handle = build_shape(&collider.shape, scale).map(|shape| {
            let mut new = ColliderBuilder::new(shape)
                .position(pose(local_pose))
                .build();
            apply_collider_settings(&mut new, collider);
            self.world.insert_collider(new, Some(body_handle))
        });
        match handle {
            Some(handle) => {
                self.owners.insert(handle, owner(entity, body, collider));
                self.moved_colliders.push(handle);
                self.reweigh.push(body);
            }
            None => log::warn!("collider on {entity} has an unusable shape and is ignored"),
        }
        self.colliders.insert(
            entity,
            ColliderEntry {
                handle,
                body: body_handle,
                pose: local_pose,
                scale,
                seen: self.stamp,
            },
        );
    }

    fn remove_collider(&mut self, entity: Entity) {
        let Some(handle) = self
            .colliders
            .remove(&entity)
            .and_then(|entry| entry.handle)
        else {
            return;
        };
        self.world.remove_collider(handle);
        self.removed.push(handle);
        if let Some(owner) = self.owners.get(&handle) {
            self.reweigh.push(owner.body);
        }
    }

    /// Removes whatever was not found in the ECS this step. Looking at what is
    /// there, instead of at removal notices, cannot miss any.
    fn remove_stale(&mut self) {
        let stamp = self.stamp;
        let stale: Vec<Entity> = self
            .colliders
            .iter()
            .filter(|(_, entry)| entry.seen != stamp)
            .map(|(entity, _)| *entity)
            .collect();
        for entity in stale {
            self.remove_collider(entity);
        }
        let world = &mut self.world;
        self.bodies.retain(|_, entry| {
            let keep = entry.seen == stamp;
            if !keep {
                world.remove_body(entry.handle);
            }
            keep
        });
    }

    fn sync_joints(&mut self, ecs: &Ecs) {
        for (entity, joint) in &ecs.joints {
            let (Some(a), Some(b)) = (self.bodies.get(&joint.a), self.bodies.get(&joint.b)) else {
                continue;
            };
            let bodies = (a.handle, b.handle);
            if bodies.0 == bodies.1 {
                continue;
            }
            let joints = &mut self.world.impulse_joints;
            if let Some(entry) = self.joints.get_mut(&entity) {
                if entry.bodies == bodies && joints.contains(entry.handle) {
                    entry.seen = self.stamp;
                    if joint.is_changed() {
                        if let Some(target) = joints.get_mut(entry.handle, true) {
                            target.data = build_joint(&joint, entry.rest);
                        }
                    }
                    continue;
                }
                joints.remove(entry.handle, true);
            }
            let rotation = |handle: RigidBodyHandle| *self.world.bodies[handle].rotation();
            let rest = rotation(bodies.1).inverse() * rotation(bodies.0);
            let data = build_joint(&joint, rest);
            let handle = self.world.insert_impulse_joint(bodies.0, bodies.1, data);
            self.joints.insert(
                entity,
                JointEntry {
                    handle,
                    bodies,
                    rest,
                    seen: self.stamp,
                },
            );
        }
        let (stamp, joints) = (self.stamp, &mut self.world.impulse_joints);
        self.joints.retain(|_, entry| {
            let keep = entry.seen == stamp;
            if !keep {
                joints.remove(entry.handle, true);
            }
            keep
        });
    }

    /// Rapier would do this during the step, but impulses need it before.
    fn update_masses(&mut self) {
        for entity in self.reweigh.drain(..) {
            let Some(entry) = self.bodies.get_mut(&entity) else {
                continue;
            };
            let colliders = &self.world.colliders;
            let body = &mut self.world.bodies[entry.handle];
            let mass: f32 = body
                .colliders()
                .iter()
                .filter_map(|handle| colliders.get(*handle))
                .map(|collider| collider.mass())
                .sum();
            // Gravity and forces have no effect on a body without mass.
            let mut additional = entry.settings.additional_mass.max(0.0);
            if mass + additional <= 0.0 {
                additional = 1.0;
            }
            if additional != entry.additional_mass {
                entry.additional_mass = additional;
                body.set_additional_mass(additional, true);
            }
            body.recompute_mass_properties_from_colliders(colliders);
        }
    }

    /// Rapier updates its query tree at the end of a step. Characters move
    /// before that and must already see new and teleported colliders.
    fn refresh_query_tree(&mut self) {
        let world = &mut self.world;
        world
            .bodies
            .propagate_modified_body_positions_to_colliders(&mut world.colliders);
        for handle in self.moved_bodies.drain(..) {
            if let Some(body) = world.bodies.get(handle) {
                self.moved_colliders.extend_from_slice(body.colliders());
            }
        }
        for handle in self.moved_colliders.drain(..) {
            let Some(collider) = world.colliders.get(handle) else {
                continue;
            };
            let aabb =
                collider.compute_broad_phase_aabb(&world.integration_parameters, &world.bodies);
            if aabb.mins.is_finite() && aabb.maxs.is_finite() {
                world
                    .broad_phase
                    .set_aabb(&world.integration_parameters, handle, aabb);
            }
        }
    }

    /// Hands velocities and forces set by the game to Rapier.
    fn sync_motion(&mut self, ecs: &mut Ecs, dt: f32) {
        for (&entity, entry) in &mut self.bodies {
            if entry.kind == BodyKind::Fixed || entry.character {
                continue;
            }
            let velocity = ecs.velocities.get(entity).copied().unwrap_or_default();
            if entry.kind == BodyKind::Kinematic {
                let still = velocity == Velocity::default();
                if !entry.driven && !still && velocity.is_finite() {
                    let turn = Quat::from_scaled_axis(velocity.angular * dt);
                    let target = Pose3::from_parts(
                        entry.current.translation + velocity.linear * dt,
                        (turn * entry.current.rotation).normalize(),
                    );
                    self.world.bodies[entry.handle].set_next_kinematic_position(pose(target));
                }
                continue;
            }

            if entry.velocity != Some(velocity) && velocity.is_finite() {
                entry.velocity = Some(velocity);
                let body = &mut self.world.bodies[entry.handle];
                body.set_linvel(vector(velocity.linear), true);
                body.set_angvel(angular(velocity.angular), true);
            }

            let mut forces = ecs.forces.get(entity).copied().unwrap_or_default();
            if (forces.force, forces.torque) != (entry.force, entry.torque)
                && forces.force.is_finite()
                && forces.torque.is_finite()
            {
                (entry.force, entry.torque) = (forces.force, forces.torque);
                let body = &mut self.world.bodies[entry.handle];
                body.reset_forces(true);
                body.reset_torques(true);
                body.add_force(vector(forces.force), true);
                body.add_torque(angular(forces.torque), true);
            }
            if forces.impulse != Vec3::ZERO || forces.torque_impulse != Vec3::ZERO {
                if forces.impulse.is_finite() && forces.torque_impulse.is_finite() {
                    let body = &mut self.world.bodies[entry.handle];
                    body.apply_impulse(vector(forces.impulse), true);
                    body.apply_torque_impulse(angular(forces.torque_impulse), true);
                }
                forces.impulse = Vec3::ZERO;
                forces.torque_impulse = Vec3::ZERO;
                if let Ok(mut target) = ecs.forces.get_mut(entity) {
                    *target = forces;
                }
            }
        }
    }

    fn move_characters(&mut self, ecs: &mut Ecs, gravity: Vec3, dt: f32) {
        for (entity, settings, mut state) in &mut ecs.characters {
            let Some(entry) = self.bodies.get_mut(&entity) else {
                continue;
            };
            let Ok(mut velocity) = ecs.velocities.get_mut(entity) else {
                continue;
            };
            let world = &mut self.world;
            let body = &world.bodies[entry.handle];
            let Some(collider) = body
                .colliders()
                .iter()
                .filter_map(|handle| world.colliders.get(*handle))
                .find(|collider| !collider.is_sensor())
            else {
                continue;
            };
            let shape = collider.shared_shape().clone();
            let start = *collider.position();
            let filter = QueryFilter::new()
                .exclude_rigid_body(entry.handle)
                .exclude_sensors()
                .groups(collider.collision_groups());

            let up = settings.up.normalize_or(Vec3::Y);
            let skin = settings.skin.max(0.001);
            let controller = KinematicCharacterController {
                up: vector(up),
                offset: CharacterLength::Absolute(skin),
                autostep: (settings.step_height > 0.0).then_some(CharacterAutostep {
                    max_height: CharacterLength::Absolute(settings.step_height),
                    min_width: CharacterLength::Absolute(settings.step_width),
                    include_dynamic_bodies: false,
                }),
                max_slope_climb_angle: settings.max_slope,
                min_slope_slide_angle: settings.max_slope,
                snap_to_ground: (settings.snap_distance > 0.0)
                    .then_some(CharacterLength::Absolute(settings.snap_distance)),
                ..Default::default()
            };

            let mut wanted = if velocity.linear.is_finite() {
                velocity.linear
            } else {
                Vec3::ZERO
            };
            wanted += gravity * entry.settings.gravity_scale * dt;
            let rising = wanted.dot(up) > 0.0;

            let mut hits = Vec::new();
            let queries = world.query_pipeline_with_filter(filter);
            // Not moving at all is how Rapier is asked to fix overlaps.
            let settle = KinematicCharacterController {
                snap_to_ground: None,
                ..controller
            };
            let freed = settle
                .move_shape(dt, &queries, &*shape, &start, Vector::ZERO, |_| {})
                .translation;
            let from = Pose::from_translation(freed) * start;

            let footing = |place: &Pose| {
                let reach = skin + GROUND_REACH;
                find_ground(
                    &queries,
                    &*shape,
                    place,
                    vector(up),
                    reach,
                    settings.max_slope,
                )
            };
            let carry = footing(&from).map(|(handle, _)| {
                world.colliders[handle]
                    .parent()
                    .and_then(|body| world.bodies.get(body))
                    .filter(|body| body.is_kinematic())
                    .map_or(Vector::ZERO, |body| {
                        body.velocity_at_point(from.translation) * dt
                    })
            });
            let walked = walk(
                &controller,
                dt,
                &queries,
                &*shape,
                &from,
                vector(wanted * dt),
                carry,
                &mut hits,
            );
            let end = Pose::from_translation(walked) * from;
            // Rapier also calls steep slopes ground, so look for footing here.
            let ground = if rising { None } else { footing(&end) };

            if settings.push_mass > 0.0 && !hits.is_empty() {
                controller.solve_character_collision_impulses(
                    dt,
                    &mut world.broad_phase.as_query_pipeline_mut(
                        world.narrow_phase.query_dispatcher(),
                        &mut world.bodies,
                        &mut world.colliders,
                        filter,
                    ),
                    &*shape,
                    settings.push_mass,
                    &hits,
                );
            }

            let translation = vector3(freed + walked);
            let mut target = entry.current;
            target.translation += translation;
            world.bodies[entry.handle].set_next_kinematic_position(pose(target));

            let actual = translation / dt;
            // Rounding the edge of a step has no footing for a moment.
            let climbing = state.grounded && !rising && actual.dot(up) > 0.01;
            let grounded = ground.is_some() || climbing;
            // Lose the speed that went into a floor, ceiling or steep slope,
            // but never gain any from being lifted over a step.
            let vertical = match (grounded, rising) {
                (true, _) => 0.0,
                (_, true) => wanted.dot(up).min(actual.dot(up)).max(0.0),
                (_, false) => {
                    let (before, after) = (velocity.linear.dot(up), wanted.dot(up));
                    let passed = (actual.dot(up) / after.min(-1.0e-6)).clamp(0.0, 1.0);
                    if passed < 0.25 {
                        after * passed
                    } else {
                        // Sliding: only as much of gravity as the slope lets through.
                        before + (after - before) * passed
                    }
                }
            };
            let result = wanted - up * wanted.dot(up) + up * vertical;
            if velocity.linear != result {
                velocity.linear = result;
            }
            state.velocity = actual;
            state.grounded = grounded;
            if let Some((handle, normal)) = ground {
                state.ground = self.owners.get(&handle).map(|owner| owner.entity);
                state.ground_normal = vector3(normal);
            } else if !grounded {
                state.ground = None;
                state.ground_normal = Vec3::ZERO;
            }
        }
    }

    fn contact(&self, event: CollisionEvent) -> Option<Contact> {
        let a = self.owners.get(&event.collider1())?;
        let b = self.owners.get(&event.collider2())?;
        Some(if event.sensor() {
            let (sensor, other) = if a.sensor {
                (a.entity, b.entity)
            } else {
                (b.entity, a.entity)
            };
            if event.started() {
                Contact::TriggerStarted(TriggerStarted { sensor, other })
            } else {
                Contact::TriggerStopped(TriggerStopped { sensor, other })
            }
        } else {
            let (a, b) = (a.entity, b.entity);
            if event.started() {
                Contact::CollisionStarted(CollisionStarted { a, b })
            } else {
                Contact::CollisionStopped(CollisionStopped { a, b })
            }
        })
    }

    fn read_back(&mut self, ecs: &mut Ecs) {
        for (&entity, entry) in &mut self.bodies {
            if entry.kind == BodyKind::Fixed {
                continue;
            }
            let body = &self.world.bodies[entry.handle];
            entry.current = pose3(body.position());
            if entry.kind != BodyKind::Dynamic {
                continue;
            }
            let velocity = Velocity {
                linear: vector3(body.linvel()),
                angular: angular3(body.angvel()),
            };
            if entry.velocity != Some(velocity) {
                if let Ok(mut target) = ecs.velocities.get_mut(entity) {
                    *target = velocity;
                    entry.velocity = Some(velocity);
                }
            }
        }
    }

    /// Writes poses between the last two steps to `Transform`. Leaves alone
    /// what the game has changed since the last write.
    pub fn write_transforms(&mut self, ecs: &mut Ecs, alpha: f32) {
        // Find all changes first: writing a parent also moves its children.
        let mut writes = std::mem::take(&mut self.writes);
        for (&entity, entry) in &self.bodies {
            let (parent, depth) = ecs.parent_matrix(entity);
            if depth == 0 && entry.kind == BodyKind::Fixed {
                continue;
            }
            let Ok(local) = ecs.transforms.get(entity) else {
                continue;
            };
            let (moved, turned) = entry.edits(local, parent);
            if !(moved && turned) {
                writes.push(PendingWrite {
                    depth,
                    entity,
                    translation: !moved,
                    rotation: !turned,
                });
            }
        }
        writes.sort_unstable_by_key(|write| write.depth);

        for write in writes.drain(..) {
            let Some(entry) = self.bodies.get_mut(&write.entity) else {
                continue;
            };
            let shown = if entry.settings.interpolate && entry.previous != entry.current {
                Pose3::from_parts(
                    entry
                        .previous
                        .translation
                        .lerp(entry.current.translation, alpha),
                    entry.previous.rotation.slerp(entry.current.rotation, alpha),
                )
            } else {
                entry.current
            };
            let parent = if write.depth > 0 {
                ecs.parent_matrix(write.entity).0
            } else {
                None
            };
            if shown == entry.written && parent == entry.parent {
                continue;
            }
            let Ok(mut transform) = ecs.transforms.get_mut(write.entity) else {
                continue;
            };
            let (mut translation, mut rotation) = (shown.translation, shown.rotation);
            if let Some(parent) = parent {
                if DIMENSION == Dimension::D2 {
                    translation.z = parent.transform_point3(transform.translation).z;
                }
                translation = parent.inverse().transform_point3(translation);
                rotation = parent.to_scale_rotation_translation().1.inverse() * rotation;
                if !translation.is_finite() || !rotation.is_finite() {
                    continue;
                }
            }
            if DIMENSION == Dimension::D2 {
                translation.z = transform.translation.z;
            }
            if write.translation {
                transform.translation = translation;
                entry.local.translation = translation;
            }
            if write.rotation {
                transform.rotation = rotation;
                entry.local.rotation = rotation;
            }
            entry.parent = parent;
            entry.written = shown;
        }
        self.writes = writes;
    }
}

// Queries.
impl Simulation {
    fn accepts(&self, handle: ColliderHandle, filter: &PhysicsFilter) -> bool {
        self.owners.get(&handle).is_some_and(|owner| {
            owner.memberships & filter.mask != 0
                && (filter.sensors || !owner.sensor)
                && filter.exclude != Some(owner.entity)
                && filter.exclude != Some(owner.body)
        })
    }

    pub fn raycast(
        &self,
        origin: Vec3,
        direction: Vec3,
        max_distance: f32,
        filter: &PhysicsFilter,
    ) -> Option<PhysicsHit> {
        let ray = ray(origin, direction)?;
        let accepts = |handle, _: &RapierCollider| self.accepts(handle, filter);
        let (handle, hit) = self.world.cast_ray_and_get_normal(
            &ray,
            max_distance.min(MAX_DISTANCE),
            true,
            QueryFilter::new().predicate(&accepts),
        )?;
        Some(PhysicsHit {
            entity: self.owners.get(&handle)?.entity,
            point: vector3(ray.point_at(hit.time_of_impact)),
            normal: vector3(hit.normal),
            distance: hit.time_of_impact,
        })
    }

    pub fn raycast_all(
        &self,
        origin: Vec3,
        direction: Vec3,
        max_distance: f32,
        filter: &PhysicsFilter,
    ) -> Vec<PhysicsHit> {
        let Some(ray) = ray(origin, direction) else {
            return Vec::new();
        };
        let accepts = |handle, _: &RapierCollider| self.accepts(handle, filter);
        let mut hits: Vec<PhysicsHit> = self
            .world
            .intersect_ray(
                ray,
                max_distance.min(MAX_DISTANCE),
                true,
                QueryFilter::new().predicate(&accepts),
            )
            .filter_map(|(handle, _, hit)| {
                Some(PhysicsHit {
                    entity: self.owners.get(&handle)?.entity,
                    point: vector3(ray.point_at(hit.time_of_impact)),
                    normal: vector3(hit.normal),
                    distance: hit.time_of_impact,
                })
            })
            .collect();
        hits.sort_by(|a, b| a.distance.total_cmp(&b.distance));
        hits
    }

    pub fn shape_cast(
        &self,
        shape: &ColliderShape,
        position: Vec3,
        rotation: Quat,
        direction: Vec3,
        max_distance: f32,
        filter: &PhysicsFilter,
    ) -> Option<PhysicsHit> {
        let shape = build_shape(shape, Vec3::ONE)?;
        let ray = ray(position, direction)?;
        let accepts = |handle, _: &RapierCollider| self.accepts(handle, filter);
        let (handle, hit) = self.world.cast_shape(
            &pose(Pose3::from_parts(position, rotation)),
            ray.dir,
            &*shape,
            ShapeCastOptions::with_max_time_of_impact(max_distance.min(MAX_DISTANCE)),
            QueryFilter::new().predicate(&accepts),
        )?;
        Some(PhysicsHit {
            entity: self.owners.get(&handle)?.entity,
            point: vector3(hit.witness1),
            normal: vector3(hit.normal1),
            distance: hit.time_of_impact,
        })
    }

    pub fn overlap(
        &self,
        shape: &ColliderShape,
        position: Vec3,
        rotation: Quat,
        filter: &PhysicsFilter,
    ) -> Vec<Entity> {
        let Some(shape) = build_shape(shape, Vec3::ONE) else {
            return Vec::new();
        };
        let accepts = |handle, _: &RapierCollider| self.accepts(handle, filter);
        self.world
            .intersect_shape(
                pose(Pose3::from_parts(position, rotation)),
                &*shape,
                QueryFilter::new().predicate(&accepts),
            )
            .filter_map(|(handle, _)| Some(self.owners.get(&handle)?.entity))
            .collect()
    }

    pub fn overlap_point(&self, point: Vec3, filter: &PhysicsFilter) -> Vec<Entity> {
        let accepts = |handle, _: &RapierCollider| self.accepts(handle, filter);
        self.world
            .intersect_point(vector(point), QueryFilter::new().predicate(&accepts))
            .filter_map(|(handle, _)| Some(self.owners.get(&handle)?.entity))
            .collect()
    }

    pub fn body_of(&self, collider: Entity) -> Option<Entity> {
        let handle = self.colliders.get(&collider)?.handle?;
        Some(self.owners.get(&handle)?.body)
    }

    pub fn mass(&self, body: Entity) -> Option<f32> {
        let handle = self.bodies.get(&body)?.handle;
        Some(self.world.bodies.get(handle)?.mass())
    }

    pub fn body_count(&self) -> usize {
        self.world.bodies.len()
    }
}

fn ray(origin: Vec3, direction: Vec3) -> Option<Ray> {
    let direction = vector(direction).try_normalize()?;
    let origin = vector(origin);
    origin.is_finite().then(|| Ray::new(origin, direction))
}

fn owner(entity: Entity, body: Entity, collider: &Collider) -> Owner {
    Owner {
        entity,
        body,
        sensor: collider.sensor,
        memberships: collider.layers.memberships,
    }
}

fn body_type(kind: BodyKind) -> RigidBodyType {
    match kind {
        BodyKind::Dynamic => RigidBodyType::Dynamic,
        BodyKind::Fixed => RigidBodyType::Fixed,
        BodyKind::Kinematic => RigidBodyType::KinematicPositionBased,
    }
}

fn apply_body_settings(body: &mut RapierBody, settings: &RigidBody, kind: BodyKind) {
    body.set_body_type(body_type(kind), true);
    body.set_gravity_scale(settings.gravity_scale, true);
    body.set_linear_damping(settings.linear_damping);
    body.set_angular_damping(settings.angular_damping);
    body.enable_ccd(settings.ccd);
    let bits = settings.lock_translation.bitmask() | settings.lock_rotation.bitmask() << 3;
    let locked = LockedAxes::from_bits_truncate(bits as u8) & VALID_AXES;
    body.set_locked_axes(locked, true);
    *body.activation_mut() = if settings.can_sleep {
        RigidBodyActivation::active()
    } else {
        RigidBodyActivation::cannot_sleep()
    };
}

fn apply_collider_settings(target: &mut RapierCollider, collider: &Collider) {
    target.set_friction(collider.friction);
    target.set_restitution(collider.restitution);
    target.set_density(if collider.sensor {
        0.0
    } else {
        collider.density.max(0.0)
    });
    target.set_sensor(collider.sensor);
    target.set_collision_groups(InteractionGroups::new(
        Group::from(collider.layers.memberships),
        Group::from(collider.layers.mask),
        InteractionTestMode::And,
    ));
    target.set_active_events(ActiveEvents::COLLISION_EVENTS);
    // Level triggers have to notice characters and moving platforms.
    target.set_active_collision_types(if collider.sensor {
        ActiveCollisionTypes::all() & !ActiveCollisionTypes::FIXED_FIXED
    } else {
        ActiveCollisionTypes::default()
    });
}

fn build_shape(shape: &ColliderShape, scale: Vec3) -> Option<SharedShape> {
    let size = scale.abs();
    let points = |points: &[Vec3]| -> Option<Vec<Vector>> {
        points
            .iter()
            .map(|point| point.is_finite().then(|| vector(*point * scale)))
            .collect()
    };
    let positive = |value: f32| value.is_finite() && value > 0.0;
    match shape {
        ColliderShape::Box { size: full } => {
            let half = *full * size * 0.5;
            let usable = positive(half.x) && positive(half.y);
            let flat = DIMENSION == Dimension::D2 || positive(half.z);
            (usable && flat).then(|| cuboid(half))
        }
        ColliderShape::Sphere { radius } => {
            let radius = radius * widest(size, true);
            positive(radius).then(|| SharedShape::ball(radius))
        }
        ColliderShape::Capsule { radius, height } => {
            let radius = radius * widest(size, false);
            let half = (height * size.y * 0.5 - radius).max(0.0);
            (positive(radius) && half.is_finite()).then(|| SharedShape::capsule_y(half, radius))
        }
        ColliderShape::Convex { points: hull } => {
            let hull = points(hull)?;
            let needed = if DIMENSION == Dimension::D2 { 3 } else { 4 };
            (hull.len() >= needed)
                .then(|| SharedShape::convex_hull(&hull))
                .flatten()
        }
        ColliderShape::Mesh { vertices, indices } => {
            let in_range = |index: &u32| (*index as usize) < vertices.len();
            let usable = !indices.is_empty() && indices.iter().flatten().all(in_range);
            let vertices = points(vertices)?;
            usable.then(|| mesh(vertices, indices.clone())).flatten()
        }
    }
}

/// The largest scale across the axes that round shapes extend along.
fn widest(scale: Vec3, include_y: bool) -> f32 {
    let mut widest = scale.x;
    if include_y {
        widest = widest.max(scale.y);
    }
    if DIMENSION == Dimension::D3 {
        widest = widest.max(scale.z);
    }
    widest
}

/// `rest` is the rotation of `a` seen from `b` that counts as zero.
fn build_joint(joint: &Joint, rest: Rotation) -> GenericJoint {
    let (locked, turn) = match joint.kind {
        JointKind::Fixed => (JointAxesMask::LOCKED_FIXED_AXES, Rotation::default()),
        JointKind::Revolute { axis, .. } => (
            JointAxesMask::LOCKED_REVOLUTE_AXES,
            joint_rotation(axis, true),
        ),
        JointKind::Prismatic { axis, .. } => (
            JointAxesMask::LOCKED_PRISMATIC_AXES,
            joint_rotation(axis, false),
        ),
        JointKind::Spherical => (JointAxesMask::LIN_AXES, Rotation::default()),
        JointKind::Spring { .. } => (JointAxesMask::empty(), Rotation::default()),
    };
    let builder = GenericJointBuilder::new(locked)
        .contacts_enabled(joint.contacts)
        .local_frame1(Pose::from_parts(vector(joint.anchor_a), turn))
        .local_frame2(Pose::from_parts(vector(joint.anchor_b), rest * turn));
    match joint.kind {
        JointKind::Revolute { limits, motor, .. } => drive(builder, JointAxis::AngX, limits, motor),
        JointKind::Prismatic { limits, motor, .. } => {
            drive(builder, JointAxis::LinX, limits, motor)
        }
        JointKind::Spring {
            rest_length,
            stiffness,
            damping,
        } => builder
            .coupled_axes(JointAxesMask::LIN_AXES)
            .motor_position(JointAxis::LinX, rest_length, stiffness, damping)
            .motor_model(JointAxis::LinX, MotorModel::ForceBased),
        _ => builder,
    }
    .build()
}

fn drive(
    mut builder: GenericJointBuilder,
    axis: JointAxis,
    limits: Option<[f32; 2]>,
    motor: Option<JointMotor>,
) -> GenericJointBuilder {
    if let Some(limits) = limits {
        builder = builder.limits(axis, limits);
    }
    if let Some(motor) = motor {
        builder = builder
            .set_motor(
                axis,
                motor.target_position,
                motor.target_velocity,
                motor.stiffness,
                motor.damping,
            )
            .motor_max_force(axis, motor.max_force);
    }
    builder
}

/// The flattest surface under a character that it can stand on.
fn find_ground(
    queries: &QueryPipeline,
    shape: &dyn Shape,
    position: &Pose,
    up: Vector,
    reach: f32,
    max_slope: f32,
) -> Option<(ColliderHandle, Vector)> {
    let aabb = shape.compute_aabb(position);
    let margin = Vector::splat(reach);
    let aabb = super::rapier::prelude::Aabb::new(aabb.mins - margin, aabb.maxs + margin);
    // Slightly generous, so that slopes of exactly `max_slope` count.
    let min_up = (max_slope + 0.01).cos();
    let mut best: Option<(ColliderHandle, Vector)> = None;
    let mut manifolds: Vec<ContactManifold> = Vec::new();
    for (handle, collider) in queries.intersect_aabb_conservative(aabb) {
        manifolds.clear();
        let relative = position.inv_mul(collider.position());
        let _ = DefaultQueryDispatcher.contact_manifolds(
            &relative,
            shape,
            collider.shape(),
            reach,
            &mut manifolds,
            &mut None,
        );
        for manifold in &manifolds {
            let normal = -(position.rotation * manifold.local_n1);
            let touching = manifold.points.iter().any(|point| point.dist <= reach);
            let flatness = normal.dot(up);
            if touching
                && flatness >= min_up
                && best.is_none_or(|(_, normal)| flatness > normal.dot(up))
            {
                best = Some((handle, normal));
            }
        }
    }
    best
}
