//! What people wear over their clothes: vests, scarfs, goggles, tall boots and
//! bags.

use std::f32::consts::{PI, TAU};

use real_engine::prelude::*;

use super::body::{only, rise, Body, Part};
use super::dress::Stuff;
use super::field::{cut, egg, join, limb, slab, touch};
use super::person::{cloth, mirrored, scalp, trunk, trunk_weights, wide, wound, ELBOW, SHOULDER};
use super::Figure;
use crate::shape::{Shape, Skin, Tone};

const BRASS: Vec3 = Vec3::new(0.80, 0.52, 0.10);

/// How far out clothes are from the trunk.
fn cover(figure: &Figure) -> f32 {
    if figure.vest {
        0.030
    } else {
        0.012
    }
}

/// Open at the front and without sleeves.
pub fn vest(body: &mut Body, figure: &Figure) {
    let wide = wide(figure);
    let color = figure.vest_color;
    let out = Vec3::X * (wide - 1.0) * 0.17;
    let thick = if body.fine { cover(figure) } else { 0.048 };
    let (shoulder, elbow) = (SHOULDER + out, ELBOW + out);
    let armhole = shoulder.x - 0.022;
    // Half as wide as its opening at a height.
    let open = |y: f32| 0.022 + 0.060 * rise(y, 1.00, 1.17) + 0.030 * rise(-y, -0.86, -0.77);
    body.dress(Stuff::Denim, wound(0.18));
    body.soft(Part {
        skin: Skin::Soft,
        low: Vec3::new(-0.27, 0.72, -0.24) - out,
        high: Vec3::new(0.27, 1.26, 0.24) + out,
        cell: body.cell(0.022, 0.066),
        distance: |at: Vec3| {
            let side = mirrored(at);
            let mut far = trunk(at, wide) - thick;
            far = -join(-far, -(0.752 - at.y), 0.018);
            far = -join(-far, -(at.y - 1.196), 0.018);
            far = cut(far, limb(side, (shoulder, 0.082), (elbow, 0.086)), 0.012);
            far = -join(-far, -(side.x - armhole), 0.014);
            if at.z < 0.02 {
                far = -join(-far, -(open(at.y) - side.x), 0.014);
            }
            // Room for the neck.
            cut(
                far,
                egg(
                    at,
                    Vec3::new(0.0, 1.30, -0.02),
                    Vec3::new(0.115, 0.150, 0.125),
                ),
                0.014,
            )
        },
        color: |at: Vec3, _: Vec3| {
            let side = mirrored(at);
            // Its hems and pockets are sewn on.
            let pocket = slab(
                side.with_z(0.0),
                Vec3::new(0.108, 0.880, 0.0),
                Vec3::new(0.040, 0.040, 0.1),
                0.008,
            );
            let hem = at.y < 0.778
                || side.x > armhole - 0.020
                || (at.z < 0.0 && side.x < open(at.y) + 0.020);
            let is_seam = at.z < 0.0 && pocket.abs() < 0.007;
            let light = match (hem, is_seam) {
                (true, _) => 1.55,
                (_, true) => 0.55,
                _ => 1.0,
            };
            cloth(color, at) * light
        },
        weigh: trunk_weights,
    });
}

/// Wound around the neck, with two ends that fall down the back.
pub fn scarf(body: &mut Body, figure: &Figure) {
    let wide = wide(figure);
    let color = figure.scarf_color;
    let thick = body.thin(0.0, 0.07);
    let back = 0.140 * wide + cover(figure);
    let tails = [(0.055, 0.905, 0.070, 0.034), (-0.020, 0.990, 0.040, 0.030)];
    body.dress(Stuff::Knit, wound(0.15));
    body.soft(Part {
        skin: Skin::Soft,
        low: Vec3::new(-0.24, 0.84, -0.24),
        high: Vec3::new(0.24, 1.33, 0.34),
        cell: body.cell(0.022, 0.062),
        distance: |at: Vec3| {
            let ring = |height: f32, out: f32, thick: f32, tilt: f32| {
                let flat = Vec2::new(at.x, (at.z - 0.006) * 1.04);
                let up = at.y - height - at.z * tilt;
                Vec2::new(flat.length() - out, up * 0.86).length() - thick
            };
            // Two rounds that lie on each other.
            let folds = 0.005 * ((at.x.atan2(at.z) * 9.0) + at.y * 60.0).sin();
            let mut far = join(
                ring(1.196, 0.118, 0.046, 0.18),
                ring(1.246, 0.104, 0.038, -0.10),
                0.010,
            ) + folds;
            let knot = egg(
                at,
                Vec3::new(0.030, 1.195, 0.165),
                Vec3::new(0.050, 0.046, 0.040),
            );
            far = join(far, knot, 0.010);
            for (x, low, lean, half) in tails {
                // Flat ends, wider below.
                let part = ((1.18 - at.y) / (1.18 - low)).clamp(0.0, 1.0);
                let middle = Vec3::new(x + 0.03 * part, at.y, back + 0.030 + lean * part);
                let wave = 0.012 * (part * 7.0 + x * 40.0).sin();
                let local = at - middle - Vec3::Z * wave;
                let flat = Vec2::new(
                    (local.x.abs() - half * (0.7 + 0.6 * part)).max(0.0),
                    local.z,
                );
                let tail = flat.length() - 0.0125 - thick * 0.4;
                let tail = tail.max(low - at.y).max(at.y - 1.20) * 0.8;
                far = join(far, tail, 0.008);
            }
            far
        },
        color: |at: Vec3, _: Vec3| {
            let end = at.z > 0.12 && ((at.y * 34.0).sin() > 0.62) && at.y < 1.05;
            let light = if end { 0.52 } else { 1.0 };
            cloth(color, at) * light
        },
        weigh: |_| only(1),
    });
}

