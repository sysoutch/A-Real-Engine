//! People: a large head, a short body, and clothes that are shapes of their own.
//! They are described as 1.97 meters tall, look to negative Z and have their
//! left side at negative X.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use real_engine::prelude::*;

use super::body::{between, only, rise, Body, Part, Shares};
use super::dress::{Lay, Stuff};
use super::field::{ball, cut, egg, join, limb, slab, touch};
use super::{wear, Bag, Figure, Hair, Hat};
use crate::shape::{noise, Shape, Skin};

/// How tall the description is, up to the top of a cap.
pub const TALL: f32 = 1.97;

pub const BONES: [&str; 11] = [
    "Hips",
    "Chest",
    "Head",
    "Arm left",
    "Hand left",
    "Arm right",
    "Hand right",
    "Leg left",
    "Foot left",
    "Leg right",
    "Foot right",
];
pub const PARENTS: [Option<usize>; 11] = [
    None,
    Some(0),
    Some(1),
    Some(1),
    Some(3),
    Some(1),
    Some(5),
    Some(0),
    Some(7),
    Some(0),
    Some(9),
];

pub const SHOULDER: Vec3 = Vec3::new(0.190, 1.120, 0.0);
pub const ELBOW: Vec3 = Vec3::new(0.262, 0.885, 0.0);
const WRIST: Vec3 = Vec3::new(0.322, 0.680, -0.012);
const HIP: Vec3 = Vec3::new(0.092, 0.690, 0.0);
const KNEE: Vec3 = Vec3::new(0.100, 0.385, -0.004);
const HEAD: Vec3 = Vec3::new(0.0, 1.265, 0.0);

/// Where the bones turn, all the way from the ground.
pub fn joints(figure: &Figure) -> [Vec3; 11] {
    let wide = wide(figure);
    let left = |at: Vec3| Vec3::new(-at.x, at.y, at.z);
    let out = |at: Vec3| at + Vec3::X * (wide - 1.0) * 0.17;
    [
        Vec3::new(0.0, 0.720, 0.0),
        Vec3::new(0.0, 0.840, 0.0),
        HEAD,
        left(out(SHOULDER)),
        left(out(ELBOW)),
        out(SHOULDER),
        out(ELBOW),
        left(HIP),
        left(KNEE),
        HIP,
        KNEE,
    ]
}

/// From a forearm to its palm and from a shin to its sole, by the name of the bone.
pub fn tip(bone: &str) -> Option<Vec3> {
    const PALM: f32 = 0.066;
    let down = (WRIST - ELBOW).normalize();
    let palm = WRIST + down * PALM - ELBOW;
    match bone {
        "Hand right" => Some(palm),
        "Hand left" => Some(palm * Vec3::new(-1.0, 1.0, 1.0)),
        "Foot right" | "Foot left" => Some(Vec3::NEG_Y * KNEE.y),
        _ => None,
    }
}

/// From a palm to the middle of what a closed hand holds: down the arm, and in.
const GRIP: Vec2 = Vec2::new(0.030, 0.046);

/// Like [`tip`], for hands that are closed around something.
pub fn grip(bone: &str) -> Option<Vec3> {
    let away = (WRIST - ELBOW).normalize() * GRIP.x + Vec3::NEG_X * GRIP.y;
    let palm = tip(bone)?;
    Some(match bone {
        "Hand right" => palm + away,
        "Hand left" => palm + away * Vec3::new(-1.0, 1.0, 1.0),
        _ => palm,
    })
}

/// How wide the body is. Usual is 1.
pub fn wide(figure: &Figure) -> f32 {
    figure.width
}

fn head_weights(at: Vec3) -> Shares {
    between(1, 2, rise(at.y, HEAD.y - 0.03, HEAD.y + 0.06))
}

pub fn trunk_weights(at: Vec3) -> Shares {
    let chest = rise(at.y, 0.74, 0.94);
    // Its shoulders go along with the arms a little.
    let arm = rise(at.x.abs(), 0.15, 0.30) * rise(at.y, 0.90, 1.02) * 0.65;
    let bone = if at.x < 0.0 { 3 } else { 5 };
    [
        (0, (1.0 - chest) * (1.0 - arm)),
        (1, chest * (1.0 - arm)),
        (bone, arm),
        (0, 0.0),
    ]
}

fn arm_weights(at: Vec3) -> Shares {
    let first = if at.x < 0.0 { 3 } else { 5 };
    let fore = 1.0 - rise(at.y, ELBOW.y - 0.05, ELBOW.y + 0.05);
    let free = rise(at.x.abs(), 0.13, 0.215);
    [
        (1, 1.0 - free),
        (first, free * (1.0 - fore)),
        (first + 1, free * fore),
        (0, 0.0),
    ]
}

fn leg_weights(at: Vec3) -> Shares {
    let leg = 1.0 - rise(at.y, 0.60, 0.76);
    let shin = 1.0 - rise(at.y, KNEE.y - 0.06, KNEE.y + 0.06);
    let right = rise(at.x, -0.035, 0.035);
    let first = if at.x < 0.0 { 7 } else { 9 };
    if shin > 0.0 {
        return between(first, first + 1, shin);
    }
    [
        (0, 1.0 - leg),
        (7, leg * (1.0 - right)),
        (9, leg * right),
        (0, 0.0),
    ]
}

/// Both sides are alike.
/// Around the trunk, the neck or the head.
pub fn wound(radius: f32) -> impl Fn(Vec3) -> Lay {
    move |_| Lay::Around {
        from: Vec3::Z * 0.016,
        to: Vec3::new(0.0, 1.0, 0.016),
        radius,
    }
}

/// Around a limb of the side where a place is, given for the right one.
fn limb_lay(at: Vec3, from: Vec3, to: Vec3, radius: f32) -> Lay {
    let side = Vec3::new(1.0f32.copysign(at.x), 1.0, 1.0);
    Lay::Around {
        from: from * side,
        to: to * side,
        radius,
    }
}

pub fn mirrored(at: Vec3) -> Vec3 {
    Vec3::new(at.x.abs(), at.y, at.z)
}

fn skull(at: Vec3) -> f32 {
    let side = mirrored(at);
    let mut far = egg(
        at,
        Vec3::new(0.0, 1.560, 0.004),
        Vec3::new(0.258, 0.278, 0.250),
    );
    far = join(
        far,
        ball(side, Vec3::new(0.100, 1.440, -0.108), 0.128),
        0.12,
    );
    // A broad jaw with a chin.
    let jaw = egg(
        at,
        Vec3::new(0.0, 1.400, -0.080),
        Vec3::new(0.150, 0.098, 0.130),
    );
    far = join(far, jaw, 0.08);
    let chin = ball(at, Vec3::new(0.0, 1.345, -0.168), 0.040);
    join(far, chin, 0.07)
}

