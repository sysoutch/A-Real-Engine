//! Things that keep something: crates and chests.

use std::f32::consts::{FRAC_PI_2, TAU};

use real_engine::prelude::*;

use crate::build::{Piece, Solid};
use crate::shape::{Shape, Skin, Tone};
use crate::wood::{append, boards, deep, lidded, rope, upright, Boards, ROPE};
use crate::Prop;

const UP: Vec3 = Vec3::Y;

/// A mark of four strokes that stand on a corner, as a gem from above.
fn mark(shape: &mut Shape, at: Vec3, out: Vec3, large: f32, thick: f32, tone: Tone) {
    let face = Quat::from_rotation_arc(Vec3::NEG_Z, out);
    for side in 0..4 {
        let turn = Quat::from_rotation_z(side as f32 * FRAC_PI_2 + FRAC_PI_2 * 0.5);
        let stroke = Vec3::new(large * 1.10, large * 0.17, thick);
        shape.board(stroke, 1, tone, |local| {
            at + face * (turn * (local + UP * large * 0.5))
        });
    }
}

/// Slats that upright battens hold together, with handles of rope.
pub fn crate_box(prop: &Prop) -> Vec<Piece> {
    let build = |fine: bool| {
        let size = prop.size;
        let half = size * 0.5;
        let mut body = Shape::new(fine, prop.seed);
        let mut lid = Shape::new(fine, prop.seed ^ 0x51);
        let least = size.min_element();
        // Battens stand out in front of the slats.
        let (slat, batten) = (least * 0.050, least * 0.055);
        let broad = least * 0.155;
        let frame = prop.wood(prop.color, 1.0);
        let slats = prop.wood(prop.accent, 1.0);
        let count = prop.parts.clamp(1, 12) as usize;
        let foot = least * 0.045;
        let top = size.y - slat - batten;
        for side in 0..4 {
            let around = Quat::from_rotation_y(side as f32 * FRAC_PI_2);
            let (long, far) = match side % 2 {
                0 => (size.x, half.z),
                _ => (size.z, half.x),
            };
            let out = around * Vec3::NEG_Z;
            // Every other side goes on over the ends of its neighbors.
            let inward = if side % 2 == 0 { batten } else { batten + slat };
            let tall = top - foot;
            let wall = Boards {
                middle: UP * (foot + tall * 0.5) + out * (far - batten - slat * 0.5),
                size: Vec3::new(long - inward * 2.0, slat, tall),
                turn: around * Quat::from_rotation_x(-FRAC_PI_2),
                count,
            };
            boards(&mut body, wall, prop.broken * 0.8, slats);
            for index in 0..prop.bands.min(4) {
                let part = (index as f32 + 0.5) / prop.bands.min(4) as f32 * 2.0 - 1.0;
                let x = part * (long * 0.5 - broad * 0.4) * 1.16;
                let x = x.clamp(-long * 0.5 + broad * 0.62, long * 0.5 - broad * 0.62);
                let at = around * Vec3::new(x, top * 0.5, -(far - batten * 0.5));
                let one = Vec3::new(top, broad, batten);
                let turn = around * upright();
                crate::wood::board(&mut body, at, one, turn, prop.broken * 0.3, frame);
                for up in [0.12, 0.5, 0.88] {
                    let at = around * Vec3::new(x, top * up, -(far - batten * 0.08));
                    let iron = Vec3::splat(0.07);
                    body.nail(at, out, broad * 0.11, Skin::Iron, iron);
                }
            }
            // A handle on the two sides where nobody opens it.
            if side % 2 == 1 && prop.broken < 0.35 {
                let steps = body.many(20, 7);
                let (wide, high) = (long * 0.17, size.y * 0.60);
                let thin = least * 0.021;
                rope(&mut body, steps, thin, ROPE, |part| {
                    let turn = part * TAU * 0.5;
                    let place = Vec3::new(
                        -turn.cos() * wide,
                        high - turn.sin().powf(0.8) * size.y * 0.15,
                        -(far - batten - thin + turn.sin() * thin * 1.3),
                    );
                    around * place
                });
                for sign in [-1.0, 1.0] {
                    let at = around * Vec3::new(sign * wide, high, -(far - batten));
                    let detail = body.many(6, 3);
                    let knot = Vec3::splat(thin * 1.75);
                    body.ball(at, knot, detail, Skin::Soft, ROPE * 0.9);
                }
            }
        }
        let floor = Boards {
            middle: UP * (foot + slat * 0.5),
            size: Vec3::new(size.x - batten * 2.2, slat, size.z - batten * 2.2),
            turn: Quat::IDENTITY,
            count,
        };
        boards(&mut body, floor, 0.0, slats.lit(0.75));
        let painted = Tone::new(Skin::Soft, Vec3::new(0.80, 0.74, 0.60)).edge(0.0);
        let front = Vec3::new(0.0, top * 0.53, -(half.z - batten + least * 0.002));
        let large = size.x.min(size.y) * 0.20;
        // What holds only on whole boards.
        let is_whole = prop.broken < 0.35;
        if is_whole {
            mark(&mut body, front, Vec3::NEG_Z, large, least * 0.012, painted);
        }
        // Angles of iron around the corners.
        if prop.metal && is_whole {
            let iron = prop.iron(Vec3::new(0.13, 0.135, 0.15));
            let (wide, thin) = (broad * 0.95, least * 0.020);
            for x in [-1.0, 1.0] {
                for z in [-1.0, 1.0] {
                    for up in [0.10, 0.90] {
                        let y = top * up;
                        let corner = Vec3::new(
                            x * (half.x - batten + thin * 0.3),
                            y,
                            z * (half.z - batten + thin * 0.3),
                        );
                        let one = Vec3::new(wide, wide * 0.62, thin);
                        let at = corner - Vec3::X * x * wide * 0.5;
                        body.board(one, 1, iron, |local| at + local);
                        let at = corner - Vec3::Z * z * wide * 0.5;
                        body.board(one, 1, iron, |local| at + deep() * local);
                    }
                }
            }
        }
        // The lid: boards on two battens that lie across.
        let cover = Boards {
            middle: UP * (size.y - batten - slat * 0.5),
            size: Vec3::new(size.x - batten * 0.7, slat, size.z - batten * 0.7),
            turn: Quat::IDENTITY,
            count,
        };
        boards(&mut lid, cover, prop.broken * 0.8, slats.lit(1.08));
        for sign in [-1.0, 1.0] {
            let at = Vec3::new(sign * size.x * 0.29, size.y - batten * 0.5, 0.0);
            let one = Vec3::new(size.z, batten, broad);
            lid.plank(at, one, deep(), frame);
        }
        (body, lid, Vec3::new(0.0, size.y - batten - slat, half.z))
    };
    let solid = Solid::Box(prop.size, UP * prop.size.y * 0.5);
    lidded(prop, build, 1.9, vec![solid], Vec::new())
}