/// Pushed up over the forehead.
pub fn goggles(body: &mut Body, figure: &Figure) {
    body.made_of(Stuff::Leather);
    let mut shape = Shape::new(body.fine, figure.seed);
    let hair = |at: Vec3| scalp(at) - 0.010;
    let height = |turn: f32| 1.722 + 0.026 * turn.cos();
    let on = |turn: f32, y: f32| {
        let way = Vec3::new(turn.sin(), 0.0, -turn.cos());
        touch(Vec3::new(0.0, y, 0.0) + way * 0.6, -way, hair)
    };
    let strap = |u: f32, v: f32| {
        let turn = u * TAU;
        on(turn, height(turn) + 0.024 - v * 0.048)
    };
    let grid = if body.fine { (40, 2) } else { (14, 1) };
    let leather = figure.shoes * 0.7;
    shape.sheet(grid, true, 0.010, Skin::Soft, strap, |at, _| {
        cloth(leather, at)
    });
    for sign in [-1.0, 1.0] {
        let turn = sign * 0.42;
        let at = on(turn, height(turn));
        let way = Vec3::new(turn.sin() * 0.8, 0.30, -turn.cos()).normalize();
        let face = Quat::from_rotation_arc(Vec3::Y, way);
        let rim = [
            (-0.030, 0.0),
            (-0.030, 0.086),
            (0.030, 0.092),
            (0.046, 0.086),
            (0.046, 0.066),
            (0.030, 0.064),
            (0.026, 0.0),
        ];
        let sides = shape.many(26, 9);
        shape.turned(at, face, &rim, sides, Skin::Gold, |row, _| {
            BRASS * [0.3, 0.55, 1.0, 1.2, 0.8, 0.5][row]
        });
        let lens = [(0.028, 0.068), (0.040, 0.046), (0.045, 0.0)];
        let glass = figure.hat_color;
        shape.turned(at, face, &lens, sides, Skin::Paint, |row, side| {
            // A stroke of light across it.
            let is_light = (side + sides - sides / 5) % sides < sides / 7;
            glass
                * if is_light && row == 0 {
                    3.2
                } else {
                    [1.0, 1.35][row]
                }
        });
    }
    // The bridge between both.
    let bridge = [-0.055f32, 0.0, 0.055].map(|x| {
        let turn = (x / 0.24).asin();
        let at = on(turn, height(turn));
        (at + Vec3::NEG_Z * 0.012, 0.013)
    });
    let sides = shape.many(7, 4);
    shape.tube(&bridge, sides, Skin::Gold, |_| BRASS * 0.8);
    body.hard(shape, 2);
}