fn head(at: Vec3) -> f32 {
    let side = mirrored(at);
    let mut far = skull(at);
    let nose = egg(
        at,
        Vec3::new(0.0, 1.488, -0.262),
        Vec3::new(0.034, 0.026, 0.040),
    );
    far = join(far, nose, 0.022);
    // Ears with a dent.
    let ear = egg(
        side,
        Vec3::new(0.266, 1.512, 0.020),
        Vec3::new(0.028, 0.058, 0.044),
    );
    let dent = egg(
        side,
        Vec3::new(0.294, 1.514, 0.002),
        Vec3::new(0.018, 0.036, 0.027),
    );
    far = join(far, cut(ear, dent, 0.014), 0.022);
    let neck = limb(
        at,
        (Vec3::new(0.0, 1.15, 0.010), 0.080),
        (Vec3::new(0.0, 1.36, 0.0), 0.088),
    );
    join(far, neck, 0.05)
}

/// The chest and the belly, below the shirt.
pub fn trunk(at: Vec3, wide: f32) -> f32 {
    // Flatter than wide.
    let at = Vec3::new(at.x / wide.sqrt(), at.y, at.z / (0.80 * wide));
    let side = mirrored(at);
    let mut far = limb(
        at,
        (Vec3::new(0.0, 0.79, 0.0), 0.152),
        (Vec3::new(0.0, 1.02, 0.0), 0.163),
    );
    let shoulder = limb(
        side,
        (Vec3::new(0.0, 1.085, 0.0), 0.120),
        (Vec3::new(0.150, 1.120, 0.0), 0.070),
    );
    far = join(far, shoulder, 0.07);
    let belly = egg(
        at,
        Vec3::new(0.0, 0.885, -0.035),
        Vec3::new(0.150, 0.130, 0.140),
    );
    far = join(far, belly, 0.08);
    far * 0.80 * wide.min(1.0)
}

pub fn build(figure: &Figure, fine: bool) -> Body {
    let mut body = Body::new(fine);
    if figure.arms_only {
        clothes(&mut body, figure);
        arms(&mut body, figure);
        return body;
    }
    face(&mut body, figure);
    hair(&mut body, figure);
    hat(&mut body, figure);
    clothes(&mut body, figure);
    arms(&mut body, figure);
    legs(&mut body, figure);
    if figure.vest {
        wear::vest(&mut body, figure);
    }
    if figure.scarf {
        wear::scarf(&mut body, figure);
    }
    if figure.boots {
        wear::boots(&mut body, figure);
    }
    match figure.bag {
        Bag::None => {}
        Bag::Backpack => backpack(&mut body, figure),
        Bag::Satchel => wear::satchel(&mut body, figure),
    }
    body
}

/// Cloth is not quite even.
pub fn cloth(color: Vec3, at: Vec3) -> Vec3 {
    color * (1.0 + 0.045 * noise(at * 16.0) + 0.05 * noise(at * 5.0))
}

/// Where the small spots on cheeks and nose are.
const FRECKLES: [(f32, f32); 11] = [
    (-0.158, 1.478),
    (-0.128, 1.462),
    (-0.098, 1.476),
    (-0.142, 1.440),
    (-0.108, 1.436),
    (0.100, 1.472),
    (0.130, 1.480),
    (0.160, 1.466),
    (0.118, 1.442),
    (0.150, 1.436),
    (0.030, 1.520),
];

fn face(body: &mut Body, figure: &Figure) {
    let skin = figure.color;
    body.made_of(Stuff::Skin);
    body.soft(Part {
        skin: Skin::Soft,
        low: Vec3::new(-0.32, 1.13, -0.32),
        high: Vec3::new(0.32, 1.84, 0.27),
        cell: body.cell(if figure.freckles { 0.013 } else { 0.024 }, 0.072),
        distance: head,
        color: |at: Vec3, _: Vec3| {
            let side = mirrored(at);
            let glow = |place: Vec3, wide: f32| (1.0 - side.distance(place) / wide).max(0.0);
            let cheek = glow(Vec3::new(0.150, 1.440, -0.200), 0.105);
            let nose = glow(Vec3::new(0.0, 1.490, -0.310), 0.060);
            let ear = glow(Vec3::new(0.300, 1.505, 0.0), 0.075);
            let warm = (cheek * 0.70 + nose * 0.22 + ear * 0.5).min(0.7);
            let spots = if figure.freckles && at.z < 0.0 {
                let near = |(x, y): &(f32, f32)| {
                    let far = Vec2::new(at.x - x, at.y - y).length();
                    (1.0 - far / 0.015).max(0.0)
                };
                FRECKLES.iter().map(near).fold(0.0, f32::max)
            } else {
                0.0
            };
            let color = skin.lerp(skin * Vec3::new(1.02, 0.60, 0.52), warm);
            color * Vec3::ONE.lerp(Vec3::new(0.62, 0.42, 0.34), (spots * 1.6).min(1.0))
        },
        weigh: head_weights,
    });
    body.made_of(Stuff::Smooth);
    let mut shape = Shape::new(body.fine, figure.seed);
    let front = |x: f32, y: f32| touch(Vec3::new(x, y, -0.6), Vec3::Z, skull);
    for sign in [-1.0, 1.0] {
        let (x, y) = (sign * 0.094, 1.560);
        let at = front(x, y);
        let detail = shape.many(12, 7);
        let white = Vec3::new(0.86, 0.86, 0.84);
        // A little turned to the side, as the face is round.
        let turned = Quat::from_rotation_y(-sign * 0.30);
        let mut eye = |off: Vec3, size: Vec3, color: Vec3, detail: usize| {
            let middle = at + turned * off;
            let line: Vec<(f32, f32)> = (0..=detail)
                .map(|row| {
                    let up = row as f32 / detail as f32 * PI;
                    (-up.cos(), up.sin())
                })
                .collect();
            shape.lathe(
                &line,
                detail * 2,
                Skin::Paint,
                |_, _| color,
                |up, out| middle + turned * (Vec3::new(out.x, up, out.y) * size),
            );
        };
        eye(
            Vec3::Z * 0.004,
            Vec3::new(0.060, 0.066, 0.026),
            white,
            detail,
        );
        let dark = Vec3::new(0.018, 0.012, 0.012);
        let inward = -sign * 0.008;
        let ahead = if body.fine { 0.0 } else { 0.004 };
        // A colored ring around a pupil.
        let iris = Vec3::new(inward, -0.006, -0.012 - ahead);
        let edge = figure.eyes * 0.30;
        eye(iris, Vec3::new(0.0395, 0.0500, 0.0165), edge, detail);
        let inner = iris + Vec3::new(0.0, -0.002, -0.0030);
        eye(
            inner,
            Vec3::new(0.0335, 0.0435, 0.0158),
            figure.eyes,
            detail,
        );
        let pupil = iris + Vec3::new(0.0, 0.002, -0.0062);
        eye(pupil, Vec3::new(0.0195, 0.0265, 0.0140), dark, detail);
        let glint = Vec3::new(inward - 0.013, 0.014, -0.0285 - ahead);
        let small = detail.min(6);
        eye(
            glint,
            Vec3::new(0.011, 0.014, 0.006),
            Vec3::splat(0.95),
            small,
        );
    }
    body.hard(shape, 2);

    let mut shape = Shape::new(body.fine, figure.seed);
    let brow = match figure.hair {
        Hair::None => skin * Vec3::new(0.30, 0.22, 0.18),
        _ => figure.hair_color * 0.9,
    };
    let steps = shape.many(8, 3);
    let sides = shape.many(7, 4);
    for sign in [-1.0, 1.0] {
        let line: Vec<(Vec3, f32)> = (0..=steps)
            .map(|step| {
                let part = step as f32 / steps as f32;
                let x = sign * (0.048 + 0.104 * part);
                let y = 1.650 + 0.020 * (part * PI * 0.85).sin() - 0.004 * part;
                let thick = 0.0190 * (1.0 - 0.55 * (part * 2.0 - 1.0).abs().powi(3));
                (front(x, y) + Vec3::NEG_Z * 0.002, thick)
            })
            .collect();
        shape.tube(&line, sides, Skin::Soft, |_| brow);
    }
    // A smile that is a little higher on one side.
    let steps = shape.many(12, 4);
    let mouth: Vec<(Vec3, f32)> = (0..=steps)
        .map(|step| {
            let part = step as f32 / steps as f32 * 2.0 - 1.0;
            let y = 1.396 + 0.032 * part * part + 0.009 * part;
            let thick = 0.0082 * (1.0 - 0.5 * part.abs().powi(4));
            (front(part * 0.088, y), thick)
        })
        .collect();
    let lips = skin * Vec3::new(0.32, 0.10, 0.09);
    shape.tube(&mouth, sides, Skin::Soft, |_| lips);
    body.hard(shape, 2);
}

