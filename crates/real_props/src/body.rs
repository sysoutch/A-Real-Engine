//! What a platform is made of below its topping: bricks, rough stones, earth,
//! wood or ice. It fills every size without stretching.

use real_engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::covering;
use crate::grown::rough;
use crate::shape::{noise, Face, Shape, Skin, Tone};
use crate::stone::{wall, Wall};
use crate::wood::{upright, wood_row};
use crate::Prop;

const UP: Vec3 = Vec3::Y;

/// What a block is made of below its topping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Body {
    #[default]
    Bricks,
    /// Large raw stones.
    Stone,
    /// With layers and small stones in it.
    Earth,
    /// Beams between posts.
    Wood,
    Ice,
}

impl Body {
    pub const ALL: [Self; 5] = [
        Self::Bricks,
        Self::Stone,
        Self::Earth,
        Self::Wood,
        Self::Ice,
    ];

    /// Its usual color.
    pub fn color(self) -> Vec3 {
        Vec3::from(match self {
            Self::Bricks => [0.46, 0.47, 0.52],
            Self::Stone => [0.36, 0.35, 0.36],
            Self::Earth => [0.27, 0.135, 0.058],
            Self::Wood => [0.36, 0.18, 0.065],
            Self::Ice => [0.10, 0.50, 0.80],
        })
    }
}

/// How many of a length fit.
fn fitting(length: f32, one: f32) -> usize {
    (length / one).round().clamp(1.0, 60.0) as usize
}

/// Fills a box that stands on the ground.
pub fn fill(shape: &mut Shape, prop: &Prop, size: Vec3) {
    match prop.body {
        Body::Bricks => stones(shape, prop, size, 0.4, false),
        Body::Stone => stones(shape, prop, size, 0.72, true),
        Body::Earth => earth(shape, prop, size),
        Body::Wood => wood(shape, prop, size),
        Body::Ice => ice(shape, prop, size),
    }
}

fn stones(shape: &mut Shape, prop: &Prop, size: Vec3, tall: f32, raw: bool) {
    let courses = match prop.parts {
        0 => fitting(prop.size.y, tall).min(40),
        count => count.min(40) as usize,
    };
    let bricks = match prop.bands {
        0 => {
            let wide = prop.size.y / courses as f32 * if raw { 1.5 } else { 2.0 };
            fitting(prop.size.x.max(prop.size.z), wide.max(0.3))
        }
        count => count as usize,
    };
    // Nobody waits for thousands.
    let bricks = bricks.min(500 / courses);
    let courses = Wall {
        size,
        courses,
        bricks,
        raw,
    };
    wall(shape, courses, prop.color);
}

fn earth(shape: &mut Shape, prop: &Prop, size: Vec3) {
    let half = Vec2::new(size.x, size.z) * 0.5;
    let start = shape.dice.between(0.0, 40.0);
    let deep = (size.min_element() * 0.09).min(0.13);
    let step = match shape.fine {
        true => 0.09f32.max(size.max_element() / 90.0),
        false => 0.36f32.max(size.max_element() / 24.0),
    };
    let rows = ((size.y / step).ceil() as usize).clamp(2, 60);
    // Dents go inward from every side a place is on, so corners stay closed.
    let place = |at: Vec3| {
        let up = at.y / size.y;
        let dent = 0.5 + 0.5 * rough(at * 1.9 + Vec3::splat(start));
        // Rain washed it out in some layers.
        let layer = 0.5 + 0.5 * (at.y * 9.0 + 1.6 * noise(at * 0.7 + Vec3::splat(start))).sin();
        let dent = deep * (0.62 * dent + 0.38 * layer) * (1.0 - up.powi(8));
        let side = |value: f32, most: f32| match value.abs() > most - 1e-4 {
            true => value - value.signum() * dent,
            false => value,
        };
        Vec3::new(side(at.x, half.x), at.y, side(at.z, half.y))
    };
    let color = prop.color;
    let paint = |at: Vec3| {
        let wave = at.y + 0.10 * noise(at * 0.8 + Vec3::splat(start));
        let layer = (wave * 4.4 + start).sin();
        let light = 1.0 + 0.34 * rough(at * 2.6) + 0.20 * layer;
        let warm = Vec3::new(1.0 + 0.10 * layer, 1.0, 1.0 - 0.12 * layer);
        color * light * warm * (0.72 + 0.28 * (at.y / size.y * 2.0).min(1.0))
    };
    let mut faces = Vec::new();
    for side in 0..4 {
        let turn = [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y][side];
        let out = Vec2::new(turn.y, -turn.x);
        let long = (turn.abs() * half).element_sum();
        let far = (out.abs() * half).element_sum();
        let steps = ((long * 2.0 / step).ceil() as usize).clamp(1, 90);
        let at = |along: usize, row: usize| {
            let along = long * (along as f32 / steps as f32 * 2.0 - 1.0);
            let flat = turn * along + out * far;
            let at = Vec3::new(flat.x, size.y * row as f32 / rows as f32, flat.y);
            place(at)
        };
        for along in 0..steps {
            for row in 0..rows {
                let corners = [
                    at(along, row),
                    at(along, row + 1),
                    at(along + 1, row + 1),
                    at(along + 1, row),
                ];
                let middle = paint(corners.iter().sum::<Vec3>() * 0.25);
                let color = |at: Vec3| if shape.fine { paint(at) } else { middle };
                faces.push(Face {
                    corners: corners.map(|at| (at, Vec2::new(at.x + at.z, at.y), color(at))),
                });
            }
        }
    }
    shape.faces(Skin::Soft, &faces);
    // Below its topping it is closed.
    let lid = Vec3::new(size.x - deep, 0.04, size.z - deep);
    let tone = Tone::new(Skin::Soft, color * 0.8).edge(0.0);
    shape.board(lid, 1, tone, |at| UP * (size.y - 0.02) + at);
    // Small stones look out of it.
    let area = (size.x + size.z) * 2.0 * size.y;
    let count = (area * 1.1).clamp(3.0, 60.0) * if shape.fine { 1.0 } else { 0.5 };
    for _ in 0..count as usize {
        let part = shape.dice.roll();
        let at = crate::stone::around(half - Vec2::splat(deep * 0.55), part);
        let wide = shape.dice.between(0.07, 0.19).min(size.y * 0.3);
        let up = shape.dice.between(0.12, 0.82) * size.y;
        let stone = Vec3::new(wide, wide * 0.72, wide * 0.8);
        let cuts = shape.block_cuts(stone, 0.35, 6);
        let turn = Quat::from_rotation_y(shape.dice.about(3.0));
        let light = shape.dice.between(0.75, 1.2);
        let gray = Vec3::new(0.40, 0.37, 0.34) * light;
        let detail = shape.many(4, 1);
        shape.stone(
            stone,
            &cuts,
            wide * 0.16,
            detail,
            Skin::Stone,
            |_, _, near| gray * (1.0 + 0.3 * near),
            |local| at + UP * up + turn * local,
        );
    }
}