/// How much narrower a chest is at its foot.
const NARROW: f32 = 0.84;

/// A chest that gets wider to its top, with a lid of three flat sides.
pub fn chest(prop: &Prop) -> Vec<Piece> {
    let size = prop.size;
    let low = size.y * 0.58;
    let build = |fine: bool| {
        let mut body = Shape::new(fine, prop.seed);
        let mut lid = Shape::new(fine, prop.seed ^ 0x51);
        let half = size * 0.5;
        let thick = size.min_element() * 0.075;
        let wood = prop.wood(prop.color, 1.0);
        let brass = prop.iron(prop.accent);
        let count = prop.parts.clamp(1, 8) as usize;
        let foot = size.y * 0.07;
        let edge = thick * 0.45;
        let (wide, across) = (size.x - edge * 2.0, size.z - edge * 2.0);
        // How much of its width it has at a height.
        let share = |y: f32| NARROW + (1.0 - NARROW) * ((y - foot) / (low - foot)).clamp(0.0, 1.0);
        let lean = |at: Vec3| {
            let share = share(at.y);
            Vec3::new(at.x * share, at.y, at.z * share)
        };
        let row = (low - foot) / count as f32;
        for side in 0..4 {
            let around = Quat::from_rotation_y(side as f32 * FRAC_PI_2);
            let (long, far) = match side % 2 {
                0 => (wide, across * 0.5),
                _ => (across - thick * 1.6, wide * 0.5),
            };
            if prop.broken == 0.0 {
                let one = Vec3::new(long - thick, low - foot - thick * 0.3, thick * 0.2);
                let at = Vec3::new(0.0, (low + foot) * 0.5, -(far - thick * 0.95));
                body.board(one, 1, wood.lit(0.35).edge(0.0), |local| {
                    lean(around * (at + local))
                });
            }
            for index in 0..count {
                if body.dice.roll() < prop.broken * 0.25 {
                    continue;
                }
                let y = foot + row * (index as f32 + 0.5);
                let light = [1.0, 0.82, 1.14][index % 3] + body.dice.about(0.05);
                let one = Vec3::new(long, row * 0.95, thick);
                let steps = body.many(2, 1);
                let at = Vec3::new(0.0, y, -(far - thick * 0.5));
                body.board(one, steps, wood.lit(light), |local| {
                    lean(around * (at + local))
                });
            }
        }
        let floor = Vec3::new(wide * 0.88, thick, across * 0.88);
        body.board(floor, 1, wood.lit(0.6), |at| {
            UP * (foot + thick * 0.5) + at * Vec3::new(NARROW, 1.0, NARROW)
        });
        // Round feet.
        let ball = size.min_element() * 0.085;
        for x in [-1.0, 1.0] {
            for z in [-1.0, 1.0] {
                let place = Vec3::new(
                    x * (half.x - ball * 1.5),
                    ball * 0.86,
                    z * (half.z - ball * 1.5),
                );
                let place = Vec3::new(place.x * NARROW, place.y, place.z * NARROW);
                let detail = body.many(8, 4);
                body.ball(
                    place,
                    Vec3::new(ball, ball * 0.86, ball),
                    detail,
                    Skin::Iron,
                    prop.accent,
                );
            }
        }

        // The lid from the side: up, flat, and down again.
        let rise = size.y - low - edge;
        let line = |out: f32| {
            [(-1.0, 0.0), (-0.60, 1.0), (0.60, 1.0), (1.0, 0.0)].map(|(z, up): (f32, f32)| {
                let z = z * across * 0.5 + z.signum() * out * if up > 0.5 { 0.5 } else { 1.0 };
                Vec2::new(z, low + up * (rise + out))
            })
        };
        let outline = line(0.0);
        for (side, pair) in outline.windows(2).enumerate() {
            let way = pair[1] - pair[0];
            let long = way.length();
            let own = if side == 1 {
                count + 1
            } else {
                count.div_ceil(2)
            };
            let normal = Vec2::new(-way.y, way.x).normalize();
            // Nothing shows between its boards.
            let middle = pair[0] + way * 0.5 - normal * thick * 0.95;
            let one = Vec3::new(wide - thick, thick * 0.2, long - thick * 0.5);
            let turn = Quat::from_rotation_x(-way.y.atan2(way.x));
            let at = Vec3::new(0.0, middle.y, middle.x);
            lid.board(one, 1, wood.lit(0.35).edge(0.0), |local| at + turn * local);
            for index in 0..own {
                let step = long / own as f32;
                let middle =
                    pair[0] + way * ((index as f32 + 0.5) / own as f32) - normal * thick * 0.5;
                let light = [1.06, 0.88, 1.16][(index + side) % 3];
                let turn = Quat::from_rotation_x(-way.y.atan2(way.x));
                let at = Vec3::new(0.0, middle.y, middle.x);
                let one = Vec3::new(wide, thick, step * 0.96);
                lid.plank(at, one, turn, wood.lit(light));
            }
        }
        for sign in [-1.0, 1.0] {
            let one = Vec3::new(across, thick, rise);
            lid.board(one, 1, wood.lit(0.86), |at| {
                let up = at.z / rise + 0.5;
                let narrow = 1.0 - 0.40 * up;
                let x = sign * (wide * 0.5 - thick * 0.5) + at.y * sign;
                Vec3::new(x, low + up * (rise - thick * 0.5), at.x * narrow * sign)
            });
        }
        if prop.metal {
            let band = size.x * 0.075;
            let strips = prop.bands.clamp(2, 6) as usize;
            let thin = thick * 0.5;
            let upper = line(thin * 0.9);
            for strip in 0..strips {
                let part = strip as f32 / (strips - 1) as f32 * 2.0 - 1.0;
                let x = (half.x - band * 0.5) * part;
                for pair in upper.windows(2) {
                    let way = pair[1] - pair[0];
                    let turn = Quat::from_rotation_x(-way.y.atan2(way.x));
                    let middle = (pair[0] + pair[1]) * 0.5;
                    let at = Vec3::new(x, middle.y, middle.x);
                    let one = Vec3::new(band, thin, way.length() + thin * 0.9);
                    lid.board(one, 1, brass, |local| at + turn * local);
                }
                for sign in [-1.0, 1.0] {
                    let one = Vec3::new(band, low - foot, thin);
                    let at = Vec3::new(x, (low + foot) * 0.5, sign * (half.z - thin * 0.4));
                    body.board(one, 1, brass, |local| lean(at + local));
                    for up in [0.2, 0.5, 0.8] {
                        let y = foot + (low - foot) * up;
                        let at = lean(Vec3::new(x, y, sign * (half.z + thin * 0.05)));
                        body.nail(
                            at,
                            Vec3::Z * sign,
                            band * 0.22,
                            Skin::Iron,
                            prop.accent * 1.7,
                        );
                    }
                }
            }
            // Around its foot and around its opening.
            for (y, tall, shape) in [
                (foot + size.y * 0.03, size.y * 0.06, &mut body),
                (low + size.y * 0.022, size.y * 0.045, &mut lid),
            ] {
                let share = share(y);
                for sign in [-1.0, 1.0] {
                    let one = Vec3::new(size.x * share + thin, tall, thin * 1.3);
                    let at = Vec3::new(0.0, y, sign * half.z * share);
                    shape.board(one, 1, brass.lit(1.12), |local| at + local);
                    let one = Vec3::new(size.z * share, tall, thin * 1.3);
                    let at = Vec3::new(sign * half.x * share, y, 0.0);
                    shape.board(one, 1, brass.lit(1.12), |local| at + deep() * local);
                }
            }
            // A ring to carry it on both ends.
            for sign in [-1.0, 1.0] {
                let large = size.z * 0.12;
                let steps = body.many(18, 7);
                let middle = Vec3::new(sign * (half.x * share(low * 0.6) + thin), low * 0.60, 0.0);
                let ring: Vec<(Vec3, f32)> = (0..=steps)
                    .map(|step| {
                        let (sin, cos) = (step as f32 / steps as f32 * TAU).sin_cos();
                        (middle + Vec3::new(0.0, cos, sin) * large, large * 0.17)
                    })
                    .collect();
                let sides = body.many(7, 4);
                body.tube(&ring, sides, Skin::Iron, |_| prop.accent * 1.2);
                body.nail(
                    middle + UP * large,
                    Vec3::X * sign,
                    large * 0.34,
                    Skin::Iron,
                    prop.accent,
                );
            }
        }
        lock(&mut lid, prop, low, thick);
        if prop.filled {
            treasure(&mut body, prop, low, thick);
        }
        (body, lid, Vec3::new(0.0, low, half.z - thick * 0.5))
    };
    let solid = Solid::Box(size.with_y(low), UP * low * 0.5);
    let above = size.y - low;
    // Seen from the hinge.
    let middle = Vec3::new(0.0, above * 0.45, -size.z * 0.5);
    let lid = Solid::Box(Vec3::new(size.x, above * 0.9, size.z * 0.86), middle);
    lidded(prop, build, 1.95, vec![solid], vec![lid])
}

