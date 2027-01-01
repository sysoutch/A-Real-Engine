//! A horse, with or without a saddle. It is described as 2.25 meters tall up to its
//! ears and looks to negative Z.

use std::f32::consts::{PI, TAU};

use real_engine::prelude::*;

use super::body::{only, rise, Body, Part, Shares};
use super::dress::Stuff;
use super::field::{ball, cut, egg, join, limb};
use super::Figure;
use crate::shape::{noise, Shape, Skin};

pub const TALL: f32 = 2.25;

pub const BONES: [&str; 17] = [
    "Body",
    "Neck",
    "Head",
    "Tail",
    "Tail end",
    "Front leg left",
    "Front shin left",
    "Front hoof left",
    "Front leg right",
    "Front shin right",
    "Front hoof right",
    "Hind leg left",
    "Hind shin left",
    "Hind hoof left",
    "Hind leg right",
    "Hind shin right",
    "Hind hoof right",
];

pub fn parents() -> [Option<usize>; 17] {
    std::array::from_fn(|bone| match bone {
        0 => None,
        1 | 3 => Some(0),
        2 | 4 => Some(bone - 1),
        _ if (bone - 5).is_multiple_of(3) => Some(0),
        _ => Some(bone - 1),
    })
}

pub const BODY: Vec3 = Vec3::new(0.0, 1.20, 0.10);
const NECK: Vec3 = Vec3::new(0.0, 1.32, -0.55);
const POLL: Vec3 = Vec3::new(0.0, 1.93, -0.95);
const NOSE: Vec3 = Vec3::new(0.0, 1.63, -1.38);
const DOCK: Vec3 = Vec3::new(0.0, 1.40, 0.84);
const TAIL: Vec3 = Vec3::new(0.0, 1.12, 1.05);
/// Where the rider sits, holds the reins, and puts the feet.
pub const SEAT: Vec3 = Vec3::new(0.0, 1.705, 0.10);
pub const REINS: Vec3 = Vec3::new(0.07, 1.90, -0.24);
pub const STIRRUP: Vec3 = Vec3::new(0.46, 1.27, -0.03);

/// Hip or shoulder, knee, fetlock and hoof of the legs on the right.
const FRONT: [Vec3; 4] = [
    Vec3::new(0.190, 1.060, -0.480),
    Vec3::new(0.190, 0.630, -0.520),
    Vec3::new(0.190, 0.215, -0.490),
    Vec3::new(0.190, 0.060, -0.545),
];
const HIND: [Vec3; 4] = [
    Vec3::new(0.190, 1.130, 0.560),
    Vec3::new(0.200, 0.640, 0.720),
    Vec3::new(0.200, 0.215, 0.640),
    Vec3::new(0.200, 0.060, 0.590),
];

fn left(at: Vec3) -> Vec3 {
    Vec3::new(-at.x, at.y, at.z)
}

pub fn joints() -> [Vec3; 17] {
    std::array::from_fn(|bone| match bone {
        0 => BODY,
        1 => NECK,
        2 => POLL,
        3 => DOCK,
        4 => TAIL,
        _ => {
            let leg = (bone - 5) / 3;
            let own = if leg < 2 { FRONT } else { HIND };
            let at = own[(bone - 5) % 3];
            if leg.is_multiple_of(2) {
                left(at)
            } else {
                at
            }
        }
    })
}

fn trunk(at: Vec3) -> f32 {
    let barrel = egg(
        at,
        Vec3::new(0.0, 1.19, 0.05),
        Vec3::new(0.345, 0.365, 0.72),
    );
    let chest = egg(
        at,
        Vec3::new(0.0, 1.21, -0.44),
        Vec3::new(0.300, 0.370, 0.35),
    );
    let croup = egg(
        at,
        Vec3::new(0.0, 1.26, 0.52),
        Vec3::new(0.325, 0.350, 0.40),
    );
    join(join(barrel, chest, 0.16), croup, 0.16)
}

