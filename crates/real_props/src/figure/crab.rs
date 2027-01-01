//! A round crab with large claws. It is described as 2 meters wide and looks to
//! negative Z.

use std::f32::consts::PI;

use real_engine::prelude::*;

use super::body::{between, only, rise, Body, Part, Shares};
use super::dress::Stuff;
use super::field::{ball, egg, join, limb, touch};
use super::Figure;
use crate::shape::{noise, Shape, Skin};

pub const TALL: f32 = 1.6;

/// The body, and for each side the arm, the claw, its moving half, and three
/// legs with a knee.
pub const BONES: [&str; 19] = [
    "Body",
    "Arm left",
    "Claw left",
    "Pincer left",
    "Leg left 1",
    "Foot left 1",
    "Leg left 2",
    "Foot left 2",
    "Leg left 3",
    "Foot left 3",
    "Arm right",
    "Claw right",
    "Pincer right",
    "Leg right 1",
    "Foot right 1",
    "Leg right 2",
    "Foot right 2",
    "Leg right 3",
    "Foot right 3",
];

pub fn parents() -> [Option<usize>; 19] {
    std::array::from_fn(|bone| match bone {
        0 => None,
        _ => match (bone - 1) % 9 {
            0 | 3 | 5 | 7 => Some(0),
            _ => Some(bone - 1),
        },
    })
}

const ARM: Vec3 = Vec3::new(0.500, 0.700, -0.240);
const ELBOW: Vec3 = Vec3::new(0.770, 0.800, -0.400);
const CLAW: Vec3 = Vec3::new(0.775, 1.000, -0.440);
const HINGE: Vec3 = Vec3::new(0.700, 1.240, -0.460);

/// Where a leg starts, bends and ends.
fn leg(index: usize) -> [Vec3; 3] {
    let deep = [-0.02, 0.20, 0.42][index];
    let wide = [0.0, 0.03, -0.05][index];
    [
        Vec3::new(0.440, 0.480, deep),
        Vec3::new(0.740 + wide, 0.560, deep * 1.25),
        Vec3::new(0.930 + wide, 0.030, deep * 1.45),
    ]
}

pub fn joints() -> [Vec3; 19] {
    std::array::from_fn(|bone| {
        if bone == 0 {
            return Vec3::new(0.0, 0.62, 0.05);
        }
        let at = match (bone - 1) % 9 {
            0 => ARM,
            1 => ELBOW,
            2 => HINGE,
            own => leg((own - 3) / 2)[(own - 3) % 2],
        };
        match bone < 10 {
            true => Vec3::new(-at.x, at.y, at.z),
            false => at,
        }
    })
}

fn mirrored(at: Vec3) -> Vec3 {
    Vec3::new(at.x.abs(), at.y, at.z)
}

fn trunk(at: Vec3) -> f32 {
    let shell = egg(
        at,
        Vec3::new(0.0, 0.740, 0.060),
        Vec3::new(0.620, 0.390, 0.480),
    );
    let face = egg(
        at,
        Vec3::new(0.0, 0.640, -0.080),
        Vec3::new(0.540, 0.300, 0.430),
    );
    join(shell, face, 0.12)
}

