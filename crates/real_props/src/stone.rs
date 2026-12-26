//! Things made of stones: blocks, rocks, doors, ruins and fire bowls, and the
//! block of ice. The window is here for its roof and flowers.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use real_engine::prelude::*;

use crate::body::{self, Body};
use crate::build::{Motion, Piece, Solid};
use crate::covering;
use crate::grown::rough;
use crate::metal::coals;
use crate::shape::{noise, Face, Shape, Skin, Tone};
use crate::topping::{self, Topping};
use crate::wood::{append, deep, upright};
use crate::{Prop, MOSS};

const UP: Vec3 = Vec3::Y;

/// A hewn stone. It lies as `place` says, with its `size` along X, Y and Z.
pub fn brick(
    shape: &mut Shape,
    prop: &Prop,
    size: Vec3,
    color: Vec3,
    place: impl Fn(Vec3) -> Vec3,
) {
    let chips = if shape.fine {
        3 + (prop.wear * 5.0) as usize
    } else {
        2
    };
    let cuts = shape.block_cuts(size, 0.025, chips);
    let light = shape.dice.between(0.84, 1.16);
    let warm = shape.dice.about(0.03);
    let color = color * light * Vec3::new(1.0 + warm, 1.0, 1.0 - warm);
    let edge = 0.14 + prop.wear * 0.42;
    let detail = shape.many(4, 2);
    let soft = (size.min_element() * 0.16).min(0.05);
    shape.stone(
        size,
        &cuts,
        soft,
        detail,
        Skin::Stone,
        |_, _, near| color * (1.0 + near * edge),
        place,
    );
}

/// Tufts of grass around the foot of something.
fn weeds(shape: &mut Shape, count: usize, tall: f32, color: Vec3, at: impl Fn(f32) -> Vec3) {
    for _ in 0..count {
        let part = shape.dice.roll();
        let tall = tall * shape.dice.between(0.6, 1.1);
        shape.tuft(at(part), tall, color * 1.15);
    }
}

/// Around a rectangle, from 0 to 1.
pub fn around(half: Vec2, part: f32) -> Vec3 {
    let (long, wide) = (half.x * 2.0, half.y * 2.0);
    let far = part.rem_euclid(1.0) * (long + wide) * 2.0;
    let place = match far {
        far if far < long => Vec2::new(far - half.x, -half.y),
        far if far < long + wide => Vec2::new(half.x, far - long - half.y),
        far if far < long * 2.0 + wide => Vec2::new(half.x - (far - long - wide), half.y),
        far => Vec2::new(-half.x, half.y - (far - long * 2.0 - wide)),
    };
    Vec3::new(place.x, 0.0, place.y)
}

/// Courses of bricks, or of raw stones.
pub struct Wall {
    pub size: Vec3,
    pub courses: usize,
    /// On the longer side of each course.
    pub bricks: usize,
    /// Broken stones instead of hewn ones.
    pub raw: bool,
}

pub fn wall(shape: &mut Shape, wall: Wall, color: Vec3) {
    let Wall {
        size,
        courses,
        bricks,
        raw,
    } = wall;
    if shape.fine {
        let ([along, across], skin) = match raw {
            true => (covering::BOULDERS, Skin::Boulders),
            false => (covering::BRICKS, Skin::Bricks),
        };
        let one = size.x.max(size.z) / bricks as f32;
        let show = |long: f32| (long / one).round().max(1.0) / along as f32;
        // The picture is darker than its stones are.
        let color = color * 1.22;
        return covering::sides(
            shape,
            skin,
            size,
            show,
            courses as f32 / across as f32,
            color,
        );
    }
    // The low-poly look has no pictures: a dark wall with a flat plate for each stone.
    let (skin, uneven) = match raw {
        true => (Skin::Boulders, 0.24),
        false => (Skin::Bricks, 0.16),
    };
    let tall = size.y / courses as f32;
    let joint = (tall * 0.055).min(0.03);
    let core = size - Vec3::new(PLATE, 0.0, PLATE) * 2.0;
    covering::sides(shape, skin, core, |_| 1.0, 1.0, color * 0.22);
    let most = size.x.max(size.z);
    let mut plates = Vec::new();
    for course in 0..courses {
        for side in 0..4 {
            let turn = Quat::from_rotation_y(side as f32 * FRAC_PI_2);
            let (long, far) = match side % 2 {
                0 => (size.x, size.z * 0.5),
                _ => (size.z, size.x * 0.5),
            };
            let count = ((bricks as f32 * long / most).round() as usize).max(1);
            // Every other course is shifted by half a brick, and around the corner too.
            let shift = if (course + side) % 2 == 0 { 0.0 } else { 0.5 };
            let one = long / (count as f32 + shift);
            let mut cuts = vec![-long * 0.5];
            for cut in 1..count {
                let at = one * (cut as f32 + shift) - long * 0.5;
                cuts.push(at + shape.dice.about(one * uneven));
            }
            cuts.push(long * 0.5);
            for pair in cuts.windows(2) {
                let light = shape.dice.between(0.82, 1.18);
                let warm = shape.dice.about(0.03);
                let color = color * light * Vec3::new(1.0 + warm, 1.0, 1.0 - warm);
                let half = Vec2::new(pair[1] - pair[0] - joint, tall - joint) * 0.5;
                let middle =
                    Vec2::new(pair[0] + half.x + joint * 0.5, (course as f32 + 0.5) * tall);
                // Broken stones have lost their corners.
                let cut = match raw {
                    true => half.min_element() * shape.dice.between(0.35, 0.75),
                    false => 0.0,
                };
                let corner = |x: f32, y: f32| {
                    let at = middle + Vec2::new(x, y);
                    let place = turn * Vec3::new(at.x, at.y, -far);
                    (place, Vec2::ZERO, color)
                };
                let (x, y) = (half.x, half.y);
                let mut quad = |corners: [Corner; 4]| plates.push(Face { corners });
                if raw {
                    quad([
                        corner(-x, 0.0),
                        corner(-x + cut, y),
                        corner(x - cut, y),
                        corner(x, 0.0),
                    ]);
                    quad([
                        corner(-x + cut, -y),
                        corner(-x, 0.0),
                        corner(x, 0.0),
                        corner(x - cut, -y),
                    ]);
                } else {
                    quad([corner(-x, -y), corner(-x, y), corner(x, y), corner(x, -y)]);
                }
            }
        }
    }
    shape.faces(skin, &plates);
}

