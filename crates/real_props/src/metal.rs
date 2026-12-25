//! Turned, cast and forged things: drums, dominoes, coins, torches and spikes.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use real_engine::prelude::*;

use crate::build::{Motion, Piece, Solid};
use crate::grown::rough;
use crate::shape::{Shape, Skin, Tone};
use crate::wood::{append, rope};
use crate::Prop;

const UP: Vec3 = Vec3::Y;

/// Around something round that stands on the ground.
fn round_hull(size: Vec3, line: &[(f32, f32)]) -> Solid {
    let mut points = Vec::new();
    for &(up, out) in line {
        for side in 0..12 {
            let turn = side as f32 / 12.0 * TAU;
            let half = size * 0.5 * out;
            points.push(Vec3::new(
                turn.cos() * half.x,
                up * size.y,
                turn.sin() * half.z,
            ));
        }
    }
    Solid::Hull(points)
}

pub fn drum(prop: &Prop) -> Vec<Piece> {
    let size = prop.size;
    let ribs = prop.bands.min(8) as usize;
    let wall = 0.93;
    // The outline: a rolled edge at both ends, and ribs around it.
    let build = |fine: bool| {
        let mut shape = Shape::new(fine, prop.seed);
        let mut line = vec![(0.03, 0.0), (0.03, 0.86), (0.0, 0.90), (0.0, 0.975)];
        line.extend(match fine {
            true => vec![(0.012, 1.0), (0.034, 0.99), (0.046, wall)],
            false => vec![(0.045, 1.0), (0.05, wall)],
        });
        for rib in 0..ribs {
            let up = (rib as f32 + 1.0) / (ribs as f32 + 1.0);
            let rib = [
                (-0.050, wall),
                (-0.036, wall),
                (-0.018, 0.982),
                (0.0, 0.995),
                (0.018, 0.982),
                (0.036, wall),
                (0.050, wall),
            ];
            let rib = if fine { &rib[..] } else { &rib[2..5] };
            line.extend(rib.iter().map(|(more, out)| (up + more, *out)));
        }
        line.extend(match fine {
            true => vec![(0.954, wall), (0.966, 0.99), (0.988, 1.0)],
            false => vec![(0.95, wall), (0.955, 1.0)],
        });
        line.extend([(1.0, 0.975), (1.0, 0.90), (0.972, 0.86), (0.972, 0.0)]);
        let sides = shape.many(40, 12);
        let last = line.len() - 1;
        let place =
            |up: f32, out: Vec2| Vec3::new(out.x * size.x * 0.5, up * size.y, out.y * size.z * 0.5);
        let is_rib = |up: f32| {
            let near = up * (ribs as f32 + 1.0);
            near > 0.5 && near < ribs as f32 + 0.5 && (near - near.round()).abs() < 0.05
        };
        let mark = shape.mark(Skin::Paint);
        // A stripe between two ribs, if there are so many.
        let stripe = |up: f32| {
            let field = (up * (ribs as f32 + 1.0)).floor();
            prop.parts > 0 && field == (ribs as f32 * 0.5).floor() && ribs.is_multiple_of(2)
        };
        shape.lathe(
            &line,
            sides,
            Skin::Paint,
            |row, _| {
                let middle = (line[row].0 + line[row + 1].0) * 0.5;
                let is_wall = line[row].1 == wall && line[row + 1].1 == wall;
                match () {
                    _ if row < 3 || row + 4 > last => prop.color * 0.72,
                    _ if stripe(middle) && is_wall && row > 5 => prop.accent,
                    _ if is_rib(middle) => prop.color * 1.25,
                    _ => prop.color,
                }
            },
            place,
        );
        // Dirt from the ground.
        shape.tint(Skin::Paint, mark, |at, _, color| {
            let low = 1.0 - (at.y / size.y * 4.0).min(1.0);
            color * (1.0 - low * 0.35)
        });
        // The outline once more, for what lies on it.
        let radius = |up: f32| {
            let pair = line
                .windows(2)
                .skip(3)
                .find(|pair| pair[0].0 <= up && up <= pair[1].0);
            pair.map_or(wall, |pair| {
                let part = (up - pair[0].0) / (pair[1].0 - pair[0].0).max(1e-4);
                pair[0].1 + (pair[1].1 - pair[0].1) * part
            })
        };
        // Bare metal where the paint is gone, with rust around it.
        let count = shape.many((prop.wear * 34.0) as usize, (prop.wear * 12.0) as usize);
        for spot in 0..count {
            let turn = shape.dice.between(0.0, TAU);
            // Most of them are where it bumps into things.
            let up = match spot % 4 {
                0 => shape.dice.between(0.06, 0.16),
                1 if ribs > 0 => {
                    let rib = (shape.dice.roll() * ribs as f32).floor() + 1.0;
                    rib / (ribs as f32 + 1.0) + shape.dice.about(0.02)
                }
                2 => shape.dice.between(0.85, 0.95),
                _ => shape.dice.between(0.1, 0.9),
            };
            let large = shape.dice.between(0.3, 1.0).powi(2) * 0.17;
            let (across, tall) = (
                large * shape.dice.between(0.8, 1.7),
                large * shape.dice.between(0.5, 1.0),
            );
            let detail = shape.many(18, 7);
            let layers = [
                (
                    1.28,
                    0.0016,
                    Skin::Paint,
                    prop.color * 0.30 + Vec3::new(0.035, 0.012, 0.003),
                ),
                (1.0, 0.0034, Skin::Iron, Vec3::new(0.42, 0.44, 0.47)),
            ];
            let before = shape.dice.clone();
            for (grown, lift, skin, color) in layers {
                // The same outline for both.
                shape.dice = before.clone();
                shape.patch(0.42, detail, skin, color, |out, high| {
                    let up = (up + out.y * tall * grown).clamp(0.05, 0.95);
                    let turn = turn + out.x * across * grown * 2.0;
                    let far = radius(up);
                    let lift = lift * high.max(0.0) * 2.0;
                    Vec3::new(
                        turn.cos() * (size.x * 0.5 * far + lift),
                        up * size.y,
                        turn.sin() * (size.z * 0.5 * far + lift),
                    )
                });
            }
        }
        // Two plugs in its lid.
        for (at, large) in [
            (Vec2::new(0.45, 0.25), 0.105),
            (Vec2::new(-0.5, -0.2), 0.065),
        ] {
            let foot = place(0.970, at);
            let radius = size.x * large;
            let steel = Vec3::new(0.26, 0.28, 0.31);
            let line = [
                (0.0, 1.0),
                (0.014, 1.0),
                (0.018, 0.86),
                (0.018, 0.55),
                (0.034, 0.5),
                (0.034, 0.0),
            ];
            let line = line.map(|(up, out)| (up * size.y, out * radius));
            let sides = shape.many(16, 6);
            shape.turned(foot, Quat::IDENTITY, &line, sides, Skin::Iron, |_, _| steel);
        }
        shape.done(Some(0.0))
    };
    let solid = round_hull(size, &[(0.0, 1.0), (1.0, 1.0)]);
    vec![Piece::still("Body", build(true), build(false)).solid(vec![solid])]
}