/// Where hair grows, before anything is taken away.
pub fn scalp(at: Vec3) -> f32 {
    egg(
        at,
        Vec3::new(0.0, 1.580, 0.020),
        Vec3::new(0.284, 0.284, 0.270),
    )
}

fn hair(body: &mut Body, figure: &Figure) {
    if figure.hair == Hair::None {
        return;
    }
    let has_hat = !matches!(figure.hat, Hat::None | Hat::Goggles);
    let seed = figure.seed as f32 * 3.7;
    // Locks that fall over the forehead.
    let mut dice = real_engine::dice::Dice::new(figure.seed ^ 0x4A1);
    let part_at = if dice.roll() < 0.5 { -0.07 } else { 0.07 };
    let locks: Vec<[(Vec3, f32); 2]> = (0..7)
        .map(|lock| {
            let part = lock as f32 / 6.0 * 2.0 - 1.0;
            let from = Vec3::new(part_at * 0.6, 1.830, -0.030);
            let turn = part * 1.15;
            let end = Vec3::new(turn.sin() * 0.262, 0.0, -turn.cos() * 0.250);
            let down = 1.700 - 0.055 * part.abs() - dice.between(0.0, 0.035);
            [(from, 0.050), (end.with_y(down), 0.030)]
        })
        .collect();
    // Over the top they lie on each other from the front to the back, and
    // their ends stand off.
    let on_head = |back: f32, aside: f32, out: f32| {
        let way = Vec3::new(
            aside.sin(),
            back.cos() * aside.cos(),
            back.sin() * aside.cos(),
        );
        Vec3::new(0.0, 1.585, 0.020) + way * Vec3::new(0.262, 0.262, 0.250) * out
    };
    let tufts: Vec<[(Vec3, f32); 2]> = [(-0.42, 3, 0.36), (0.02, 4, 0.34), (0.46, 3, 0.40)]
        .into_iter()
        .flat_map(|(back, count, apart)| {
            (0..count).map(move |tuft| (back, (tuft as f32 - (count - 1) as f32 * 0.5) * apart))
        })
        .flat_map(|(back, aside)| {
            let back = back + dice.about(0.08);
            let side = aside + part_at * 0.8 + dice.about(0.06);
            let long = dice.between(0.40, 0.54);
            let turn = aside * 0.35 + part_at * 2.0;
            let foot = (on_head(back, side, 0.93), 0.052);
            let bend = (on_head(back + long * 0.6, side + turn * 0.6, 1.00), 0.046);
            let tip = on_head(back + long, side + turn, dice.between(1.14, 1.22));
            [[foot, bend], [bend, (tip, 0.010)]]
        })
        .collect();
    // Balls all over the head for curls.
    let curls: Vec<Vec3> = (0..46)
        .map(|index| {
            let up = 1.0 - (index as f32 + 0.5) / 46.0 * 1.45;
            let turn = index as f32 * 2.399_963 + seed;
            let out = (1.0 - up * up).max(0.0).sqrt();
            let way = Vec3::new(out * turn.cos(), up, out * turn.sin());
            Vec3::new(0.0, 1.585, 0.020) + way * Vec3::new(0.262, 0.262, 0.250)
        })
        .collect();
    let style = figure.hair;
    let distance = |at: Vec3| {
        let side = mirrored(at);
        let strands = 0.007 * ((at.x * 60.0 + at.y * 8.0 + seed).sin() + noise(at * 14.0));
        let mut far = scalp(at) + strands;
        // Free for the face, the ears and the neck.
        let open = egg(
            at,
            Vec3::new(0.0, 1.455, -0.270),
            Vec3::new(0.232, 0.235, 0.235),
        );
        far = cut(far, open, 0.03);
        far = cut(far, ball(side, Vec3::new(0.300, 1.475, 0.0), 0.085), 0.03);
        far = join(far, 1.0, 0.0).max(1.385 + 0.10 * (-at.z * 4.0).max(0.0) - at.y);
        match style {
            Hair::Curly => {
                for curl in &curls {
                    let is_free = curl.z > -0.10 || curl.y > 1.70;
                    if is_free {
                        far = join(far, ball(at, *curl, 0.072), 0.02);
                    }
                }
            }
            Hair::Long | Hair::Short | Hair::Tail => {
                if !has_hat {
                    for [from, to] in &locks {
                        far = join(far, limb(at, *from, *to), 0.022);
                    }
                    for [from, to] in &tufts {
                        far = join(far, limb(at, *from, *to), 0.014);
                    }
                }
            }
            Hair::None => {}
        }
        if style == Hair::Long {
            // Down to the shoulders, around the neck.
            let fall = egg(
                at,
                Vec3::new(0.0, 1.400, 0.085),
                Vec3::new(0.268, 0.310, 0.180),
            );
            let fall = cut(
                fall,
                egg(
                    at,
                    Vec3::new(0.0, 1.36, -0.19),
                    Vec3::new(0.20, 0.34, 0.235),
                ),
                0.03,
            );
            let sides = limb(
                side,
                (Vec3::new(0.248, 1.60, -0.02), 0.052),
                (Vec3::new(0.225, 1.25, -0.02), 0.030),
            );
            far = join(far, join(fall, sides, 0.05) + strands, 0.03);
        }
        if style == Hair::Tail {
            let knot = ball(at, Vec3::new(0.0, 1.640, 0.305), 0.052);
            let high = limb(
                at,
                (Vec3::new(0.0, 1.640, 0.330), 0.050),
                (Vec3::new(0.0, 1.480, 0.425), 0.078),
            );
            let low = limb(
                at,
                (Vec3::new(0.0, 1.480, 0.425), 0.078),
                (Vec3::new(0.0, 1.240, 0.395), 0.018),
            );
            far = join(
                join(far, knot, 0.02),
                join(high, low, 0.03) + strands,
                0.012,
            );
        }
        if has_hat {
            far = far.max(at.y - 1.700 - 0.1 * at.z);
        }
        far
    };
    let color = figure.hair_color;
    let has_tail = style == Hair::Tail;
    body.dress(Stuff::Hair, move |at: Vec3| {
        match has_tail && at.z > 0.325 {
            true => Lay::Around {
                from: Vec3::new(0.0, 1.700, 0.350),
                to: Vec3::new(0.0, 1.240, 0.400),
                radius: 0.070,
            },
            false => wound(0.27)(at),
        }
    });
    body.soft(Part {
        skin: Skin::Soft,
        low: Vec3::new(-0.36, 1.08, -0.34),
        high: Vec3::new(0.36, 1.94, 0.52),
        cell: body.cell(0.025, 0.075),
        distance,
        color: |at: Vec3, normal: Vec3| {
            let strand = 0.5 + 0.5 * (at.x * 60.0 + at.y * 8.0 + seed).sin();
            color * (0.80 + 0.28 * strand + 0.16 * normal.y.max(0.0))
        },
        weigh: |_| only(2),
    });
}

