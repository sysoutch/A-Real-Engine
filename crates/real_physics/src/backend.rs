//! One simulation. Compiled twice: `super` is `dim2` or `dim3`, which provide
//! the matching Rapier crate and the conversions that differ.

use std::collections::HashMap;
use std::sync::Mutex;

use bevy_ecs::change_detection::DetectChanges;
use bevy_ecs::entity::{Entity, EntityHashMap, EntityHashSet};
use bevy_ecs::hierarchy::ChildOf;
use real_engine::glam::{Mat4, Quat, Vec3};
use real_engine::transform::Transform;

use super::rapier::control::{CharacterAutostep, CharacterLength, KinematicCharacterController};
use super::rapier::math::{Pose, Pose3, Rotation, Vector};
use super::rapier::parry::bounding_volume::BoundingVolume;
use super::rapier::parry::query::{
    DefaultQueryDispatcher, PersistentQueryDispatcher, ShapeCastOptions,
};
use super::rapier::prelude::{
    ActiveCollisionTypes, ActiveEvents, ActiveHooks, Collider as RapierCollider, ColliderBuilder,
    ColliderHandle, ColliderSet, CollisionEvent, ContactManifold, ContactModificationContext,
    ContactPair, EventHandler, GenericJoint, GenericJointBuilder, Group, ImpulseJointHandle,
    InteractionGroups, InteractionTestMode, JointAxesMask, JointAxis, LockedAxes, MotorModel,
    PhysicsHooks, PhysicsWorld, QueryFilter, QueryFilterFlags, QueryPipeline, Ray,
    RigidBody as RapierBody, RigidBodyActivation, RigidBodyBuilder, RigidBodyHandle, RigidBodySet,
    RigidBodyType, Shape, SharedShape, SoftBodySet, SoftBodyTearEvent,
};
use super::{
    angular, angular3, cast, cells, contact, cuboid, inertia, joint_rotation, mesh, pose, pose3,
    smooth, turn_about, vector, vector3, walk, Grids, DIMENSION, VALID_AXES,
};
use crate::components::{BodyKind, Collider, ColliderShape, Dimension, RigidBody, Velocity};
use crate::events::{CollisionStarted, CollisionStopped, Contact, TriggerStarted, TriggerStopped};
use crate::grid::Grid;
use crate::joint::{Joint, JointKind, JointMotor};
use crate::query::{BodyMass, PhysicsFilter, PhysicsHit};
use crate::systems::{Ecs, Placement};

/// Rapier needs finite distances.
const MAX_DISTANCE: f32 = 1.0e6;
/// How far beyond its skin a character still counts as standing on something.
const GROUND_REACH: f32 = 0.03;
/// Things that change their speed by more than this in one step, in meters and
/// radians per second, were put somewhere else and did not move there.
const LEAP_SPEED: f32 = 30.0;
const LEAP_TURN: f32 = 60.0;
/// More than the margin in the query tree of Rapier, which is 0.04.
const TREE_MARGIN: f32 = 0.05;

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
    /// A fixed body that the game moves. It is kinematic from then on.
    moves: bool,
    /// How far the game moved and turned it in the last step.
    pace: (Vec3, Vec3),
    /// The game moves it once per frame, and not in fixed steps.
    by_frame: bool,
    goal: Option<Goal>,
    /// Its place for the game while `Transform` holds the one that is drawn.
    hidden: Option<(Vec3, Quat)>,
    /// `Transform` has to be written although the pose is the same.
    stale: bool,
    above: Option<Entity>,
    /// What a character stands on.
    ground: Option<ColliderHandle>,
    /// The speed a character in the air has from what it stood on.
    drift: Vec3,
    /// The step this entry was last found in the ECS.
    seen: u64,
}

/// Where the game wants a body that it moves once per frame.
#[derive(Clone, Copy)]
struct Goal {
    place: Pose3,
    /// How many seconds of movement are left until there. Spreading them over the
    /// steps keeps the speed even, however many frames there are.
    behind: f32,
}

impl BodyEntry {
    /// Moved by physics and not by the game.
    fn simulated(&self) -> bool {
        self.kind == BodyKind::Dynamic || self.character
    }

    fn start_moving(&mut self, body: &mut RapierBody) {
        self.moves = true;
        self.kind = BodyKind::Kinematic;
        body.set_body_type(body_type(self.kind), true);
    }

    /// `from` with the parts that the game changed.
    fn edited(&self, from: Pose3, placement: &Placement, edits: (bool, bool)) -> Pose3 {
        let mut place = from;
        if edits.0 {
            place.translation = placement.pose.translation;
        }
        if edits.1 {
            place.rotation = placement.pose.rotation;
        }
        place
    }

    /// Whether nothing changed but that its parent moved a bit. What physics
    /// moves does not go along then: the ground takes it along already.
    fn only_dragged(
        &self,
        placement: &Placement,
        above: Option<Entity>,
        target: &Pose3,
        dt: f32,
    ) -> bool {
        self.simulated()
            && above.is_some()
            && above == self.above
            && placement.local.translation == self.local.translation
            && placement.local.rotation == self.local.rotation
            && !is_leap(motion(&self.current, target), Default::default(), dt)
    }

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
    /// Colliders that are made of places of a grid.
    grids: Grids,
    /// Colliders to forget once the step has reported their last events.
    removed: Vec<ColliderHandle>,
    /// Those that were taken away since the last step, which queries leave out.
    gone: EntityHashSet,
    /// Colliders and bodies whose place in the query tree is out of date.
    moved_colliders: Vec<ColliderHandle>,
    moved_bodies: Vec<RigidBodyHandle>,
    /// Bodies whose mass may have changed.
    reweigh: Vec<Entity>,
    /// Forces and torques for the next step only.
    pushes: Vec<(Entity, Vec3, Vec3)>,
    writes: Vec<PendingWrite>,
    riders: Vec<Rider>,
    stamp: u64,
}