/// A corner of a face: where it is, its place in the picture and its color.
type Corner = (Vec3, Vec2, Vec3);

/// How far plates of stones stand out of the wall behind them, in meters.
const PLATE: f32 = 0.015;

pub fn block(prop: &Prop) -> Vec<Piece> {
    let size = prop.size;
    let back = topping::set_back(prop);
    let [left, right, front, rear] =
        topping::joined(prop).map(|joined| if joined { 0.0 } else { back });
    let build = |fine: bool| {
        let mut shape = Shape::new(fine, prop.seed);
        let sunk = match prop.top {
            Topping::Bare if prop.body != Body::Bricks => 0.0,
            Topping::Bare | Topping::Slabs | Topping::Planks => 0.95,
            _ => 0.6,
        };
        let below = size - Vec3::new(left + right, topping::thick(prop) * sunk, front + rear);
        body::fill(&mut shape, prop, below);
        for skin in [Skin::Bricks, Skin::Boulders, Skin::Boards] {
            shape.stain(skin, prop.wear);
        }
        let shift = Vec3::new(left - right, 0.0, front - rear) * 0.5;
        shape.place_all(|at| at + shift, |normal| normal);
        // Green only where it can grow.
        let green = if prop.body == Body::Ice {
            0.0
        } else {
            prop.moss
        };
        for skin in [
            Skin::Stone,
            Skin::Rock,
            Skin::Soft,
            Skin::Wood,
            Skin::Bricks,
            Skin::Boulders,
            Skin::Boards,
        ] {
            let less = if skin == Skin::Soft { 0.5 } else { 0.72 };
            shape.grow_moss(skin, 0, green * less, prop.accent, size.max_element() * 0.5);
        }
        // Bricks without a topping end in slabs, and the others as they are.
        if prop.top != Topping::Bare || prop.body == Body::Bricks {
            topping::cover(&mut shape, prop);
        }
        let count = (green * 14.0) as usize;
        let count = if fine { count } else { count / 2 };
        let half = Vec2::new(size.x - back, size.z - back) * 0.5;
        let tall = (size.y * 0.27).clamp(0.05, 0.42);
        weeds(&mut shape, count, tall, prop.accent, |part| {
            around(half, part)
        });
        if prop.body == Body::Ice {
            drifts(&mut shape, prop);
        }
        shape.done(Some(0.0))
    };
    let solid = Solid::Box(size, UP * size.y * 0.5);
    vec![Piece::still("Body", build(true), build(false)).solid(vec![solid])]
}

/// Snow that the wind left against the foot of ice, if there is snow on it.
fn drifts(shape: &mut Shape, prop: &Prop) {
    if prop.top != Topping::Snow {
        return;
    }
    let least = prop.size.min_element();
    let half = Vec2::new(prop.size.x, prop.size.z) * 0.5;
    let white = prop.top_color;
    let count = ((half.x + half.y) * 1.6 / least).clamp(3.0, 14.0) as usize;
    for drift in 0..count {
        let part = (drift as f32 + shape.dice.between(0.2, 0.8)) / count as f32;
        let at = around(half - Vec2::splat(least * 0.03), part);
        let wide = least * shape.dice.between(0.10, 0.19);
        let tall = wide * shape.dice.between(0.5, 0.9);
        let line = [
            (0.0, 1.0),
            (0.30, 0.90),
            (0.66, 0.62),
            (0.92, 0.28),
            (1.0, 0.0),
        ];
        let line = line.map(|(up, out)| (up * tall, out * wide));
        let sides = shape.many(16, 7);
        shape.lathe(
            &line,
            sides,
            Skin::Soft,
            |row, _| white * [0.80, 0.90, 0.97, 1.0][row],
            |up, out| {
                let out = (Vec2::new(at.x, at.z) + out).clamp(-half, half);
                Vec3::new(out.x, up, out.y)
            },
        );
    }
}

/// Directions all around, spread evenly but not regularly.
fn ways(shape: &mut Shape, count: usize) -> Vec<Vec3> {
    (0..count)
        .map(|index| {
            let up = 1.0 - (index as f32 + 0.5) / count as f32 * 2.0;
            let turn = index as f32 * 2.399_963;
            let out = (1.0 - up * up).sqrt();
            let way = Vec3::new(out * turn.cos(), up, out * turn.sin());
            (way + shape.dice.way() * 0.28).normalize()
        })
        .collect()
}

pub fn rock(prop: &Prop) -> Vec<Piece> {
    let size = prop.size;
    let least = size.min_element();
    let build = |fine: bool| {
        let mut shape = Shape::new(fine, prop.seed);
        let count = prop.parts.clamp(5, 60) as usize;
        let mut cuts: Vec<(Vec3, f32)> = Vec::new();
        for way in ways(&mut shape, count) {
            cuts.push((way, shape.dice.between(0.43, 0.5)));
        }
        // It lies on a flat side.
        cuts.push((Vec3::NEG_Y, 0.36));
        let detail = shape.many(20, 3);
        let edge = 0.12 + prop.wear * 1.1;
        let color = prop.color;
        let facets: Vec<f32> = (0..cuts.len())
            .map(|_| shape.dice.between(0.76, 1.30))
            .collect();
        shape.stone(
            Vec3::ONE,
            &cuts,
            0.055,
            detail,
            Skin::Rock,
            |at, _, near| {
                // Every flat side has its own light.
                let far =
                    |(index, (way, limit)): (usize, &(Vec3, f32))| (index, at.dot(*way) - limit);
                let (own, _) = cuts
                    .iter()
                    .enumerate()
                    .map(far)
                    .fold(
                        (0, f32::MIN),
                        |best, one| {
                            if one.1 > best.1 {
                                one
                            } else {
                                best
                            }
                        },
                    );
                color * facets[own] * (1.0 + near * near * edge)
            },
            |at| at,
        );
        let (low, scale) = shape.room(size);
        shape.fill(size);
        // How high it is above a place, worked out from its flat sides.
        let height = |at: Vec2| {
            let at = Vec2::new(at.x / scale.x + low.x, at.y / scale.z + low.z);
            let mut most = f32::MAX;
            for (way, limit) in &cuts {
                let rest = limit - way.x * at.x - way.z * at.y;
                match way.y {
                    up if up > 1e-3 => most = most.min(rest / up),
                    up if up < -1e-3 => {}
                    _ if rest < 0.0 => return None,
                    _ => {}
                }
            }
            let is_in =
                |(way, limit): &(Vec3, f32)| way.dot(Vec3::new(at.x, most, at.y)) <= limit + 1e-3;
            cuts.iter().all(is_in).then_some((most - low.y) * scale.y)
        };
        let top = height(Vec2::ZERO).unwrap_or(size.y);
        // As far as it does not get too steep.
        let far = |way: Vec2| {
            let step = least * 0.02;
            let (mut out, mut before) = (0.0, top);
            while let Some(up) = height(way * (out + step)) {
                if before - up > step * 1.5 || up < top * 0.42 {
                    break;
                }
                (out, before) = (out + step, up);
            }
            out.max(step * 4.0)
        };
        let low = |at: Vec3| 0.72 + 0.28 * (at.y / size.y * 2.2).min(1.0);
        shape.tint(Skin::Rock, 0, |at, _, color| color * low(at));
        shape.grow_moss(Skin::Rock, 0, prop.moss, prop.accent, least * 0.9);
        topping::drape(&mut shape, prop, height, far);
        let count = (prop.moss * 7.0) as usize;
        let count = if fine { count } else { count / 2 };
        weeds(&mut shape, count, least * 0.16, MOSS, |part| {
            let turn = part * TAU;
            Vec3::new(turn.cos() * size.x * 0.40, 0.0, turn.sin() * size.z * 0.40)
        });
        shape.done(Some(0.0))
    };
    let plain = build(false);
    let points = plain[Skin::Rock as usize].vertices.iter();
    let points = points.map(|vertex| Vec3::from(vertex.position)).collect();
    vec![Piece::still("Body", build(true), plain).solid(vec![Solid::Hull(points)])]
}