fn hat(body: &mut Body, figure: &Figure) {
    let color = figure.hat_color;
    const LOW: f32 = 1.655;
    // Lower at the back than at the front.
    const TILT: f32 = 0.15;
    let around = Vec3::new(0.0, LOW, 0.016);
    let dome_size = Vec3::new(0.300, 0.282, 0.292);
    let dome = |at: Vec3| egg(at + Vec3::Y * at.z * TILT, around, dome_size);
    let shade = |at: Vec3, normal: Vec3| {
        let low = 1.0 - 0.10 * (1.0 - normal.y.clamp(0.0, 1.0));
        cloth(color, at) * low
    };
    let cell = body.cell(0.025, 0.075);
    let mut shape = Shape::new(body.fine, figure.seed);
    let is_fine = body.fine;
    let grid = |fine: (usize, usize), plain: (usize, usize)| if is_fine { fine } else { plain };
    // The brims of the other hats, by how far out they are.
    let straw = figure.hat == Hat::Straw;
    body.dress(if straw { Stuff::Straw } else { Stuff::Cloth }, wound(0.30));
    let brim = |shape: &mut Shape,
                from: f32,
                to: f32,
                height: &dyn Fn(f32, f32) -> f32,
                color: &dyn Fn(Vec3) -> Vec3| {
        let sheet = |u: f32, v: f32| {
            let (turn, out) = (-u * TAU, from + (to - from) * v);
            let up = LOW + height(turn, out);
            Vec3::new(turn.cos() * out, up, 0.016 - turn.sin() * out)
        };
        let grid = if shape.fine { (44, 9) } else { (14, 2) };
        shape.sheet(grid, true, 0.011, Skin::Soft, sheet, |at, up| {
            color(at) * if up { 1.0 } else { 0.72 }
        });
    };
    // A ribbon around the crown.
    let ribbon = |shape: &mut Shape, low: (f32, f32), high: (f32, f32), color: Vec3| {
        let sheet = |u: f32, v: f32| {
            let turn = -u * TAU;
            let (up, out) = (high.0 + (low.0 - high.0) * v, high.1 + (low.1 - high.1) * v);
            Vec3::new(turn.cos() * out, LOW + up, 0.016 - turn.sin() * out)
        };
        let grid = if shape.fine { (40, 2) } else { (14, 1) };
        shape.sheet(grid, true, 0.007, Skin::Soft, sheet, |at, _| {
            cloth(color, at)
        });
    };
    match figure.hat {
        Hat::None => return,
        Hat::Goggles => return wear::goggles(body, figure),
        Hat::Cap => {
            const THICK: f32 = 0.0085;
            let edge = |z: f32| LOW - z * TILT - 0.004;
            let crown = |u: f32, v: f32| {
                let (turn, up) = (-u * TAU, (1.0 - v * 1.012) * FRAC_PI_2);
                let way = Vec3::new(turn.cos() * up.cos(), up.sin(), -turn.sin() * up.cos());
                let at = around + way * (dome_size - Vec3::splat(THICK));
                at - Vec3::Y * at.z * TILT
            };
            // The seam at its edge is darker.
            shape.sheet(
                grid((40, 14), (12, 4)),
                true,
                THICK,
                Skin::Soft,
                crown,
                |at, up| {
                    let hem = body.fine && at.y < edge(at.z) + 0.030;
                    cloth(color, at)
                        * if !up {
                            0.45
                        } else if hem {
                            0.86
                        } else {
                            1.0
                        }
                },
            );
            let peak = |u: f32, v: f32| {
                let side = u * 2.0 - 1.0;
                let near = side * 0.98;
                let near = Vec2::new(near.sin() * 0.282, 0.016 - near.cos() * 0.274);
                let far = side * 1.80;
                let far = Vec2::new(far.sin() * 0.240, -0.232 - far.cos() * 0.250);
                let at = near.lerp(far, v);
                let falls = 0.75 * far.x * far.x + 0.030;
                Vec3::new(
                    at.x,
                    edge(near.y) + 0.010 - falls * v * (0.5 + 0.5 * v),
                    at.y,
                )
            };
            shape.sheet(
                grid((26, 9), (8, 2)),
                false,
                0.0095,
                Skin::Soft,
                peak,
                |at, up| cloth(color, at) * if up { 0.94 } else { 0.60 },
            );
            // Seams, a band and a button.
            let steps = shape.many(14, 0);
            for seam in 0..if body.fine { 6 } else { 0 } {
                let turn = seam as f32 / 6.0 * TAU + TAU / 12.0;
                let line: Vec<(Vec3, f32)> = (0..=steps)
                    .map(|step| {
                        let up = 0.10 + step as f32 / steps as f32 * 1.40;
                        let way = Vec3::new(turn.cos() * up.cos(), up.sin(), turn.sin() * up.cos());
                        let from = Vec3::new(0.0, LOW, 0.016) + way * 0.5;
                        (touch(from, -way, dome) - way * 0.0012, 0.0042)
                    })
                    .collect();
                shape.tube(&line, 5, Skin::Soft, |_| color * 0.62);
            }
            let detail = shape.many(8, 4);
            let button = Vec3::new(0.0, LOW + 0.279, 0.016);
            shape.ball(
                button,
                Vec3::new(0.034, 0.018, 0.034),
                detail,
                Skin::Soft,
                color * 0.92,
            );
        }
        Hat::Straw => {
            let fine = body.fine;
            let woven = |at: Vec3, ring: f32| {
                let ring = if fine {
                    0.14 * (ring * 150.0).sin()
                } else {
                    0.0
                };
                color * (0.92 + ring + 0.05 * noise(at * 9.0))
            };
            let height = |turn: f32, out: f32| {
                0.8 * (out - 0.30).max(0.0).powi(2) * 1.5 - 0.010
                    + 0.014 * (turn * 3.0).sin() * (out / 0.4)
            };
            brim(&mut shape, 0.25, 0.455, &height, &|at| {
                woven(at, Vec2::new(at.x, at.z - 0.016).length())
            });
            ribbon(
                &mut shape,
                (0.004, 0.307),
                (0.066, 0.296),
                figure.shirt * 0.8,
            );
            body.soft(Part {
                skin: Skin::Soft,
                low: Vec3::new(-0.47, LOW - 0.07, -0.47),
                high: Vec3::new(0.47, 1.96, 0.50),
                cell,
                distance: |at: Vec3| {
                    let crown = -join(-dome(at), -(at.y - 1.880), 0.05);
                    crown.max(LOW - 0.02 - at.y)
                },
                color: |at: Vec3, _: Vec3| woven(at, at.y),
                weigh: |_| only(2),
            });
        }
        Hat::Pointed => {
            let height = |turn: f32, out: f32| {
                0.022 - 0.16 * (out - 0.28).max(0.0) + 0.016 * (turn * 3.0).cos() * out
            };
            brim(&mut shape, 0.27, 0.455, &height, &|at| cloth(color, at));
            let lines = [
                (Vec3::new(0.0, LOW, 0.016), 0.316),
                (Vec3::new(0.0, LOW + 0.24, 0.040), 0.165),
                (Vec3::new(0.02, LOW + 0.44, 0.110), 0.075),
                (Vec3::new(0.06, LOW + 0.55, 0.210), 0.022),
            ];
            ribbon(&mut shape, (0.026, 0.316), (0.086, 0.290), figure.shoes);
            body.soft(Part {
                skin: Skin::Soft,
                low: Vec3::new(-0.46, LOW - 0.08, -0.46),
                high: Vec3::new(0.46, LOW + 0.62, 0.48),
                cell,
                distance: |at: Vec3| {
                    let mut cone = f32::MAX;
                    for pair in lines.windows(2) {
                        cone = join(cone, limb(at, pair[0], pair[1]), 0.03);
                    }
                    let folds = 0.008 * (at.y * 34.0 + at.x * 6.0).sin();
                    (cone + folds).max(LOW - 0.02 - at.y)
                },
                color: shade,
                weigh: |_| only(2),
            });
        }
    }
    body.hard(shape, 2);
}