/// A round plate with a hole for a key that is as square as a gem.
fn lock(lid: &mut Shape, prop: &Prop, low: f32, thick: f32) {
    let gold = Vec3::new(0.90, 0.56, 0.10);
    let large = prop.size.x.min(prop.size.y * 1.3) * 0.105;
    let at = Vec3::new(0.0, low, -prop.size.z * 0.5 - thick * 0.25);
    let turn = Quat::from_rotation_arc(UP, Vec3::NEG_Z);
    let line = [
        (0.0, 1.0),
        (0.30, 1.0),
        (0.42, 0.90),
        (0.34, 0.74),
        (0.34, 0.0),
    ];
    let line = line.map(|(up, out)| (up * large, out * large));
    let sides = lid.many(26, 8);
    lid.turned(at, turn, &line, sides, Skin::Gold, |row, _| {
        gold * [0.8, 1.15, 0.9, 0.75][row]
    });
    let dark = Tone::new(Skin::Paint, Vec3::splat(0.012)).edge(0.0);
    let hole = Vec3::new(large * 0.52, large * 0.52, large * 0.08);
    let tilt = Quat::from_rotation_z(FRAC_PI_2 * 0.5);
    let front = at + Vec3::NEG_Z * large * 0.35;
    lid.board(hole, 1, dark, |local| front + tilt * local);
}