fn neck(at: Vec3) -> f32 {
    // Flat from side to side.
    let flat = Vec3::new(at.x * 1.28, at.y, at.z);
    limb(
        flat,
        (NECK, 0.265),
        (POLL + Vec3::new(0.0, -0.02, 0.02), 0.165),
    )
}

fn head(at: Vec3) -> f32 {
    let skull = limb(at, (POLL, 0.150), (POLL.lerp(NOSE, 0.72), 0.108));
    let cheek = egg(
        at,
        Vec3::new(0.0, 1.825, -1.02),
        Vec3::new(0.128, 0.165, 0.165),
    );
    let muzzle = egg(at, NOSE, Vec3::new(0.108, 0.108, 0.128));
    join(join(skull, cheek, 0.06), muzzle, 0.09)
}

fn leg(at: Vec3, own: &[Vec3; 4], strong: f32) -> f32 {
    let upper = limb(at, (own[0], 0.150 * strong), (own[1], 0.082));
    let shin = limb(at, (own[1], 0.080), (own[2], 0.056));
    let end = limb(at, (own[2], 0.064), (own[3] + Vec3::Y * 0.05, 0.062));
    join(join(upper, shin, 0.03), end, 0.03)
}

fn hoof(at: Vec3, own: &[Vec3; 4]) -> f32 {
    let cone = limb(
        at,
        (own[3] + Vec3::new(0.0, 0.055, 0.012), 0.072),
        (own[3] + Vec3::new(0.0, -0.030, -0.012), 0.098),
    );
    cone.max(-at.y)
}

fn coat(at: Vec3) -> f32 {
    let side = Vec3::new(at.x.abs(), at.y, at.z);
    let mut far = join(trunk(at), neck(at), 0.16);
    far = join(far, head(at), 0.05);
    let ear = limb(
        side,
        (Vec3::new(0.075, 2.040, -0.920), 0.050),
        (Vec3::new(0.105, 2.215, -0.935), 0.012),
    );
    // The inside of the ear.
    let hollow = ball(side, Vec3::new(0.095, 2.130, -0.985), 0.034);
    far = join(far, cut(ear, hollow, 0.012), 0.03);
    far = join(far, leg(side, &FRONT, 1.0), 0.07);
    join(far, leg(side, &HIND, 1.42), 0.09)
}

/// Which bones move a place of the body, legs or head.
fn weights(at: Vec3) -> Shares {
    let side = Vec3::new(at.x.abs(), at.y, at.z);
    let hind = at.z > 0.05;
    let own = if hind { &HIND } else { &FRONT };
    let first = 5 + if hind { 6 } else { 0 } + if at.x > 0.0 { 3 } else { 0 };
    // Legs are where their line is, and the belly between them is not theirs.
    let line = own[0].lerp(
        own[1],
        ((own[0].y - at.y) / (own[0].y - own[1].y)).clamp(0.0, 1.0),
    );
    let aside = Vec2::new(side.x - line.x, side.z - line.z).length();
    let (low, high) = if hind { (0.84, 1.14) } else { (0.84, 1.06) };
    let near = 1.0 - rise(aside, 0.17, 0.30);
    let below = 1.0 - rise(at.y, 0.66, 0.78);
    let of_leg = (1.0 - rise(at.y, low, high)) * near.max(below);
    if of_leg > 0.0 {
        let shin = 1.0 - rise(at.y, own[1].y - 0.05, own[1].y + 0.05);
        let end = 1.0 - rise(at.y, own[2].y - 0.04, own[2].y + 0.04);
        return [
            (0, 1.0 - of_leg),
            (first, of_leg * (1.0 - shin)),
            (first + 1, of_leg * shin * (1.0 - end)),
            (first + 2, of_leg * shin * end),
        ];
    }
    let way = (POLL - NECK).normalize();
    let along = (at - NECK).dot(way);
    let of_neck = rise(along, -0.14, 0.30) * (1.0 - rise(at.z, -0.52, -0.22));
    let skull = limb(at, (POLL, 0.12), (NOSE, 0.12));
    let throat = limb(at, (NECK, 0.12), (POLL + Vec3::new(0.0, -0.05, 0.10), 0.12));
    let of_head = of_neck * rise(throat - skull, -0.06, 0.05);
    [
        (0, 1.0 - of_neck),
        (1, of_neck - of_head),
        (2, of_head),
        (0, 0.0),
    ]
}