pub fn build(figure: &Figure, fine: bool) -> Body {
    let mut body = Body::new(fine);
    let (color, accent) = (figure.color, figure.accent);
    let mut dice = real_engine::dice::Dice::new(figure.seed ^ 0xC4A);
    // Bumps on its shell.
    let bumps: Vec<(Vec3, f32)> = (0..15)
        .map(|index| {
            let far = ((index as f32 + 0.6) / 15.0).sqrt() * 0.80;
            let turn = index as f32 * 2.4 + dice.about(0.2);
            let from = Vec3::new(turn.cos() * far * 0.60, 1.6, turn.sin() * far * 0.42 + 0.14);
            (touch(from, Vec3::NEG_Y, trunk), dice.between(0.030, 0.055))
        })
        .collect();
    let grown = |at: Vec3| {
        let mut far = trunk(at);
        for (place, large) in &bumps {
            far = join(far, ball(at, *place, *large), 0.045);
        }
        // Stalks for the eyes.
        let side = mirrored(at);
        let stalk = limb(
            side,
            (Vec3::new(0.165, 0.900, -0.300), 0.070),
            (Vec3::new(0.205, 1.150, -0.370), 0.060),
        );
        far = join(far, stalk, 0.06);
        far
    };
    body.made_of(Stuff::Shell);
    body.soft(Part {
        skin: Skin::Paint,
        low: Vec3::new(-0.66, 0.30, -0.56),
        high: Vec3::new(0.66, 1.26, 0.60),
        cell: body.cell(0.040, 0.105),
        distance: grown,
        color: |at: Vec3, normal: Vec3| {
            // The belly is pale, with a soft edge.
            let edge = 0.500 + 0.10 * at.x * at.x + 0.012 * noise(at * 7.0);
            let belly = 1.0 - rise(at.y, edge - 0.05, edge + 0.05);
            let spots = rise(noise(at * 6.5), 0.35, 0.6) * normal.y.max(0.0);
            let bump = bumps
                .iter()
                .map(|(place, large)| 1.0 - at.distance(*place) / (large * 1.5));
            let bump = bump.fold(0.0f32, f32::max);
            let shell = color * (0.94 + 0.12 * normal.y + 0.05 * noise(at * 3.0));
            shell
                .lerp(color * 0.72, spots * 0.6)
                .lerp(color * 1.35 + 0.03, bump)
                .lerp(accent, belly)
        },
        weigh: |_| only(0),
    });
    body.made_of(Stuff::Smooth);
    let mut shape = Shape::new(fine, figure.seed);
    let detail = shape.many(12, 8);
    for sign in [-1.0, 1.0] {
        let at = Vec3::new(0.212 * sign, 1.225, -0.385);
        shape.ball(
            at,
            Vec3::splat(0.118),
            detail,
            Skin::Paint,
            Vec3::new(0.86, 0.86, 0.84),
        );
        let way = Vec3::new(-sign * 0.10, -0.04, -1.0).normalize();
        let turn = Quat::from_rotation_arc(Vec3::Y, way);
        for (size, off, color) in [
            (0.058, 0.099, Vec3::new(0.012, 0.010, 0.012)),
            (0.018, 0.121, Vec3::splat(0.95)),
        ] {
            let shift = if size < 0.05 {
                Vec3::new(0.018, 0.024, 0.0)
            } else {
                Vec3::ZERO
            };
            let line: Vec<(f32, f32)> = (0..=5)
                .map(|row| {
                    let up = row as f32 / 5.0 * PI * 0.5;
                    (up.sin() * size * 0.42, up.cos() * size)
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
            let sides = shape.many(16, 7);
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
    // A wide smile.
    let steps = shape.many(16, 5);
    let mouth: Vec<(Vec3, f32)> = (0..=steps)
        .map(|step| {
            let part = step as f32 / steps as f32 * 2.0 - 1.0;
            let from = Vec3::new(part * 0.235, 0.600 + 0.055 * part * part, -1.0);
            let thick = 0.0165 * (1.0 - 0.55 * part.abs().powi(5));
            (touch(from, Vec3::Z, trunk), thick)
        })
        .collect();
    let sides = shape.many(7, 4);
    shape.tube(&mouth, sides, Skin::Soft, |_| color * 0.16);
    body.hard(shape, 0);

    body.made_of(Stuff::Shell);
    let tip = accent * Vec3::new(1.0, 0.92, 0.85);
    // Claws are this many times as large.
    let large = figure.head;
    for sign in [-1.0, 1.0] {
        let first = if sign < 0.0 { 1 } else { 10 };
        let own = |at: Vec3| Vec3::new(at.x * sign, at.y, at.z);
        let sides = |low: Vec3, high: Vec3| {
            let (a, b) = (own(low), own(high));
            (a.min(b), a.max(b))
        };
        let (low, high) = sides(Vec3::new(0.40, 0.60, -0.54), Vec3::new(0.90, 1.12, -0.12));
        body.soft(Part {
            skin: Skin::Paint,
            low,
            high,
            cell: body.cell(0.034, 0.065),
            distance: |at: Vec3| {
                let at = own(at);
                let upper = limb(at, (ARM, 0.080), (ELBOW, 0.082));
                join(upper, limb(at, (ELBOW, 0.086), (CLAW, 0.070)), 0.012)
            },
            color: |at: Vec3, normal: Vec3| {
                let joint = 1.0 - rise(own(at).distance(ELBOW), 0.05, 0.12);
                color * (0.92 + 0.12 * normal.y - 0.25 * joint)
            },
            weigh: |at: Vec3| -> Shares {
                let at = own(at);
                let along = (at - ELBOW).dot((CLAW - ELBOW).normalize());
                let free = rise(at.x, 0.46, 0.60);
                match along > 0.0 {
                    true => between(first, first + 1, rise(along, 0.0, 0.07)),
                    false => between(0, first, free),
                }
            },
        });
        // A thick claw with a tooth, and the half that moves.
        let grown = |at: Vec3| CLAW + (own(at) - CLAW) / large;
        let palm = |at: Vec3| {
            let mut far = egg(
                at,
                CLAW + Vec3::new(0.030, 0.140, -0.010),
                Vec3::new(0.165, 0.185, 0.125),
            );
            let finger = join(
                limb(
                    at,
                    (CLAW + Vec3::new(0.110, 0.220, -0.010), 0.090),
                    (CLAW + Vec3::new(0.125, 0.390, -0.010), 0.062),
                ),
                limb(
                    at,
                    (CLAW + Vec3::new(0.125, 0.390, -0.010), 0.062),
                    (CLAW + Vec3::new(0.030, 0.545, -0.010), 0.016),
                ),
                0.03,
            );
            far = join(far, finger, 0.05);
            let tooth = ball(at, CLAW + Vec3::new(0.055, 0.370, -0.010), 0.024);
            join(far, tooth, 0.02)
        };
        let thumb = |at: Vec3| {
            join(
                limb(
                    at,
                    (HINGE, 0.064),
                    (HINGE + Vec3::new(-0.055, 0.125, 0.0), 0.050),
                ),
                limb(
                    at,
                    (HINGE + Vec3::new(-0.055, 0.125, 0.0), 0.050),
                    (HINGE + Vec3::new(0.010, 0.262, 0.0), 0.012),
                ),
                0.03,
            )
        };
        let paint = |at: Vec3, normal: Vec3| {
            let up = rise(grown(at).y, CLAW.y + 0.36, CLAW.y + 0.53);
            let shell = color * (1.0 + 0.10 * normal.y + 0.06 * noise(at * 5.0));
            shell.lerp(tip, up * 0.85)
        };
        let reach = Vec3::new(0.24, 0.58, 0.17) * large;
        let (low, high) = sides(
            CLAW - Vec3::new(reach.x, 0.08 * large, reach.z),
            CLAW + reach,
        );
        body.soft(Part {
            skin: Skin::Paint,
            low,
            high,
            cell: body.cell(0.030, 0.058),
            distance: |at: Vec3| palm(grown(at)) * large,
            color: paint,
            weigh: |_| only(first + 1),
        });
        body.soft(Part {
            skin: Skin::Paint,
            low,
            high,
            cell: body.cell(0.027, 0.055),
            distance: |at: Vec3| thumb(grown(at)) * large,
            color: paint,
            weigh: |_| only(first + 2),
        });
        for index in 0..3 {
            let [hip, knee, foot] = leg(index);
            let (low, high) = sides(
                Vec3::new(0.34, 0.0, hip.z.min(foot.z) - 0.09),
                Vec3::new(1.02, 0.66, hip.z.max(foot.z) + 0.09),
            );
            let bone = first + 3 + index * 2;
            let ankle = knee.lerp(foot, 0.58) + Vec3::X * 0.030;
            body.soft(Part {
                skin: Skin::Paint,
                low,
                high,
                cell: body.cell(0.030, 0.058),
                distance: |at: Vec3| {
                    let at = own(at);
                    let upper = limb(at, (hip, 0.052), (knee, 0.064));
                    let shin = limb(at, (knee, 0.062), (ankle, 0.044));
                    let end = limb(at, (ankle, 0.046), (foot, 0.012));
                    join(join(upper, shin, 0.010), end, 0.008)
                },
                color: |at: Vec3, _: Vec3| {
                    let at = own(at);
                    let end = 1.0 - rise(at.y, 0.03, 0.17);
                    let joint = 1.0 - rise(at.distance(knee), 0.03, 0.09);
                    (color * (0.86 - 0.18 * joint)).lerp(tip * 0.8, end * 0.7)
                },
                weigh: |at: Vec3| {
                    let at = own(at);
                    match at.x < knee.x - 0.03 {
                        true => between(0, bone, rise(at.x, 0.42, 0.52)),
                        false => {
                            between(bone, bone + 1, rise(-at.y, -knee.y - 0.05, -knee.y + 0.06))
                        }
                    }
                },
            });
        }
    }
    body
}