/// Where the dots of a number are, up to 6.
fn dots(number: u32) -> &'static [(f32, f32)] {
    const L: f32 = -1.0;
    match number {
        0 => &[],
        1 => &[(0.0, 0.0)],
        2 => &[(L, 1.0), (1.0, L)],
        3 => &[(L, 1.0), (0.0, 0.0), (1.0, L)],
        4 => &[(L, 1.0), (1.0, 1.0), (L, L), (1.0, L)],
        5 => &[(L, 1.0), (1.0, 1.0), (0.0, 0.0), (L, L), (1.0, L)],
        _ => &[(L, 1.0), (1.0, 1.0), (L, 0.0), (1.0, 0.0), (L, L), (1.0, L)],
    }
}

pub fn domino(prop: &Prop) -> Vec<Piece> {
    let size = prop.size;
    let build = |fine: bool| {
        let mut shape = Shape::new(fine, prop.seed);
        let middle = UP * size.y * 0.5;
        let tone = Tone::new(Skin::Paint, prop.color).edge(0.12);
        shape.board(size, 1, tone, |at| middle + at);
        // A darker layer in the middle, as real ones have.
        let inner = Tone::new(Skin::Paint, prop.accent * 1.6).edge(0.0);
        let core = size * Vec3::new(1.006, 1.004, 0.20);
        shape.board(core, 1, inner, |at| middle + at);
        let dark = Tone::new(Skin::Paint, prop.accent).edge(0.0);
        for sign in [-1.0, 1.0] {
            let out = Vec3::Z * sign;
            let front = middle + out * size.z * 0.5;
            let turn = Quat::from_rotation_arc(UP, out);
            let line = Vec3::new(size.x * 0.74, size.y * 0.016, size.z * 0.05);
            shape.board(line, 1, dark, |at| front + at);
            let gold = Vec3::new(0.90, 0.56, 0.10);
            shape.nail(front, out, size.x * 0.075, Skin::Gold, gold);
            for (number, up) in [(prop.parts, 0.25), (prop.bands, -0.25)] {
                for (x, y) in dots(number) {
                    let place = Vec3::new(x * size.x * 0.235, (up + y * 0.135) * size.y, 0.0);
                    let large = size.x * 0.082;
                    // A dent with a rim.
                    let pip = [
                        (0.0, 1.10),
                        (0.10, 1.04),
                        (0.07, 0.9),
                        (0.03, 0.5),
                        (0.02, 0.0),
                    ];
                    let pip = pip.map(|(up, out)| (up * large, out * large));
                    let pip = if shape.fine {
                        &pip[..]
                    } else {
                        &[(0.0, large), (large * 0.12, 0.0)][..]
                    };
                    let sides = shape.many(20, 7);
                    shape.turned(front + place, turn, pip, sides, Skin::Paint, |_, _| {
                        prop.accent
                    });
                }
            }
        }
        shape.done(Some(0.0))
    };
    let solid = Solid::Box(size, UP * size.y * 0.5);
    vec![Piece::still("Body", build(true), build(false)).solid(vec![solid])]
}

