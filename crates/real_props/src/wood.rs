//! Things made of boards: crates, chests, barrels, rafts, jetties and bare trees.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use real_engine::prelude::*;

use crate::build::{Motion, Piece, Solid};
use crate::shape::{noise, Shape, Skin, Tone};
use crate::Prop;

const UP: Vec3 = Vec3::Y;

/// Upright, for a board that lies along X.
pub fn upright() -> Quat {
    Quat::from_rotation_z(FRAC_PI_2)
}

/// Along the depth, for a board that lies along X.
pub fn deep() -> Quat {
    Quat::from_rotation_y(-FRAC_PI_2)
}

impl Prop {
    /// The wood of this thing. `light` above 1 is lighter.
    pub(crate) fn wood(&self, color: Vec3, light: f32) -> Tone {
        Tone {
            edge: 0.16 + self.wear * 0.42,
            end: 0.28,
            ..Tone::new(Skin::Wood, color * light)
        }
    }

    pub(crate) fn iron(&self, color: Vec3) -> Tone {
        Tone::new(Skin::Iron, color).edge(0.35 + self.wear * 0.5)
    }
}

/// A board, or what is left of it. `broken` is how likely it is not whole.
fn board(shape: &mut Shape, middle: Vec3, size: Vec3, turn: Quat, broken: f32, tone: Tone) {
    let (luck, left) = (shape.dice.roll(), shape.dice.between(0.25, 0.7));
    let other_way = shape.dice.roll() < 0.5;
    if luck < broken * 0.3 {
        return;
    }
    if luck < broken {
        // It broke off on one side or the other.
        let turn = match other_way {
            true => turn * Quat::from_rotation_y(PI),
            false => turn,
        };
        shape.broken_plank(middle, size, turn, left, tone);
        return;
    }
    shape.plank(middle, size, turn, tone);
}

/// Boards next to each other on a flat place: `across` is where they follow
/// each other, and `turn` turns them from lying along X with Z across.
struct Boards {
    middle: Vec3,
    /// Length, thickness, and all of them together.
    size: Vec3,
    turn: Quat,
    count: usize,
}

fn boards(shape: &mut Shape, all: Boards, broken: f32, tone: Tone) {
    let wide = all.size.z / all.count as f32;
    for index in 0..all.count {
        let across = wide * (index as f32 + 0.5) - all.size.z * 0.5;
        let at = all.middle + all.turn * Vec3::Z * across;
        let size = Vec3::new(all.size.x, all.size.y, wide * 0.965);
        let light = [1.0, 0.84, 1.08, 0.92][(index + all.count) % 4];
        board(shape, at, size, all.turn, broken, tone.lit(light));
    }
}

/// Rope along a line, with its strands.
pub fn rope(shape: &mut Shape, count: usize, radius: f32, color: Vec3, line: impl Fn(f32) -> Vec3) {
    let points: Vec<(Vec3, f32)> = (0..=count)
        .map(|step| {
            let thick = if step % 2 == 0 { 1.12 } else { 0.90 };
            (line(step as f32 / count as f32), radius * thick)
        })
        .collect();
    let sides = shape.many(7, 4);
    shape.tube(&points, sides, Skin::Soft, |row| {
        color * if row % 2 == 0 { 1.12 } else { 0.72 }
    });
}

pub const ROPE: Vec3 = Vec3::new(0.62, 0.40, 0.16);