/// A pillar of square stones that carries a broken ring.
pub fn ruin(prop: &Prop) -> Vec<Piece> {
    let size = prop.size;
    let wide = size.x.min(size.z);
    let step = size.y * 0.065;
    let foot = step * 2.0;
    let has_ring = prop.broken < 0.95;
    let ring_out = (size.y * 0.225).min(size.x * 0.46);
    let shaft_top = match has_ring {
        true => size.y - ring_out * 1.86,
        false => size.y,
    };
    let thick = wide * 0.40;
    let build = |fine: bool| {
        let mut shape = Shape::new(fine, prop.seed);
        let color = prop.color;
        for (up, share) in [(0.0, 0.86), (1.0, 0.64)] {
            let one = Vec3::new(size.x * share, step, size.z * share);
            let turn = Quat::from_rotation_y(shape.dice.about(0.04));
            brick(&mut shape, prop, one, color * 0.92, |at| {
                UP * step * (up + 0.5) + turn * at
            });
        }
        // Each stone is turned a little against the one below.
        let count = prop.parts.clamp(1, 12) as usize;
        let tall = (shaft_top - foot) / count as f32;
        for stone in 0..count {
            let part = stone as f32 / count as f32;
            let narrow = thick * (1.0 - 0.22 * part);
            let turn = Quat::from_rotation_y(shape.dice.about(0.13));
            let off = Vec3::new(shape.dice.about(1.0), 0.0, shape.dice.about(1.0));
            let middle = UP * (foot + tall * (stone as f32 + 0.5)) + off * thick * 0.04;
            let one = Vec3::new(narrow, tall * 0.985, narrow);
            brick(&mut shape, prop, one, color, |at| middle + turn * at);
            // A band with a cut line on every other one.
            if stone % 2 == 1 {
                let band = Vec3::new(narrow * 1.12, tall * 0.20, narrow * 1.12);
                brick(&mut shape, prop, band, color * 1.10, |at| {
                    middle + turn * at
                });
            }
        }
        if has_ring {
            // The ring stands on the pillar and faces the front.
            let middle = UP * (size.y - ring_out);
            let (stones, broad) = (11, ring_out * 0.36);
            let gone = 2.0 + prop.broken * 6.0;
            let far = ring_out - broad * 0.5;
            let step = TAU / stones as f32;
            for stone in 0..stones {
                // The first one lies on the pillar, and it broke at its upper right.
                if (stone as f32 - 7.5).abs() < gone * 0.5 {
                    continue;
                }
                let turn = step * stone as f32 - FRAC_PI_2;
                let deep = wide * 0.24 * shape.dice.between(0.90, 1.08);
                let long = step * far * 0.97;
                let one = Vec3::new(long, broad * shape.dice.between(0.94, 1.0), deep);
                let light = if stone % 3 == 1 { 1.12 } else { 0.98 };
                brick(&mut shape, prop, one, color * light, |at| {
                    let bent = turn + at.x / far;
                    let out = far + at.y;
                    middle + Vec3::new(bent.cos() * out, bent.sin() * out, at.z)
                });
            }
        }
        // What fell down lies around it.
        for fallen in 0..prop.bands.min(16) {
            let turn = fallen as f32 * 2.2 + shape.dice.about(0.4) + 0.5;
            let large = wide * shape.dice.between(0.15, 0.24);
            let one = Vec3::new(large * shape.dice.between(1.0, 1.5), large * 0.8, large);
            let out = Vec3::new(
                turn.cos() * (size.x * 0.5 - large * 0.75),
                0.0,
                turn.sin() * (size.z * 0.5 - large * 0.75),
            );
            let lies = Quat::from_rotation_y(shape.dice.between(0.0, PI))
                * Quat::from_rotation_z(shape.dice.about(0.35))
                * Quat::from_rotation_x(shape.dice.about(0.25));
            brick(&mut shape, prop, one, color, |at| {
                out + UP * large * 0.36 + lies * at
            });
        }
        shape.grow_moss(Skin::Stone, 0, prop.moss, prop.accent, wide * 0.8);
        // Ivy climbs up one side of it.
        let vines = shape.many((prop.moss * 4.0) as usize, (prop.moss * 2.0) as usize);
        for _ in 0..vines {
            let start = shape.dice.between(0.0, 30.0);
            let turn = shape.dice.between(0.0, TAU);
            let high = shape.dice.between(0.35, 0.95) * shaft_top;
            let steps = shape.many(12, 5);
            let on = |part: f32| {
                let turn = turn + 0.8 * noise(Vec3::new(start, part * 2.2, 0.0));
                let way = Vec2::from_angle(turn);
                let far = thick * (0.52 - 0.10 * part) / way.abs().max_element();
                Vec3::new(
                    way.x * far,
                    foot * 0.8 + (high - foot * 0.8) * part,
                    way.y * far,
                )
            };
            let line: Vec<(Vec3, f32)> = (0..=steps)
                .map(|step| (on(step as f32 / steps as f32), wide * 0.011))
                .collect();
            shape.tube(&line, 4, Skin::Soft, |_| prop.accent * 0.55);
            for leaf in 0..steps * 2 {
                let part = (leaf as f32 + 0.5) / (steps * 2) as f32;
                let at = on(part);
                let out = Vec3::new(at.x, 0.0, at.z).normalize_or(Vec3::X);
                let aside = out.cross(UP) * if leaf % 2 == 0 { 1.0 } else { -1.0 };
                let large = wide * shape.dice.between(0.035, 0.06);
                let light = shape.dice.between(0.9, 1.7);
                let detail = shape.many(4, 3);
                let turn = Quat::from_rotation_arc(Vec3::Z, out);
                let place = at + out * large * 0.25 + aside * large * 0.9;
                let line = [(-0.18, 0.0), (0.0, 1.0), (0.18, 0.0)];
                shape.lathe(
                    &line,
                    detail + 2,
                    Skin::Soft,
                    |_, _| prop.accent * light,
                    |up, flat| place + turn * (Vec3::new(flat.x, flat.y, up) * large),
                );
            }
        }
        let count = shape.many((prop.moss * 14.0) as usize, (prop.moss * 6.0) as usize);
        for _ in 0..count {
            let (turn, out) = (shape.dice.between(0.0, TAU), shape.dice.between(0.55, 0.92));
            let at = Vec3::new(
                turn.cos() * size.x * 0.5 * out,
                0.0,
                turn.sin() * size.z * 0.5 * out,
            );
            let tall = size.y * shape.dice.between(0.045, 0.085);
            shape.tuft(at, tall, prop.accent * 1.2);
        }
        let covered = Vec3::new(size.x * 0.86, step * 3.0, size.z * 0.86);
        topping::cover_part(
            &mut shape,
            prop,
            covered,
            UP * (step + topping::thick(prop) * 0.4),
        );
        shape.done(Some(0.0))
    };
    let base = Vec3::new(size.x * 0.75, foot, size.z * 0.75);
    let shaft = Vec3::new(thick, shaft_top - foot, thick);
    let mut solid = vec![
        Solid::Box(base, UP * foot * 0.5),
        Solid::Box(shaft, UP * (foot + shaft_top) * 0.5),
    ];
    if has_ring {
        let ring = Vec3::new(ring_out * 1.9, ring_out * 1.9, wide * 0.24);
        solid.push(Solid::Box(ring, UP * (size.y - ring_out)));
    }
    vec![Piece::still("Body", build(true), build(false)).solid(solid)]
}

