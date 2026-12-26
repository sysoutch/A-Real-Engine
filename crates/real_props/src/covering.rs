//! Walls, paving and floorboards as flat shapes. Their stones and boards are drawn, and
//! come out of them with bumps and a height map, like those of grounds. Only the low-poly
//! look, which has no pictures, builds them one by one.

use real_engine::prelude::*;

use crate::shape::{Face, Shape, Skin};

/// How many bricks, raw stones, slabs and boards one picture shows, along and across.
pub const BRICKS: [usize; 2] = [4, 8];
pub const BOULDERS: [usize; 2] = [4, 4];
pub const PAVING: [usize; 2] = [3, 4];
pub const BOARDS: usize = 8;
/// How long a picture of boards is, in meters.
const LONG_BOARD: f32 = 1.92;

/// Vertices are so far apart, for moss and shade.
const STEP: f32 = 0.4;
const MOST_STEPS: usize = 48;

fn steps(long: f32) -> usize {
    ((long / STEP).ceil() as usize).clamp(1, MOST_STEPS)
}

/// How round the edges are.
fn soft(size: Vec3) -> f32 {
    (size.min_element() * 0.08).min(0.03)
}

/// The four sides of a box that stands on the ground, and its lid and bottom. `along` says how
/// much of the picture a side shows by its length, and `across` how much all of its height does.
pub fn sides(
    shape: &mut Shape,
    skin: Skin,
    size: Vec3,
    along: impl Fn(f32) -> f32,
    across: f32,
    color: Vec3,
) {
    let half = size * 0.5;
    let soft = soft(size);
    // Around it from corner to corner, with the place in the picture.
    let mut ring: Vec<(Vec2, f32)> = Vec::new();
    // A corner never falls on a gap between two bricks.
    let mut start = 0.25 / BRICKS[0] as f32;
    let corners = [
        Vec2::new(-half.x, -half.z),
        Vec2::new(-half.x, half.z),
        Vec2::new(half.x, half.z),
        Vec2::new(half.x, -half.z),
    ];
    for side in 0..4 {
        let (from, to) = (corners[side], corners[(side + 1) % 4]);
        let long = from.distance(to);
        let shows = along(long);
        let count = steps(long);
        for step in 0..=count {
            let far = soft + (long - soft * 2.0) * step as f32 / count as f32;
            let part = far / long;
            ring.push((from.lerp(to, part), start + part * shows));
        }
        start += shows;
    }
    ring.push((ring[0].0, ring[0].1 + start - 0.25 / BRICKS[0] as f32));
    let rows = steps(size.y);
    let mut faces = Vec::new();
    for row in 0..rows {
        let part = |row: usize| row as f32 / rows as f32;
        for pair in ring.windows(2) {
            let corner = |(at, u): (Vec2, f32), up: f32| {
                let place = Vec3::new(at.x, up * size.y, at.y);
                // Darker where it meets the ground.
                let shade = 0.80 + 0.20 * (up * size.y / 0.5).min(1.0);
                (place, Vec2::new(u, (1.0 - up) * across), color * shade)
            };
            faces.push(Face {
                corners: [
                    corner(pair[0], part(row)),
                    corner(pair[1], part(row)),
                    corner(pair[1], part(row + 1)),
                    corner(pair[0], part(row + 1)),
                ],
            });
        }
    }
    for (y, up) in [(size.y, true), (0.0, false)] {
        let corner = |x: f32, z: f32| {
            let at = Vec3::new(x * (half.x - soft), y, z * (half.z - soft));
            let show = along(1.0);
            (at, Vec2::new(at.x, at.z) * show, color * 0.8)
        };
        let mut corners = [
            corner(-1.0, -1.0),
            corner(-1.0, 1.0),
            corner(1.0, 1.0),
            corner(1.0, -1.0),
        ];
        if !up {
            corners.reverse();
        }
        faces.push(Face { corners });
    }
    shape.faces(skin, &faces);
}

/// The width and length that a floor covers, and how thick it is.
pub struct Floor {
    pub low: Vec2,
    pub high: Vec2,
    pub top: f32,
    pub thick: f32,
    /// Left, right, front and back, where another one goes on.
    pub joined: [bool; 4],
}

/// The top of something with edges that bend down. `picture` gets a place on it, from 0 to 1 and
/// a little beyond where it bends down.
pub fn floor(
    shape: &mut Shape,
    skin: Skin,
    floor: Floor,
    picture: impl Fn(Vec2) -> Vec2,
    color: Vec3,
) {
    let long = floor.high - floor.low;
    let soft = soft(Vec3::new(long.x, floor.thick, long.y)).max(floor.thick * 0.12);
    // Places along one way: where it is, how far below the top, and where in the picture.
    let line = |low: f32, high: f32, joined: [bool; 2]| -> Vec<(f32, f32, f32)> {
        let edge = |joined: bool| if joined { 0.0 } else { soft };
        let (from, to) = (low + edge(joined[0]), high - edge(joined[1]));
        let count = steps(to - from);
        let mut all = Vec::new();
        if !joined[0] {
            all.push((low, floor.thick, low - floor.thick));
            all.push((low, soft, low));
        }
        all.extend((0..=count).map(|step| {
            let at = from + (to - from) * step as f32 / count as f32;
            (at, 0.0, at)
        }));
        if !joined[1] {
            all.push((high, soft, high));
            all.push((high, floor.thick, high + floor.thick));
        }
        all
    };
    let [left, right, front, back] = floor.joined;
    let wide = line(floor.low.x, floor.high.x, [left, right]);
    let deep = line(floor.low.y, floor.high.y, [front, back]);
    let mut faces = Vec::new();
    for x in wide.windows(2) {
        for z in deep.windows(2) {
            let corner = |x: (f32, f32, f32), z: (f32, f32, f32)| {
                let down = x.1.max(z.1);
                let at = Vec3::new(x.0, floor.top - down, z.0);
                let uv = picture((Vec2::new(x.2, z.2) - floor.low) / long);
                (at, uv, color)
            };
            faces.push(Face {
                corners: [
                    corner(x[0], z[0]),
                    corner(x[0], z[1]),
                    corner(x[1], z[1]),
                    corner(x[1], z[0]),
                ],
            });
        }
    }
    shape.faces(skin, &faces);
}

/// How much of the picture of boards a length shows.
pub fn along_boards(long: f32) -> f32 {
    long / LONG_BOARD
}

/// Puts what was built from single stones or boards into the place of the drawn ones, for the
/// low-poly look.
pub fn stand_in(shape: &mut Shape, built: Shape, skin: Skin) {
    for (own, mesh) in crate::shape::ALL.into_iter().zip(built.meshes) {
        let is_main = matches!(own, Skin::Stone | Skin::Rock | Skin::Wood);
        crate::wood::append(shape, mesh, if is_main { skin } else { own });
    }
}