fn clothes(body: &mut Body, figure: &Figure) {
    let wide = wide(figure);
    let color = figure.shirt;
    let out = Vec3::X * (wide - 1.0) * 0.17;
    let (shoulder, elbow, wrist) = (SHOULDER + out, ELBOW + out, WRIST + out);
    // Arms alone are looked at from close by.
    let cell = match figure.arms_only {
        true => body.cell(0.014, 0.036),
        false => body.cell(0.025, 0.075),
    };
    let end = match figure.sleeves {
        true => wrist.lerp(elbow, 0.10),
        false => shoulder.lerp(elbow, 0.86),
    };
    let along = (elbow - shoulder).normalize();
    let fore = (wrist - elbow).normalize();
    let sleeve = |at: Vec3| {
        let side = mirrored(at);
        let from = shoulder - along * 0.02;
        match figure.sleeves {
            true => {
                let upper = limb(side, (from, 0.076), (elbow, 0.064));
                let lower = limb(side, (elbow, 0.064), (wrist, 0.060));
                let far = join(upper, lower, 0.02) - 0.004 * (side.y * 70.0).sin().max(0.0);
                -join(-far, -(side - end).dot(fore), 0.024)
            }
            // Short ones are wider at their end.
            false => {
                let far = limb(side, (from, 0.076), (elbow, 0.094));
                -join(-far, -(side - end).dot(along), 0.024)
            }
        }
    };
    let shirt = |at: Vec3| {
        let folds = 0.004 * (at.y * 42.0 + at.x * 11.0).sin() * rise(-at.y, -0.95, -0.82);
        let mut far = trunk(at, wide) - 0.012 + folds;
        // A little wider at its lower edge, over the belt.
        far -= 0.010 * rise(-at.y, -0.86, -0.78);
        far = -join(-far, -(0.772 - at.y), 0.026);
        far = join(far, sleeve(at), 0.035);
        // Room for the neck.
        cut(far, ball(at, Vec3::new(0.0, 1.300, -0.042), 0.110), 0.02)
    };
    let high = Vec3::new(shoulder.x + 0.26, 1.28, 0.24 * wide.max(1.0));
    body.dress(Stuff::Cloth, move |at: Vec3| {
        match mirrored(at).x > shoulder.x - 0.02 {
            true => limb_lay(at, shoulder, wrist, 0.072),
            false => wound(0.165)(at),
        }
    });
    body.soft(Part {
        skin: Skin::Soft,
        low: Vec3::new(-high.x, if figure.sleeves { 0.62 } else { 0.74 }, -high.z),
        high,
        cell,
        distance: shirt,
        color: |at: Vec3, _: Vec3| {
            let side = mirrored(at);
            // The hems are sewn double.
            let near = match figure.sleeves {
                true => (side - end).dot(fore),
                false => (side - end).dot(along),
            };
            let is_sleeve = side.x > shoulder.x - 0.03;
            let hem = (is_sleeve && near > -0.024) || (!is_sleeve && at.y < 0.795);
            cloth(color, at) * if hem { 0.80 } else { 1.0 }
        },
        weigh: |at: Vec3| {
            // Of the arm is what is nearer to the sleeve than to the trunk.
            let own = trunk(at, wide) - 0.012 - sleeve(at);
            let part =
                rise(own, -0.030, 0.020) * rise(at.x.abs(), shoulder.x - 0.07, shoulder.x - 0.01);
            let (trunk, arm) = (trunk_weights(at), arm_weights(at - out * at.x.signum()));
            if part < 0.5 {
                trunk
            } else {
                arm
            }
        },
    });
    body.dress(Stuff::Cloth, wound(0.12));
    // The collar: two flaps that are open at the front.
    let mut shape = Shape::new(body.fine, figure.seed);
    let collar: &[f32] = if figure.scarf { &[] } else { &[-1.0, 1.0] };
    for &sign in collar {
        let flap = |u: f32, v: f32| {
            let u = if sign > 0.0 { u } else { 1.0 - u };
            let from = 0.10 + v * 0.40;
            let turn = from + (PI + 0.06 - from) * u;
            let falls = v * (0.050 + 0.036 * (1.0 - rise(u, 0.0, 0.45)));
            let out = 0.100 + 0.030 * (v * 3.0).min(1.0) + falls * 0.55;
            let z = -0.004 - turn.cos() * out / 1.06;
            Vec3::new(turn.sin() * out * sign, 1.282 - falls - z * 0.10, z)
        };
        let grid = if body.fine { (18, 6) } else { (5, 2) };
        shape.sheet(grid, false, 0.0085, Skin::Soft, flap, |at, _| {
            cloth(color * 1.22, at)
        });
    }
    let front =
        |x: f32, y: f32| touch(Vec3::new(x, y, -0.6), Vec3::Z, |at| trunk(at, wide) - 0.012);
    let pale = Vec3::new(0.85, 0.85, 0.80);
    if figure.bag != Bag::Backpack || body.fine {
        for button in 0..3 {
            let at = front(0.0, 1.130 - button as f32 * 0.075);
            shape.nail(at + Vec3::Z * 0.002, Vec3::NEG_Z, 0.0125, Skin::Paint, pale);
        }
    }
    body.hard(shape, 1);
    body.made_of(Stuff::Leather);
    // A belt with a buckle.
    let leather = figure.shoes * 0.85;
    const BELT: f32 = 0.170;
    let belt = |u: f32, v: f32| {
        let turn = u * TAU;
        let (x, z) = (
            turn.cos() * BELT * wide.sqrt(),
            -turn.sin() * BELT * 0.84 * wide,
        );
        Vec3::new(x, 0.781 - v * 0.052, z)
    };
    let mut shape = Shape::new(body.fine, figure.seed);
    let grid = if body.fine { (36, 2) } else { (12, 1) };
    shape.sheet(grid, true, 0.011, Skin::Soft, belt, |_, _| leather);
    let at = Vec3::new(0.0, 0.755, -(BELT * 0.84 * wide + 0.012));
    let gold = Vec3::new(0.80, 0.52, 0.10);
    let tone = crate::shape::Tone::new(Skin::Gold, gold);
    if body.fine {
        for (size, off) in [
            (Vec3::new(0.070, 0.011, 0.012), Vec3::Y * 0.022),
            (Vec3::new(0.070, 0.011, 0.012), Vec3::NEG_Y * 0.022),
            (Vec3::new(0.011, 0.055, 0.012), Vec3::X * 0.030),
            (Vec3::new(0.011, 0.055, 0.012), Vec3::NEG_X * 0.030),
            (Vec3::new(0.036, 0.008, 0.012), Vec3::X * 0.012),
        ] {
            shape.board(size, 1, tone, |local| at + off + local);
        }
    } else {
        shape.board(Vec3::new(0.075, 0.060, 0.02), 1, tone, |local| at + local);
    }
    body.hard(shape, 0);
}

