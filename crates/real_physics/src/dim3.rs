//! What the shared backend needs to know about 3D.

#[path = "backend.rs"]
#[allow(clippy::duplicate_mod)]
mod backend;

pub(crate) use backend::Simulation;

use rapier3d as rapier;
use rapier3d::control::{CharacterCollision, KinematicCharacterController};
use rapier3d::math::{Pose, Pose3, Rotation, Vector};
use rapier3d::prelude::{LockedAxes, QueryPipeline, Shape, SharedShape, TriMeshFlags};
use real_engine::glam::{Quat, Vec3};

use crate::components::Dimension;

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

/// Moves a character and returns the distance covered. Rapier finds moving
/// ground by itself, so `_carry` is only needed in 2D.
#[allow(clippy::too_many_arguments)]
fn walk(
    settings: &KinematicCharacterController,
    dt: f32,
    queries: &QueryPipeline,
    shape: &dyn Shape,
    start: &Pose,
    wanted: Vector,
    _carry: Option<Vector>,
    hits: &mut Vec<CharacterCollision>,
) -> Vector {
    settings
        .move_shape(dt, queries, shape, start, wanted, |hit| hits.push(hit))
        .translation
}

fn cuboid(half: Vec3) -> SharedShape {
    SharedShape::cuboid(half.x, half.y, half.z)
}

fn mesh(vertices: Vec<Vector>, indices: Vec<[u32; 3]>) -> Option<SharedShape> {
    // Keeps things from catching on the edges between flat triangles, and works
    // whichever way the triangles face.
    let flags = TriMeshFlags::FIX_INTERNAL_EDGES_TWO_SIDED;
    SharedShape::trimesh_with_flags(vertices, indices, flags).ok()
}