/// Up to below the knee, with a turned down edge and a strap.
pub fn boots(body: &mut Body, figure: &Figure) {
    let leather = figure.shoes;
    body.made_of(Stuff::Leather);
    for sign in [-1.0, 1.0] {
        let bone = if sign < 0.0 { 8 } else { 10 };
        let middle = Vec3::new(0.102 * sign, 0.0, 0.0);
        body.soft(Part {
            skin: Skin::Soft,
            low: middle + Vec3::new(-0.13, 0.12, -0.13),
            high: middle + Vec3::new(0.13, 0.38, 0.13),
            cell: body.cell(0.022, 0.066),
            distance: |at: Vec3| {
                let out = Vec2::new(at.x - middle.x, at.z).length();
                let shaft = out - 0.084 - 0.030 * rise(at.y, 0.14, 0.30);
                let shaft = -join(-shaft, -((at.y - 0.225).abs() - 0.095), 0.014);
                let edge = -join(-(out - 0.118), -((at.y - 0.32).abs() - 0.030), 0.016);
                let buckled = (at.y - 0.175 - at.z * 0.12).abs() - 0.014;
                let strap = -join(-(out - 0.100), -buckled, 0.006);
                join(shaft, edge, 0.006).min(strap)
            },
            color: |at: Vec3, _: Vec3| {
                let is_strap = (at.y - 0.175 - at.z * 0.12).abs() < 0.015;
                let light = match (at.y > 0.288, is_strap) {
                    (true, _) => 1.75,
                    (_, true) => 0.50,
                    _ => 1.0,
                };
                cloth(leather, at) * light
            },
            weigh: |_| only(bone),
        });
        if body.fine {
            let mut shape = Shape::new(true, figure.seed);
            let tone = Tone::new(Skin::Gold, BRASS);
            let at = middle + Vec3::new(0.070 * sign, 0.170, -0.074);
            let turn = Quat::from_rotation_y(-sign * 0.76);
            shape.board(Vec3::new(0.034, 0.036, 0.012), 1, tone, |local| {
                at + turn * local
            });
            body.hard(shape, bone);
        }
    }
}

/// A bag at the left hip, on a strap over the right shoulder.
pub fn satchel(body: &mut Body, figure: &Figure) {
    let wide = wide(figure);
    let color = figure.bag_color;
    let leather = color * 0.60;
    let turn = Quat::from_rotation_y(-0.62);
    // Behind the hand.
    let hip = Vec3::new(-0.150 * wide.sqrt(), 0.775, 0.142 * wide + 0.040);
    let bag = |at: Vec3| {
        let local = turn.inverse() * (at - hip);
        let belly = 0.012 * (1.0 - (local.x / 0.12).powi(2)).max(0.0);
        slab(
            local,
            Vec3::ZERO,
            Vec3::new(0.122, 0.092, 0.050 + belly),
            0.034,
        )
    };
    let thick = body.thin(0.011, 0.066);
    let low = hip - Vec3::new(0.18, 0.13, 0.16);
    let high = hip + Vec3::new(0.18, 0.14, 0.16);
    body.made_of(Stuff::Leather);
    body.soft(Part {
        skin: Skin::Soft,
        low,
        high,
        cell: body.cell(0.022, 0.066),
        distance: bag,
        color: |at: Vec3, _: Vec3| cloth(color, at),
        weigh: |_| only(1),
    });
    body.soft(Part {
        skin: Skin::Soft,
        low,
        high,
        cell: body.cell(0.022, 0.066),
        distance: |at: Vec3| {
            let local = turn.inverse() * (at - hip);
            // The flap ends in a point.
            let edge = -0.030 + 0.42 * local.x.abs();
            let far = -join(-(bag(at) - thick), -(edge - local.y), 0.010);
            match local.z < -0.02 {
                true => -join(-far, -(0.05 - local.y), 0.010),
                false => far,
            }
        },
        color: |at: Vec3, _: Vec3| {
            let local = turn.inverse() * (at - hip);
            let is_hem = local.y < 0.42 * local.x.abs() - 0.008;
            cloth(leather, at) * if is_hem { 1.9 } else { 1.0 }
        },
        weigh: |_| only(1),
    });
    let mut shape = Shape::new(body.fine, figure.seed);
    let button = hip + turn * Vec3::new(0.0, -0.002, 0.074);
    let away = turn * Vec3::Z;
    shape.nail(button, away, 0.016, Skin::Gold, BRASS);
    // All around the trunk, from the hip over the other shoulder.
    let cover = cover(figure) + 0.007;
    let middle = Vec3::new(-0.018, 0.985, 0.0);
    let up = Vec3::new(0.62, 0.785, 0.0).normalize();
    let aside = Vec3::new(up.y, -up.x, 0.0);
    let strap = |u: f32, v: f32| {
        let round = v * TAU + PI;
        let way = up * round.cos() + Vec3::NEG_Z * round.sin();
        let middle = middle + aside * (u - 0.5) * 0.042;
        touch(middle + way * 0.6, -way, |at| trunk(at, wide) - cover)
    };
    let grid = if body.fine { (3, 44) } else { (1, 14) };
    shape.sheet(grid, false, 0.0085, Skin::Soft, strap, |at, _| {
        cloth(leather, at)
    });
    if body.fine {
        let buckle = strap(0.5, 0.27);
        let tone = Tone::new(Skin::Gold, BRASS);
        let turn = Quat::from_rotation_z(-0.67);
        shape.board(Vec3::new(0.052, 0.036, 0.014), 1, tone, |local| {
            buckle + Vec3::NEG_Z * 0.006 + turn * local
        });
    }
    body.hard(shape, 1);
}