/// A bowl of hammered metal on bent legs, which stand on round steps of stone.
pub fn brazier(prop: &Prop) -> Vec<Piece> {
    let size = prop.size;
    let least = size.x.min(size.z);
    let steps = prop.bands.clamp(1, 8) as usize;
    let step = size.y * 0.085;
    let base = step * steps as f32;
    let (below, above) = (base + (size.y - base) * 0.46, size.y * 0.90);
    let build = |fine: bool| {
        let mut shape = Shape::new(fine, prop.seed);
        // Steps of stones that lie in a circle.
        for ring in 0..steps {
            let far = 1.0 - 0.24 * ring as f32 / steps as f32 * 1.6;
            let stones = 9 - ring.min(3);
            let start = shape.dice.between(0.0, TAU);
            let one = TAU / stones as f32;
            for stone in 0..stones {
                let middle = start + one * stone as f32;
                let deep = 0.62;
                let block = Vec3::new(one * 0.97, step * 0.97, deep);
                brick(
                    &mut shape,
                    prop,
                    block * Vec3::new(least * 0.4, 1.0, least * 0.5),
                    prop.color,
                    |at| {
                        let turn = middle + at.x / (least * 0.4);
                        let out = (far - deep * 0.5) + at.z / (least * 0.5);
                        Vec3::new(
                            turn.cos() * out * size.x * 0.5,
                            step * (ring as f32 + 0.5) + at.y,
                            turn.sin() * out * size.z * 0.5,
                        )
                    },
                );
            }
            let far = far - 0.3;
            let line = [(0.0, far), (step * 0.96, far), (step * 0.96, 0.0)];
            let sides = shape.many(18, 8);
            shape.lathe(
                &line,
                sides,
                Skin::Stone,
                |_, _| prop.color * 0.8,
                |up, out| {
                    Vec3::new(
                        out.x * size.x * 0.5,
                        step * ring as f32 + up,
                        out.y * size.z * 0.5,
                    )
                },
            );
        }
        shape.grow_moss(Skin::Stone, 0, prop.moss * 0.7, MOSS, least * 0.8);
        let count = (prop.moss * 12.0) as usize;
        let count = if fine { count } else { count / 2 };
        weeds(&mut shape, count, least * 0.12, MOSS, |part| {
            let turn = part * TAU;
            Vec3::new(turn.cos() * size.x * 0.48, 0.0, turn.sin() * size.z * 0.48)
        });
        let metal = prop.accent;
        let mark = shape.mark(Skin::Iron);
        let far = least * 0.5;
        // Legs that bend out, in, and out again to their feet.
        let legs = prop.parts.clamp(3, 8) as usize;
        for leg in 0..legs {
            let turn = leg as f32 / legs as f32 * TAU - FRAC_PI_2;
            let out = Vec3::new(turn.cos(), 0.0, turn.sin());
            let at = |away: f32, up: f32| out * far * away + UP * (base + (above - base) * up);
            let line = [
                (at(0.66, 0.02), 0.075),
                (at(0.54, 0.03), 0.060),
                (at(0.42, 0.16), 0.052),
                (at(0.44, 0.34), 0.052),
                (at(0.66, 0.56), 0.055),
                (at(0.92, 0.80), 0.058),
                (at(1.02, 1.00), 0.050),
                (at(0.94, 1.10), 0.030),
            ];
            let line = line.map(|(at, thick)| (at, thick * far));
            let sides = shape.many(8, 4);
            shape.tube(&line, sides, Skin::Iron, |_| metal * 0.42);
        }
        // A ring holds them together.
        let rounds = shape.many(26, 10);
        let ring: Vec<(Vec3, f32)> = (0..=rounds)
            .map(|step| {
                let (sin, cos) = (step as f32 / rounds as f32 * TAU).sin_cos();
                let up = base + (above - base) * 0.20;
                (
                    Vec3::new(cos * 0.40, 0.0, sin * 0.40) * far + UP * up,
                    far * 0.04,
                )
            })
            .collect();
        let sides = shape.many(6, 4);
        shape.tube(&ring, sides, Skin::Iron, |_| metal * 0.42);
        let high = above - below;
        let line = [
            (0.0, 0.0),
            (0.02, 0.26),
            (0.10, 0.44),
            (0.26, 0.62),
            (0.50, 0.78),
            (0.80, 0.87),
            (0.90, 0.90),
            (0.95, 0.99),
            (1.00, 0.985),
            (0.99, 0.86),
            (0.72, 0.76),
            (0.70, 0.0),
        ];
        let plain: Vec<(f32, f32)> = [0, 2, 4, 6, 7, 8, 9, 10, 11].map(|at| line[at]).into();
        let line: Vec<(f32, f32)> = if fine { line.into() } else { plain };
        let line: Vec<(f32, f32)> = line
            .iter()
            .map(|(up, out)| (up * high, out * far))
            .collect();
        let sides = shape.many(36, 12);
        shape.turned(
            UP * below,
            Quat::IDENTITY,
            &line,
            sides,
            Skin::Iron,
            |row, _| metal * if row + 5 > line.len() { 0.7 } else { 1.0 },
        );
        let wear = prop.wear;
        shape.tint(Skin::Iron, mark, |at, _, color| {
            // Copper turns green where rain runs down.
            let green = Vec3::new(0.10, 0.30, 0.22);
            let spots = (rough(at * 6.0 / least) * 1.7 - 0.25).clamp(0.0, 1.0) * wear;
            color.lerp(green, spots * 0.8)
        });
        for rivet in 0..shape.many(16, 8) {
            let turn = rivet as f32 / if fine { 16.0 } else { 8.0 } * TAU;
            let out = Vec3::new(turn.cos(), 0.0, turn.sin());
            let at = UP * (below + high * 0.84) + out * far * 0.875;
            shape.nail(at, out, far * 0.035, Skin::Iron, metal * 1.8);
        }
        if prop.filled {
            let bowl = UP * (below + high * 0.72);
            coals(&mut shape, bowl, far * 0.80, size.y - bowl.y);
        }
        shape.done(Some(0.0))
    };
    let round = |line: &[(f32, f32)]| {
        let points = line.iter().flat_map(|&(up, out)| {
            (0..10).map(move |side| {
                let turn = side as f32 / 10.0 * TAU;
                Vec3::new(
                    turn.cos() * least * 0.5 * out,
                    up,
                    turn.sin() * least * 0.5 * out,
                )
            })
        });
        Solid::Hull(points.collect())
    };
    vec![Piece::still("Body", build(true), build(false)).solid(vec![
        round(&[(0.0, 1.0), (base, 0.9)]),
        round(&[(base, 0.6), (below, 0.6), (above, 1.0)]),
    ])]
}