fn arms(body: &mut Body, figure: &Figure) {
    let out = Vec3::X * (wide(figure) - 1.0) * 0.17;
    let (shoulder, elbow, wrist) = (SHOULDER + out, ELBOW + out, WRIST + out);
    let skin = figure.color;
    let paint = |at: Vec3, _: Vec3| skin * (1.0 + 0.03 * noise(at * 9.0));
    body.made_of(Stuff::Skin);
    if !figure.sleeves {
        for sign in [-1.0f32, 1.0] {
            let low = Vec3::new(if sign < 0.0 { -0.45 } else { 0.10 }, 0.64, -0.08);
            let low = low + out * sign.min(0.0);
            body.soft(Part {
                skin: Skin::Soft,
                low,
                high: Vec3::new(low.x + 0.35 + out.x, 1.20, 0.08),
                cell: body.cell(0.024, 0.044),
                distance: |at: Vec3| {
                    let side = Vec3::new(at.x * sign, at.y, at.z);
                    let upper = limb(side, (shoulder, 0.056), (elbow, 0.049));
                    join(upper, limb(side, (elbow, 0.050), (wrist, 0.040)), 0.02)
                },
                color: paint,
                weigh: |at: Vec3| arm_weights(at - out * at.x.signum()),
            });
        }
    }
    // Hands with four fingers and a thumb, a little bent.
    let down = (wrist - elbow).normalize();
    let hand = |side: Vec3| {
        let palm = wrist + down * 0.066 + Vec3::NEG_Z * 0.004;
        let local = side - palm;
        // Flat against the leg.
        let flat = Vec3::new(local.x * 1.42, local.y, local.z);
        let mut far = (egg(flat, Vec3::ZERO, Vec3::new(0.044, 0.056, 0.049))) * 0.74;
        far = join(
            far,
            limb(side, (wrist - down * 0.02, 0.0385), (palm, 0.034)),
            0.03,
        );
        for finger in 0..4 {
            let part = finger as f32 / 3.0 * 2.0 - 1.0;
            let from = palm + down * 0.036 + Vec3::Z * part * 0.034;
            let long = 0.062 - 0.012 * (part - 0.25).abs() - if finger == 3 { 0.012 } else { 0.0 };
            let middle = from + down * long * 0.62 + Vec3::Z * part * 0.006;
            let tip = middle + (down + Vec3::NEG_X * 0.45).normalize() * long * 0.55;
            let one = join(
                limb(side, (from, 0.0185), (middle, 0.0175)),
                limb(side, (middle, 0.0175), (tip, 0.0150)),
                0.006,
            );
            far = join(far, one, 0.010);
        }
        let root = palm - down * 0.012 + Vec3::NEG_Z * 0.030;
        let knuckle = root + Vec3::new(-0.012, -0.022, -0.036);
        let tip = knuckle + Vec3::new(-0.004, -0.040, -0.010);
        let thumb = join(
            limb(side, (root, 0.022), (knuckle, 0.0190)),
            limb(side, (knuckle, 0.0190), (tip, 0.0155)),
            0.008,
        );
        join(far, thumb, 0.016)
    };
    // Closed around a bar from front to back.
    let fist = |side: Vec3| {
        let palm = wrist + down * 0.066;
        let on = |along: f32, inward: f32, z: f32| {
            palm + down * along + Vec3::NEG_X * inward + Vec3::Z * z
        };
        let local = side - palm;
        let flat = Vec3::new(local.x * 1.42, local.y, local.z);
        let mut far = egg(flat, Vec3::ZERO, Vec3::new(0.044, 0.060, 0.049)) * 0.74;
        far = join(
            far,
            limb(side, (wrist - down * 0.02, 0.0385), (palm, 0.034)),
            0.03,
        );
        let bent = |points: [Vec3; 4], thick: [f32; 4]| {
            let parts = (0..3).map(|at| {
                limb(
                    side,
                    (points[at], thick[at]),
                    (points[at + 1], thick[at + 1]),
                )
            });
            parts.fold(f32::MAX, |far, part| join(far, part, 0.006))
        };
        for finger in 0..4 {
            let z = (finger as f32 / 3.0 * 2.0 - 1.0) * 0.036;
            // The little finger is shorter.
            let last = if finger == 3 { 0.004 } else { 0.0 };
            let points = [
                on(0.048, 0.004, z),
                on(0.074 - last, 0.040, z),
                on(0.054 - last, 0.082 - last, z),
                on(0.020, 0.080 - last, z),
            ];
            far = join(far, bent(points, [0.0190, 0.0178, 0.0165, 0.0150]), 0.005);
        }
        let thumb = [
            on(-0.012, 0.006, -0.030),
            on(-0.018, 0.034, -0.050),
            on(0.000, 0.066, -0.056),
            on(0.028, 0.088, -0.046),
        ];
        join(far, bent(thumb, [0.0220, 0.0195, 0.0175, 0.0155]), 0.008)
    };
    for sign in [-1.0, 1.0] {
        let middle = (wrist + down * 0.075) * Vec3::new(sign, 1.0, 1.0);
        let half = match figure.arms_only {
            true => Vec3::new(0.125, 0.120, 0.125),
            false => Vec3::new(0.095, 0.120, 0.125),
        };
        body.soft(Part {
            skin: Skin::Soft,
            low: middle - half,
            high: middle + half,
            cell: match figure.arms_only {
                true => body.cell(0.0065, 0.017),
                false => body.cell(0.0125, 0.032),
            },
            distance: |at: Vec3| {
                let side = Vec3::new(at.x * sign, at.y, at.z);
                match figure.arms_only {
                    true => fist(side),
                    false => hand(side),
                }
            },
            color: paint,
            weigh: |_| only(if sign < 0.0 { 4 } else { 6 }),
        });
    }
}