/// A heap of coins with a few gems.
fn treasure(body: &mut Shape, prop: &Prop, low: f32, thick: f32) {
    let gold = Vec3::new(0.95, 0.58, 0.08);
    let (wide, deep) = (
        prop.size.x * 0.5 - thick * 2.0,
        prop.size.z * 0.5 - thick * 2.0,
    );
    let height = |x: f32, z: f32| {
        let away = Vec2::new(x / wide, z / deep).length();
        low * (0.70 + 0.30 * (1.0 - away * away * 0.8).max(0.0))
    };
    let rows = body.many(6, 3);
    let line: Vec<(f32, f32)> = (0..=rows)
        .map(|row| (0.0, 1.0 - row as f32 / rows as f32))
        .collect();
    let sides = body.many(20, 10);
    body.lathe(
        &line,
        sides,
        Skin::Gold,
        |_, _| gold * 0.6,
        |_, out| {
            // A square with round corners.
            let most = out.abs().max_element().max(1e-4);
            let out = out * (out.length() / most).min(1.25);
            let (x, z) = (out.x * wide, out.y * deep);
            Vec3::new(x, height(x, z) - low * 0.05, z)
        },
    );
    let coin = prop.size.min_element() * 0.085;
    for _ in 0..body.many(46, 14) {
        let (x, z) = (body.dice.about(wide * 0.9), body.dice.about(deep * 0.9));
        let lean = Vec3::new(body.dice.about(0.7), 1.0, body.dice.about(0.7)).normalize();
        let turn = Quat::from_rotation_arc(UP, lean);
        let at = Vec3::new(x, height(x, z), z);
        let light = body.dice.between(0.75, 1.15);
        let line = [
            (-0.16, 0.0),
            (-0.16, 0.9),
            (-0.08, 1.0),
            (0.08, 1.0),
            (0.16, 0.9),
            (0.1, 0.72),
            (0.1, 0.0),
        ];
        let line = line.map(|(up, out)| (up * coin, out * coin));
        let line = if body.fine { &line[..] } else { &line[1..5] };
        let sides = body.many(12, 6);
        body.turned(at, turn, line, sides, Skin::Gold, |_, _| gold * light);
        if !body.fine {
            body.turned(
                at,
                turn,
                &[(coin * 0.16, coin * 0.9), (coin * 0.17, 0.0)],
                6,
                Skin::Gold,
                |_, _| gold,
            );
        }
    }
    for (index, color) in [[0.75, 0.02, 0.05], [0.02, 0.35, 0.75], [0.03, 0.55, 0.16]]
        .into_iter()
        .enumerate()
    {
        let (x, z) = (
            (index as f32 - 1.0) * wide * 0.5,
            body.dice.about(deep * 0.4),
        );
        let line = [(-1.0, 0.0), (0.25, 0.85), (0.6, 0.55), (0.6, 0.0)];
        let line = line.map(|(up, out)| (up * coin * 1.1, out * coin * 1.1));
        let turn = Quat::from_rotation_z(body.dice.about(0.8));
        let at = Vec3::new(x, height(x, z) + coin * 0.4, z);
        // One face after the other, so that they stay flat.
        let mut gem = Shape::new(true, index as u32);
        gem.turned(at, turn, &line, 6, Skin::Paint, |_, _| color.into());
        append(
            body,
            gem.meshes[Skin::Paint as usize].faceted(),
            Skin::Paint,
        );
    }
}