fn mane_weights(at: Vec3) -> Shares {
    let up = rise(at.y, 1.86, 2.0) * (1.0 - rise(at.z, -0.86, -0.72));
    let low = rise(at.y, 1.42, 1.62);
    [
        (0, (1.0 - low) * (1.0 - up)),
        (1, low * (1.0 - up)),
        (2, up),
        (0, 0.0),
    ]
}

/// Places from the forehead down to the withers, for the mane.
const CREST: [Vec3; 7] = [
    Vec3::new(0.0, 2.060, -1.045),
    Vec3::new(0.0, 2.100, -0.935),
    Vec3::new(0.0, 2.050, -0.800),
    Vec3::new(0.0, 1.930, -0.690),
    Vec3::new(0.0, 1.790, -0.590),
    Vec3::new(0.0, 1.660, -0.480),
    Vec3::new(0.0, 1.560, -0.340),
];

fn hair(figure: &Figure, body: &mut Body) {
    let color = figure.hair_color;
    let mut dice = real_engine::dice::Dice::new(figure.seed ^ 0x40_25E);
    // Locks that fall to one side, one behind the other.
    let mut locks: Vec<[(Vec3, f32); 3]> = Vec::new();
    for (index, at) in CREST.iter().enumerate().skip(1) {
        let long = 0.26 + dice.about(0.05) - index as f32 * 0.008;
        let out = 0.13 + index as f32 * 0.006;
        locks.push([
            (*at + Vec3::new(0.0, 0.015, 0.0), 0.062),
            (*at + Vec3::new(out, -0.075, 0.0), 0.066),
            (
                *at + Vec3::new(out + 0.055, -long, 0.03 + dice.about(0.03)),
                0.018,
            ),
        ]);
    }
    // Over the forehead.
    locks.push([
        (CREST[0], 0.058),
        (CREST[0] + Vec3::new(0.015, -0.055, -0.095), 0.048),
        (CREST[0] + Vec3::new(0.035, -0.175, -0.165), 0.014),
    ]);
    let thick = body.thin(0.0, 0.10) * 0.12;
    body.made_of(Stuff::Hair);
    body.soft(Part {
        skin: Skin::Soft,
        low: Vec3::new(-0.16, 1.26, -1.34),
        high: Vec3::new(0.38, 2.26, -0.18),
        cell: body.cell(0.030, 0.075),
        distance: |at: Vec3| {
            let ridge = CREST.windows(2).map(|pair| {
                let flat = Vec3::new(at.x * 1.15, at.y, at.z);
                limb(flat, (pair[0], 0.062), (pair[1], 0.062))
            });
            let mut far = ridge.fold(f32::MAX, f32::min);
            for lock in &locks {
                let upper = limb(at, lock[0], lock[1]);
                far = join(far, join(upper, limb(at, lock[1], lock[2]), 0.02), 0.028);
            }
            far - thick
        },
        color: |at: Vec3, normal: Vec3| {
            color * (0.92 + 0.16 * normal.y + 0.10 * noise(at * Vec3::new(4.0, 2.0, 16.0)))
        },
        weigh: mane_weights,
    });
    let line = [
        (DOCK + Vec3::new(0.0, -0.02, -0.03), 0.050),
        (DOCK + Vec3::new(0.0, -0.02, 0.12), 0.066),
        (TAIL, 0.092),
        (Vec3::new(0.0, 0.78, 1.10), 0.100),
        (Vec3::new(0.0, 0.44, 1.05), 0.022),
    ];
    body.soft(Part {
        skin: Skin::Soft,
        low: Vec3::new(-0.16, 0.38, 0.72),
        high: Vec3::new(0.16, 1.50, 1.28),
        cell: body.cell(0.034, 0.080),
        distance: |at: Vec3| {
            let parts = line.windows(2).map(|pair| limb(at, pair[0], pair[1]));
            let far = parts.fold(f32::MAX, |far, part| join(far, part, 0.03));
            // Strands.
            far + (at.x * 60.0 + at.z * 34.0).sin() * 0.006 * (1.0 - rise(at.y, 1.2, 1.4)) - thick
        },
        color: |at: Vec3, normal: Vec3| {
            color * (0.90 + 0.14 * normal.y + 0.12 * noise(at * Vec3::new(18.0, 2.0, 18.0)))
        },
        weigh: |at: Vec3| {
            let tail = rise(at.z, 0.80, 0.90);
            let end = 1.0 - rise(at.y, TAIL.y - 0.14, TAIL.y + 0.10);
            [
                (0, 1.0 - tail),
                (3, tail * (1.0 - end)),
                (4, tail * end),
                (0, 0.0),
            ]
        },
    });
}