pub fn door(prop: &Prop) -> Vec<Piece> {
    let size = prop.size;
    let half = size * 0.5;
    let jamb = (size.x * 0.19).min(size.y * 0.2);
    // The round part starts at this height.
    let spring = (size.y - half.x).max(size.y * 0.3);
    // How high the arch is compared to a round one.
    let arch = (size.y - spring) / half.x;
    let inner = half.x - jamb;
    let on_arch = |turn: f32, far: f32| {
        // From the left over the top to the right.
        Vec3::new(
            -turn.cos() * far,
            spring + turn.sin() * (far - half.x + half.x * arch),
            0.0,
        )
    };
    let frame = |fine: bool| {
        let mut shape = Shape::new(fine, prop.seed);
        let stones = prop.bands.clamp(3, 40) as f32;
        let bend = PI * (half.x - jamb * 0.5);
        let whole = spring * 2.0 + bend;
        let side = ((stones * spring / whole).round() as usize).max(1);
        let over = (stones as usize).saturating_sub(side * 2).max(1);
        let joint = jamb * 0.045;
        for sign in [-1.0, 1.0] {
            let mut from = 0.0;
            for stone in 0..side {
                let rest = (spring - from) / (side - stone) as f32;
                let tall = if stone + 1 == side {
                    spring - from
                } else {
                    rest * shape.dice.between(0.85, 1.18)
                };
                let out = shape.dice.between(0.0, 0.10) * jamb;
                let deep = size.z * shape.dice.between(0.90, 1.0);
                let one = Vec3::new(jamb + out, tall - joint, deep);
                let at = Vec3::new(
                    sign * (half.x - jamb * 0.5 - out * 0.5),
                    from + tall * 0.5,
                    0.0,
                );
                brick(&mut shape, prop, one, prop.accent, |local| at + local);
                from += tall;
            }
        }
        for stone in 0..over {
            let step = PI / over as f32;
            let middle = step * (stone as f32 + 0.5);
            // The one in the middle is larger.
            let key = over % 2 == 1 && stone == over / 2;
            let far = half.x - jamb * 0.5;
            let deep = size.z
                * if key {
                    1.0
                } else {
                    shape.dice.between(0.88, 0.96)
                };
            let one = Vec3::new(step * far - joint, jamb, deep);
            let light = if key { 1.12 } else { 1.0 };
            if key {
                // A gem of stone stands out of it.
                let (large, out) = (jamb * 0.36, half.z * 0.99);
                let at = on_arch(middle, far);
                for sign in [-1.0, 1.0] {
                    let gem = [
                        (0.0, large),
                        (large * 0.34, large * 0.55),
                        (large * 0.34, 0.0),
                    ];
                    let turn = Quat::from_rotation_arc(UP, Vec3::Z * sign);
                    let mut own = Shape::new(true, 0);
                    own.turned(
                        at + Vec3::Z * sign * out,
                        turn,
                        &gem,
                        6,
                        Skin::Paint,
                        |row, side| {
                            let light = [0.8, 1.5][row] * [1.0, 0.7, 1.3][side % 3];
                            Vec3::new(0.03, 0.30, 0.30) * light
                        },
                    );
                    let mesh = own.meshes[Skin::Paint as usize].faceted();
                    append(&mut shape, mesh, Skin::Paint);
                }
            }
            brick(&mut shape, prop, one, prop.accent * light, |at| {
                let place = on_arch(middle + at.x / far, far + at.y);
                place + Vec3::Z * at.z
            });
        }
        let sill = Vec3::new(inner * 2.0, size.y * 0.02, size.z * 0.8);
        let tone = Tone::new(Skin::Stone, prop.accent * 0.7);
        shape.board(sill, 1, tone, |at| UP * sill.y * 0.5 + at);
        shape.grow_moss(Skin::Stone, 0, prop.moss * 0.8, MOSS, size.x * 0.6);
        let count = (prop.moss * 12.0) as usize;
        let count = if fine { count } else { count / 2 };
        weeds(&mut shape, count, size.y * 0.06, MOSS, |part| {
            let sign = if part < 0.5 { -1.0 } else { 1.0 };
            let part = (part * 2.0).fract() * 2.0 - 1.0;
            Vec3::new(
                sign * (half.x - jamb * 0.5 + part * jamb * 0.45),
                0.0,
                -half.z * 0.9,
            )
        });
        shape.done(Some(0.0))
    };
    let hinge = Vec3::new(inner * 0.985, 0.0, size.z * 0.02);
    let thick = size.z * 0.17;
    let leaf = |fine: bool| {
        let mut shape = Shape::new(fine, prop.seed ^ 0x33);
        let count = prop.parts.clamp(1, 16) as usize;
        let reach = inner * 0.985;
        let wide = reach * 2.0 / count as f32;
        let wood = prop.wood(prop.color, 1.0);
        let foot = size.y * 0.025;
        let top = |x: f32| {
            let part = (x / reach).clamp(-1.0, 1.0);
            on_arch((-part).clamp(-1.0, 1.0).acos(), reach).y
        };
        for board in 0..count {
            let x = -reach + wide * (board as f32 + 0.5);
            let light =
                [1.0, 0.82, 1.12, 0.92, 1.05][board * 2 % 5] * (1.0 + shape.dice.about(0.05));
            let one = Vec3::new(1.0, thick * (1.0 + shape.dice.about(0.12)), wide * 0.965);
            let steps = shape.many(3, 1);
            // Its length is worked out below, so soft edges stay small.
            let long = top(x) - foot;
            shape.board(one.with_x(long), steps, wood.lit(light), |at| {
                let own = top(x + at.z) - foot;
                Vec3::new(x + at.z, foot + (at.x / long + 0.5) * own, at.y)
            });
        }
        // Boards across its back.
        for up in [0.17, 0.62] {
            let one = Vec3::new(reach * 1.8, thick * 0.6, size.y * 0.075);
            let at = Vec3::new(0.0, size.y * up, thick * 0.75);
            let turn = Quat::from_rotation_x(FRAC_PI_2);
            shape.plank(at, one, turn, wood.lit(0.8));
        }
        let iron = Vec3::new(0.10, 0.085, 0.075);
        for sign in [-1.0, 1.0] {
            // A board across from corner to corner.
            let (from, to) = (
                Vec3::new(reach * 0.80, size.y * 0.20, 0.0),
                Vec3::new(-reach * 0.80, size.y * 0.50, 0.0),
            );
            let way = to - from;
            let turn = Quat::from_rotation_arc(Vec3::X, way.normalize());
            let one = Vec3::new(way.length(), size.y * 0.06, thick * 0.45);
            let at = (from + to) * 0.5 + Vec3::Z * sign * thick * 0.62;
            shape.plank(at, one, turn, wood.lit(1.45));
            for up in [0.17, 0.53] {
                let one = Vec3::new(reach * 1.84, size.y * 0.062, thick * 0.45);
                let at = Vec3::new(0.0, size.y * up, sign * thick * 0.68);
                shape.plank(at, one, Quat::IDENTITY, wood.lit(1.55));
                if !prop.metal {
                    continue;
                }
                for x in [-0.82, 0.0, 0.82] {
                    let at = Vec3::new(x * reach, size.y * up, sign * thick * 0.90);
                    shape.nail(at, Vec3::Z * sign, size.y * 0.015, Skin::Iron, iron * 3.0);
                }
            }
            // A round window with a cross, and light behind it.
            let middle = Vec3::new(0.0, size.y * 0.70, sign * thick * 0.52);
            let large = reach * 0.40;
            let turn = Quat::from_rotation_arc(UP, Vec3::Z * sign);
            let glass = [(0.0, large), (thick * 0.10, large), (thick * 0.10, 0.0)];
            let sides = shape.many(26, 10);
            shape.turned(middle, turn, &glass, sides, Skin::Lamp, |_, _| {
                Vec3::new(1.0, 0.72, 0.25)
            });
            for turn in [0.0, FRAC_PI_2] {
                let bar = Vec3::new(large * 2.0, large * 0.13, thick * 0.30);
                let turn = Quat::from_rotation_z(turn);
                shape.board(bar, 1, prop.iron(iron), |at| {
                    middle + Vec3::Z * sign * thick * 0.14 + turn * at
                });
            }
            let count = shape.many(28, 10);
            let ring: Vec<(Vec3, f32)> = (0..=count)
                .map(|step| {
                    let (sin, cos) = (step as f32 / count as f32 * TAU).sin_cos();
                    let place = Vec3::new(sin, cos, 0.0) * large * 1.04;
                    (middle + place + Vec3::Z * sign * thick * 0.08, large * 0.13)
                })
                .collect();
            let around = shape.many(8, 4);
            shape.tube(&ring, around, Skin::Iron, |_| iron);
            // A handle on a plate that stands on a corner.
            let brass = Vec3::new(0.80, 0.46, 0.08);
            let at = Vec3::new(-reach * 0.66, size.y * 0.355, sign * thick * 0.55);
            let large = size.x * 0.042;
            let plate = Vec3::new(large * 1.7, large * 1.7, thick * 0.22);
            let turn = Quat::from_rotation_z(FRAC_PI_2 * 0.5);
            let tone = Tone::new(Skin::Gold, brass);
            shape.board(plate, 1, tone, |local| at + turn * local);
            let bar = [
                (at + UP * large * 1.3, 0.16),
                (at + UP * large * 1.0 + Vec3::Z * sign * large * 0.85, 0.20),
                (at - UP * large * 1.0 + Vec3::Z * sign * large * 0.85, 0.20),
                (at - UP * large * 1.3, 0.16),
            ];
            let bar = bar.map(|(at, wide)| (at, wide * large));
            shape.tube(&bar, around, Skin::Gold, |_| brass * 1.1);
        }
        shape.place_all(|at| at - hinge.with_z(0.0), |normal| normal);
        shape.done(None)
    };
    let post = Vec3::new(jamb, spring, size.z);
    let mut solid: Vec<Solid> = [-1.0, 1.0]
        .map(|sign| {
            Solid::Box(
                post,
                Vec3::new(sign * (half.x - jamb * 0.5), spring * 0.5, 0.0),
            )
        })
        .into();
    for part in 0..4 {
        let points = [part, part + 1].into_iter().flat_map(|step| {
            let turn = PI * step as f32 / 4.0;
            [inner, half.x].into_iter().flat_map(move |far| {
                [-half.z, half.z].map(move |z| on_arch(turn, far) + Vec3::Z * z)
            })
        });
        solid.push(Solid::Hull(points.collect()));
    }
    let panel = Vec3::new(inner * 1.95, size.y - jamb, thick);
    let panel = Solid::Box(panel, Vec3::new(-hinge.x, panel.y * 0.5, 0.0));
    vec![
        Piece::still("Frame", frame(true), frame(false)).solid(solid),
        Piece {
            motion: Motion::Turn {
                axis: Vec3::Y,
                most: 1.85,
            },
            place: hinge,
            ..Piece::still("Leaf", leaf(true), leaf(false))
        }
        .solid(vec![panel]),
    ]
}

