//! Basic shapes, all around their middle.

use std::f32::consts::TAU;

use real_engine::prelude::*;

use super::{node, one, room_for, Builtin, With, MOST_CORNERS, SHAPES};
use crate::edit::{loft, Loft};
use crate::shape::{Corner, Look, Shape};
use crate::value::Value;

/// More sides than this look the same.
const MOST_SIDES: usize = 512;
/// Each step has four times as many triangles.
const MOST_DETAIL: usize = 6;
const MOST_STEPS: usize = 1000;

#[rustfmt::skip]
pub const ALL: &[Builtin] = &[
    node(("box", "Box", SHAPES), "(size: place = [1, 1, 1]): shape",
        "A box around its middle", cuboid),
    node(("ball", "Ball", SHAPES), "(radius: number = 0.5, detail: number = 3): shape",
        "A ball of even triangles. Each step of detail has four times as many", ball),
    node(("cylinder", "Cylinder or cone", SHAPES),
        "(radius: number = 0.5, top: number = 0.5, height: number = 1, sides: number = 24): shape",
        "Upright and round. A top radius of 0 makes a cone, and few sides a column with corners", cylinder),
    node(("ring", "Ring", SHAPES),
        "(radius: number = 0.5, thick: number = 0.15, sides: number = 24, tube_sides: number = 12): shape",
        "A round tube that lies on the ground as a ring. The radius goes to the middle of the tube", ring),
    node(("plane", "Plane", SHAPES), "(width: number = 1, depth: number = 1, steps: number = 1): shape",
        "A flat rectangle that faces up. It needs several steps if something shall bend it", plane),
];

/// Around Y, counter-clockwise when seen from above.
pub fn around(part: f32) -> Vec3 {
    let (sin, cos) = (part * TAU).sin_cos();
    Vec3::new(cos, 0.0, -sin)
}

/// From 0 to 1 in even steps, both included.
pub fn steps(count: usize) -> Vec<f32> {
    (0..=count).map(|i| i as f32 / count as f32).collect()
}

fn cuboid(with: &With) -> Result<Vec<Value>, String> {
    // A negative size would turn it inside out.
    let size = with.place("size").abs();
    let mut shape = Shape::default();
    for i in 0..8 {
        let side = |bit: usize| (i >> bit & 1) as f32 - 0.5;
        shape.add_place(size * Vec3::new(side(0), side(1), side(2)));
    }
    // Each one from its lower left corner, as seen from the front.
    const FACES: [[u32; 4]; 6] = [
        [5, 1, 3, 7],
        [0, 4, 6, 2],
        [6, 7, 3, 2],
        [0, 1, 5, 4],
        [4, 5, 7, 6],
        [1, 0, 2, 3],
    ];
    const CORNERS: [Vec2; 4] = [Vec2::Y, Vec2::ONE, Vec2::X, Vec2::ZERO];
    for face in FACES {
        let corners = [0, 1, 2, 3].map(|i| Corner::new(face[i], CORNERS[i]));
        shape.add_face(&corners, Look::default());
    }
    one(shape)
}

fn ball(with: &With) -> Result<Vec<Value>, String> {
    let radius = with.size("radius").abs();
    let mesh = Mesh::icosphere(radius, with.whole("detail", 0, MOST_DETAIL) as u32);
    let mut shape = Shape::default();
    for vertex in &mesh.vertices {
        shape.add_place(vertex.position.into());
    }
    // A coarse ball is a ball too.
    let look = Look {
        smooth: 75.0,
        ..Look::default()
    };
    for three in mesh.indices.as_chunks::<3>().0 {
        let mut uvs = [0, 1, 2].map(|i| Vec2::from(mesh.vertices[three[i] as usize].uv));
        // Where the picture begins again, a triangle would show all of it.
        let most = uvs[0].x.max(uvs[1].x).max(uvs[2].x);
        for uv in &mut uvs {
            if most - uv.x > 0.5 {
                uv.x += 1.0;
            }
        }
        let corners = [0, 1, 2].map(|i| Corner::new(three[i], uvs[i]));
        shape.add_face(&corners, look);
    }
    one(shape)
}

fn cylinder(with: &With) -> Result<Vec<Value>, String> {
    let sides = with.whole("sides", 3, MOST_SIDES);
    let half = with.size("height").abs() * 0.5;
    let rings: Vec<Vec<Vec3>> = [("radius", -half), ("top", half)]
        .into_iter()
        .map(|(radius, height)| {
            let radius = with.size(radius).abs();
            let places = (0..sides).map(|i| around(i as f32 / sides as f32) * radius);
            places.map(|place| place + Vec3::Y * height).collect()
        })
        .collect();
    let ends: Vec<Vec2> = (0..sides)
        .map(|i| around(i as f32 / sides as f32))
        .map(|at| Vec2::new(at.x, at.z) * 0.5 + 0.5)
        .collect();
    one(loft(&Loft {
        rings: &rings,
        across: &steps(sides),
        upwards: &[1.0, 0.0],
        around: true,
        along: false,
        ends: Some(&ends),
    }))
}

fn ring(with: &With) -> Result<Vec<Value>, String> {
    let sides = with.whole("sides", 3, MOST_SIDES);
    let tube = with.whole("tube_sides", 3, MOST_SIDES);
    let (radius, thick) = (with.size("radius").abs(), with.size("thick").abs());
    let rings: Vec<Vec<Vec3>> = (0..sides)
        .map(|i| {
            let out = around(i as f32 / sides as f32);
            let places = (0..tube).map(|j| {
                let (sin, cos) = (j as f32 / tube as f32 * TAU).sin_cos();
                out * (radius + cos * thick) - Vec3::Y * sin * thick
            });
            places.collect()
        })
        .collect();
    one(loft(&Loft {
        rings: &rings,
        across: &steps(tube),
        upwards: &steps(sides),
        around: true,
        along: true,
        ends: None,
    }))
}

fn plane(with: &With) -> Result<Vec<Value>, String> {
    let count = with.whole("steps", 1, MOST_STEPS);
    room_for(count * count * 4, MOST_CORNERS, "corners")?;
    let (width, depth) = (with.size("width").abs(), with.size("depth").abs());
    let parts = steps(count);
    // From the front to the back, so that it faces up.
    let rows: Vec<Vec<Vec3>> = parts
        .iter()
        .map(|back| {
            let z = (0.5 - back) * depth;
            let places = parts.iter();
            places
                .map(|right| Vec3::new((right - 0.5) * width, 0.0, z))
                .collect()
        })
        .collect();
    let upwards: Vec<f32> = parts.iter().map(|back| 1.0 - back).collect();
    one(loft(&Loft {
        rings: &rows,
        across: &parts,
        upwards: &upwards,
        around: false,
        along: false,
        ends: None,
    }))
}