/// A blanket, the saddle on it, the bridle, reins and stirrups.
fn tack(figure: &Figure, body: &mut Body) {
    let (leather, cloth) = (figure.vest_color, figure.scarf_color);
    let grown = |by: f32| move |at: Vec3| trunk(at) - by;
    let blanket = grown(body.thin(0.022, 0.09).min(0.045));
    body.made_of(Stuff::Cloth);
    body.soft(Part {
        skin: Skin::Soft,
        low: Vec3::new(-0.46, 1.00, -0.34),
        high: Vec3::new(0.46, 1.68, 0.56),
        cell: body.cell(0.036, 0.085),
        distance: |at: Vec3| {
            let edge = (at.z - 0.11).abs() - 0.36;
            blanket(at).max(edge).max(1.09 - at.y)
        },
        color: |at: Vec3, _: Vec3| {
            // A pale border.
            let border = rise((at.z - 0.11).abs(), 0.29, 0.31).max(1.0 - rise(at.y, 1.145, 1.165));
            cloth.lerp(Vec3::new(0.72, 0.62, 0.44), border * 0.85)
        },
        weigh: |_| only(0),
    });
    body.all_of(Stuff::Leather);
    let padding = grown(body.thin(0.055, 0.09).min(0.075));
    body.soft(Part {
        skin: Skin::Paint,
        low: Vec3::new(-0.50, 1.04, -0.32),
        high: Vec3::new(0.50, 1.92, 0.50),
        cell: body.cell(0.028, 0.070),
        distance: |at: Vec3| {
            // Wide at the top and narrow at the flaps.
            let long = 0.16 + 0.10 * rise(at.y, 1.22, 1.48);
            let flaps = padding(at).max((at.z - 0.08).abs() - long).max(1.18 - at.y);
            let back = limb(
                at,
                (Vec3::new(-0.13, 1.635, 0.335), 0.050),
                (Vec3::new(0.13, 1.635, 0.335), 0.050),
            );
            let front = limb(
                at,
                (Vec3::new(-0.06, 1.625, -0.165), 0.052),
                (Vec3::new(0.06, 1.625, -0.165), 0.052),
            );
            let horn = limb(
                at,
                (Vec3::new(0.0, 1.64, -0.175), 0.030),
                (Vec3::new(0.0, 1.745, -0.205), 0.034),
            );
            join(join(join(flaps, back, 0.07), front, 0.06), horn, 0.02)
        },
        color: |at: Vec3, normal: Vec3| {
            let worn = rise(normal.y, 0.6, 1.0) * 0.18;
            leather * (0.94 + worn + 0.08 * noise(at * 9.0))
        },
        weigh: |_| only(0),
    });

    let mut shape = Shape::new(figure_is_fine(body), figure.seed);
    let sides = shape.many(7, 4);
    let dark = leather * 0.55;
    for sign in [-1.0, 1.0] {
        let own = |x: f32, y: f32, z: f32| Vec3::new(x * sign, y, z);
        // The strap of the stirrup, and the stirrup itself.
        let strap = [
            (own(0.31, 1.50, 0.0), 0.016),
            (own(0.455, 1.435, -0.025), 0.016),
        ];
        shape.tube(&strap, sides, Skin::Paint, |_| dark);
        let steps = shape.many(14, 7);
        let ring: Vec<(Vec3, f32)> = (0..=steps)
            .map(|step| {
                let turn = step as f32 / steps as f32 * TAU;
                let at = own(
                    STIRRUP.x,
                    STIRRUP.y + 0.075 + turn.cos() * 0.088,
                    STIRRUP.z + turn.sin() * 0.072,
                );
                (at, 0.013)
            })
            .collect();
        shape.tube(&ring, sides, Skin::Gold, |_| Vec3::new(0.52, 0.50, 0.46));
    }
    // The strap around the belly.
    let steps = shape.many(22, 10);
    let girth: Vec<(Vec3, f32)> = (0..=steps)
        .map(|step| {
            let turn = (step as f32 / steps as f32 - 0.5) * PI * 1.25;
            let from = Vec3::new(turn.sin() * 2.0, 1.19 - turn.cos() * 2.0, 0.0);
            let way = (Vec3::new(0.0, 1.19, 0.0) - from).normalize();
            (super::field::touch(from, way, trunk), 0.020)
        })
        .collect();
    shape.tube(&girth, sides, Skin::Paint, |_| dark);
    body.hard(shape, 0);

    // The bridle goes around the nose and behind the ears.
    let mut bridle = Shape::new(figure_is_fine(body), figure.seed);
    let way = (NOSE - POLL).normalize();
    let across = Vec3::X;
    let up = across.cross(way);
    let steps = bridle.many(18, 8);
    for (part, thick) in [(0.60, 0.013), (0.06, 0.013)] {
        let middle = POLL.lerp(NOSE, part);
        let ring: Vec<(Vec3, f32)> = (0..=steps)
            .map(|step| {
                let turn = step as f32 / steps as f32 * TAU;
                let out = across * turn.cos() + up * turn.sin();
                let at = super::field::touch(middle + out * 0.6, -out, head);
                (at, thick)
            })
            .collect();
        bridle.tube(&ring, sides, Skin::Paint, |_| dark);
    }
    for sign in [-1.0f32, 1.0] {
        let cheek: Vec<(Vec3, f32)> = (0..=6)
            .map(|step| {
                let middle = POLL.lerp(NOSE, 0.06 + step as f32 / 6.0 * 0.54);
                let from = middle + Vec3::X * sign * 0.6;
                (super::field::touch(from, -Vec3::X * sign, head), 0.012)
            })
            .collect();
        bridle.tube(&cheek, sides, Skin::Paint, |_| dark);
    }
    body.hard(bridle, 2);
    // The reins hang from the mouth to the hands of the rider.
    let mut reins = Shape::new(figure_is_fine(body), figure.seed);
    let mouth = POLL.lerp(NOSE, 0.72);
    let steps = reins.many(12, 6);
    for sign in [-1.0f32, 1.0] {
        let from = mouth + Vec3::X * sign * 0.112;
        let to = Vec3::new(REINS.x * sign, REINS.y, REINS.z);
        let line: Vec<(Vec3, f32)> = (0..=steps)
            .map(|step| {
                let part = step as f32 / steps as f32;
                let sag = (part * PI).sin();
                let at = from.lerp(to, part);
                (at + Vec3::new(sign * 0.17 * sag, -0.05 * sag, 0.0), 0.010)
            })
            .collect();
        reins.tube(&line, sides, Skin::Paint, |_| dark);
    }
    // Between the hands.
    let hands = [
        (Vec3::new(-REINS.x, REINS.y, REINS.z), 0.010),
        (Vec3::new(REINS.x, REINS.y, REINS.z), 0.010),
    ];
    reins.tube(&hands, sides, Skin::Paint, |_| dark);
    body.hard_by(reins, |at: Vec3| {
        let part = rise(at.z, mouth.z + 0.05, REINS.z - 0.05);
        [(2, 1.0 - part), (0, part), (0, 0.0), (0, 0.0)]
    });
}