pub fn crate_box(prop: &Prop) -> Vec<Piece> {
    let build = |fine: bool| {
        let size = prop.size;
        let mut body = Shape::new(fine, prop.seed);
        let mut lid = Shape::new(fine, prop.seed ^ 0x51);
        let beam = size.min_element() * 0.155;
        let thick = beam * 0.62;
        let frame = prop.wood(prop.color, 1.0);
        let inner = prop.wood(prop.accent, 1.0);
        let half = size * 0.5;
        let middle = UP * half.y;
        let count = prop.parts.clamp(1, 12) as usize;
        let inside = size - Vec3::splat(beam * 0.9);
        // The walls: turned so that Z goes up the wall and Y looks outward.
        for side in 0..4 {
            let around = Quat::from_rotation_y(side as f32 * FRAC_PI_2);
            let (long, far) = match side % 2 {
                0 => (size.x, half.z),
                _ => (size.z, half.x),
            };
            let lies = around * Quat::from_rotation_x(-FRAC_PI_2);
            let out = around * Vec3::NEG_Z;
            let walls = Boards {
                middle: middle + out * (far - thick - thick * 0.35),
                size: Vec3::new(long - beam * 0.8, thick * 0.7, inside.y),
                turn: lies,
                count,
            };
            boards(&mut body, walls, prop.broken * 0.8, inner);
            // Bars across from corner to corner.
            let (wide, tall) = (long - beam * 1.9, size.y - beam * 1.9);
            let slant = (tall / wide).atan();
            let length = Vec2::new(wide, tall).length() + beam * 0.15;
            for bar in 0..prop.bands.min(2) {
                let way = if (bar + side) % 2 == 0 { 1.0 } else { -1.0 };
                let turn = around * Quat::from_rotation_z(slant * way);
                let deeper = if bar == 0 { 0.0 } else { thick * 0.18 };
                let at = middle + out * (far - thick * 0.62 - deeper);
                let bar = Vec3::new(length, beam * 0.92, thick * 0.72);
                board(&mut body, at, bar, turn, prop.broken * 0.4, frame.lit(0.95));
            }
        }
        // The floor inside.
        let floor = Boards {
            middle: UP * beam * 0.5,
            size: Vec3::new(size.x - beam, thick * 0.7, size.z - beam),
            turn: Quat::IDENTITY,
            count,
        };
        boards(&mut body, floor, 0.0, inner.lit(0.8));
        let snap = prop.broken * 0.22;
        for x in [-1.0, 1.0] {
            for z in [-1.0, 1.0] {
                let at = Vec3::new((half.x - beam * 0.5) * x, half.y, (half.z - beam * 0.5) * z);
                let post = Vec3::new(size.y - beam * 1.9, beam * 0.96, beam * 0.96);
                board(&mut body, at, post, upright(), snap, frame);
            }
        }
        let ring = |shape: &mut Shape, y: f32, snap: f32| {
            for sign in [-1.0, 1.0] {
                let at = Vec3::new(0.0, y, (half.z - beam * 0.5) * sign);
                let long = Vec3::new(size.x, beam, beam);
                board(shape, at, long, Quat::IDENTITY, snap, frame.lit(1.05));
                let at = Vec3::new((half.x - beam * 0.5) * sign, y, 0.0);
                let long = Vec3::new(size.z - beam * 2.0, beam, beam * 0.98);
                board(shape, at, long, deep(), snap, frame);
            }
        };
        ring(&mut body, beam * 0.5, 0.0);
        ring(&mut lid, size.y - beam * 0.5, snap);
        let top = Boards {
            middle: UP * (size.y - beam * 0.55),
            size: Vec3::new(size.x - beam * 1.7, thick * 0.7, size.z - beam * 1.7),
            turn: Quat::IDENTITY,
            count,
        };
        boards(&mut lid, top, prop.broken * 0.8, inner.lit(1.1));
        if prop.metal {
            for corner in 0..8 {
                let sign = |bit: usize| if corner >> bit & 1 == 0 { -1.0 } else { 1.0 };
                let signs = Vec3::new(sign(0), sign(1), sign(2));
                let shape = if signs.y > 0.0 { &mut lid } else { &mut body };
                corner_iron(shape, prop, middle + half * signs, signs, beam);
            }
        }
        let hinge = Vec3::new(0.0, size.y - beam, half.z);
        (body, lid, hinge)
    };
    let half = prop.size * 0.5;
    let solid = Solid::Box(prop.size, UP * half.y);
    lidded(prop, build, 1.9, vec![solid], Vec::new())
}

/// A cap of iron around a corner, with a rivet on each side.
fn corner_iron(shape: &mut Shape, prop: &Prop, corner: Vec3, signs: Vec3, beam: f32) {
    let tone = prop.iron(Vec3::new(0.115, 0.135, 0.17));
    let size = Vec3::splat(beam * 1.34);
    let middle = corner - signs * (size * 0.5 - Vec3::splat(beam * 0.07));
    let grown = size * 0.5;
    let turn = Quat::IDENTITY;
    shape.board(size, 1, tone, |at| middle + turn * at);
    if !shape.fine {
        return;
    }
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        let out = axis * signs;
        let bright = Vec3::new(0.30, 0.33, 0.38);
        shape.nail(
            middle + out * grown * 0.99,
            out,
            beam * 0.24,
            Skin::Iron,
            bright,
        );
    }
}

/// Body and lid, where the lid turns around `hinge`.
fn lidded(
    prop: &Prop,
    build: impl Fn(bool) -> (Shape, Shape, Vec3),
    most: f32,
    solid: Vec<Solid>,
    lid_solid: Vec<Solid>,
) -> Vec<Piece> {
    let [fine, plain] = [true, false].map(build);
    let hinge = fine.2;
    let mut lids = [fine.1, plain.1];
    for lid in &mut lids {
        lid.place_all(|at| at - hinge, |normal| normal);
    }
    let [lid, plain_lid] = lids;
    let motion = Motion::Turn {
        axis: Vec3::X,
        most,
    };
    vec![
        Piece::still("Body", fine.0.done(Some(0.0)), plain.0.done(Some(0.0))).solid(solid),
        Piece {
            motion,
            place: hinge,
            ..Piece::still("Lid", lid.done(None), plain_lid.done(None))
        }
        .solid(match prop.solid {
            true => lid_solid,
            false => Vec::new(),
        }),
    ]
}