fn legs(body: &mut Body, figure: &Figure) {
    let wide = wide(figure);
    let color = figure.trousers;
    let ankle = Vec3::new(0.102, 0.165, 0.0);
    let trousers = move |at: Vec3| match at.y > 0.64 {
        true => wound(0.165)(at),
        false => limb_lay(at, ankle + (HIP - ankle) * 1.3, ankle, 0.090),
    };
    body.dress(Stuff::Denim, trousers);
    body.soft(Part {
        skin: Skin::Soft,
        low: Vec3::new(-0.30, 0.14, -0.24),
        high: Vec3::new(0.30, 0.80, 0.26),
        cell: body.cell(0.026, 0.078),
        distance: |at: Vec3| {
            let side = mirrored(at);
            let hips = egg(
                at,
                Vec3::new(0.0, 0.700, 0.008),
                Vec3::new(0.176 * wide.sqrt(), 0.125, 0.150 * wide),
            );
            let waist = limb(
                Vec3::new(at.x / wide.sqrt(), at.y, at.z / (0.84 * wide)),
                (Vec3::new(0.0, 0.70, 0.0), 0.160),
                (Vec3::new(0.0, 0.79, 0.0), 0.150),
            ) * 0.84;
            let hips = join(hips, waist, 0.03);
            let upper = limb(side, (HIP, 0.100), (KNEE, 0.084));
            let lower = limb(side, (KNEE, 0.084), (ankle, 0.083));
            let folds = 0.004
                * (at.y * 75.0 + at.z * 20.0).sin()
                * (1.0 - rise((at.y - KNEE.y).abs(), 0.03, 0.10));
            let leg = join(upper, lower, 0.03) + folds;
            let far = join(hips, leg, 0.035);
            far.max(0.165 - at.y)
        },
        color: |at: Vec3, _: Vec3| {
            let seam = at.x.abs() < 0.008 && at.z < 0.0 && at.y > 0.62;
            // Worn a little at the knees.
            let worn = 0.22 * (1.0 - at.distance(Vec3::new(at.x, KNEE.y, -0.09)) / 0.11).max(0.0);
            cloth(color, at) * if seam { 0.7 } else { 1.0 + worn }
        },
        weigh: leg_weights,
    });
    // Turned up ends.
    let cuff = color * 1.7 + Vec3::splat(0.03);
    let leather = figure.shoes;
    for sign in [-1.0, 1.0] {
        let bone = if sign < 0.0 { 8 } else { 10 };
        let middle = Vec3::new(ankle.x * sign, 0.0, 0.0);
        if !figure.boots {
            body.dress(Stuff::Denim, trousers);
            body.soft(Part {
                skin: Skin::Soft,
                low: middle + Vec3::new(-0.11, 0.13, -0.11),
                high: middle + Vec3::new(0.11, 0.24, 0.11),
                cell: body.cell(0.022, 0.066),
                distance: |at: Vec3| {
                    let out = Vec2::new(at.x - middle.x, at.z).length() - 0.095;
                    -join(-out, -((at.y - 0.187).abs() - 0.029), 0.016)
                },
                color: |at: Vec3, _: Vec3| cloth(cuff, at),
                weigh: |_| only(bone),
            });
        }
        body.made_of(Stuff::Leather);
        let foot = |at: Vec3| {
            let shaft = limb(
                at,
                (middle + Vec3::Y * 0.17, 0.074),
                (middle + Vec3::Y * 0.080, 0.078),
            );
            let toe = egg(
                at,
                middle + Vec3::new(0.008 * sign, 0.052, -0.098),
                Vec3::new(0.090, 0.078, 0.128),
            );
            let heel = egg(
                at,
                middle + Vec3::new(0.0, 0.050, 0.030),
                Vec3::new(0.080, 0.080, 0.078),
            );
            join(join(shaft, toe, 0.05), heel, 0.03)
        };
        let thick = if body.fine { 0.012 } else { 0.004 };
        body.soft(Part {
            skin: Skin::Soft,
            low: middle + Vec3::new(-0.125, 0.0, -0.25),
            high: middle + Vec3::new(0.125, 0.22, 0.13),
            cell: body.cell(0.016, 0.066),
            distance: |at: Vec3| {
                // The sole stands out a little.
                let sole = foot(at.with_y(at.y.max(0.040))) - thick;
                let sole = -join(-sole, -(at.y - 0.030), 0.016);
                let boot = foot(at);
                -join(-join(boot, sole, 0.012), -(-at.y), 0.016)
            },
            color: |at: Vec3, _: Vec3| {
                // Shoes have pale soles, and boots dark ones.
                let sole = match figure.boots {
                    true => leather * 0.34,
                    false => Vec3::new(0.62, 0.58, 0.50),
                };
                let light = 1.0 + 0.10 * noise(at * 22.0) + 0.18 * rise(-at.z, 0.12, 0.20);
                sole.lerp(leather * light, rise(at.y, 0.024, 0.042))
            },
            weigh: |_| only(bone),
        });
        if body.fine && !figure.boots {
            body.made_of(Stuff::Cloth);
            let mut shape = Shape::new(true, figure.seed);
            for lace in 0..3 {
                let part = lace as f32 / 2.0;
                let z = -0.062 - 0.050 * part;
                let line: Vec<(Vec3, f32)> = (0..=6)
                    .map(|step| {
                        let x = (step as f32 / 6.0 * 2.0 - 1.0) * 0.036;
                        let from = Vec3::new(middle.x + x, 0.40, z - 0.012 * (x / 0.036).powi(2));
                        let way = Vec3::new(0.0, -1.0, 0.35).normalize();
                        (touch(from - way * 0.05, way, foot), 0.0062)
                    })
                    .collect();
                shape.tube(&line, 5, Skin::Soft, |_| Vec3::new(0.62, 0.52, 0.36));
            }
            body.hard(shape, bone);
        }
    }
}

