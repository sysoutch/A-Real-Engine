//! What the shared backend needs to know about 2D.

#[path = "backend.rs"]
#[allow(clippy::duplicate_mod)]
mod backend;

pub(crate) use backend::Simulation;

use rapier2d as rapier;
use rapier2d::control::{CharacterCollision, KinematicCharacterController};
use rapier2d::math::{Pose, Pose3, Rotation, Vector};
use rapier2d::prelude::{LockedAxes, QueryPipeline, Shape, SharedShape};
use real_engine::glam::{Mat3, Quat, Vec3};

use crate::components::Dimension;
use crate::walk2d::Walker;

const DIMENSION: Dimension = Dimension::D2;
/// Axes that exist in this dimension.
const VALID_AXES: LockedAxes = LockedAxes::TRANSLATION_LOCKED_X
    .union(LockedAxes::TRANSLATION_LOCKED_Y)
    .union(LockedAxes::ROTATION_LOCKED_Z);

fn vector(v: Vec3) -> Vector {
    v.truncate()
}

fn vector3(v: Vector) -> Vec3 {
    v.extend(0.0)
}

fn angular(v: Vec3) -> f32 {
    v.z
}

fn angular3(v: f32) -> Vec3 {
    Vec3::new(0.0, 0.0, v)
}

/// Turns in 2D are only about Z.
fn inertia(inverse: &f32) -> Mat3 {
    Mat3::from_diagonal(Vec3::new(0.0, 0.0, *inverse))
}

fn rotation(q: Quat) -> Rotation {
    Rotation::new(2.0 * q.z.atan2(q.w))
}

fn pose(p: Pose3) -> Pose {
    Pose::from_parts(vector(p.translation), rotation(p.rotation))
}

fn pose3(p: &Pose) -> Pose3 {
    Pose3::from_parts(
        vector3(p.translation),
        Quat::from_rotation_z(p.rotation.angle()),
    )
}

/// Turns the joint's X axis onto `axis`. Hinges always turn about Z.
fn joint_rotation(axis: Vec3, hinge: bool) -> Rotation {
    if hinge {
        Rotation::identity()
    } else {
        Rotation::new(axis.y.atan2(axis.x))
    }
}

/// The part of a turn that also turns a character. In 2D there is none.
fn turn_about(_: Rotation, _: Vec3) -> Quat {
    Quat::IDENTITY
}

/// Moves a character and returns the distance covered.
fn walk(
    settings: &KinematicCharacterController,
    queries: &QueryPipeline,
    shape: &dyn Shape,
    start: &Pose,
    wanted: Vector,
    grounded: bool,
    hits: &mut Vec<CharacterCollision>,
) -> Vector {
    let walker = Walker {
        settings,
        queries,
        shape,
    };
    walker.walk(start, wanted, grounded, hits)
}

fn cuboid(half: Vec3) -> SharedShape {
    SharedShape::cuboid(half.x, half.y)
}

fn mesh(vertices: Vec<Vector>, mut indices: Vec<[u32; 3]>) -> Option<SharedShape> {
    // Collisions only work with counter-clockwise triangles.
    for triangle in &mut indices {
        let [a, b, c] = triangle.map(|index| vertices[index as usize]);
        if (b - a).perp_dot(c - a) < 0.0 {
            triangle.swap(1, 2);
        }
    }
    SharedShape::trimesh(vertices, indices).ok()
}