pub fn coin(prop: &Prop) -> Vec<Piece> {
    let half = prop.size * 0.5;
    let build = |fine: bool| {
        let mut shape = Shape::new(fine, prop.seed);
        let line = [
            (-0.45, 0.0),
            (-0.45, 0.70),
            (-0.62, 0.735),
            (-0.94, 0.77),
            (-1.0, 0.80),
            (-1.0, 0.90),
            (-0.86, 0.965),
            (-0.5, 1.0),
        ];
        let plain = [
            (-0.45, 0.0),
            (-0.45, 0.70),
            (-1.0, 0.77),
            (-1.0, 0.90),
            (-0.7, 1.0),
        ];
        let line = if fine { &line[..] } else { &plain[..] };
        let back = line.iter().rev().map(|(up, out)| (-up, *out));
        let line: Vec<(f32, f32)> = line.iter().copied().chain(back).collect();
        let sides = shape.many(56, 14);
        let last = line.len() - 2;
        let color = |row: usize, _: usize| match row.min(last - row) {
            0 => prop.color * 0.84,
            1 | 2 => prop.color * 0.62,
            _ => prop.color,
        };
        shape.lathe(&line, sides, Skin::Gold, color, |up, out| {
            Vec3::new(out.x, out.y, -up) * half
        });
        let points = prop.parts.clamp(3, 12) as usize;
        for sign in [-1.0, 1.0] {
            // A star with sharp edges.
            let mut star = Shape::new(true, 0);
            let at = |step: usize, out: f32, up: f32| {
                let turn = step as f32 / points as f32 * PI + FRAC_PI_2;
                Vec3::new(turn.cos() * out * sign, turn.sin() * out, sign * up) * half
            };
            for step in 0..points * 2 {
                let far = |step: usize| if step.is_multiple_of(2) { 0.60 } else { 0.29 };
                let next = step + 1;
                let (a, b) = (at(step, far(step), 0.62), at(next, far(next), 0.62));
                let (low_a, low_b) = (
                    at(step, far(step) * 1.06, 0.4),
                    at(next, far(next) * 1.06, 0.4),
                );
                star.triangle(Skin::Gold, [at(0, 0.0, 1.12), a, b], prop.accent);
                star.triangle(Skin::Gold, [a, low_a, low_b], prop.color * 0.6);
                star.triangle(Skin::Gold, [a, low_b, b], prop.color * 0.6);
            }
            append(
                &mut shape,
                star.meshes[Skin::Gold as usize].faceted(),
                Skin::Gold,
            );
        }
        shape.done(None)
    };
    let mut points = Vec::new();
    for side in 0..12 {
        let turn = side as f32 / 12.0 * TAU;
        for sign in [-1.0, 1.0] {
            points.push(Vec3::new(turn.cos(), turn.sin(), sign) * half);
        }
    }
    vec![Piece::still("Body", build(true), build(false)).solid(vec![Solid::Hull(points)])]
}