pub fn chest(prop: &Prop) -> Vec<Piece> {
    let size = prop.size;
    // The lid is the upper part.
    let low = size.y * 0.56;
    let build = |fine: bool| {
        let mut body = Shape::new(fine, prop.seed);
        let mut lid = Shape::new(fine, prop.seed ^ 0x51);
        let half = size * 0.5;
        let thick = size.min_element() * 0.085;
        let wood = prop.wood(prop.color, 1.0);
        let iron = prop.iron(prop.accent);
        let count = prop.parts.clamp(1, 8) as usize;
        let edge = thick * 0.55;
        let (wide, long) = (size.z - edge * 2.0, size.x - edge * 2.0);
        for side in 0..4 {
            let around = Quat::from_rotation_y(side as f32 * FRAC_PI_2);
            let (across, far) = match side % 2 {
                0 => (long, half.z - edge),
                _ => (wide - thick * 2.0, half.x - edge),
            };
            let out = around * Vec3::NEG_Z;
            let walls = Boards {
                middle: UP * low * 0.5 + out * (far - thick * 0.5),
                size: Vec3::new(across, thick, low),
                turn: around * Quat::from_rotation_x(-FRAC_PI_2),
                count,
            };
            boards(&mut body, walls, prop.broken * 0.7, wood);
        }
        let floor = Boards {
            middle: UP * thick,
            size: Vec3::new(long - thick, thick, wide - thick),
            turn: Quat::IDENTITY,
            count: 3,
        };
        boards(&mut body, floor, 0.0, wood.lit(0.6));

        // The lid is a flat arch of staves. `out` is how far from its wood.
        let rise = size.y - low - edge;
        let arch = |turn: f32, out: f32| {
            let (sin, cos) = turn.sin_cos();
            Vec2::new(
                -(wide * 0.5 + out) * cos,
                (rise + out) * sin.max(0.0).powf(0.86),
            )
        };
        let staves = count + 2;
        for stave in 0..staves {
            let (from, to) = (
                PI * (stave as f32 + 0.02) / staves as f32,
                PI * (stave as f32 + 0.98) / staves as f32,
            );
            let light = [1.0, 1.14, 0.88][stave % 3];
            let tone = wood.lit(light * (1.0 + lid.dice.about(0.06)));
            let arc = wide * 0.5 * PI / staves as f32;
            let steps = lid.many(2, 1);
            lid.board(Vec3::new(long, thick, arc), steps, tone, |at| {
                let part = at.z / arc + 0.5;
                let place = arch(from + (to - from) * part, at.y - thick * 0.5);
                Vec3::new(at.x, low + place.y, place.x)
            });
        }
        // Both ends of the lid.
        for sign in [-1.0, 1.0] {
            let x = (half.x - edge - thick * 0.55) * sign;
            let steps = lid.many(12, 6);
            let turn = Vec3::new(wide * 0.97, thick, rise);
            lid.board(turn, steps, wood.lit(0.86), |at| {
                let part = (at.x / turn.x).clamp(-0.5, 0.5);
                let tall = arch(
                    PI * 0.5 + (part * 2.0).clamp(-1.0, 1.0).asin(),
                    -thick * 0.5,
                )
                .y;
                let up = (at.z / turn.z + 0.5) * tall;
                Vec3::new(x + at.y * sign, low + up, at.x * sign)
            });
        }
        if prop.metal {
            let band = size.x * 0.125;
            let strips = prop.bands.clamp(2, 6) as usize;
            for strip in 0..strips {
                let x = (half.x - band * 0.5) * (strip as f32 / (strips - 1) as f32 * 2.0 - 1.0);
                let thin = thick * 0.75;
                // Over the lid.
                let steps = lid.many(14, 7);
                lid.board(Vec3::new(PI, thin, band), steps, iron, |at| {
                    let turn = (at.x + PI * 0.5).clamp(0.0, PI);
                    let place = arch(turn, edge + at.y - thin * 0.5);
                    Vec3::new(x + at.z, low + place.y, place.x)
                });
                for nail in 0..5 {
                    let turn = PI * (nail as f32 + 0.5) / 5.0;
                    let place = arch(turn, edge);
                    let ahead = arch(turn + 0.01, edge) - place;
                    let out = Vec3::new(0.0, ahead.x, -ahead.y).normalize_or(UP);
                    let out = if out.y < 0.0 && nail != 0 && nail != 4 {
                        -out
                    } else {
                        out
                    };
                    let out = if out.dot(Vec3::new(0.0, place.y, place.x)) < 0.0 {
                        -out
                    } else {
                        out
                    };
                    let at = Vec3::new(x, low + place.y, place.x);
                    lid.nail(at, out, band * 0.21, Skin::Iron, prop.accent * 1.9);
                }
                // Down the front and the back.
                for sign in [-1.0, 1.0] {
                    let at = Vec3::new(x, low * 0.5, (half.z - thin * 0.4) * sign);
                    let turn = Quat::from_rotation_z(FRAC_PI_2);
                    body.plank(at, Vec3::new(low, band, thin), turn, iron);
                    for up in [0.24, 0.70] {
                        let at = Vec3::new(x, low * up, half.z * sign + thin * 0.1 * sign);
                        body.nail(
                            at,
                            Vec3::Z * sign,
                            band * 0.21,
                            Skin::Iron,
                            prop.accent * 1.9,
                        );
                    }
                }
            }
            for sign in [-1.0, 1.0] {
                let thin = thick * 0.75;
                // Corners from the side.
                for deep_sign in [-1.0, 1.0] {
                    let z = (half.z - band * 0.42) * deep_sign;
                    let at = Vec3::new((half.x - thin * 0.4) * sign, low * 0.5, z);
                    let up = Vec3::new(low, thin, band * 0.84);
                    body.plank(at, up, upright(), iron);
                    for up in [0.24, 0.70] {
                        let at = Vec3::new(half.x * sign + thin * 0.1 * sign, low * up, z);
                        body.nail(
                            at,
                            Vec3::X * sign,
                            band * 0.21,
                            Skin::Iron,
                            prop.accent * 1.9,
                        );
                    }
                }
            }
            // A rim on both, where they meet.
            let rim = size.y * 0.085;
            for (shape, y) in [(&mut body, low - rim * 0.52), (&mut lid, low + rim * 0.52)] {
                let tone = iron.lit(1.25);
                for sign in [-1.0, 1.0] {
                    let at = Vec3::new(0.0, y, half.z * sign);
                    let long = Vec3::new(size.x + thick * 0.6, rim, thick * 0.8);
                    shape.plank(at, long, Quat::IDENTITY, tone);
                    let at = Vec3::new(half.x * sign, y, 0.0);
                    let long = Vec3::new(size.z, rim * 0.98, thick * 0.8);
                    shape.plank(at, long, deep(), tone);
                }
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
    let lid_middle = Vec3::new(0.0, above * 0.45, -size.z * 0.5);
    let lid = Solid::Box(Vec3::new(size.x, above * 0.9, size.z * 0.92), lid_middle);
    lidded(prop, build, 1.95, vec![solid], vec![lid])
}

/// A golden plate with a keyhole, in the middle of the front.
fn lock(lid: &mut Shape, prop: &Prop, low: f32, thick: f32) {
    let gold = Tone::new(Skin::Gold, Vec3::new(0.85, 0.50, 0.07)).edge(0.3);
    let (wide, tall) = (prop.size.x * 0.15, prop.size.y * 0.25);
    let front = -prop.size.z * 0.5 - thick * 0.55;
    let at = Vec3::new(0.0, low - tall * 0.08, front);
    lid.board(Vec3::new(wide, tall, thick * 1.1), 1, gold, |local| {
        // Narrower at the bottom, like a shield.
        let narrow = 1.0 - 0.28 * (0.5 - local.y / tall).max(0.0);
        at + Vec3::new(local.x * narrow, local.y, local.z)
    });
    let dark = Vec3::splat(0.012);
    let hole = at + Vec3::new(0.0, tall * 0.08, -thick * 0.5);
    lid.nail(hole, Vec3::NEG_Z, wide * 0.17, Skin::Paint, dark);
    let slot = Tone::new(Skin::Paint, dark).edge(0.0);
    let below = hole - UP * tall * 0.16;
    lid.board(
        Vec3::new(wide * 0.13, tall * 0.26, thick * 0.12),
        1,
        slot,
        |local| below + local,
    );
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

/// Adds triangles that were made elsewhere.
pub fn append(shape: &mut Shape, mesh: Mesh, skin: Skin) {
    let to = &mut shape.meshes[skin as usize];
    let first = to.vertices.len() as u32;
    to.vertices.extend(mesh.vertices);
    to.indices.extend(mesh.indices.iter().map(|at| at + first));
}

pub fn barrel(prop: &Prop) -> Vec<Piece> {
    let size = prop.size;
    let radius = |up: f32| {
        let away = up * 2.0 - 1.0;
        1.0 - 0.21 * away * away
    };
    let build = |fine: bool| {
        let mut body = Shape::new(fine, prop.seed);
        let mut lid = Shape::new(fine, prop.seed ^ 0x51);
        let half = size * 0.5;
        let wood = prop.wood(prop.color, 1.0);
        let staves = prop.parts.clamp(6, 32) as usize;
        let staves = if fine { staves } else { staves.min(12) };
        let thick = half.x * 0.13;
        let hoop = thick * 0.45;
        // Where something is around the barrel, `out` meters from its wood.
        let around = |up: f32, turn: f32, out: f32| {
            let (sin, cos) = turn.sin_cos();
            let wide = Vec2::new(half.x, half.z) - Vec2::splat(hoop);
            let far = radius(up);
            Vec3::new(
                cos * (wide.x * far + out),
                up * size.y,
                sin * (wide.y * far + out),
            )
        };
        for stave in 0..staves {
            let middle = stave as f32 / staves as f32 * TAU;
            let wide = TAU / staves as f32 * 0.975;
            let light = [1.0, 0.86, 1.10, 0.95, 0.80][stave * 7 % 5] + body.dice.about(0.05);
            let broken = body.dice.roll() < prop.broken * 0.55;
            let left = if broken {
                body.dice.between(0.35, 0.8)
            } else {
                1.0
            };
            let slant = body.dice.about(if broken { 0.12 } else { 0.006 });
            let uneven = body.dice.about(thick * 0.10);
            let steps = body.many(7, 3);
            let across = half.x * wide;
            let tone = Tone {
                end: if broken { 0.8 } else { 0.2 },
                ..wood.lit(light)
            };
            body.board(Vec3::new(size.y, thick, across), steps, tone, |at| {
                let up = at.x / size.y + 0.5;
                let up = up * (left + slant * (at.z / across * 2.0) * up);
                around(
                    up.clamp(0.0, 1.0),
                    middle - at.z / across * wide,
                    uneven + at.y - thick * 0.5,
                )
            });
        }
        let bands = prop.bands.min(6) as usize;
        for band in 0..bands {
            let part = (band as f32 + 0.5) / bands as f32;
            // Closer to the ends than to the middle.
            let up = 0.5 + (part - 0.5) * 1.22;
            let tall = size.y * 0.088;
            let steps = body.many(32, 12);
            let iron = prop.iron(prop.accent);
            body.board(Vec3::new(TAU, hoop * 1.6, tall), steps, iron, |at| {
                let up = up + at.z / size.y;
                around(up, -at.x, hoop * 0.2 + at.y)
            });
            for nail in 0..body.many(8, 0) {
                let turn = nail as f32 / 8.0 * TAU + 0.2;
                let at = around(up, turn, hoop);
                let out = Vec3::new(turn.cos(), 0.0, turn.sin());
                body.nail(at, out, tall * 0.2, Skin::Iron, prop.accent * 2.2);
            }
        }
        for (shape, up, count) in [(&mut body, 0.055, 4), (&mut lid, 0.935, 5)] {
            let wide = half * radius(up) - Vec3::splat(thick * 1.15);
            for index in 0..count {
                let across = 2.0 / count as f32;
                let middle = -1.0 + across * (index as f32 + 0.5);
                let light = [1.12, 0.94, 1.03][index % 3];
                let steps = shape.many(1, 1);
                let long = Vec3::new(wide.x * 2.0, thick * 0.8, wide.z * across * 0.97);
                shape.board(long, steps, wood.lit(light), |at| {
                    let z = middle + at.z / wide.z;
                    let chord = (1.0 - z * z).max(0.0).sqrt();
                    Vec3::new(at.x * chord.max(0.12), up * size.y + at.y, z * wide.z)
                });
            }
        }
        if prop.filled {
            let wide = half * radius(0.8) - Vec3::splat(thick * 1.1);
            let water = [(0.0, 1.0), (0.001, 0.0)];
            let color = Vec3::new(0.03, 0.17, 0.24);
            body.lathe(
                &water,
                24,
                Skin::Glass,
                |_, _| color,
                |up, out| Vec3::new(out.x * wide.x, size.y * 0.82 + up, out.y * wide.z),
            );
        }
        let hinge = Vec3::new(0.0, size.y * 0.935, half.z * 0.72);
        (body, lid, hinge)
    };
    let mut points = Vec::new();
    for up in [0.0, 0.3, 0.7, 1.0] {
        for side in 0..12 {
            let turn = side as f32 / 12.0 * TAU;
            let far = radius(up) * 0.5;
            points.push(Vec3::new(
                turn.cos() * size.x * far,
                up * size.y,
                turn.sin() * size.z * far,
            ));
        }
    }
    lidded(prop, build, 2.0, vec![Solid::Hull(points)], Vec::new())
}

pub fn raft(prop: &Prop) -> Vec<Piece> {
    let size = prop.size;
    let build = |fine: bool| {
        let mut shape = Shape::new(fine, prop.seed);
        let logs = prop.parts.clamp(2, 16) as usize;
        let wide = size.z / logs as f32;
        let bars = prop.bands.clamp(1, 6) as usize;
        let bar_thick = size.y * 0.30;
        let round = (size.y - bar_thick * 0.8) * 0.5;
        for log in 0..logs {
            let z = -size.z * 0.5 + wide * (log as f32 + 0.5);
            let long = size.x * (1.0 - shape.dice.between(0.0, 0.07));
            let shift = shape.dice.about(size.x * 0.02);
            let thick = shape.dice.between(0.94, 1.0);
            let light = shape.dice.between(0.84, 1.14);
            let wood = prop.color * light;
            let rim = prop.color * 1.5;
            let bend = shape.dice.between(0.0, 9.0);
            let steps = shape.many(9, 3);
            let sides = shape.many(12, 6);
            let mut line = vec![
                (-long * 0.5, 0.0),
                (-long * 0.5, 0.88),
                (-long * 0.485, 1.0),
            ];
            for step in 1..steps {
                let part = step as f32 / steps as f32;
                line.push((
                    long * (part - 0.5),
                    1.0 + noise(Vec3::new(part * 6.0, bend, 0.0)) * 0.05,
                ));
            }
            line.extend([(long * 0.485, 1.0), (long * 0.5, 0.88), (long * 0.5, 0.0)]);
            let rows = line.len() - 1;
            shape.lathe(
                &line,
                sides,
                Skin::Wood,
                |row, side| match row {
                    0 => rim,
                    row if row == rows - 1 => rim,
                    row if row == 1 || row == rows - 2 => wood * 1.3,
                    _ => wood * [1.0, 0.93, 1.05][side % 3],
                },
                |along, out| {
                    let up = round + out.y * round * thick;
                    Vec3::new(along + shift, up, z + out.x * wide * 0.51 * thick)
                },
            );
        }
        for bar in 0..bars {
            let part = match bars {
                1 => 0.5,
                _ => bar as f32 / (bars - 1) as f32,
            };
            let x = size.x * 0.36 * (part * 2.0 - 1.0);
            let at = Vec3::new(x, size.y - bar_thick * 0.5, 0.0);
            let long = Vec3::new(size.z * 1.0, bar_thick, size.x * 0.085);
            shape.plank(at, long, deep(), prop.wood(prop.accent, 1.0));
            // Rope crosses the bar over every gap between two logs.
            let thin = size.y * 0.075;
            for gap in 0..logs - 1 {
                let z = -size.z * 0.5 + wide * (gap + 1) as f32;
                for way in [-1.0, 1.0] {
                    let count = shape.many(18, 6);
                    let reach = size.x * 0.066;
                    rope(&mut shape, count, thin, ROPE, |part| {
                        let turn = part * PI;
                        Vec3::new(
                            x - turn.cos() * reach,
                            size.y - bar_thick * 0.9
                                + turn.sin().max(0.0).powf(0.6) * bar_thick * 0.93,
                            z - turn.cos() * wide * 0.22 * way,
                        )
                    });
                }
            }
        }
        shape.done(None)
    };
    vec![
        Piece::still("Body", build(true), build(false)).solid(vec![Solid::Box(
            size.with_y(size.y * 0.9),
            UP * size.y * 0.45,
        )]),
    ]
}

pub fn jetty(prop: &Prop) -> Vec<Piece> {
    let size = prop.size;
    let build = |fine: bool| {
        let mut shape = Shape::new(fine, prop.seed);
        let half = size * 0.5;
        let deck = 0.10f32.min(size.y * 0.25);
        let beam = deck * 1.5;
        let count = prop.parts.clamp(2, 60) as usize;
        let wide = size.x / count as f32;
        let wood = prop.wood(prop.color, 1.0);
        for index in 0..count {
            let x = -half.x + wide * (index as f32 + 0.5);
            let long = size.z * (1.0 - shape.dice.between(0.0, 0.13));
            let sunk = shape.dice.between(0.0, 0.12) * deck;
            let at = Vec3::new(
                x,
                size.y - deck * 0.5 - sunk,
                shape.dice.about(size.z * 0.03),
            );
            let turn = deep() * Quat::from_rotation_y(shape.dice.about(0.03));
            let light = [1.0, 0.70, 1.18, 0.86, 1.06][index * 3 % 5];
            let one = Vec3::new(long, deck, wide * 0.88);
            board(
                &mut shape,
                at,
                one,
                turn,
                prop.broken * 0.5,
                wood.lit(light),
            );
            for sign in [-1.0, 1.0] {
                if shape.fine && prop.metal {
                    let nail = at + Vec3::new(0.0, deck * 0.48, half.z * 0.70 * sign);
                    shape.nail(nail, UP, 0.017, Skin::Iron, Vec3::splat(0.06));
                }
            }
        }
        let posts = prop.bands.clamp(2, 20) as usize;
        let post = 0.135f32.min(size.z * 0.12);
        for sign in [-1.0, 1.0] {
            let z = half.z * 0.72 * sign;
            let at = Vec3::new(0.0, size.y - deck - beam * 0.5, z);
            let long = Vec3::new(size.x * 0.985, beam, beam * 0.9);
            shape.plank(at, long, Quat::IDENTITY, prop.wood(prop.accent, 1.0));
        }
        for pair in 0..posts {
            let x = (half.x - post * 1.7) * (pair as f32 / (posts - 1) as f32 * 2.0 - 1.0);
            for sign in [-1.0, 1.0] {
                let z = half.z * 0.72 * sign;
                let lean = Vec2::new(shape.dice.about(0.04), 0.05 * sign);
                let top = size.y - deck - beam * 0.9;
                let steps = shape.many(7, 3);
                let start = shape.dice.between(0.0, 50.0);
                let line: Vec<(Vec3, f32)> = (0..=steps)
                    .map(|step| {
                        let part = step as f32 / steps as f32;
                        let down = (1.0 - part) * top;
                        let at = Vec3::new(x + lean.x * down, part * top, z + lean.y * down);
                        let bump = noise(Vec3::new(start, part * 4.0, 0.0)) * 0.10;
                        (at, post * (1.08 - 0.14 * part) * (1.0 + bump))
                    })
                    .collect();
                let sides = shape.many(12, 6);
                let (dry, wet) = (prop.accent, prop.accent * Vec3::new(0.40, 0.52, 0.42));
                shape.tube(&line, sides, Skin::Wood, |row| {
                    let part = row as f32 / steps as f32;
                    // Below the water it is dark and green.
                    wet.lerp(dry, ((part - 0.25) * 2.4).clamp(0.0, 1.0))
                });
                let turns = shape.many(3, 2);
                for turn in 0..turns {
                    let up = top - beam * 0.35 - turn as f32 * 0.052;
                    let down = top - up;
                    let middle = Vec3::new(x + lean.x * down, up, z + lean.y * down);
                    let count = shape.many(16, 6);
                    rope(&mut shape, count, 0.027, ROPE, |part| {
                        let turn = part * TAU;
                        middle + Vec3::new(turn.cos(), 0.0, turn.sin()) * post * 1.05
                    });
                }
            }
            // A bar between the two posts.
            let at = Vec3::new(x, size.y - deck - beam * 1.3, 0.0);
            let long = Vec3::new(size.z * 0.86, beam, beam * 0.8);
            shape.plank(at, long, deep(), prop.wood(prop.accent, 0.9));
        }
        shape.done(None)
    };
    let deck = Vec3::new(size.x, 0.22f32.min(size.y), size.z);
    vec![Piece::still("Body", build(true), build(false))
        .solid(vec![Solid::Box(deck, UP * (size.y - deck.y * 0.5))])]
}

/// A bare old tree with roots, branches and a hole.
pub fn trunk(prop: &Prop) -> Vec<Piece> {
    let size = prop.size;
    let build = |fine: bool| {
        let mut shape = Shape::new(fine, prop.seed);
        let thick = size.x.min(size.z) * 0.105;
        let lean = Vec2::new(shape.dice.about(0.1), shape.dice.about(0.1)) * size.y;
        let start = shape.dice.between(0.0, 90.0);
        let trunk_top = 0.52 + shape.dice.about(0.03);
        let spine = |part: f32| {
            let sway = Vec3::new(
                noise(Vec3::new(part * 2.2, start, 0.0)),
                0.0,
                noise(Vec3::new(part * 2.2, start, 7.0)),
            );
            Vec3::new(lean.x * part, part * size.y * trunk_top, lean.y * part)
                + sway * thick * 0.75 * part
        };
        let bark = prop.color;
        let moss = prop.accent;
        // The trunk swells to its foot and has ridges that turn around it.
        let rows = shape.many(22, 7);
        let sides = shape.many(26, 9);
        let line: Vec<(f32, f32)> = (0..=rows)
            .map(|row| {
                let part = row as f32 / rows as f32;
                let foot = 1.0 + 0.95 * (1.0 - part).powi(5);
                (part, thick * foot * (1.0 - 0.32 * part))
            })
            .collect();
        let hole = (shape.dice.between(-2.4, -0.8), 0.52);
        shape.lathe(
            &line,
            sides,
            Skin::Wood,
            |row, side| {
                let (part, turn) = (row as f32 / rows as f32, side as f32 / sides as f32 * TAU);
                let ridge = (turn * 7.0 + part * 5.0 + start).sin();
                let place = Vec3::new(turn.cos() * 1.3, part * 4.0, turn.sin() * 1.3 + start);
                let green = (noise(place) * 1.6 - 0.35 - part * 0.6).clamp(0.0, 1.0) * prop.moss;
                (bark * (1.0 + 0.22 * ridge)).lerp(moss, green)
            },
            |part, out| {
                let turn = out.y.atan2(out.x);
                let ridge = (turn * 7.0 + part * 5.0 + start).sin() * 0.075;
                let roots = (turn * 5.0 + start).sin().max(0.0) * (1.0 - part).powi(6) * 0.8;
                let lumps = noise(Vec3::new(
                    turn.cos() * 1.5,
                    part * 5.0,
                    turn.sin() * 1.5 + start,
                )) * 0.10;
                let away = Vec2::new((turn - hole.0) * 1.0, (part - hole.1) * 7.0);
                let rim = away.length();
                let dent = 0.16 * (-(rim - 1.0).powi(2) * 9.0).exp() * (rim < 1.8) as u8 as f32;
                spine(part) + Vec3::new(out.x, 0.0, out.y) * (1.0 + ridge + roots + lumps + dent)
            },
        );
        // The hole is a dark spot inside of its rim.
        let out = Vec3::new(hole.0.cos(), 0.0, hole.0.sin());
        let far = thick * (1.0 - 0.32 * hole.1) * 1.06;
        let at = spine(hole.1) + out * far * 0.90;
        let detail = shape.many(6, 4);
        let dark = bark * 0.10;
        shape.ball(
            at,
            Vec3::new(thick * 0.42, thick * 0.70, thick * 0.42).lerp(Vec3::splat(thick * 0.4), 0.2),
            detail,
            Skin::Soft,
            dark,
        );
        for root in 0..7 {
            let turn = root as f32 / 7.0 * TAU + shape.dice.about(0.3);
            let long = thick * shape.dice.between(2.2, 3.7);
            let way = Vec3::new(turn.cos(), 0.0, turn.sin());
            let aside = way.cross(UP) * shape.dice.about(0.5);
            let steps = shape.many(7, 3);
            let line: Vec<(Vec3, f32)> = (0..=steps)
                .map(|step| {
                    let part = step as f32 / steps as f32;
                    let out = way + aside * part * part;
                    let up = thick * (0.85 * (1.0 - part).powi(3) + 0.10 - 0.18 * part * part);
                    let bump = 1.0 + 0.16 * (part * 9.0 + root as f32).sin();
                    (
                        out * (thick * 0.7 + long * part) + UP * up,
                        thick * (0.44 - 0.38 * part) * bump,
                    )
                })
                .collect();
            let sides = shape.many(9, 5);
            let green = shape.dice.between(0.0, 0.5) * prop.moss;
            shape.tube(&line, sides, Skin::Wood, |_| {
                (bark * 0.92).lerp(moss, green)
            });
        }
        // Branches, and smaller ones on them.
        let main = prop.parts.clamp(1, 12) as usize;
        let top = spine(1.0);
        for index in 0..main {
            let turn = index as f32 * 2.4 + shape.dice.about(0.3) + start;
            let low = index as f32 / main as f32;
            let from = match index {
                0 => top - UP * thick * 0.4,
                _ => spine(0.96 - 0.38 * low),
            };
            let out = if index == 0 {
                0.25
            } else {
                shape.dice.between(0.7, 1.05)
            };
            let rise = size.y * (1.0 - trunk_top) * (1.0 - 0.45 * low);
            let away = size.x.min(size.z) * 0.44 * out;
            let end = Vec3::new(turn.cos() * away, from.y + rise, turn.sin() * away);
            branch(&mut shape, prop, from, end, thick * (0.60 - 0.18 * low), 0);
        }
        shape.fill(size);
        shape.done(Some(0.0))
    };
    let thick = size.x.min(size.z) * 0.13;
    let hull = [0.0, 0.62].into_iter().flat_map(|up| {
        (0..8).map(move |side| {
            let turn = side as f32 / 8.0 * TAU;
            Vec3::new(turn.cos() * thick, up * size.y, turn.sin() * thick)
        })
    });
    vec![Piece::still("Body", build(true), build(false)).solid(vec![Solid::Hull(hull.collect())])]
}

fn branch(shape: &mut Shape, prop: &Prop, from: Vec3, to: Vec3, thick: f32, level: usize) {
    let steps = shape.many([9, 6, 4][level], [4, 2, 2][level]);
    let long = from.distance(to);
    let start = shape.dice.between(0.0, 60.0);
    // First outward and then up, with bends.
    let elbow = Vec3::new(
        to.x * 0.72 + from.x * 0.28,
        from.y * 0.72 + to.y * 0.28,
        to.z * 0.72 + from.z * 0.28,
    );
    let at = |part: f32| {
        let smooth = from.lerp(elbow, part).lerp(elbow.lerp(to, part), part);
        let bend = Vec3::new(
            noise(Vec3::new(part * 3.5, start, 1.0)),
            noise(Vec3::new(part * 3.5, start, 5.0)),
            noise(Vec3::new(part * 3.5, start, 9.0)),
        );
        smooth + bend * long * 0.10 * (part * PI).sin()
    };
    let line: Vec<(Vec3, f32)> = (0..=steps)
        .map(|step| {
            let part = step as f32 / steps as f32;
            (at(part), thick * (1.0 - 0.80 * part - 0.17 * part.powi(6)))
        })
        .collect();
    let sides = shape.many([11, 8, 5][level], [6, 4, 3][level]);
    let light = shape.dice.between(0.9, 1.12);
    shape.tube(&line, sides, Skin::Wood, |row| {
        prop.color * light * (0.94 + 0.12 * (row % 2) as f32)
    });
    if level == 2 {
        return;
    }
    let twigs = if level == 0 { 4 } else { 2 };
    for twig in 0..twigs {
        let part = 0.42 + 0.5 * twig as f32 / twigs as f32;
        let from = at(part);
        let ahead = (at(part + 0.05) - from).normalize_or(UP);
        let aside = ahead.any_orthonormal_vector();
        let turn = twig as f32 * 2.6 + start;
        let out = aside * turn.cos() + ahead.cross(aside) * turn.sin();
        let way = (ahead * 0.75 + out * 0.8 + UP * 0.45).normalize();
        let long = long * shape.dice.between(0.32, 0.5) * (1.15 - part * 0.4);
        branch(
            shape,
            prop,
            from,
            from + way * long,
            thick * (1.0 - 0.80 * part) * 0.72,
            level + 1,
        );
    }
}
