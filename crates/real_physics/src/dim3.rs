//! What the shared backend needs to know about 3D.

#[path = "backend.rs"]
#[allow(clippy::duplicate_mod)]
mod backend;

pub(crate) use backend::Simulation;

use rapier3d as rapier;
use rapier3d::control::{CharacterCollision, CharacterLength, KinematicCharacterController};
use rapier3d::math::{AngularInertia, Pose, Pose3, Rotation, Vector};
use rapier3d::parry::bounding_volume::BoundingVolume;
use rapier3d::parry::query::{Contact, ShapeCastHit, ShapeCastOptions};
use rapier3d::prelude::{
    Aabb, Collider, ColliderHandle, ContactModificationContext, LockedAxes, QueryPipeline,
    RigidBodySet, Shape, SharedShape, TriMeshFlags,
};
use real_engine::glam::{Mat3, Quat, Vec3};

use crate::components::Dimension;
use crate::grid::Grid;

pub(crate) type Grids = std::collections::HashMap<ColliderHandle, Grid>;

const DIMENSION: Dimension = Dimension::D3;
/// Axes that exist in this dimension.
const VALID_AXES: LockedAxes = LockedAxes::all();

fn vector(v: Vec3) -> Vector {
    v
}

fn vector3(v: Vector) -> Vec3 {
    v
}

fn angular(v: Vec3) -> Vec3 {
    v
}

fn angular3(v: Vec3) -> Vec3 {
    v
}

fn inertia(inverse: &AngularInertia) -> Mat3 {
    Mat3::from_cols(
        Vec3::new(inverse.m11, inverse.m12, inverse.m13),
        Vec3::new(inverse.m12, inverse.m22, inverse.m23),
        Vec3::new(inverse.m13, inverse.m23, inverse.m33),
    )
}

fn pose(p: Pose3) -> Pose {
    p
}

fn pose3(p: &Pose) -> Pose3 {
    *p
}

/// Turns the joint's X axis onto `axis`.
fn joint_rotation(axis: Vec3, _hinge: bool) -> Rotation {
    Quat::from_rotation_arc(Vec3::X, axis.normalize_or(Vec3::X))
}

/// The part of a turn that also turns a character: the one about its own axis.
fn turn_about(turn: Rotation, up: Vec3) -> Quat {
    let along = up * turn.xyz().dot(up);
    let twist = Quat::from_xyzw(along.x, along.y, along.z, turn.w);
    if twist.length_squared() > 1.0e-6 {
        twist.normalize()
    } else {
        Quat::IDENTITY
    }
}

/// Moves a character and returns the distance covered. Rapier also follows
/// kinematic ground that the character bumps into, but by how it moved in the
/// step before, and gets stuck on it. Here it is already where it will be, so if
/// there is some, Rapier does not get to know what kinds of bodies there are.
#[allow(clippy::too_many_arguments)]
fn walk(
    settings: &KinematicCharacterController,
    queries: &QueryPipeline,
    _: &Grids,
    shape: &dyn Shape,
    start: &Pose,
    wanted: Vector,
    _grounded: bool,
    hits: &mut Vec<CharacterCollision>,
) -> Vector {
    let mut settings = *settings;
    let step = settings.autostep.map_or(Default::default(), |step| {
        settings.up * meters(step.max_height)
    });
    let reach = Vector::splat(meters(settings.offset) + 0.05);
    let area = shape.compute_aabb(start);
    let area = area.merged(&shape.compute_aabb(&(Pose::from_translation(wanted + step) * *start)));
    let area = Aabb::new(area.mins - reach, area.maxs + reach);
    let (mut moving, mut loose) = (false, false);
    for (_, collider) in queries.intersect_aabb_conservative(area) {
        let body = collider.parent().and_then(|body| queries.bodies.get(body));
        moving |= body.is_some_and(|body| body.is_kinematic());
        loose |= body.is_some_and(|body| body.is_dynamic());
    }
    let nothing = RigidBodySet::new();
    let mut queries = *queries;
    if moving {
        queries.bodies = &nothing;
        if loose {
            // It could not tell crates from steps.
            settings.autostep = None;
        }
    }
    settings
        .move_shape(0.0, &queries, shape, start, wanted, |hit| hits.push(hit))
        .translation
}

fn meters(length: CharacterLength) -> f32 {
    match length {
        CharacterLength::Absolute(length) | CharacterLength::Relative(length) => length,
    }
}

fn cuboid(half: Vec3) -> SharedShape {
    SharedShape::cuboid(half.x, half.y, half.z)
}

fn cast(
    queries: &QueryPipeline,
    _: &Grids,
    place: &Pose,
    direction: Vector,
    shape: &dyn Shape,
    options: ShapeCastOptions,
) -> Option<(ColliderHandle, ShapeCastHit)> {
    queries.cast_shape(place, direction, shape, options)
}

fn contact(
    queries: &QueryPipeline,
    _: &Grids,
    (shape, place): (&dyn Shape, &Pose),
    (_, collider): (ColliderHandle, &Collider),
    reach: f32,
) -> Option<Contact> {
    let relative = place.inv_mul(collider.position());
    let contact = queries
        .dispatcher
        .contact(&relative, shape, collider.shape(), reach);
    contact.ok().flatten()
}

/// Grids are flat.
fn cells(_: &Grid) -> Option<SharedShape> {
    None
}

fn smooth(_: &mut ContactModificationContext, _: &Grids) {}

fn mesh(vertices: Vec<Vector>, indices: Vec<[u32; 3]>) -> Option<SharedShape> {
    // Keeps things from catching on the edges between flat triangles, and works
    // whichever way the triangles face.
    let flags = TriMeshFlags::FIX_INTERNAL_EDGES_TWO_SIDED;
    SharedShape::trimesh_with_flags(vertices, indices, flags).ok()
}