/// Embers and dark coals in a round bowl.
pub fn coals(shape: &mut Shape, at: Vec3, wide: f32, heap: f32) {
    let glow = Vec3::new(1.0, 0.30, 0.04);
    let sides = shape.many(16, 8);
    let line = [(0.0, wide), (heap * 0.55, wide * 0.55), (heap * 0.65, 0.0)];
    shape.turned(at, Quat::IDENTITY, &line, sides, Skin::Glow, |_, _| glow);
    let count = shape.many(17, 9);
    for coal in 0..count {
        let far = ((coal as f32 + 0.5) / count as f32).sqrt() * wide * 0.86;
        let turn = coal as f32 * 2.4;
        let up = heap * (0.92 - 0.72 * (far / wide).powi(2));
        let place = at + Vec3::new(turn.cos() * far, up * 0.8, turn.sin() * far);
        let large = wide * shape.dice.between(0.30, 0.42);
        let size = Vec3::new(large, large * 0.8, large * 0.9);
        let cuts = shape.block_cuts(size, 0.3, 5);
        let spin = Quat::from_rotation_y(turn * 1.7) * Quat::from_rotation_x(turn);
        let light = coal % 4 == 1;
        let (skin, color) = match light {
            true => (Skin::Glow, Vec3::new(0.9, 0.22, 0.03)),
            false => (Skin::Stone, Vec3::new(0.045, 0.035, 0.035)),
        };
        let detail = shape.many(3, 1);
        shape.stone(
            size,
            &cuts,
            large * 0.12,
            detail,
            skin,
            |_, _, near| color * (1.0 + near),
            |at| place + spin * at,
        );
    }
}