fn backpack(body: &mut Body, figure: &Figure) {
    let wide = wide(figure);
    let canvas = figure.bag_color;
    let leather = figure.shoes * 0.75;
    let back = 0.135 * wide;
    let at_back = |x: f32, y: f32, z: f32| Vec3::new(x, y, back + z);
    let pack = |at: Vec3| {
        let main = slab(
            at,
            at_back(0.0, 1.000, 0.088),
            Vec3::new(0.158, 0.185, 0.092),
            0.055,
        );
        let pocket = slab(
            at,
            at_back(0.0, 0.915, 0.185),
            Vec3::new(0.105, 0.075, 0.040),
            0.028,
        );
        let sides = slab(
            mirrored(at),
            at_back(0.165, 0.920, 0.085),
            Vec3::new(0.032, 0.080, 0.055),
            0.024,
        );
        join(join(main, pocket, 0.012), sides, 0.012)
    };
    body.made_of(Stuff::Cloth);
    body.soft(Part {
        skin: Skin::Soft,
        low: at_back(-0.24, 0.79, -0.03),
        high: at_back(0.24, 1.21, 0.25),
        cell: body.cell(0.025, 0.075),
        distance: pack,
        color: |at: Vec3, _: Vec3| cloth(canvas, at),
        weigh: |_| only(1),
    });
    body.made_of(Stuff::Leather);
    // The flap over it.
    let thick = body.thin(0.010, 0.075);
    body.soft(Part {
        skin: Skin::Soft,
        low: at_back(-0.20, 1.02, -0.03),
        high: at_back(0.20, 1.24, 0.24),
        cell: body.cell(0.024, 0.072),
        distance: |at: Vec3| {
            let lower = 1.055 - 0.030 * (at.x * 18.0).cos().max(0.0);
            -join(-(pack(at) - thick), -(lower - at.y), 0.010)
        },
        color: |at: Vec3, _: Vec3| cloth(leather * 1.35, at),
        weigh: |_| only(1),
    });
    body.dress(Stuff::Knit, move |_| Lay::Around {
        from: Vec3::new(0.0, 1.228, back + 0.075),
        to: Vec3::new(1.0, 1.228, back + 0.075),
        radius: 0.060,
    });
    // A rolled blanket on top.
    let roll = canvas.lerp(Vec3::new(0.62, 0.20, 0.05), 0.75);
    let (left, right) = (at_back(-0.175, 1.228, 0.075), at_back(0.175, 1.228, 0.075));
    body.soft(Part {
        skin: Skin::Soft,
        low: at_back(-0.24, 1.15, -0.01),
        high: at_back(0.24, 1.31, 0.16),
        cell: body.cell(0.024, 0.072),
        distance: |at: Vec3| {
            let round = limb(at, (left, 0.058), (right, 0.058));
            let ends = at.x.abs() - 0.198;
            let straps = if (at.x.abs() - 0.095).abs() < 0.014 {
                0.006
            } else {
                0.0
            };
            -join(-(round - straps), -ends, 0.02)
        },
        color: |at: Vec3, _: Vec3| match (at.x.abs() - 0.095).abs() < 0.018 {
            true => leather,
            false => cloth(roll, at) * if at.x.abs() > 0.185 { 1.25 } else { 1.0 },
        },
        weigh: |_| only(1),
    });
    body.made_of(Stuff::Leather);
    // Straps over the shoulders, and one across the chest.
    let mut shape = Shape::new(body.fine, figure.seed);
    let gold = Vec3::new(0.80, 0.52, 0.10);
    let near = |from: Vec3, way: Vec3| touch(from, way, |at| trunk(at, wide) - 0.012 - 0.007);
    let front = |x: f32, y: f32| near(Vec3::new(x, y, -0.6), Vec3::Z);
    for sign in [-1.0, 1.0] {
        let strap = |u: f32, v: f32| {
            // From the front over the shoulder to the pack.
            let turn = (v * 1.10 - 0.05).clamp(0.0, 1.0);
            let (low, high) = (0.870, 1.115);
            let x = 0.122 + 0.026 * (1.0 - (v * 2.5).min(1.0)) + (u - 0.5) * 0.048;
            let straight = 0.42;
            if turn < straight {
                return front(x * sign, low + (high - low) * turn / straight);
            }
            let round = (turn - straight) / (1.0 - straight) * 2.6;
            let way = Vec3::new(0.0, round.sin(), -round.cos());
            near(Vec3::new(x * sign, high, 0.0) + way * 0.5, -way)
        };
        let grid = if body.fine { (3, 30) } else { (1, 10) };
        shape.sheet(grid, false, 0.0085, Skin::Soft, strap, |at, _| {
            cloth(leather, at)
        });
    }
    let chest = |u: f32, v: f32| front((u - 0.5) * 0.25, 1.030 - v * 0.030);
    let grid = if body.fine { (12, 2) } else { (4, 1) };
    shape.sheet(grid, false, 0.0075, Skin::Soft, chest, |at, _| {
        cloth(leather, at)
    });
    let front = |x: f32, y: f32| front(x, y) + Vec3::NEG_Z * 0.008;
    if body.fine {
        let tone = crate::shape::Tone::new(Skin::Gold, gold);
        for x in [-0.135, 0.0, 0.135] {
            let y = if x == 0.0 { 1.015 } else { 0.965 };
            let at = front(x, y);
            shape.board(Vec3::new(0.040, 0.034, 0.012), 1, tone, |local| at + local);
        }
        for x in [-0.075, 0.075] {
            let at = at_back(x, 1.050, 0.196);
            shape.board(
                Vec3::new(0.030, 0.075, 0.014),
                1,
                crate::shape::Tone::new(Skin::Soft, leather),
                |local| at + local,
            );
            shape.board(Vec3::new(0.034, 0.028, 0.018), 1, tone, |local| {
                at + local + Vec3::NEG_Y * 0.022
            });
        }
    }
    body.hard(shape, 1);
}