fn figure_is_fine(body: &Body) -> bool {
    body.fine
}

pub fn build(figure: &Figure, fine: bool) -> Body {
    let mut body = Body::new(fine);
    let (color, accent) = (figure.color, figure.accent);
    let spotted = figure.freckles;
    body.made_of(Stuff::Fur);
    body.soft(Part {
        skin: Skin::Soft,
        low: Vec3::new(-0.46, 0.06, -1.58),
        high: Vec3::new(0.46, 2.26, 1.00),
        cell: body.cell(0.042, 0.095),
        distance: coat,
        color: |at: Vec3, normal: Vec3| {
            let mut own = color * (0.95 + 0.10 * normal.y + 0.06 * noise(at * 2.6));
            // The belly is a little paler, and the lower legs are darker.
            own *= 1.0 + 0.12 * rise(-normal.y, 0.3, 1.0);
            let lower = 1.0 - rise(at.y, 0.42, 0.80);
            own = own.lerp(color * 0.45, lower * 0.75);
            let nose = 1.0 - rise(at.distance(NOSE + Vec3::new(0.0, -0.02, -0.05)), 0.08, 0.17);
            own = own.lerp(color * 0.30 + 0.012, nose);
            if spotted {
                let spot = rise(noise(at * 5.2) + noise(at * 9.1) * 0.35, 0.22, 0.34);
                own = own.lerp(
                    accent,
                    spot * rise(at.y, 0.7, 1.0) * rise(at.z, -0.75, -0.35),
                );
            }
            // White feet and a white line down the face.
            let sock = 1.0 - rise(at.y + 0.02 * noise(at * 12.0), 0.30, 0.34);
            own = own.lerp(accent, sock);
            let front = rise(normal.dot(Vec3::new(0.0, 0.62, -0.78)), 0.62, 0.78);
            let on_face = (1.0 - rise(at.x.abs(), 0.030, 0.052)) * rise(-at.z, 0.98, 1.04);
            own.lerp(accent, front * on_face * rise(at.y, 1.66, 1.72))
        },
        weigh: weights,
    });
    body.made_of(Stuff::Smooth);
    for (own, first) in [(&FRONT, 5), (&HIND, 11)] {
        for (sign, index) in [(-1.0f32, 0), (1.0, 3)] {
            let middle = Vec3::new(own[3].x * sign, 0.0, own[3].z);
            body.soft(Part {
                skin: Skin::Paint,
                low: middle - Vec3::new(0.13, 0.01, 0.14),
                high: middle + Vec3::new(0.13, 0.20, 0.14),
                cell: body.cell(0.030, 0.060),
                distance: |at: Vec3| hoof(Vec3::new(at.x * sign, at.y, at.z), own),
                color: |at: Vec3, _: Vec3| figure.shoes * (0.85 + 2.0 * at.y.max(0.0)),
                weigh: |_| only(first + index + 2),
            });
        }
    }
    let mut shape = Shape::new(fine, figure.seed);
    let detail = shape.many(12, 7);
    for sign in [-1.0f32, 1.0] {
        let from = Vec3::new(sign, 1.885, -1.095);
        let eye = super::field::touch(from, -Vec3::X * sign, head);
        let at = eye - Vec3::X * sign * 0.026;
        shape.ball(
            at,
            Vec3::new(0.046, 0.058, 0.056),
            detail,
            Skin::Paint,
            figure.eyes * 0.35,
        );
        shape.ball(
            at + Vec3::new(sign * 0.036, 0.024, -0.020),
            Vec3::splat(0.0135),
            shape.many(8, 5),
            Skin::Paint,
            Vec3::splat(0.95),
        );
        let nostril = super::field::touch(
            NOSE + Vec3::new(sign * 0.30, 0.10, -0.42),
            Vec3::new(-sign * 0.24, -0.09, 0.34).normalize(),
            head,
        );
        shape.ball(
            nostril,
            Vec3::new(0.016, 0.022, 0.014),
            shape.many(8, 5),
            Skin::Soft,
            Vec3::splat(0.010),
        );
    }
    body.hard(shape, 2);
    hair(figure, &mut body);
    if figure.vest {
        tack(figure, &mut body);
    }
    body
}