pub fn torch(prop: &Prop) -> Vec<Piece> {
    let size = prop.size;
    let build = |fine: bool| {
        let mut shape = Shape::new(fine, prop.seed);
        let half = size * 0.5;
        // It leans to the front, away from its wall.
        let head = size.x * 0.5;
        let (from, to) = match prop.metal {
            true => (
                Vec3::new(0.0, size.x * 0.12, half.z * 0.42),
                Vec3::new(0.0, size.y, -half.z + head),
            ),
            false => (Vec3::ZERO, Vec3::new(0.0, size.y, 0.0)),
        };
        let (long, way) = ((to - from).length(), (to - from).normalize());
        let turn = Quat::from_rotation_arc(UP, way);
        let thick = size.x * 0.155;
        let sides = shape.many(14, 6);
        let bump = shape.dice.between(0.0, 9.0);
        let mut line = vec![
            (-0.01, 0.0),
            (0.0, thick * 0.9),
            (long * 0.02, thick * 1.12),
            (long * 0.06, thick * 1.05),
        ];
        for step in 1..8 {
            let part = step as f32 / 8.0;
            let uneven = 1.0 + 0.06 * (part * 14.0 + bump).sin();
            line.push((
                long * (0.06 + 0.66 * part),
                thick * (0.92 + 0.28 * part) * uneven,
            ));
        }
        let shade =
            |row: usize, side: usize| prop.color * [1.0, 0.86, 1.1][(side / 2 + row / 3) % 3];
        shape.turned(from, turn, &line, sides, Skin::Wood, shade);
        // Cord around the grip.
        for ring in 0..shape.many(5, 2) {
            let at =
                from + way * long * (0.10 + ring as f32 * 0.028 * if fine { 1.0 } else { 2.4 });
            let count = shape.many(14, 6);
            rope(&mut shape, count, thick * 0.24, prop.accent * 0.8, |part| {
                let (sin, cos) = (part * TAU).sin_cos();
                at + turn * Vec3::new(cos, 0.0, sin) * thick * 1.08
            });
        }
        // Cloth wound around the head, in slanted turns.
        let (low, high) = (long * 0.60, long * 0.93);
        let turns = shape.many(5, 3);
        for wrap in 0..turns {
            let part = wrap as f32 / turns as f32;
            let up = low + (high - low) * part;
            let tall = (high - low) / turns as f32 * 1.35;
            let far = head * (0.52 + 0.40 * (part + 0.1).sqrt());
            let tilt = Quat::from_rotation_x(shape.dice.about(0.14))
                * Quat::from_rotation_z(shape.dice.about(0.14));
            let line = [
                (0.0, far * 0.6),
                (tall * 0.12, far * 0.92),
                (tall * 0.5, far),
                (tall * 0.9, far * 0.96),
                (tall, far * 0.55),
            ];
            let light = [1.0, 0.82, 1.1][wrap % 3];
            let burnt = Vec3::splat(0.05).lerp(prop.accent, (1.35 - part).clamp(0.0, 1.0));
            shape.turned(
                from + way * up,
                turn * tilt,
                &line,
                sides,
                Skin::Soft,
                |row, _| burnt * light * [0.55, 1.0, 1.05, 0.6][row],
            );
        }
        let iron = Vec3::new(0.10, 0.11, 0.13);
        // Hoops and prongs hold it.
        for (up, wide) in [(0.62, 0.80), (0.86, 1.03)]
            .into_iter()
            .take(prop.bands.min(2) as usize)
        {
            let wide = head * wide;
            let tall = size.y * 0.035;
            let line = [
                (0.0, wide * 0.93),
                (0.0, wide),
                (tall, wide),
                (tall, wide * 0.93),
            ];
            shape.turned(
                from + way * long * up,
                turn,
                &line,
                sides,
                Skin::Iron,
                |_, _| iron,
            );
        }
        for prong in 0..prop.parts.min(12) {
            let around = prong as f32 / prop.parts as f32 * TAU;
            let out = Vec3::new(around.cos(), 0.0, around.sin());
            let at = |up: f32, far: f32| from + turn * (out * head * far + UP * long * up);
            let line = [
                (at(0.62, 0.80), 0.11),
                (at(0.86, 1.02), 0.11),
                (at(0.95, 0.99), 0.095),
                (at(1.0, 0.86), 0.03),
            ];
            let line = line.map(|(at, thick)| (at, thick * head));
            let sides = shape.many(6, 3);
            shape.tube(&line, sides, Skin::Iron, |row| iron * [1.0, 1.0, 1.5][row]);
        }
        if prop.filled {
            coals(
                &mut shape,
                from + way * long * 0.91,
                head * 0.80,
                head * 0.42,
            );
        }
        if prop.metal {
            // A plate for the wall, with an arm that ends in a ring.
            let plate = Vec3::new(size.y * 0.40, size.z * 0.055, size.x * 0.52);
            let middle = Vec3::new(0.0, size.y * 0.40, half.z - plate.y * 0.5);
            let tone = prop.iron(iron);
            shape.board(plate, 1, tone, |at| middle + Vec3::new(at.z, at.x, at.y));
            for up in [-0.36, 0.36] {
                let at = middle + Vec3::new(0.0, up * plate.x, -plate.y * 0.5);
                shape.nail(at, Vec3::NEG_Z, size.x * 0.075, Skin::Iron, iron * 2.4);
            }
            let on = |part: f32| from + (to - from) * part;
            for part in [0.30, 0.50] {
                let ring = on(part);
                let count = shape.many(18, 7);
                let line: Vec<(Vec3, f32)> = (0..=count)
                    .map(|step| {
                        let (sin, cos) = (step as f32 / count as f32 * TAU).sin_cos();
                        (
                            ring + turn * Vec3::new(cos, 0.0, sin) * thick * 1.32,
                            thick * 0.26,
                        )
                    })
                    .collect();
                let around = shape.many(6, 3);
                shape.tube(&line, around, Skin::Iron, |_| iron * 1.2);
                let start = ring + Vec3::Z * thick * 1.3;
                let end = Vec3::new(0.0, ring.y - size.y * 0.02, middle.z);
                let dip = UP * size.y * 0.045;
                let arm = [(start, 1.0), (start.lerp(end, 0.5) - dip, 1.15), (end, 1.4)];
                let arm = arm.map(|(at, wide)| (at, thick * 0.30 * wide));
                shape.tube(&arm, around, Skin::Iron, |_| iron);
            }
        }
        shape.done(None)
    };
    let half = size * 0.5;
    let solid = match prop.metal {
        true => Solid::Box(size * Vec3::new(0.8, 0.95, 0.8), UP * half.y),
        false => Solid::Box(Vec3::new(size.x, size.y, size.x), UP * half.y),
    };
    vec![Piece::still("Body", build(true), build(false)).solid(vec![solid])]
}

