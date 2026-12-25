//! A ball full of spikes with an angry face. The ball rolls, and the face stays
//! upright. It is described as 1.12 meters large and looks to negative Z.

use std::f32::consts::PI;

use real_engine::prelude::*;

use super::body::Body;
use super::Figure;
use crate::shape::{noise, Shape, Skin};

pub const TALL: f32 = 1.12;
pub const BONES: [&str; 2] = ["Ball", "Face"];
pub const MIDDLE: Vec3 = Vec3::new(0.0, 0.56, 0.0);
const RADIUS: f32 = 0.425;

pub fn build(figure: &Figure, fine: bool) -> Body {
    let mut body = Body::new(fine);
    let mut shape = Shape::new(fine, figure.seed);
    let (color, accent) = (figure.color, figure.accent);
    let detail = shape.many(18, 7);
    shape.ball(MIDDLE, Vec3::splat(RADIUS), detail, Skin::Paint, color);
    shape.tint(Skin::Paint, 0, |at, _, color| {
        color * (1.0 + 0.22 * noise(at * 5.0))
    });
    let count = 52;
    for spike in 0..count {
        let up = 1.0 - (spike as f32 + 0.5) / count as f32 * 2.0;
        let turn = spike as f32 * 2.399_963;
        let out = (1.0 - up * up).sqrt();
        let way = Vec3::new(out * turn.cos(), up, out * turn.sin());
        let long = TALL * 0.5 - RADIUS;
        // Skin is pulled up around its foot.
        let line = [
            (-0.10, 1.0),
            (0.10, 0.72),
            (0.22, 0.58),
            (0.60, 0.33),
            (0.90, 0.13),
            (1.0, 0.0),
        ];
        let line = line.map(|(up, out)| (up * long, out * 0.062));
        let line = if fine {
            &line[..]
        } else {
            &[line[0], line[5]][..]
        };
        let turn = Quat::from_rotation_arc(Vec3::Y, way);
        let foot = MIDDLE + way * RADIUS;
        let sides = shape.many(12, 5);
        let last = line.len() - 2;
        shape.turned(foot, turn, line, sides, Skin::Paint, |row, _| match row {
            0 if last > 0 => color.lerp(accent, 0.12),
            1 => accent * Vec3::new(0.80, 0.62, 0.48),
            _ => accent,
        });
    }
    body.hard(shape, 0);

    let mut shape = Shape::new(fine, figure.seed);
    let detail = shape.many(14, 8);
    for sign in [-1.0, 1.0] {
        let at = MIDDLE + Vec3::new(sign * 0.150, 0.175, -0.420);
        let white = Vec3::new(0.86, 0.86, 0.84);
        shape.ball(
            at,
            Vec3::new(0.158, 0.165, 0.150),
            detail,
            Skin::Paint,
            white,
        );
        // Both look at whoever is in front.
        let way = Vec3::new(-sign * 0.24, -0.10, -1.0).normalize();
        let turn = Quat::from_rotation_arc(Vec3::Y, way);
        for (size, off, color) in [
            (0.082, 0.126, Vec3::new(0.012, 0.010, 0.012)),
            (0.026, 0.158, Vec3::splat(0.95)),
        ] {
            let shift = if size < 0.05 {
                Vec3::new(0.026, 0.034, 0.0)
            } else {
                Vec3::ZERO
            };
            let line: Vec<(f32, f32)> = (0..=5)
                .map(|row| {
                    let up = row as f32 / 5.0 * PI * 0.5;
                    (up.sin() * size * 0.36, up.cos() * size)
                })
                .collect();
            let line = if fine {
                line
            } else {
                vec![
                    (-size * 0.5, size),
                    (size * 0.30, size * 0.92),
                    (size * 0.45, 0.0),
                ]
            };
            let sides = shape.many(18, 7);
            shape.turned(
                at + way * off + shift,
                turn,
                &line,
                sides,
                Skin::Paint,
                |_, _| color,
            );
        }
    }
    // One brow for both eyes.
    let brow = color * 1.5 + Vec3::new(0.05, 0.0, 0.0);
    let steps = shape.many(16, 4);
    let line: Vec<(Vec3, f32)> = (0..=steps)
        .map(|step| {
            let side = step as f32 / steps as f32 * 2.0 - 1.0;
            let part = side.abs();
            // Round where both sides meet, and at the ends.
            let bend = (part * part + 0.010).sqrt() - 0.05;
            let at = Vec3::new(0.290 * side, 0.232 + 0.180 * bend, -0.565 + 0.095 * part);
            let round = (1.0 - part.powi(10)).max(0.0).sqrt();
            (MIDDLE + at, (0.052 - 0.014 * part) * (0.35 + 0.65 * round))
        })
        .collect();
    let sides = shape.many(12, 6);
    shape.tube(&line, sides, Skin::Paint, |_| brow);
    body.hard(shape, 1);
    body
}