pub fn window(prop: &Prop) -> Vec<Piece> {
    let size = prop.size;
    let half = size * 0.5;
    // The opening, and the beam around it.
    let beam = size.y * 0.075;
    let wide = size.x * 0.50;
    let (low, high) = (size.y * 0.27, size.y * 0.80);
    let front = half.z - size.z * 0.30;
    let body = |fine: bool| {
        let mut shape = Shape::new(fine, prop.seed);
        let wood = prop.wood(prop.color, 1.0);
        let deep_beam = half.z - front;
        let middle = Vec3::new(0.0, (low + high) * 0.5, (front + half.z) * 0.5);
        for sign in [-1.0, 1.0] {
            let at = middle + Vec3::X * sign * (wide * 0.5 - beam * 0.5);
            let post = Vec3::new(high - low, beam, deep_beam);
            shape.plank(at, post, upright(), wood);
            let at = middle + UP * sign * ((high - low) * 0.5 - beam * 0.5);
            let bar = Vec3::new(wide - beam * 2.0, beam, deep_beam);
            shape.plank(at, bar, Quat::IDENTITY, wood.lit(1.08));
        }
        // Light behind small panes.
        let pane = Tone::new(Skin::Lamp, Vec3::new(1.0, 0.72, 0.25)).edge(0.0);
        let glass = Vec3::new(wide - beam * 1.8, high - low - beam * 1.8, deep_beam * 0.2);
        let back = Vec3::Z * deep_beam * 0.12;
        let mark = shape.mark(Skin::Lamp);
        shape.board(glass, 1, pane, |at| middle + back + at);
        shape.tint(Skin::Lamp, mark, |at, _, color| {
            // Brighter in the middle, where the lamp stands.
            let away = (at - middle).truncate().length() / wide;
            color * (1.15 - away * 0.7)
        });
        let (columns, rows) = (prop.parts.clamp(1, 8), prop.bands.clamp(1, 8));
        let thin = beam * 0.42;
        let ahead = back - Vec3::Z * deep_beam * 0.14;
        for column in 1..columns {
            let x = glass.x * (column as f32 / columns as f32 - 0.5);
            let one = Vec3::new(glass.y, thin, thin);
            shape.plank(middle + ahead + Vec3::X * x, one, upright(), wood.lit(1.15));
        }
        for row in 1..=rows {
            let y = glass.y * (row as f32 / (rows + 1) as f32 - 0.5);
            let one = Vec3::new(glass.x, thin, thin * 0.9);
            shape.plank(middle + ahead + UP * y, one, Quat::IDENTITY, wood.lit(1.15));
        }
        // A sill on two brackets.
        let sill = Vec3::new(wide * 1.22, beam * 0.75, size.z * 0.62);
        let at = Vec3::new(0.0, low - sill.y * 0.4, half.z - sill.z * 0.5);
        shape.plank(at, sill, Quat::IDENTITY, wood.lit(1.2));
        for sign in [-1.0, 1.0] {
            let x = sign * wide * 0.42;
            let from = Vec3::new(x, low - size.y * 0.22, half.z - beam * 0.4);
            let to = Vec3::new(x, low - beam * 0.9, half.z - sill.z * 0.72);
            let way = to - from;
            let turn = Quat::from_rotation_arc(Vec3::X, way.normalize());
            let one = Vec3::new(way.length() + beam * 0.5, beam * 0.7, beam * 0.7);
            shape.plank((from + to) * 0.5, one, turn, wood.lit(0.85));
        }
        // The roof: boards that lie over each other, on two beams.
        let (eaves, ridge) = (size.y * 0.80, size.y);
        let roof = size.z * 1.0;
        let courses = 4;
        for sign in [-1.0, 1.0] {
            let x = sign * wide * 0.56;
            let from = Vec3::new(x, high - size.y * 0.06, half.z - beam * 0.3);
            let to = Vec3::new(x, eaves + size.y * 0.035, half.z - roof * 0.80);
            let way = to - from;
            let turn = Quat::from_rotation_arc(Vec3::X, way.normalize());
            let one = Vec3::new(way.length(), beam * 0.62, beam * 0.62);
            shape.plank((from + to) * 0.5, one, turn, wood.lit(0.85));
        }
        let slope = Vec2::new(roof, ridge - eaves - beam * 0.5);
        for course in 0..courses {
            let part = (course as f32 + 0.5) / courses as f32;
            let tiles = shape.many(7, 5);
            let across = size.x * 0.80 / tiles as f32;
            for tile in 0..tiles {
                let x = across * (tile as f32 + 0.5 - tiles as f32 * 0.5);
                let at = Vec3::new(
                    x,
                    eaves + slope.y * part + beam * 0.32 * (1.0 - part),
                    half.z - roof * (1.0 - part),
                );
                let long = slope.length() / courses as f32 * 1.42;
                let tilt = Quat::from_rotation_x(-(slope.y / slope.x).atan() + 0.10);
                let one = Vec3::new(long, beam * 0.36, across * 0.95);
                let light = shape.dice.between(0.80, 1.25);
                let slate = Vec3::new(0.075, 0.098, 0.150);
                shape.plank(at, one, tilt * deep(), prop.wood(slate, light));
            }
        }
        if prop.filled {
            // A box with earth and flowers in front of the sill.
            let one = Vec3::new(wide * 1.10, size.y * 0.135, size.z * 0.24);
            let at = Vec3::new(0.0, low + one.y * 0.42, half.z - sill.z + one.z * 0.55);
            let paint = prop.wood(prop.accent, 1.0);
            for sign in [-1.0, 1.0] {
                let long = Vec3::new(one.x, one.y, beam * 0.3);
                shape.plank(
                    at + Vec3::Z * sign * one.z * 0.45,
                    long,
                    Quat::IDENTITY,
                    paint,
                );
                let end = Vec3::new(one.z * 0.8, one.y, beam * 0.3);
                shape.plank(
                    at + Vec3::X * sign * one.x * 0.485,
                    end,
                    deep(),
                    paint.lit(0.9),
                );
            }
            let earth = Tone::new(Skin::Soft, Vec3::new(0.055, 0.028, 0.014));
            let soil = Vec3::new(one.x * 0.95, one.y * 0.7, one.z * 0.85);
            shape.board(soil, 1, earth, |local| at + local);
            let blossoms = shape.many(9, 6);
            let colors = [
                Vec3::new(0.40, 0.14, 0.70),
                Vec3::new(0.90, 0.88, 0.84),
                Vec3::new(0.14, 0.22, 0.78),
                Vec3::new(0.78, 0.30, 0.62),
            ];
            for index in 0..blossoms {
                let part = (index as f32 + 0.5) / blossoms as f32 * 2.0 - 1.0;
                let foot = at
                    + Vec3::new(
                        part * one.x * 0.44,
                        one.y * 0.35,
                        shape.dice.about(one.z * 0.22),
                    );
                let tall = one.y * shape.dice.between(0.55, 0.95);
                for leaf in 0..shape.many(4, 2) {
                    let turn = leaf as f32 * 1.7 + index as f32;
                    let out = Vec3::new(turn.cos(), 0.35, turn.sin()) * one.y * 0.32;
                    let green = Vec3::new(0.07, 0.24, 0.03) * shape.dice.between(0.8, 1.5);
                    let detail = shape.many(4, 3);
                    shape.ball(
                        foot + out + UP * one.y * 0.12,
                        Vec3::new(0.30, 0.15, 0.24) * one.y,
                        detail,
                        Skin::Soft,
                        green,
                    );
                }
                let out = Vec3::new(shape.dice.about(0.45), 0.55, -0.85);
                let large = one.y * shape.dice.between(0.34, 0.44);
                let place = foot + UP * tall + Vec3::NEG_Z * one.z * 0.28;
                shape.tube(
                    &[(foot, one.y * 0.03), (place, one.y * 0.025)],
                    4,
                    Skin::Soft,
                    |_| Vec3::new(0.06, 0.2, 0.03),
                );
                shape.blossom(
                    place,
                    out,
                    large,
                    colors[(index * 3 + prop.seed as usize) % 4],
                );
            }
        }
        shape.done(None)
    };
    let (shutter, tall) = (wide * 0.5, high - low);
    let leaf = |fine: bool, sign: f32| {
        let mut shape = Shape::new(fine, prop.seed ^ if sign < 0.0 { 0x90 } else { 0x91 });
        let paint = prop.wood(prop.accent, 1.0);
        let boards = 3;
        let across = shutter / boards as f32;
        let thick = beam * 0.42;
        for board in 0..boards {
            let x = -sign * across * (board as f32 + 0.5);
            let one = Vec3::new(
                tall * (1.0 - shape.dice.between(0.0, 0.03)),
                across * 0.95,
                thick,
            );
            let light = [1.0, 0.82, 1.15][board];
            shape.plank(Vec3::new(x, 0.0, 0.0), one, upright(), paint.lit(light));
        }
        // A gem in the middle of each side.
        for side in [-1.0, 1.0] {
            let at = Vec3::new(-sign * shutter * 0.5, 0.0, side * thick * 0.55);
            let large = shutter * 0.42;
            let one = Vec3::new(large, large, thick * 0.6);
            let turn = Quat::from_rotation_z(FRAC_PI_2 * 0.5);
            shape.board(one, 1, prop.wood(prop.color, 1.15), |local| {
                at + turn * local
            });
        }
        for up in [-0.38, 0.38] {
            for side in [-1.0, 1.0] {
                let at = Vec3::new(-sign * shutter * 0.5, tall * up, side * thick * 0.75);
                let one = Vec3::new(shutter * 0.92, beam * 0.95, thick * 0.6);
                shape.plank(at, one, Quat::IDENTITY, paint.lit(1.2));
                for nail in [0.2, 0.8] {
                    let at = Vec3::new(-sign * shutter * nail, tall * up, side * thick * 1.05);
                    shape.nail(
                        at,
                        Vec3::Z * side,
                        beam * 0.17,
                        Skin::Iron,
                        Vec3::splat(0.09),
                    );
                }
            }
        }
        shape.done(None)
    };
    let shutters = [("Left shutter", -1.0), ("Right shutter", 1.0)].map(|(name, sign)| Piece {
        motion: Motion::Turn {
            axis: Vec3::Y,
            most: -sign * 2.62,
        },
        place: Vec3::new(sign * wide * 0.5, (low + high) * 0.5, front - beam * 0.35),
        ..Piece::still(name, leaf(true, sign), leaf(false, sign))
    });
    let frame = Vec3::new(wide, high - low, half.z - front);
    let sill = Vec3::new(wide * 1.22, size.y * 0.2, size.z * 0.62);
    let roof = Vec3::new(size.x * 0.8, size.y * 0.2, size.z * 0.9);
    let solid = vec![
        Solid::Box(
            frame,
            Vec3::new(0.0, (low + high) * 0.5, (front + half.z) * 0.5),
        ),
        Solid::Box(sill, Vec3::new(0.0, low, half.z - sill.z * 0.5)),
        Solid::Box(roof, Vec3::new(0.0, size.y * 0.9, half.z - roof.z * 0.5)),
    ];
    let mut all = vec![Piece::still("Frame", body(true), body(false)).solid(solid)];
    all.extend(shutters);
    all
}