struct PendingWrite {
    depth: u32,
    entity: Entity,
    translation: bool,
    rotation: bool,
}

impl PendingWrite {
    fn both(depth: u32, entity: Entity) -> Self {
        Self {
            depth,
            entity,
            translation: true,
            rotation: true,
        }
    }
}

/// A character on something that physics moves.
struct Rider {
    entity: Entity,
    ground: RigidBodyHandle,
    /// Where the ground was before the step.
    now: Pose,
    feet: Vector,
    /// How far the character was taken along in advance.
    carry: Vector,
    skin: f32,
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
        self.sync_bodies(ecs, dt);
        self.sync_colliders(ecs, dt);
        self.remove_stale();
        self.gone.clear();
        if self.bodies.is_empty() && self.removed.is_empty() {
            return;
        }
        self.sync_joints(ecs);
        self.update_masses();
        self.refresh_query_tree();
        self.sync_motion(ecs, dt);
        self.watch_turns();
        self.move_characters(ecs, gravity, dt);

        let gravity = vector(gravity);
        if self.world.gravity != gravity {
            self.world.gravity = gravity;
            self.world.wake_up_all(true);
        }
        self.world.integration_parameters.dt = dt;
        for (entity, force, torque) in &self.pushes {
            if let Some(entry) = self.bodies.get(entity) {
                let body = &mut self.world.bodies[entry.handle];
                body.add_force(vector(*force), true);
                body.add_torque(angular(*torque), true);
            }
        }
        let collector = Collector::default();
        self.world
            .step_with_events(&Hooks { grids: &self.grids }, &collector);
        for (entity, ..) in self.pushes.drain(..) {
            if let Some(entry) = self.bodies.get(&entity) {
                let body = &mut self.world.bodies[entry.handle];
                body.reset_forces(false);
                body.reset_torques(false);
                body.add_force(vector(entry.force), false);
                body.add_torque(angular(entry.torque), false);
            }
        }