fn wood(shape: &mut Shape, prop: &Prop, size: Vec3) {
    let post = (size.min_element() * 0.2).clamp(0.05, 0.24);
    let rows = match prop.parts {
        0 => fitting(size.y, 0.3).min(40),
        count => count.min(40) as usize,
    };
    let core = size - Vec3::new(post, 0.02, post);
    // The boards between the posts.
    if shape.fine {
        let across = rows as f32 / covering::BOARDS as f32;
        let color = prop.color * 1.25;
        let along = covering::along_boards;
        covering::sides(shape, Skin::Boards, core, along, across, color);
    } else {
        let mut built = Shape::new(false, prop.seed);
        let dark = Tone::new(Skin::Wood, prop.color * 0.18).edge(0.0);
        built.board(core, 1, dark, |at| UP * size.y * 0.5 + at);
        covering::stand_in(shape, built, Skin::Boards);
    }
    let half = size * 0.5;
    for side in 0..4 {
        let around = Quat::from_rotation_y(side as f32 * std::f32::consts::FRAC_PI_2);
        let (long, far) = match side % 2 {
            0 => (size.x, half.z),
            _ => (size.z, half.x),
        };
        // Long sides are put together from beams of a usual length.
        let posts = match prop.bands {
            0 => fitting(long, 2.2),
            count => count.min(40) as usize,
        };
        let one = long / posts as f32;
        for beam in 0..posts {
            let x = -half_of(long) + one * (beam as f32 + 0.5);
            let middle = around * Vec3::new(x, size.y * 0.5, -(far - post * 0.42));
            let wide = Vec3::new(one - post * 0.7, size.y, post * 0.5);
            if !shape.fine {
                wood_row(shape, prop, middle, wide, around, rows);
            }
            let x = x - one * 0.5;
            let is_corner = beam == 0;
            let inward = if is_corner { post * 0.5 } else { 0.0 };
            let at = around * Vec3::new(x + inward, size.y * 0.5, -(far - post * 0.5));
            let light = 0.80 + shape.dice.about(0.08);
            let tone = prop.wood(prop.color, light);
            shape.plank(at, Vec3::new(size.y, post, post), upright(), tone);
        }
    }
}

fn half_of(long: f32) -> f32 {
    long * 0.5
}

fn ice(shape: &mut Shape, prop: &Prop, size: Vec3) {
    let least = size.min_element();
    let frost = prop.accent;
    let color = prop.color;
    // Large ones are blocks side by side, with frozen gaps between them.
    let many = |long: f32| (long / (least * 2.4).max(2.6)).round().max(1.0) as usize;
    let (wide, deep) = (many(size.x), many(size.z));
    let one = Vec3::new(size.x / wide as f32, size.y, size.z / deep as f32);
    for x in 0..wide {
        for z in 0..deep {
            let inside = x > 0 && x + 1 < wide && z > 0 && z + 1 < deep;
            if inside && prop.top != crate::Topping::Bare {
                continue;
            }
            let middle = Vec3::new(
                one.x * (x as f32 + 0.5) - size.x * 0.5,
                size.y * 0.5,
                one.z * (z as f32 + 0.5) - size.z * 0.5,
            );
            let cuts = shape.block_cuts(one, 0.012, 7);
            let detail = shape.many(10, 3);
            let fine = shape.fine;
            // The picture brings the cracks, and the mesh the light.
            shape.stone(
                one,
                &cuts,
                least * 0.06,
                detail,
                Skin::Ice,
                |at, normal, near| {
                    let up = 0.90 + 0.16 * normal.y + 0.45 * (at.y / size.y);
                    let bright = color * if fine { 2.3 } else { 1.0 };
                    let plate = if fine {
                        0.0
                    } else {
                        0.35 * noise((middle + at) * 4.0 / least)
                    };
                    (bright * (up + plate)).lerp(frost, near * 0.55)
                },
                |at| middle + at,
            );
        }
    }
}
