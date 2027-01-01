//! A ball full of spikes behind a mask of iron. The ball rolls, and the mask stays
//! upright. It is described as 1.12 meters large and looks to negative Z.

use std::f32::consts::{PI, TAU};

use real_engine::prelude::*;

use super::body::Body;
use super::dress::Stuff;
use super::Figure;
use crate::shape::{noise, Shape, Skin};

pub const TALL: f32 = 1.12;
pub const BONES: [&str; 2] = ["Ball", "Face"];
pub const MIDDLE: Vec3 = Vec3::new(0.0, 0.56, 0.0);
const RADIUS: f32 = 0.425;

pub fn build(figure: &Figure, fine: bool) -> Body {
    let mut body = Body::new(fine);
    body.all_of(Stuff::Shell);
    let mut shape = Shape::new(fine, figure.seed);
    let (color, accent) = (figure.color, figure.accent);
    let detail = shape.many(18, 7);
    shape.ball(MIDDLE, Vec3::splat(RADIUS), detail, Skin::Paint, color);
    shape.tint(Skin::Paint, 0, |at, _, color| {
        color * (1.0 + 0.22 * noise(at * 5.0))
    });
    // Broad studs in rings from pole to pole, each with six sides.
    let long = TALL * 0.5 - RADIUS;
    for (row, count) in [1usize, 6, 10, 12, 10, 6, 1].into_iter().enumerate() {
        let up = PI * (row as f32 / 6.0 - 0.5);
        for stud in 0..count {
            let turn = (stud as f32 + 0.5 * (row % 2) as f32) / count as f32 * TAU;
            let way = Vec3::new(turn.cos() * up.cos(), up.sin(), turn.sin() * up.cos());
            let foot = MIDDLE + way * RADIUS;
            let turn = Quat::from_rotation_arc(Vec3::Y, way);
            let collar = [(-0.03, 0.100), (0.016, 0.092), (0.016, 0.050)];
            let sides = shape.many(16, 6);
            shape.turned(foot, turn, &collar, sides, Skin::Paint, |row, _| {
                color * [0.42, 0.55][row]
            });
            let mut own = Shape::new(true, 0);
            let line = [(0.0, 0.074), (long * 0.45, 0.056), (long, 0.0)];
            own.turned(foot, turn, &line, 6, Skin::Paint, |row, side| {
                accent * [0.62, 1.0][row] * [1.0, 0.80, 0.92][side % 3]
            });
            let mesh = own.meshes[Skin::Paint as usize].faceted();
            crate::wood::append(&mut shape, mesh, Skin::Paint);
        }
    }
    body.hard(shape, 0);

    body.made_of(Stuff::Smooth);
    // A mask of iron in front of it, bent like the ball.
    let mut shape = Shape::new(fine, figure.seed);
    let on = |x: f32, y: f32, out: f32| {
        let far = 0.572 + out;
        let (side, up) = (x * 0.55, 0.40 + y * 0.36);
        MIDDLE + Vec3::new(side.sin() * up.cos(), up.sin(), -side.cos() * up.cos()) * far
    };
    let iron = Vec3::new(0.085, 0.080, 0.105);
    // Its upper edge has two horns, and the lower one a chin.
    let high = |x: f32| 0.74 + 0.34 * x.abs().powf(1.6) - 0.10 * (x * PI * 0.5).cos();
    let low = |x: f32| -0.98 + 0.62 * x.abs().powf(2.4);
    let mask = |u: f32, v: f32| {
        let x = u * 2.0 - 1.0;
        on(x, high(x) + (low(x) - high(x)) * v, 0.0)
    };
    let grid = if fine { (30, 14) } else { (10, 4) };
    shape.sheet(grid, false, 0.020, Skin::Iron, mask, |_, up| {
        iron * if up { 1.0 } else { 0.5 }
    });
    // A rim around it.
    let steps = shape.many(24, 8);
    let edge = |x: f32, up: bool| on(x, if up { high(x) } else { low(x) }, 0.006);
    let mut rim: Vec<(Vec3, f32)> = Vec::new();
    for up in [true, false] {
        for step in 0..=steps {
            let x = step as f32 / steps as f32 * 2.0 - 1.0;
            rim.push((edge(if up { x } else { -x }, up), 0.017));
        }
    }
    rim.push(rim[0]);
    let sides = shape.many(8, 4);
    shape.tube(&rim, sides, Skin::Iron, |_| iron * 2.4);
    // Eyes that glow through slits. Outside they reach up higher.
    let light = Vec3::new(1.0, 0.62, 0.08);
    for sign in [-1.0f32, 1.0] {
        let slit = |grow: f32, out: f32| {
            move |u: f32, v: f32| {
                let u = if sign > 0.0 { u } else { 1.0 - u };
                let part = u * (1.0 + 2.0 * grow) - grow;
                let x = sign * (0.13 + 0.62 * part);
                let upper = 0.13 + 0.42 * part + grow;
                let lower = -0.13 + 0.30 * part * part - grow;
                on(x, upper + (lower - upper) * v, out)
            }
        };
        let grid = if fine { (12, 5) } else { (3, 1) };
        shape.sheet(
            grid,
            false,
            0.006,
            Skin::Paint,
            slit(0.09, 0.022),
            |_, _| Vec3::splat(0.010),
        );
        shape.sheet(grid, false, 0.008, Skin::Glow, slit(0.0, 0.030), |_, _| {
            light
        });
    }
    // A mouth with a zigzag of teeth.
    let teeth = 9;
    let line: Vec<(Vec3, f32)> = (0..=teeth)
        .map(|tooth| {
            let x = tooth as f32 / teeth as f32 * 2.0 - 1.0;
            let bend = 0.12 * x * x;
            let y = -0.52 + bend + if tooth % 2 == 0 { 0.085 } else { -0.085 };
            (on(x * 0.50, y, 0.024), 0.0125)
        })
        .collect();
    shape.tube(&line, sides, Skin::Glow, |_| light * 0.9);
    for (x, y) in [(-0.80, 0.62), (0.80, 0.62), (0.0, 0.46), (0.0, -0.80)] {
        let at = on(x, y, 0.018);
        shape.nail(at, (at - MIDDLE).normalize(), 0.020, Skin::Iron, iron * 3.4);
    }
    body.hard(shape, 1);
    body
}