        for event in collector.0.into_inner().unwrap() {
            if let Some(contact) = self.contact(event) {
                send(contact);
            }
        }
        for handle in self.removed.drain(..) {
            self.owners.remove(&handle);
        }
        self.stay_on_circles(gravity);
        self.correct_riders();
        self.read_back(ecs);
        self.write_transforms(ecs, 1.0);
    }

    fn sync_bodies(&mut self, ecs: &Ecs, dt: f32) {
        for (entity, body, dimension) in &ecs.bodies {
            if *dimension == DIMENSION {
                self.sync_body(entity, *body, body.is_changed(), ecs, dt);
            }
        }
    }

    fn sync_body(
        &mut self,
        entity: Entity,
        settings: RigidBody,
        changed: bool,
        ecs: &Ecs,
        dt: f32,
    ) {
        let character = ecs.characters.contains(entity);
        let kind = if character {
            BodyKind::Kinematic
        } else {
            settings.kind
        };
        let placement = ecs.placement(entity);
        let above = ecs.parents.get(entity).ok().map(ChildOf::parent);

        let Some(entry) = self.bodies.get_mut(&entity) else {
            if let Some(placement) = placement {
                self.add_body(entity, settings, kind, character, placement, above);
            }
            return;
        };
        entry.seen = self.stamp;
        entry.previous = entry.current;
        entry.driven = false;
        let pace = std::mem::take(&mut entry.pace);

        let kind = if entry.moves && kind == BodyKind::Fixed {
            BodyKind::Kinematic
        } else {
            kind
        };
        if changed || entry.kind != kind || entry.settings != settings {
            apply_body_settings(&mut self.world.bodies[entry.handle], &settings, kind);
            if entry.kind != kind {
                entry.velocity = None;
                entry.by_frame = false;
                entry.goal = None;
            }
            entry.settings = settings;
            entry.kind = kind;
            self.reweigh.push(entity);
        }
        entry.character = character;

        // An unusable transform leaves the body where it was.
        let Some(placement) = placement else { return };
        let (moved, turned) = entry.edits(&placement.local, placement.parent);
        let teleport = ecs.teleports.contains(entity);
        let (target, steps) = if moved || turned {
            // The untouched half may hold an interpolated value, so take that from
            // the simulation.
            let target = entry.edited(entry.current, &placement, (moved, turned));
            if !teleport && entry.only_dragged(&placement, above, &target, dt) {
                entry.parent = placement.parent;
                entry.stale = true;
                return;
            }
            entry.local = placement.local;
            entry.parent = placement.parent;
            entry.written = target;
            entry.above = above;
            entry.goal = None;
            entry.by_frame = false;
            (target, 1.0)
        } else if let Some(goal) = entry.goal {
            (goal.place, (goal.behind / dt).max(1.0))
        } else {
            return;
        };

        // The same turn can be written in two ways, and Rapier takes the way from
        // one to the other for a full turn.
        let mut target = target;
        if target.rotation.dot(entry.current.rotation) < 0.0 {
            target.rotation = -target.rotation;
        }

        let body = &mut self.world.bodies[entry.handle];
        let (shift, turn) = motion(&entry.current, &target);
        let step = (shift / steps, turn / steps);
        let leaps = teleport || is_leap(step, pace, dt);
        if entry.simulated() || leaps {
            body.set_position(pose(target), true);
            entry.current = target;
            entry.goal = None;
            if shift != Vec3::ZERO {
                entry.previous.translation = target.translation;
            }
            if turn != Vec3::ZERO {
                entry.previous.rotation = target.rotation;
            }
            if leaps {
                entry.ground = None;
                entry.drift = Vec3::ZERO;
                entry.pace = if teleport { Default::default() } else { step };
            }
            self.moved_bodies.push(entry.handle);
            return;
        }
        if entry.kind == BodyKind::Fixed {
            entry.start_moving(body);
        }
        let next = match &mut entry.goal {
            Some(goal) if steps > 1.0 => {
                goal.behind -= dt;
                between(&entry.current, &target, 1.0 / steps)
            }
            _ => {
                entry.goal = None;
                target
            }
        };
        body.set_next_kinematic_position(pose(next));
        entry.driven = true;
        entry.pace = step;
    }

    fn add_body(
        &mut self,
        entity: Entity,
        settings: RigidBody,
        kind: BodyKind,
        character: bool,
        placement: Placement,
        above: Option<Entity>,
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
                moves: false,
                pace: Default::default(),
                by_frame: false,
                goal: None,
                hidden: None,
                stale: false,
                above,
                ground: None,
                drift: Vec3::ZERO,
                seen: self.stamp,
            },
        );
    }

    fn sync_colliders(&mut self, ecs: &Ecs, dt: f32) {
        for (entity, collider, dimension) in &ecs.colliders {
            let body = ecs.body_above(entity);
            if body.map_or(*dimension, |(_, dimension)| dimension) != DIMENSION {
                continue;
            }
            // Without a body it is level geometry, which gets a fixed one.
            let body = body.map(|(body, _)| body).unwrap_or_else(|| {
                self.sync_body(entity, RigidBody::fixed(), false, ecs, dt);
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
                        if reshape {
                            self.sync_grid(handle, &collider.shape, scale);
                        }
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
                self.sync_grid(handle, &collider.shape, scale);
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

    fn sync_grid(&mut self, handle: ColliderHandle, shape: &ColliderShape, scale: Vec3) {
        match grid(shape, scale) {
            Some(grid) => self.grids.insert(handle, grid),
            None => self.grids.remove(&handle),
        };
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
        self.grids.remove(&handle);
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
            update_tree(world, handle);
        }
    }

    /// Hands velocities and forces set by the game to Rapier.
    fn sync_motion(&mut self, ecs: &mut Ecs, dt: f32) {
        // Bodies that move by their velocity, with where they go.
        let mut pushed: Vec<(Entity, Pose3, Pose3)> = Vec::new();
        for (&entity, entry) in &mut self.bodies {
            if entry.kind == BodyKind::Fixed || entry.character {
                continue;
            }
            let velocity = ecs.velocities.get(entity).copied().unwrap_or_default();
            if entry.kind == BodyKind::Kinematic {
                let still = velocity == Velocity::default();
                let own = entry.settings.kind == BodyKind::Kinematic;
                if own && !entry.driven && !still && velocity.is_finite() {
                    let turn = Quat::from_scaled_axis(velocity.angular * dt);
                    let target = Pose3::from_parts(
                        entry.current.translation + velocity.linear * dt,
                        (turn * entry.current.rotation).normalize(),
                    );
                    self.world.bodies[entry.handle].set_next_kinematic_position(pose(target));
                    pushed.push((entity, entry.current, target));
                    entry.driven = true;
                    entry.stale |= entry.by_frame;
                    entry.by_frame = false;
                    entry.goal = None;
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
        if !pushed.is_empty() {
            self.take_along(ecs, &pushed);
        }
    }

    /// Bodies of their own below one that moves by its velocity go along.
    fn take_along(&mut self, ecs: &Ecs, pushed: &[(Entity, Pose3, Pose3)]) {
        for (&entity, entry) in &mut self.bodies {
            if entry.simulated() || entry.driven || entry.above.is_none() {
                continue;
            }
            let mut above = ecs.parents.iter_ancestors(entity);
            let Some((_, from, to)) =
                above.find_map(|above| pushed.iter().find(|(entity, ..)| *entity == above))
            else {
                continue;
            };
            let mut target = *to * (from.inverse() * entry.current);
            target.rotation = target.rotation.normalize();
            let body = &mut self.world.bodies[entry.handle];
            if entry.kind == BodyKind::Fixed {
                entry.start_moving(body);
            }
            body.set_next_kinematic_position(pose(target));
            entry.driven = true;
        }
    }

    /// Everything that the game moves is already where it will be after this
    /// step while characters move, so that they stand on it exactly.
    fn move_characters(&mut self, ecs: &mut Ecs, gravity: Vec3, dt: f32) {
        let mut order: Vec<(f32, Entity)> = Vec::new();
        for (entity, settings, _) in &ecs.characters {
            if let Some(entry) = self.bodies.get(&entity) {
                order.push((entry.current.translation.dot(settings.up), entity));
            }
        }
        if order.is_empty() {
            return;
        }
        // The lowest first, because others may stand on it.
        order.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));

        let mut ahead: Vec<RigidBodyHandle> = Vec::new();
        for entry in self.bodies.values() {
            if entry.kind == BodyKind::Kinematic && !entry.character {
                ahead.push(entry.handle);
            }
        }
        ahead.retain(|handle| look_ahead(&mut self.world, *handle));
        let several = order.len() > 1;
        for (_, entity) in order {
            let moved = self.move_character(ecs, entity, gravity, dt);
            if let (Some(handle), true) = (moved, several) {
                if look_ahead(&mut self.world, handle) {
                    ahead.push(handle);
                }
            }
        }
        for handle in ahead {
            let now = *self.world.bodies[handle].position();
            place_colliders(&mut self.world, handle, &now);
        }
    }

    fn move_character(
        &mut self,
        ecs: &mut Ecs,
        entity: Entity,
        gravity: Vec3,
        dt: f32,
    ) -> Option<RigidBodyHandle> {
        let (_, settings, mut state) = ecs.characters.get_mut(entity).ok()?;
        let entry = self.bodies.get_mut(&entity)?;
        let mut velocity = ecs.velocities.get_mut(entity).ok()?;
        let world = &mut self.world;
        let body = &world.bodies[entry.handle];
        let collider = body
            .colliders()
            .iter()
            .filter_map(|handle| world.colliders.get(*handle))
            .find(|collider| !collider.is_sensor())?;
        let shape = collider.shared_shape().clone();
        let start = *collider.position();
        let standing_on = entry.ground;
        let holds = |handle: ColliderHandle, other: &RapierCollider| {
            !is_one_way(other)
                || !settings.fall_through
                    && (standing_on == Some(handle)
                        || is_above(&*shape, &start, other, &world.bodies))
        };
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

        // Go along with what it stands on.
        let half = shape.compute_aabb(&start).half_extents();
        let feet = start.translation - vector(up) * half.dot(vector(up.abs()));
        let below = entry.ground.and_then(|ground| {
            let handle = world.colliders.get(ground)?.parent()?;
            world.bodies.contains(handle).then_some(handle)
        });
        let ride = below.and_then(|handle| {
            let body = &world.bodies[handle];
            let (now, next) = (*body.position(), coming(body, dt)?);
            Some((handle, now, next))
        });
        let queries = world.query_pipeline_with_filter(filter.predicate(&holds));
        let (mut carry, mut carried) = (Vector::ZERO, Vector::ZERO);
        let mut turn = Quat::IDENTITY;
        if let Some((handle, now, next)) = &ride {
            carry = shift_at(now, next, feet);
            turn = turn_about(next.rotation * now.rotation.inverse(), up);
            carried = shove(&queries, &self.grids, *handle, &*shape, &start, carry, skin);
        }
        let ground_velocity = vector3(carry) / dt;

        let from = Pose::from_translation(carried) * start;
        let flattest = settings.max_slope.cos();
        let freed = unstick(
            &queries,
            &self.grids,
            &*shape,
            &from,
            vector(up),
            flattest,
            skin,
        );
        let from = Pose::from_translation(freed) * from;

        let mut hits = Vec::new();
        let walked = walk(
            &controller,
            &queries,
            &self.grids,
            &*shape,
            &from,
            vector((wanted + entry.drift) * dt),
            below.is_some(),
            &mut hits,
        );
        let end = Pose::from_translation(walked) * from;
        // Rapier also calls steep slopes ground, so look for footing here.
        let ground = if rising {
            None
        } else {
            let reach = skin + GROUND_REACH;
            let slope = settings.max_slope;
            find_ground(&queries, &*shape, &end, vector(up), reach, slope)
        };

        // Rapier looks around once for every hit, which takes long in a crowd.
        let looks = hits
            .iter()
            .map(|hit| shape.compute_aabb(&hit.character_pos));
        let near = looks.reduce(|all, next| all.merged(&next));
        let pushes = near.is_some_and(|near| {
            let near = near.loosened(half.length() * 0.2 + skin);
            let mut near = queries.intersect_aabb_conservative(near);
            near.any(|(_, collider)| {
                let body = collider.parent().and_then(|body| world.bodies.get(body));
                body.is_some_and(|body| body.is_dynamic())
            })
        });
        if settings.push_mass > 0.0 && pushes {
            // Things on the same platform already move as fast as it does.
            for hit in &mut hits {
                hit.translation_remaining += carry;
            }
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

        let translation = vector3(carried + freed + walked);
        let mut target = entry.current;
        target.translation += translation;
        target.rotation = (turn * target.rotation).normalize();
        world.bodies[entry.handle].set_next_kinematic_position(pose(target));

        let climbed = vector3(walked).dot(up) / dt;
        // Rounding the edge of a step has no footing for a moment.
        let climbing = state.grounded && !rising && climbed > 0.01;
        let grounded = ground.is_some() || climbing;
        // Lose the speed that went into a floor, ceiling or steep slope,
        // but never gain any from being lifted over a step.
        let vertical = match (grounded, rising) {
            (true, _) => 0.0,
            (_, true) => wanted.dot(up).min(climbed).max(0.0),
            (_, false) => {
                let (before, after) = (velocity.linear.dot(up), wanted.dot(up));
                let passed = (climbed / after.min(-1.0e-6)).clamp(0.0, 1.0);
                if passed < 0.25 {
                    after * passed
                } else {
                    // Sliding: only as much of gravity as the slope lets through.
                    before + (after - before) * passed
                }
            }
        };
        let mut result = wanted - up * wanted.dot(up) + up * vertical;
        if grounded {
            entry.drift = Vec3::ZERO;
        } else if below.is_some() {
            // Whoever leaves a platform keeps its speed. One that sinks makes no
            // jump lower.
            let lift = ground_velocity.dot(up);
            entry.drift = ground_velocity - up * lift;
            result += up * if rising { lift.max(0.0) } else { lift };
        } else {
            for hit in &hits {
                let normal = vector3(hit.hit.normal1);
                let into = entry.drift.dot(normal).min(0.0);
                entry.drift -= normal * into;
                entry.drift -= up * entry.drift.dot(up);
            }
        }
        if velocity.linear != result {
            velocity.linear = result;
        }
        state.velocity = translation / dt;
        state.grounded = grounded;
        state.ground_velocity = if grounded {
            ground_velocity
        } else {
            entry.drift
        };
        if let Some((handle, normal)) = ground {
            state.ground = self.owners.get(&handle).map(|owner| owner.entity);
            state.ground_normal = vector3(normal);
            entry.ground = Some(handle);
        } else if !grounded {
            state.ground = None;
            state.ground_normal = Vec3::ZERO;
            entry.ground = None;
        }
        if let Some((ground, now, _)) = ride.filter(|_| grounded) {
            if world.bodies[ground].is_dynamic() {
                self.riders.push(Rider {
                    entity,
                    ground,
                    now,
                    feet,
                    carry,
                    skin,
                });
            }
        }
        Some(entry.handle)
    }

    /// Rapier keeps contacts for a while when both sides hardly move against each
    /// other, but in world space. On something that turns, they would soon be in
    /// the wrong place, and what stands there would creep to the edge. It never
    /// keeps those with hooks, even if the hooks do nothing.
    fn watch_turns(&mut self) {
        for entry in self.bodies.values() {
            if entry.kind != BodyKind::Kinematic || entry.character {
                continue;
            }
            let body = &self.world.bodies[entry.handle];
            if body.next_position().rotation == body.position().rotation {
                continue;
            }
            for handle in body.colliders() {
                let colliders = &mut self.world.colliders;
                let known = colliders
                    .get(*handle)
                    .is_none_or(|collider| !collider.active_hooks().is_empty());
                if let (false, Some(collider)) = (known, colliders.get_mut(*handle)) {
                    collider.set_active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS);
                }
            }
        }
    }

    /// In a step, things only move straight ahead. What stands on something that
    /// turns would get a bit farther from its middle every time.
    fn stay_on_circles(&mut self, gravity: Vector) {
        if DIMENSION == Dimension::D2 {
            return;
        }
        let down = gravity.normalize_or_zero();
        let world = &mut self.world;
        for entry in self.bodies.values() {
            if entry.kind != BodyKind::Kinematic || entry.character {
                continue;
            }
            let (now, next) = (entry.current, *world.bodies[entry.handle].position());
            let (_, turn) = motion(&now, &pose3(&next));
            let upright = vector(turn).dot(down).abs();
            if turn == Vec3::ZERO || upright < 0.7 * turn.length() {
                continue;
            }
            // What stands on it, and what stands on that.
            let mut found = vec![entry.handle];
            let mut done = 0;
            while let Some(handle) = found.get(done).copied() {
                done += 1;
                let colliders = world.bodies[handle].colliders().to_vec();
                let pairs = colliders.iter().flat_map(|collider| {
                    let pairs = world.narrow_phase.contact_pairs_with(*collider);
                    pairs.map(move |pair| (*collider, pair))
                });
                let mut near = Vec::new();
                for (collider, pair) in pairs {
                    let other = if pair.collider1 == collider {
                        pair.collider2
                    } else {
                        pair.collider1
                    };
                    if pair.has_any_active_contact() {
                        near.extend(self.owners.get(&other).map(|owner| owner.body));
                    }
                }
                for entity in near {
                    let Some(rider) = self.bodies.get(&entity) else {
                        continue;
                    };
                    let body = &mut world.bodies[rider.handle];
                    if !body.is_dynamic() || found.contains(&rider.handle) {
                        continue;
                    }
                    let before = vector(rider.current.translation);
                    let went = body.position().translation - before;
                    let missing = shift_at(&pose(now), &next, before) - went;
                    let missing = missing - down * missing.dot(down);
                    let arm = before - next.translation;
                    let arm = (arm - down * arm.dot(down)).length();
                    // Whatever slides or rolls on it goes its own way.
                    if missing.length() < arm * upright * upright + 1.0e-5 {
                        let place = Pose::from_translation(missing) * *body.position();
                        body.set_position(place, false);
                        found.push(rider.handle);
                    }
                }
            }
        }
    }

    /// Where a floating thing goes is only known after the step. Moves those who
    /// stand on one by what was guessed wrong.
    fn correct_riders(&mut self) {
        for rider in std::mem::take(&mut self.riders) {
            let world = &mut self.world;
            let (Some(entry), Some(ground)) = (
                self.bodies.get(&rider.entity),
                world.bodies.get(rider.ground),
            ) else {
                continue;
            };
            let missing = shift_at(&rider.now, ground.position(), rider.feet) - rider.carry;
            if missing.length_squared() < 1.0e-12 {
                continue;
            }
            let body = &world.bodies[entry.handle];
            let place = *body.position();
            let Some(collider) = body
                .colliders()
                .iter()
                .filter_map(|handle| world.colliders.get(*handle))
                .find(|collider| !collider.is_sensor())
            else {
                continue;
            };
            let solid = |_: ColliderHandle, other: &RapierCollider| !is_one_way(other);
            let filter = QueryFilter::new()
                .exclude_rigid_body(entry.handle)
                .exclude_sensors()
                .groups(collider.collision_groups())
                .predicate(&solid);
            let queries = world.query_pipeline_with_filter(filter);
            let shape = collider.shape();
            let start = collider.position();
            let way = shove(
                &queries,
                &self.grids,
                rider.ground,
                shape,
                start,
                missing,
                rider.skin,
            );
            let place = Pose::from_translation(way) * place;
            world.bodies[entry.handle].set_position(place, false);
            self.moved_bodies.push(entry.handle);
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

    /// Before drawing: takes note of what the game moved in this frame, and
    /// shows it between its last two simulated poses like everything else, so
    /// that things and what rides on them stay together in the picture.
    /// [`Simulation::restore`] puts the places of the game back.
    pub fn show(&mut self, ecs: &mut Ecs, delta: f32, alpha: f32, dt: f32) {
        let mut writes = std::mem::take(&mut self.writes);
        let mut free = Vec::new();
        for (&entity, entry) in &mut self.bodies {
            let simulated = entry.simulated();
            if entry.kind == BodyKind::Fixed || (simulated && entry.above.is_none()) {
                continue;
            }
            // While the game is paused, what it moves is shown at once.
            if !simulated && delta <= 0.0 {
                continue;
            }
            let Some(placement) = ecs.placement(entity) else {
                continue;
            };
            let edits = entry.edits(&placement.local, placement.parent);
            let edited = edits.0 || edits.1;
            if simulated {
                let above = ecs.parents.get(entity).ok().map(ChildOf::parent);
                let target = entry.edited(entry.current, &placement, edits);
                if edited && entry.only_dragged(&placement, above, &target, dt) {
                    entry.parent = placement.parent;
                    entry.stale = true;
                    writes.push(PendingWrite::both(ecs.parent_matrix(entity).1, entity));
                }
            } else if edited && !ecs.teleports.contains(entity) {
                free.push((entity, placement, edits));
            } else if entry.by_frame && !edited {
                writes.push(PendingWrite::both(ecs.parent_matrix(entity).1, entity));
            }
        }
        for (entity, placement, edits) in free {
            // What hangs on something that physics moves is written every frame.
            if self.hangs_on_body(ecs, entity) {
                continue;
            }
            let Some(entry) = self.bodies.get_mut(&entity) else {
                continue;
            };
            let (from, behind) = entry
                .goal
                .map_or((entry.current, 0.0), |goal| (goal.place, goal.behind));
            entry.goal = Some(Goal {
                place: entry.edited(from, &placement, edits),
                behind: behind + delta,
            });
            entry.by_frame = true;
            entry.local = placement.local;
            entry.parent = placement.parent;
            entry.above = ecs.parents.get(entity).ok().map(ChildOf::parent);
            writes.push(PendingWrite::both(ecs.parent_matrix(entity).1, entity));
        }
        self.write(ecs, alpha, writes);
    }

    /// Puts back what [`Simulation::show`] and [`Simulation::write_transforms`]
    /// changed for the picture.
    pub fn restore(&mut self, ecs: &mut Ecs) {
        for (&entity, entry) in &mut self.bodies {
            let Some((translation, rotation)) = entry.hidden.take() else {
                continue;
            };
            if let Ok(mut transform) = ecs.transforms.get_mut(entity) {
                transform.translation = translation;
                transform.rotation = rotation;
            }
        }
        self.write_transforms(ecs, 1.0);
    }

    /// Whether something above moves by physics and not by the game.
    fn hangs_on_body(&self, ecs: &Ecs, entity: Entity) -> bool {
        ecs.parents.iter_ancestors(entity).any(|above| {
            let entry = self.bodies.get(&above);
            entry.is_some_and(|entry| entry.kind != BodyKind::Fixed && !entry.by_frame)
        })
    }

    /// Writes poses between the last two steps to `Transform`. Leaves alone
    /// what the game has changed since the last write.
    pub fn write_transforms(&mut self, ecs: &mut Ecs, alpha: f32) {
        // Find all changes first: writing a parent also moves its children.
        let mut writes = std::mem::take(&mut self.writes);
        for (&entity, entry) in &self.bodies {
            // Code that moves it a bit every frame has to find it where it left it.
            if entry.by_frame {
                continue;
            }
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
        self.write(ecs, alpha, writes);
    }

    fn write(&mut self, ecs: &mut Ecs, alpha: f32, mut writes: Vec<PendingWrite>) {
        writes.sort_unstable_by_key(|write| write.depth);

        for write in writes.drain(..) {
            let Some(entry) = self.bodies.get_mut(&write.entity) else {
                continue;
            };
            let shown = if entry.settings.interpolate && entry.previous != entry.current {
                between(&entry.previous, &entry.current, alpha)
            } else {
                entry.current
            };
            let parent = if write.depth > 0 {
                ecs.parent_matrix(write.entity).0
            } else {
                None
            };
            let same = shown == entry.written && parent == entry.parent;
            if same && !entry.stale && !entry.by_frame {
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
            if entry.by_frame {
                entry.hidden = Some((transform.translation, transform.rotation));
                transform.translation = translation;
                transform.rotation = rotation;
                continue;
            }
            if write.translation {
                transform.translation = translation;
                entry.local.translation = translation;
            }
            if write.rotation {
                transform.rotation = rotation;
                entry.local.rotation = rotation;
            }
            entry.stale = false;
            entry.parent = parent;
            entry.written = shown;
        }
        self.writes = writes;
    }
}

// Queries.
impl Simulation {
    /// Lets queries forget a collider before the next step does.
    pub fn forget(&mut self, collider: Entity) {
        if self.colliders.contains_key(&collider) {
            self.gone.insert(collider);
        }
    }

    fn accepts(&self, handle: ColliderHandle, filter: &PhysicsFilter) -> bool {
        self.owners.get(&handle).is_some_and(|owner| {
            owner.memberships & filter.mask != 0
                && (filter.sensors || !owner.sensor)
                && filter.exclude != Some(owner.entity)
                && !self.gone.contains(&owner.entity)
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

    pub fn body_mass(&self, body: Entity) -> Option<BodyMass> {
        let entry = self.bodies.get(&body)?;
        let mass = self.world.bodies.get(entry.handle)?.mass_properties();
        Some(BodyMass {
            place: entry.current.translation,
            rotation: entry.current.rotation,
            center: vector3(mass.world_com),
            inverse: vector3(mass.effective_inv_mass),
            inverse_inertia: inertia(&mass.effective_world_inv_inertia),
        })
    }

    pub fn velocity_at(&self, collider: Entity, place: Vec3) -> Option<Vec3> {
        let handle = self.colliders.get(&collider)?.handle?;
        let body = self.world.colliders.get(handle)?.parent()?;
        let body = self.world.bodies.get(body)?;
        Some(vector3(body.velocity_at_point(vector(place))))
    }

    pub fn push_in_step(&mut self, body: Entity, force: Vec3, torque: Vec3) {
        self.pushes.push((body, force, torque));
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
    target.user_data = if collider.one_way { ONE_WAY } else { 0 };
    if collider.one_way || matches!(collider.shape, ColliderShape::Cells { .. }) {
        target.set_active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS);
    }
    target.set_active_events(ActiveEvents::COLLISION_EVENTS);
    // Level triggers have to notice characters and moving platforms.
    target.set_active_collision_types(if collider.sensor {
        ActiveCollisionTypes::all() & !ActiveCollisionTypes::FIXED_FIXED
    } else {
        ActiveCollisionTypes::default()
    });
}

/// Marks colliders that hold up only what comes from above.
const ONE_WAY: u128 = 1;
/// So far below the top of one, figures still get onto it.
const LEDGE_REACH: f32 = 0.05;
/// Things lie on one as long as it is not steeper than this, in radians.
const LEDGE_SLOPE: f32 = 0.8;

fn is_one_way(collider: &RapierCollider) -> bool {
    collider.user_data & ONE_WAY != 0
}

/// Whether a figure is above something that it could have come up through.
fn is_above(
    shape: &dyn Shape,
    place: &Pose,
    ledge: &RapierCollider,
    bodies: &RigidBodySet,
) -> bool {
    let feet = shape.compute_aabb(&ledge.position().inv_mul(place)).mins.y;
    let top = ledge.shape().compute_local_aabb().maxs.y;
    // One that comes up from below takes figures along.
    let body = ledge.parent().and_then(|body| bodies.get(body));
    let lift = body.map_or(0.0, |body| {
        let way = body.next_position().translation - body.position().translation;
        (ledge.position().rotation.inverse() * way).y.max(0.0)
    });
    feet >= top - LEDGE_REACH - lift
}

/// Lets things through what holds up only what comes from above, and over the
/// edges inside of grids.
struct Hooks<'a> {
    grids: &'a Grids,
}

impl PhysicsHooks for Hooks<'_> {
    fn modify_solver_contacts(&self, context: &mut ContactModificationContext) {
        smooth(context, self.grids);
        let find = |handle| context.colliders.get(handle);
        let (Some(a), Some(b)) = (find(context.collider1), find(context.collider2)) else {
            return;
        };
        let up = vector(Vec3::Y);
        let way = if is_one_way(a) {
            up
        } else if is_one_way(b) {
            // Seen from the other one, it is the way down.
            a.position().rotation.inverse() * (b.position().rotation * -up)
        } else {
            return;
        };
        context.update_as_oneway_platform(way, LEDGE_SLOPE);
    }
}

fn grid(shape: &ColliderShape, scale: Vec3) -> Option<Grid> {
    let ColliderShape::Cells {
        cells,
        border,
        size,
    } = shape
    else {
        return None;
    };
    Grid::new(cells, border, *size * scale.truncate())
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
        ColliderShape::Parts { parts } => {
            let needed = if DIMENSION == Dimension::D2 { 3 } else { 4 };
            let hulls = parts.iter().filter_map(|part| {
                let hull = points(part).filter(|hull| hull.len() >= needed)?;
                Some((Pose::default(), SharedShape::convex_hull(&hull)?))
            });
            let hulls: Vec<_> = hulls.collect();
            (!hulls.is_empty()).then(|| SharedShape::compound(hulls))
        }
        ColliderShape::Cells { .. } => cells(&grid(shape, scale)?),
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

/// Between two poses.
fn between(from: &Pose3, to: &Pose3, part: f32) -> Pose3 {
    Pose3::from_parts(
        from.translation.lerp(to.translation, part),
        from.rotation.slerp(to.rotation, part),
    )
}

/// How far it is from one pose to the other, and the turn as an axis with the
/// angle as its length.
fn motion(from: &Pose3, to: &Pose3) -> (Vec3, Vec3) {
    let shift = to.translation - from.translation;
    if to.rotation == from.rotation {
        return (shift, Vec3::ZERO);
    }
    let turn = to.rotation * from.rotation.inverse();
    let turn = if turn.w < 0.0 { -turn } else { turn };
    (shift, turn.to_scaled_axis())
}

/// Whether a step is so different from the one before that nothing moves like
/// that, and it was put somewhere else instead.
fn is_leap(step: (Vec3, Vec3), before: (Vec3, Vec3), dt: f32) -> bool {
    step.0.distance(before.0) > LEAP_SPEED * dt || step.1.distance(before.1) > LEAP_TURN * dt
}

/// Where a body is after this step, `None` if it stays.
fn coming(body: &RapierBody, dt: f32) -> Option<Pose> {
    if body.is_kinematic() {
        return (body.next_position() != body.position()).then(|| *body.next_position());
    }
    let awake = body.is_dynamic() && !body.is_sleeping();
    awake.then(|| body.predict_position_using_velocity(dt))
}

/// How a point on a body moves when the body goes from one pose to the other.
fn shift_at(from: &Pose, to: &Pose, point: Vector) -> Vector {
    let shift = to.translation - from.translation;
    if to.rotation == from.rotation {
        return shift;
    }
    let arm = point - from.translation;
    shift + to.rotation * (from.rotation.inverse() * arm) - arm
}

/// Puts the colliders of a body where they are after this step. False if they
/// stay where they are.
fn look_ahead(world: &mut PhysicsWorld, handle: RigidBodyHandle) -> bool {
    let body = &world.bodies[handle];
    let next = *body.next_position();
    let moves = next != *body.position();
    if moves {
        place_colliders(world, handle, &next);
    }
    moves
}

fn place_colliders(world: &mut PhysicsWorld, handle: RigidBodyHandle, place: &Pose) {
    let mut next = 0;
    while let Some(handle) = world.bodies[handle].colliders().get(next).copied() {
        next += 1;
        let Some(collider) = world.colliders.get_mut(handle) else {
            continue;
        };
        let local = collider.position_wrt_parent().copied().unwrap_or_default();
        collider.set_position(*place * local);
        update_tree(world, handle);
    }
}

/// Tells the query tree where a collider is now.
fn update_tree(world: &mut PhysicsWorld, handle: ColliderHandle) {
    let Some(collider) = world.colliders.get(handle) else {
        return;
    };
    let aabb = collider.compute_broad_phase_aabb(&world.integration_parameters, &world.bodies);
    // Boxes in the tree have a margin, so that not every move changes them, but
    // the boxes around those are made without it. Things are then not found after
    // moves within the margin, so this adds one that is larger.
    let aabb = aabb.loosened(TREE_MARGIN);
    if aabb.mins.is_finite() && aabb.maxs.is_finite() {
        world
            .broad_phase
            .set_aabb(&world.integration_parameters, handle, aabb);
    }
}

/// Moves a character along with something, or out of it. What stands in the way
/// stops it, except for the thing itself and what can be pushed.
fn shove(
    queries: &QueryPipeline,
    grids: &Grids,
    by: RigidBodyHandle,
    shape: &dyn Shape,
    start: &Pose,
    way: Vector,
    skin: f32,
) -> Vector {
    let known = queries.filter.predicate;
    let others = |handle: ColliderHandle, collider: &RapierCollider| {
        collider.parent() != Some(by) && known.is_none_or(|known| known(handle, collider))
    };
    let mut filter = queries.filter.predicate(&others);
    filter.flags |= QueryFilterFlags::EXCLUDE_DYNAMIC;
    let queries = queries.with_filter(filter);
    let mut done = Vector::ZERO;
    let mut left = way;
    for _ in 0..4 {
        let distance = left.length();
        if distance < 1.0e-6 {
            break;
        }
        let direction = left / distance;
        let place = Pose::from_translation(done) * *start;
        let options = ShapeCastOptions {
            target_distance: skin,
            stop_at_penetration: false,
            max_time_of_impact: distance,
            compute_impact_geometry_on_penetration: true,
        };
        let Some((_, hit)) = cast(&queries, grids, &place, direction, shape, options) else {
            done += left;
            break;
        };
        let covered = direction * hit.time_of_impact;
        done += covered;
        left -= covered;
        left -= hit.normal1 * left.dot(hit.normal1).min(0.0);
        // A bit away from it, or the next cast would hit it again at once.
        left += hit.normal1 * 1.0e-4;
    }
    // Casts that begin very close to something can miss it.
    let end = Pose::from_translation(done) * *start;
    if done != Vector::ZERO
        && is_inside(&queries, grids, shape, &end)
        && !is_inside(&queries, grids, shape, start)
    {
        return Vector::ZERO;
    }
    done
}

fn is_inside(queries: &QueryPipeline, grids: &Grids, shape: &dyn Shape, place: &Pose) -> bool {
    let near = queries.intersect_aabb_conservative(shape.compute_aabb(place));
    near.into_iter().any(|other| {
        let contact = contact(queries, grids, (shape, place), other, 0.0);
        contact.is_some_and(|contact| contact.dist < -1.0e-3)
    })
}

/// The way out of everything that a character is inside of, and away from what
/// moves towards it.
fn unstick(
    queries: &QueryPipeline,
    grids: &Grids,
    shape: &dyn Shape,
    start: &Pose,
    up: Vector,
    flattest: f32,
    skin: f32,
) -> Vector {
    let mut done = Vector::ZERO;
    let mut most = shape.compute_aabb(start).half_extents().dot(up.abs()) * 0.5;
    // Several times, because the way out of one thing may lead into another.
    for _ in 0..4 {
        let mut freed = false;
        let place = Pose::from_translation(done) * *start;
        let aabb = shape.compute_aabb(&place).loosened(skin);
        for (other, collider) in queries.intersect_aabb_conservative(aabb) {
            let Some((handle, body)) = collider
                .parent()
                .and_then(|handle| Some((handle, queries.bodies.get(handle)?)))
            else {
                continue;
            };
            // Physics moves those out of the way.
            if body.is_dynamic() {
                continue;
            }
            let moves = body.is_kinematic() && body.next_position() != body.position();
            let gap = if moves { skin - 1.0e-4 } else { -1.0e-5 };
            let place = Pose::from_translation(done) * *start;
            let other = (other, collider);
            let Some(contact) = contact(queries, grids, (shape, &place), other, skin) else {
                continue;
            };
            if contact.dist >= gap {
                continue;
            }
            let normal = -(place.rotation * contact.normal1);
            let push = (skin - contact.dist).min(most);
            // Straight up from the ground, or it would creep down slopes.
            let steep = normal.dot(up);
            let way = if steep >= flattest.max(0.1) {
                up * (push / steep)
            } else {
                normal * push
            };
            let way = shove(queries, grids, handle, shape, &place, way, skin);
            let length = way.length();
            if length > 1.0e-6 {
                most -= length;
                done += way;
                freed = true;
            }
        }
        if !freed || most <= 0.0 {
            break;
        }
    }
    done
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
