//! Things made of stones: blocks, rocks, doors, ruins and fire bowls, and the
//! block of ice. The window is here for its roof and flowers.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use real_engine::prelude::*;

use crate::build::{Motion, Piece, Solid};
use crate::grown::{rough, Cap};
use crate::metal::coals;
use crate::shape::{noise, Shape, Skin, Tone};
use crate::wood::{deep, upright};
use crate::{Prop, MOSS};

const UP: Vec3 = Vec3::Y;

/// A hewn stone. It lies as `place` says, with its `size` along X, Y and Z.
fn brick(shape: &mut Shape, prop: &Prop, size: Vec3, color: Vec3, place: impl Fn(Vec3) -> Vec3) {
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
fn weeds(shape: &mut Shape, count: usize, tall: f32, at: impl Fn(f32) -> Vec3) {
    for _ in 0..count {
        let part = shape.dice.roll();
        let tall = tall * shape.dice.between(0.6, 1.1);
        shape.tuft(at(part), tall, MOSS * 1.15);
    }
}

/// Around a rectangle, from 0 to 1.
fn around(half: Vec2, part: f32) -> Vec3 {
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

/// Courses of bricks around a dark middle.
struct Wall {
    size: Vec3,
    courses: usize,
    /// On the longer side of each course.
    bricks: usize,
}

fn wall(shape: &mut Shape, prop: &Prop, wall: Wall, color: Vec3) {
    let Wall {
        size,
        courses,
        bricks,
    } = wall;
    let tall = size.y / courses as f32;
    let deep = (size.x.min(size.z) * 0.32).min(tall * 0.8);
    let joint = (tall * 0.055).min(0.03);
    let mortar = Tone::new(Skin::Stone, color * 0.22).edge(0.0);
    let core = size - Vec3::new(joint, 0.0, joint) * 5.0 - UP * joint * 2.0;
    shape.board(core, 1, mortar, |at| UP * size.y * 0.5 + at);
    for course in 0..courses {
        let y = tall * (course as f32 + 0.5);
        for side in 0..4 {
            let turn = Quat::from_rotation_y(side as f32 * FRAC_PI_2);
            let (long, far) = match side % 2 {
                0 => (size.x, size.z * 0.5),
                _ => (size.z, size.x * 0.5),
            };
            let most = size.x.max(size.z);
            let count = ((bricks as f32 * long / most).round() as usize).max(1);
            // Every other course is shifted, so corners lock into each other:
            // each side leaves out the last corner, which the next one fills.
            let from = -long * 0.5 + if course % 2 == 0 { 0.0 } else { deep };
            let to = long * 0.5 - if course % 2 == 0 { deep } else { 0.0 };
            let mut cuts = vec![from];
            for cut in 1..count {
                let wide = (to - from) / count as f32;
                cuts.push(from + wide * cut as f32 + shape.dice.about(wide * 0.16));
            }
            cuts.push(to);
            for pair in cuts.windows(2) {
                let out = shape.dice.about(joint * 0.8) - joint * 0.4;
                let one = Vec3::new(pair[1] - pair[0] - joint, tall - joint, deep);
                let middle = Vec3::new((pair[0] + pair[1]) * 0.5, y, -far + deep * 0.5 - out);
                // The gap at the corners is as wide as the others.
                let first = shape.meshes[Skin::Stone as usize].indices.len();
                brick(shape, prop, one, color, |at| turn * (middle + at));
                // Nobody sees their backs.
                let mesh = &mut shape.meshes[Skin::Stone as usize];
                let is_back = |index: &u32| {
                    let at = Vec3::from(mesh.vertices[*index as usize].position);
                    (turn.inverse() * at).z > middle.z + one.z * 0.2
                };
                let added = mesh.indices.split_off(first);
                let seen = added
                    .chunks_exact(3)
                    .filter(|three| !three.iter().all(is_back));
                let seen: Vec<u32> = seen.flatten().copied().collect();
                mesh.indices.extend(seen);
            }
        }
    }
}

pub fn block(prop: &Prop) -> Vec<Piece> {
    let size = prop.size;
    let turf = (size.y * 0.16).clamp(0.02, 0.24);
    let build = |fine: bool| {
        let mut shape = Shape::new(fine, prop.seed);
        let courses = prop.parts.clamp(1, 14) as usize;
        let below = size - Vec3::new(turf * 0.7, turf * 0.8, turf * 0.7);
        let bricks = prop.bands.clamp(1, 10) as usize;
        wall(
            &mut shape,
            prop,
            Wall {
                size: below,
                courses,
                bricks,
            },
            prop.color,
        );
        shape.grow_moss(
            Skin::Stone,
            0,
            prop.moss * 0.72,
            MOSS,
            size.max_element() * 0.5,
        );
        let grass = prop.accent;
        let start = shape.dice.between(0.0, 30.0);
        let drops = ((size.x + size.z) * 6.5).clamp(12.0, 72.0) as usize;
        let cap = Cap {
            at: UP * (size.y - turf),
            wide: Vec2::new(size.x, size.z) - Vec2::splat(turf * 1.86),
            thick: turf * 0.93,
            hangs: [turf * 0.35, turf * 1.25],
            drops,
            square: 9.0,
        };
        shape.cap(cap, Skin::Soft, |at| {
            let light = 1.0 + 0.24 * rough(at * 1.3 + Vec3::splat(start));
            let low = ((size.y - turf - at.y) / turf).clamp(0.0, 1.2);
            let yellow = Vec3::new(1.12, 1.0, 0.9);
            grass * light * (1.06 - 0.42 * low) * Vec3::ONE.lerp(yellow, noise(at * 0.9).abs())
        });
        if shape.fine {
            for _ in 0..(size.x * size.z * 3.4).min(60.0) as usize {
                let part = |shape: &mut Shape, wide: f32| shape.dice.about(wide * 0.5 - turf);
                let at = Vec3::new(
                    part(&mut shape, size.x),
                    size.y - turf * 0.12,
                    part(&mut shape, size.z),
                );
                shape.tuft(at, turf * 0.62, grass * 1.35);
            }
        }
        let count = (prop.moss * 14.0) as usize;
        let count = if fine { count } else { count / 2 };
        let half = Vec2::new(size.x - turf * 0.9, size.z - turf * 0.9) * 0.5;
        weeds(&mut shape, count, turf * 1.8, |part| around(half, part));
        shape.done(Some(0.0))
    };
    let solid = Solid::Box(size, UP * size.y * 0.5);
    vec![Piece::still("Body", build(true), build(false)).solid(vec![solid])]
}

pub fn ice_block(prop: &Prop) -> Vec<Piece> {
    let size = prop.size;
    let half = size * 0.5;
    let build = |fine: bool| {
        let mut shape = Shape::new(fine, prop.seed);
        let least = size.min_element();
        let snow = least * 0.075;
        let body = size - Vec3::new(snow * 0.9, snow * 0.6, snow * 0.9);
        let cuts = shape.block_cuts(body, 0.012, 7);
        let color = prop.color;
        let detail = shape.many(10, 3);
        let middle = UP * body.y * 0.5;
        // The picture brings the cracks, and the mesh the light.
        shape.stone(
            body,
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
                    0.35 * noise(at * 4.0 / least)
                };
                (bright * (up + plate)).lerp(Vec3::new(0.75, 0.93, 1.0), near * 0.55)
            },
            |at| middle + at,
        );
        let white = prop.accent;
        let shaded = |at: Vec3, low: f32| {
            let blue = Vec3::new(0.80, 0.90, 1.0);
            white
                * Vec3::ONE.lerp(blue, low.clamp(0.0, 1.0))
                * (0.97 + 0.05 * noise(at * 6.0 / least))
        };
        let cap = Cap {
            at: UP * (size.y - snow),
            wide: Vec2::new(size.x, size.z) - Vec2::splat(snow * 2.0),
            thick: snow,
            hangs: [snow * 0.6, least * 0.34],
            drops: 17,
            square: 10.0,
        };
        shape.cap(cap, Skin::Soft, |at| {
            shaded(at, (size.y - at.y) / (least * 0.4))
        });
        // Snow that lies around its foot.
        for corner in 0..4 {
            let turn = corner as f32 * FRAC_PI_2 + PI * 0.25;
            let to = Vec2::new(turn.cos().signum(), turn.sin().signum());
            let at = Vec3::new(
                to.x * (half.x - snow * 1.25),
                0.0,
                to.y * (half.z - snow * 1.25),
            );
            let (wide, tall) = (
                least * shape.dice.between(0.13, 0.19),
                least * shape.dice.between(0.12, 0.26),
            );
            let line = [
                (0.0, 1.0),
                (0.25, 0.98),
                (0.55, 0.78),
                (0.82, 0.50),
                (1.0, 0.0),
            ];
            let sides = shape.many(18, 7);
            let line = line.map(|(up, out)| (up * tall, out * wide));
            let mark = shape.mark(Skin::Soft);
            let limit = Vec2::new(half.x, half.z);
            shape.lathe(
                &line,
                sides,
                Skin::Soft,
                |_, _| Vec3::ONE,
                |up, out| {
                    let out = (Vec2::new(at.x, at.z) + out * 1.15).clamp(-limit, limit);
                    Vec3::new(out.x, up, out.y)
                },
            );
            shape.tint(Skin::Soft, mark, |at, _, _| shaded(at, 0.5 - at.y / tall));
        }
        shape.done(Some(0.0))
    };
    let solid = Solid::Box(size, UP * half.y);
    vec![Piece::still("Body", build(true), build(false)).solid(vec![solid])]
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
        shape.fill(size);
        let low = |at: Vec3| 0.72 + 0.28 * (at.y / size.y * 2.2).min(1.0);
        shape.tint(Skin::Rock, 0, |at, _, color| color * low(at));
        shape.grow_moss(Skin::Rock, 0, prop.moss, prop.accent, least * 0.9);
        let count = (prop.moss * 7.0) as usize;
        let count = if fine { count } else { count / 2 };
        weeds(&mut shape, count, least * 0.16, |part| {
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

pub fn ruin(prop: &Prop) -> Vec<Piece> {
    let size = prop.size;
    let wide = size.x.min(size.z);
    let radius = wide * 0.225;
    let build = |fine: bool| {
        let mut shape = Shape::new(fine, prop.seed);
        let color = prop.color;
        // The foot: two slabs, with grass around.
        let slab = Vec3::new(wide * 0.72, size.y * 0.075, wide * 0.72);
        for (up, share) in [(0.0, 1.0), (1.0, 0.80)] {
            let one = Vec3::new(slab.x * share, slab.y, slab.z * share);
            let turn = Quat::from_rotation_y(shape.dice.about(0.05));
            brick(&mut shape, prop, one, color, |at| {
                UP * slab.y * (up + 0.5) + turn * at
            });
        }
        let foot = slab.y * 2.0;
        // Rings between the foot and the shaft.
        let has_top = prop.broken < 0.5;
        let top = if has_top { size.y * 0.82 } else { size.y };
        let sides = shape.many(48, 12);
        let ring = |shape: &mut Shape, at: Vec3, tall: f32, far: f32| {
            let line = [
                (0.0, 0.0),
                (0.0, 0.92),
                (0.2, 1.0),
                (0.8, 1.0),
                (1.0, 0.92),
                (1.0, 0.0),
            ];
            let line = line.map(|(up, out)| (up * tall, out * far));
            let sides = shape.many(28, 12);
            shape.turned(at, Quat::IDENTITY, &line, sides, Skin::Stone, |row, _| {
                color * [0.8, 1.2, 1.0, 1.2, 0.9][row]
            });
        };
        ring(&mut shape, UP * foot, size.y * 0.035, radius * 1.32);
        let foot = foot + size.y * 0.035;
        // The shaft: drums with grooves, each a little out of place.
        let drums = prop.parts.clamp(1, 12) as usize;
        let tall = (top - foot) / drums as f32;
        for drum in 0..drums {
            let part = drum as f32 / drums as f32;
            let off =
                Vec3::new(shape.dice.about(1.0), 0.0, shape.dice.about(1.0)) * radius * 0.10 * part;
            let spin = shape.dice.about(0.2);
            let light = shape.dice.between(0.88, 1.12);
            let last = drum + 1 == drums && !has_top;
            let (slant, notch) = (shape.dice.between(0.35, 0.6), shape.dice.between(0.0, TAU));
            let far = radius * (1.0 - 0.10 * part);
            let gap = tall * 0.018;
            let line = [
                (gap, 0.0),
                (gap, 0.93),
                (tall * 0.035, 1.0),
                (tall * 0.25, 1.0),
                (tall * 0.5, 1.0),
                (tall * 0.75, 1.0),
                (tall * 0.965, 1.0),
                (tall - gap, 0.93),
                (tall - gap, 0.5),
                (tall - gap, 0.0),
            ];
            let mark = shape.mark(Skin::Stone);
            shape.lathe(
                &line,
                sides,
                Skin::Stone,
                |row, side| {
                    let groove = if fine && side % 4 >= 2 { 0.74 } else { 1.05 };
                    color
                        * light
                        * match row {
                            0 | 8 => 0.85,
                            1 | 6 => 1.18,
                            7 => 1.0,
                            _ => groove,
                        }
                },
                |up, out| {
                    let turn = out.y.atan2(out.x);
                    let groove = match fine {
                        true => {
                            1.0 - 0.085
                                * (0.5 - 0.5 * (turn * 12.0).cos()).powf(0.7)
                                * (out.length() > 0.9) as u8 as f32
                        }
                        false => 1.0,
                    };
                    let part = up / tall;
                    // The highest one ends where it broke.
                    let cut = if last {
                        let ragged = 0.13 * noise(Vec3::new(out.x * 3.0, notch, out.y * 3.0));
                        1.0 - part.powi(2)
                            * (slant * (0.5 + 0.5 * out.dot(Vec2::from_angle(notch))) + ragged)
                    } else {
                        1.0
                    };
                    let turned = Quat::from_rotation_y(spin) * Vec3::new(out.x, 0.0, out.y);
                    UP * (foot + tall * drum as f32 + up * cut) + off + turned * far * groove
                },
            );
            let start = shape.dice.between(0.0, 60.0);
            shape.tint(Skin::Stone, mark, |at, _, color| {
                color * (1.0 + 0.2 * rough(at * 4.0 / wide + Vec3::splat(start)))
            });
        }
        if has_top {
            let far = radius * 0.92;
            let rows = [
                (0.0, 0.0),
                (0.0, 1.08),
                (0.10, 1.16),
                (0.20, 1.10),
                (0.24, 1.0),
                (0.52, 1.12),
                (0.80, 1.52),
                (0.80, 0.0),
            ];
            let high = size.y - top;
            let line = rows.map(|(up, out)| (up * high * 0.80, out * far));
            let sides = shape.many(28, 12);
            shape.turned(
                UP * top,
                Quat::IDENTITY,
                &line,
                sides,
                Skin::Stone,
                |row, _| color * [0.8, 1.1, 1.2, 0.8, 0.95, 1.1, 0.9][row],
            );
            let plate = Vec3::new(far * 3.35, high * 0.36, far * 3.35);
            let turn = Quat::from_rotation_y(0.06);
            brick(&mut shape, prop, plate, color, |at| {
                UP * (size.y - plate.y * 0.5) + turn * at
            });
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
        if prop.moss > 0.2 {
            // A cushion on top, which hangs over the edge.
            if has_top {
                let side = radius * 0.92 * 3.35;
                let cap = Cap {
                    at: UP * (size.y - size.y * 0.012),
                    wide: Vec2::splat(side * 0.94),
                    thick: size.y * 0.02,
                    hangs: [0.0, size.y * 0.075 * prop.moss],
                    drops: 15,
                    square: 7.0,
                };
                let moss = prop.accent;
                shape.cap(cap, Skin::Soft, |at| moss * (1.1 + 0.3 * noise(at * 9.0)));
            }
            let count = shape.many((prop.moss * 16.0) as usize, (prop.moss * 7.0) as usize);
            let accent = prop.accent;
            for _ in 0..count {
                let (turn, out) = (shape.dice.between(0.0, TAU), shape.dice.between(0.55, 0.92));
                let at = Vec3::new(
                    turn.cos() * size.x * 0.5 * out,
                    0.0,
                    turn.sin() * size.z * 0.5 * out,
                );
                let tall = size.y * shape.dice.between(0.045, 0.085);
                shape.tuft(at, tall, accent * 1.2);
            }
        }
        shape.done(Some(0.0))
    };
    let tall = Solid::Box(
        Vec3::new(radius * 2.0, size.y, radius * 2.0),
        UP * size.y * 0.5,
    );
    let foot = Vec3::new(wide * 0.72, size.y * 0.15, wide * 0.72);
    let foot = Solid::Box(foot, UP * foot.y * 0.5);
    vec![Piece::still("Body", build(true), build(false)).solid(vec![tall, foot])]
}

pub fn brazier(prop: &Prop) -> Vec<Piece> {
    let size = prop.size;
    let half = size * 0.5;
    let least = size.x.min(size.z);
    let pillar = size.y * 0.60;
    let build = |fine: bool| {
        let mut shape = Shape::new(fine, prop.seed);
        let cap = pillar * 0.22;
        let below = Vec3::new(size.x * 0.76, pillar - cap, size.z * 0.76);
        wall(
            &mut shape,
            prop,
            Wall {
                size: below,
                courses: prop.parts.clamp(1, 12) as usize,
                bricks: prop.bands.clamp(1, 8) as usize,
            },
            prop.color,
        );
        // Four slabs on top, wider than the pillar.
        for x in [-1.0, 1.0] {
            for z in [-1.0, 1.0] {
                let one = Vec3::new(size.x * 0.475, cap * 0.96, size.z * 0.475);
                let at = Vec3::new(x * size.x * 0.24, pillar - cap * 0.5, z * size.z * 0.24);
                brick(&mut shape, prop, one, prop.color * 1.08, |local| at + local);
            }
        }
        shape.grow_moss(Skin::Stone, 0, prop.moss * 0.8, MOSS, least * 0.8);
        // Moss hangs from some corners.
        let patches = (prop.moss * 9.0) as usize;
        for _ in 0..patches {
            let part = shape.dice.roll();
            let edge = Vec2::new(size.x, size.z) * 0.478;
            let at = around(edge, part);
            let out = around(edge, part)
                * Vec3::new(
                    (at.x.abs() > edge.x * 0.99) as u8 as f32,
                    0.0,
                    (at.z.abs() > edge.y * 0.99) as u8 as f32,
                );
            let out = out.normalize_or(Vec3::NEG_Z);
            let along = out.cross(UP);
            let (wide, tall) = (
                least * shape.dice.between(0.08, 0.15),
                least * shape.dice.between(0.09, 0.17),
            );
            let detail = shape.many(16, 7);
            let light = shape.dice.between(0.9, 1.25);
            // From the top over the edge and down the side.
            shape.patch(0.4, detail, Skin::Soft, MOSS * light, |local, high| {
                let down = local.y * tall + tall * 0.2;
                let lift = least * 0.022 * high;
                let base = at + along * local.x * wide + UP * pillar;
                match down {
                    down if down < 0.0 => base + out * down + UP * lift,
                    down => {
                        base - UP * down + out * lift + UP * lift * (1.0 - down / tall).max(0.0)
                    }
                }
            });
        }
        let edge = Vec2::new(size.x, size.z) * 0.41;
        let count = (prop.moss * 14.0) as usize;
        let count = if fine { count } else { count / 2 };
        weeds(&mut shape, count, least * 0.15, |part| around(edge, part));
        // The bowl stands on a ring.
        let iron = prop.accent;
        let far = least * 0.5;
        let high = size.y * 0.90 - pillar;
        let line = [
            (0.0, 0.0),
            (0.0, 0.50),
            (0.10, 0.52),
            (0.14, 0.42),
            (0.22, 0.52),
            (0.40, 0.78),
            (0.62, 0.92),
            (0.86, 0.975),
            (0.88, 1.0),
            (0.98, 1.0),
            (1.0, 0.98),
            (1.0, 0.90),
            (0.80, 0.86),
            (0.62, 0.72),
            (0.60, 0.0),
        ];
        let plain: Vec<(f32, f32)> = [0, 1, 3, 5, 7, 9, 11, 13, 14].map(|at| line[at]).into();
        let line: Vec<(f32, f32)> = if fine { line.into() } else { plain };
        let line: Vec<(f32, f32)> = line
            .iter()
            .map(|(up, out)| (up * high, out * far))
            .collect();
        let sides = shape.many(36, 12);
        let mark = shape.mark(Skin::Iron);
        shape.turned(
            UP * pillar,
            Quat::IDENTITY,
            &line,
            sides,
            Skin::Iron,
            |_, _| iron,
        );
        let (wear, bottom) = (prop.wear, pillar);
        shape.tint(Skin::Iron, mark, |at, _, color| {
            let part = (at.y - bottom) / high;
            let rim = ((part - 0.84) * 9.0).clamp(0.0, 1.0);
            let rust = Vec3::new(0.15, 0.055, 0.022);
            let spots = (rough(at * 6.0 / least) * 1.6 - 0.2).clamp(0.0, 1.0) * wear;
            (color * (1.0 + rim * 1.1)).lerp(rust, spots)
        });
        for rivet in 0..shape.many(12, 6) {
            let turn = rivet as f32 / if fine { 12.0 } else { 6.0 } * TAU;
            let out = Vec3::new(turn.cos(), 0.0, turn.sin());
            let at = UP * (pillar + high * 0.93) + out * far * 0.99;
            shape.nail(at, out, far * 0.05, Skin::Iron, iron * 3.0);
        }
        let bowl = UP * (pillar + high * 0.78);
        if prop.filled {
            coals(&mut shape, bowl, far * 0.86, size.y - bowl.y);
        }
        shape.done(Some(0.0))
    };
    let pillar_size = Vec3::new(size.x * 0.95, pillar, size.z * 0.95);
    let bowl: Vec<Vec3> = [(0.60, 0.4), (0.75, 0.92), (0.9, 1.0)]
        .into_iter()
        .flat_map(|(up, out)| {
            (0..10).map(move |side| {
                let turn = side as f32 / 10.0 * TAU;
                Vec3::new(
                    turn.cos() * least * 0.5 * out,
                    up * size.y,
                    turn.sin() * least * 0.5 * out,
                )
            })
        })
        .collect();
    let _ = half;
    vec![Piece::still("Body", build(true), build(false)).solid(vec![
        Solid::Box(pillar_size, UP * pillar * 0.5),
        Solid::Hull(bowl),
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
        weeds(&mut shape, count, size.y * 0.06, |part| {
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
        let iron = Vec3::new(0.045, 0.05, 0.06);
        if prop.metal {
            for up in [0.17, 0.62] {
                for sign in [-1.0, 1.0] {
                    let long = reach * 1.32;
                    let tall = size.y * 0.052;
                    let at = Vec3::new(reach - long * 0.5, size.y * up, sign * thick * 0.60);
                    let steps = shape.many(12, 4);
                    let band = Vec3::new(long, tall, thick * 0.22);
                    // It ends in a leaf.
                    shape.board(band, steps, prop.iron(iron), |local| {
                        let part = 0.5 - local.x / long;
                        let shape = match part {
                            part if part < 0.72 => 1.0 - part * 0.35,
                            part => {
                                0.75 + 1.25 * ((part - 0.72) / 0.28 * PI).sin().max(0.0)
                                    - (part - 0.72) * 2.4
                            }
                        };
                        at + Vec3::new(local.x, local.y * shape.max(0.05), local.z)
                    });
                    for nail in 0..3 {
                        let x = reach - long * (0.12 + 0.27 * nail as f32);
                        let at = Vec3::new(x, size.y * up, sign * thick * 0.70);
                        shape.nail(at, Vec3::Z * sign, tall * 0.26, Skin::Iron, iron * 4.5);
                    }
                }
            }
        }
        // A golden ring on a plate, on both sides.
        for sign in [-1.0, 1.0] {
            let gold = Vec3::new(0.92, 0.55, 0.08);
            let at = Vec3::new(-reach * 0.62, size.y * 0.43, sign * thick * 0.55);
            let out = Vec3::Z * sign;
            let turn = Quat::from_rotation_arc(UP, out);
            let large = size.x * 0.052;
            let plate = [
                (0.0, 1.0),
                (0.18, 0.95),
                (0.26, 0.75),
                (0.24, 0.45),
                (0.62, 0.34),
                (0.70, 0.0),
            ];
            let plate = plate.map(|(up, out)| (up * large, out * large));
            let sides = shape.many(20, 8);
            shape.turned(at, turn, &plate, sides, Skin::Gold, |_, _| gold);
            let count = shape.many(20, 8);
            let ring: Vec<(Vec3, f32)> = (0..=count)
                .map(|step| {
                    let (sin, cos) = (step as f32 / count as f32 * TAU).sin_cos();
                    let place =
                        Vec3::new(sin * large * 0.86, cos * large * 0.86 - large * 0.72, 0.0);
                    (
                        at + out * large * (0.48 - 0.10 * (1.0 - cos)) + place,
                        large * 0.15,
                    )
                })
                .collect();
            let around = shape.many(7, 4);
            shape.tube(&ring, around, Skin::Gold, |_| gold * 1.05);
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
                shape.plank(at, one, tilt * deep(), prop.wood(prop.color * 1.45, light));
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
                Vec3::new(0.80, 0.03, 0.03),
                Vec3::new(0.95, 0.55, 0.03),
                Vec3::new(0.85, 0.12, 0.35),
                Vec3::new(0.90, 0.85, 0.80),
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
        for up in [-0.32, 0.32] {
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