pub fn spikes(prop: &Prop) -> Vec<Piece> {
    let size = prop.size;
    let half = size * 0.5;
    let tall = size.y * 0.30;
    let points = prop.parts.clamp(1, 40) as usize;
    let cap = (size.x * 0.10).min(size.z * 0.6);
    let gap = (size.x - cap * 2.0) / points as f32;
    let beam = |fine: bool| {
        let mut shape = Shape::new(fine, prop.seed);
        let long = Vec3::new(size.x - cap * 0.5, tall * 0.90, size.z * 0.86);
        let wood = prop.wood(prop.color, 1.0);
        let boards = 3;
        for board in 0..boards {
            let wide = long.z / boards as f32;
            let z = wide * (board as f32 - 1.0);
            let light = [0.95, 1.12, 0.86][board];
            let one = Vec3::new(long.x, long.y, wide * 0.97);
            shape.plank(
                Vec3::new(0.0, tall * 0.47, z),
                one,
                Quat::IDENTITY,
                wood.lit(light),
            );
        }
        let steel = Vec3::new(0.10, 0.11, 0.13);
        for sign in [-1.0, 1.0] {
            let middle = Vec3::new((half.x - cap * 0.5) * sign, tall * 0.5, 0.0);
            let tone = Tone::new(Skin::Paint, prop.accent).edge(0.45);
            let one = Vec3::new(cap, tall, size.z);
            shape.board(one, 1, tone, |at| middle + at);
            for front in [-1.0, 1.0] {
                for up in [-0.24, 0.24] {
                    let at = middle + Vec3::new(0.0, tall * up, half.z * front);
                    shape.nail(at, Vec3::Z * front, cap * 0.15, Skin::Iron, steel * 2.2);
                }
            }
            // Bands around the beam.
            if prop.bands > 0 && prop.metal {
                let middle = Vec3::new(size.x * 0.22 * sign, tall * 0.48, 0.0);
                let band = Vec3::new(cap * 0.42, tall * 0.99, size.z * 0.93);
                shape.board(band, 1, prop.iron(steel), |at| middle + at);
            }
        }
        // A collar around each hole.
        for point in 0..points {
            let x = -half.x + cap + gap * (point as f32 + 0.5);
            let wide = (gap * 0.5).min(size.z * 0.42) * 0.52;
            let line = [
                (0.0, wide),
                (tall * 0.10, wide * 0.94),
                (tall * 0.13, wide * 0.7),
                (0.0, wide * 0.6),
            ];
            let sides = shape.many(14, 6);
            let foot = Vec3::new(x, tall * 0.92, 0.0);
            shape.turned(foot, Quat::IDENTITY, &line, sides, Skin::Iron, |_, _| {
                steel * 1.5
            });
        }
        shape.done(Some(0.0))
    };
    let rise = size.y - tall * 0.6;
    let build = |fine: bool| {
        let mut shape = Shape::new(fine, prop.seed ^ 0x77);
        for point in 0..points {
            let x = -half.x + cap + gap * (point as f32 + 0.5);
            let wide = (gap * 0.5).min(size.z * 0.42) * 0.42;
            let own = if points > 1 {
                shape.dice.between(0.93, 1.0)
            } else {
                1.0
            };
            let line = [
                (0.0, 0.0),
                (0.0, 0.74),
                (0.44, 0.72),
                (0.47, 1.12),
                (0.50, 1.20),
                (0.74, 0.66),
                (1.0, 0.0),
            ];
            let line = line.map(|(up, out)| (up * rise * own, out * wide));
            let foot = Vec3::new(x, tall * 0.6, 0.0);
            let turn = Quat::from_rotation_y(shape.dice.about(0.4));
            let steel = Vec3::new(0.24, 0.26, 0.30);
            // Eight flat sides.
            let mut one = Shape::new(true, point as u32);
            one.turned(foot, turn, &line, 8, Skin::Iron, |row, side| {
                steel * [0.6, 0.6, 1.5, 1.9, 1.0, 1.35][row] * [1.0, 0.86][side % 2]
            });
            append(
                &mut shape,
                one.meshes[Skin::Iron as usize].faceted(),
                Skin::Iron,
            );
            // Thorns below its head.
            for thorn in 0..shape.many(6, 3) {
                let around = thorn as f32 * 2.1;
                let out = Vec3::new(around.cos(), 0.25, around.sin()).normalize();
                let at = foot + UP * rise * (0.22 + 0.07 * (thorn % 3) as f32) + out * wide * 0.55;
                let line = [(at, wide * 0.24), (at + out * wide * 0.72, wide * 0.01)];
                shape.tube(&line, 4, Skin::Iron, |_| steel * 1.5);
            }
        }
        let rust = prop.wear;
        shape.tint(Skin::Iron, 0, |at, _, color| {
            let spots = rough(at * 9.0) + 0.3 - (at.y / size.y) * 1.3;
            let brown = Vec3::new(0.16, 0.055, 0.02);
            color.lerp(brown, (spots * 2.0).clamp(0.0, 1.0) * rust)
        });
        shape.done(None)
    };
    let beam_size = Vec3::new(size.x, tall, size.z);
    let points_size = Vec3::new(size.x - cap * 2.0, rise, size.z * 0.4);
    vec![
        Piece::still("Beam", beam(true), beam(false))
            .solid(vec![Solid::Box(beam_size, UP * tall * 0.5)]),
        Piece {
            motion: Motion::Slide(Vec3::NEG_Y * (rise + tall * 0.1)),
            ..Piece::still("Points", build(true), build(false))
        }
        .solid(vec![Solid::Box(
            points_size,
            UP * (tall * 0.6 + rise * 0.5),
        )]),
    ]
}
