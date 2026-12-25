//! What the shared backend needs to know about 2D.

#[path = "backend.rs"]
#[allow(clippy::duplicate_mod)]
mod backend;

use crate::grid2d::{cast, contact};
pub(crate) use backend::Simulation;

use rapier2d as rapier;
use rapier2d::control::{CharacterCollision, KinematicCharacterController};
use rapier2d::math::{Pose, Pose3, Rotation, Vector};
use rapier2d::prelude::{
    ColliderHandle, ContactModificationContext, LockedAxes, QueryPipeline, Shape, SharedShape,
};
use real_engine::glam::{Mat3, Quat, Vec3};

use crate::components::Dimension;
use crate::grid::Grid;
use crate::walk2d::Walker;

pub(crate) type Grids = std::collections::HashMap<ColliderHandle, Grid>;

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
#[allow(clippy::too_many_arguments)]
fn walk(
    settings: &KinematicCharacterController,
    queries: &QueryPipeline,
    grids: &Grids,
    shape: &dyn Shape,
    start: &Pose,
    wanted: Vector,
    grounded: bool,
    hits: &mut Vec<CharacterCollision>,
) -> Vector {
    let walker = Walker {
        settings,
        queries,
        grids,
        shape,
    };
    walker.walk(start, wanted, grounded, hits)
}

fn cuboid(half: Vec3) -> SharedShape {
    SharedShape::cuboid(half.x, half.y)
}

/// The boxes that the filled places of a grid make.
fn cells(grid: &Grid) -> Option<SharedShape> {
    let boxes = grid.boxes().into_iter().map(|(low, high)| {
        let (low, high) = (low.as_vec2() * grid.size, high.as_vec2() * grid.size);
        let half = (high - low) * 0.5;
        (
            Pose::from_translation(low + half),
            SharedShape::cuboid(half.x, half.y),
        )
    });
    Some(SharedShape::compound(boxes.collect()))
}

/// Forgets contacts with edges between two places of a grid.
fn smooth(context: &mut ContactModificationContext, grids: &Grids) {
    let (first, second) = (grids.get(&context.collider1), grids.get(&context.collider2));
    let (grid, handle, way) = match (first, second) {
        (Some(grid), _) => (grid, context.collider1, 1.0),
        (_, Some(grid)) => (grid, context.collider2, -1.0),
        _ => return,
    };
    let Some(place) = context.colliders.get(handle).map(|it| *it.position()) else {
        return;
    };
    let Some(rigid) = context.rigid_mut() else {
        return;
    };
    let normal = place.rotation.inverse() * (*rigid.normal * way);
    rigid.solver_contacts.retain(|contact| {
        let point = if way > 0.0 {
            contact.anchor1
        } else {
            contact.anchor2
        };
        grid.is_real(place.inverse_transform_point(point), normal)
    });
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
