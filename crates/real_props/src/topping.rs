//! What lies on top of a block: grass, snow, slabs and more. It follows every
//! size, and hangs over the sides that are not joined to another block.

use std::f32::consts::{FRAC_PI_2, TAU};

use real_engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::covering;
use crate::grown::rough;
use crate::shape::{noise, Face, Shape, Skin, Tone};
use crate::{Prop, MOSS};

const UP: Vec3 = Vec3::Y;

/// What a block has on top.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Topping {
    /// The stone of the block itself.
    Bare,
    #[default]
    Grass,
    Snow,
    Sand,
    Earth,
    Moss,
    /// Slabs of stone with green between them.
    Slabs,
    Planks,
    /// With icicles.
    Ice,
    /// Glows under its dark crust.
    Lava,
    /// Fallen ones, in the colors of autumn.
    Leaves,
}

/// What grows or lies on a topping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Litter {
    /// What fits the topping: blades on grass, stones on sand.
    #[default]
    Usual,
    Grass,
    /// Between blades of grass.
    Flowers,
    Pebbles,
    Leaves,
    Mushrooms,
    /// They hang from its edges.
    Icicles,
    Crystals,
}

impl Litter {
    pub const ALL: [Self; 8] = [
        Self::Usual,
        Self::Grass,
        Self::Flowers,
        Self::Pebbles,
        Self::Leaves,
        Self::Mushrooms,
        Self::Icicles,
        Self::Crystals,
    ];
}

/// How something soft lies there.
struct Way {
    skin: Skin,
    /// How wide one drop at the edge is, and how far it hangs down at most, in
    /// meters.
    drop: f32,
    long: f32,
    /// How uneven it is on top, as a part of its thickness, and how wide its hills
    /// are.
    bump: f32,
    hill: f32,
    /// How pointed its drops are: 0.5 is round and 2 a thorn.
    point: f32,
}

impl Topping {
    pub const ALL: [Self; 11] = [
        Self::Bare,
        Self::Grass,
        Self::Snow,
        Self::Sand,
        Self::Earth,
        Self::Moss,
        Self::Slabs,
        Self::Planks,
        Self::Ice,
        Self::Lava,
        Self::Leaves,
    ];

    /// Its usual color.
    pub fn color(self) -> Vec3 {
        Vec3::from(match self {
            Self::Bare => [0.46, 0.47, 0.52],
            Self::Grass => [0.17, 0.46, 0.025],
            Self::Snow => [0.86, 0.93, 1.0],
            Self::Sand => [0.80, 0.55, 0.24],
            Self::Earth => [0.235, 0.115, 0.045],
            Self::Moss => [0.17, 0.33, 0.03],
            Self::Slabs => [0.50, 0.47, 0.42],
            Self::Planks => [0.50, 0.24, 0.07],
            Self::Ice => [0.42, 0.78, 0.95],
            Self::Lava => [1.0, 0.27, 0.03],
            Self::Leaves => [0.230, 0.085, 0.025],
        })
    }

    /// What soft toppings are made of.
    pub(crate) fn skin(self) -> Option<Skin> {
        self.way().map(|way| way.skin)
    }

    fn way(self) -> Option<Way> {
        let way = |skin, [drop, long, bump, hill, point]: [f32; 5]| Way {
            skin,
            drop,
            long,
            bump,
            hill,
            point,
        };
        Some(match self {
            Self::Bare | Self::Slabs | Self::Planks => return None,
            Self::Grass => way(Skin::Soft, [0.30, 0.86, 0.20, 0.55, 0.62]),
            Self::Snow => way(Skin::Soft, [0.50, 0.70, 0.42, 0.8, 0.5]),
            Self::Sand => way(Skin::Soft, [0.62, 0.26, 0.20, 0.8, 0.9]),
            Self::Earth => way(Skin::Soft, [0.36, 0.46, 0.24, 0.32, 0.6]),
            Self::Moss => way(Skin::Soft, [0.22, 0.74, 0.34, 0.26, 0.5]),
            Self::Ice => way(Skin::Ice, [0.17, 0.80, 0.08, 0.9, 1.7]),
            Self::Lava => way(Skin::Glow, [0.40, 0.85, 0.12, 0.5, 0.8]),
            Self::Leaves => way(Skin::Soft, [0.22, 0.30, 0.55, 0.30, 0.8]),
        })
    }
}

/// How far the block below stands back on a side that is not joined.
pub fn set_back(prop: &Prop) -> f32 {
    let least = prop.size.x.min(prop.size.z);
    match prop.top {
        Topping::Bare => 0.0,
        _ => (thick(prop) * 0.42).min(least * 0.08).min(0.12),
    }
}

/// How thick the topping is on this block.
pub fn thick(prop: &Prop) -> f32 {
    match prop.top {
        Topping::Bare => (prop.size.y * 0.2).min(0.1),
        _ => prop.thick.clamp(0.02, 2.0).min(prop.size.y * 0.7),
    }
}

/// Whether the sides to the left, right, front and back are joined.
pub fn joined(prop: &Prop) -> [bool; 4] {
    [
        prop.join_left,
        prop.join_right,
        prop.join_front,
        prop.join_back,
    ]
}

/// A place around the edge.
#[derive(Clone, Copy)]
struct Edge {
    at: Vec2,
    out: Vec2,
    /// How far down it hangs there, from 0 to 1.
    down: f32,
}

pub fn cover(shape: &mut Shape, prop: &Prop) {
    match prop.top.way() {
        Some(way) => return soft(shape, prop, way),
        None => {
            let (skin, color, build): (_, _, fn(&mut Shape, &Prop)) = match prop.top {
                Topping::Planks => (Skin::Boards, prop.top_color, planks),
                Topping::Bare => (Skin::Paving, prop.color, slabs),
                _ => (Skin::Paving, prop.top_color, slabs),
            };
            if shape.fine {
                drawn_floor(shape, prop, skin, color);
                if prop.top != Topping::Bare {
                    sprouts(shape, prop);
                }
            } else {
                built_floor(shape, prop, skin, build);
            }
        }
    }
    let half = Vec2::new(prop.size.x, prop.size.z) * 0.5;
    scatter(shape, prop, half * 0.9, |_| Some(prop.size.y));
    if prop.litter == Litter::Icicles {
        let steps = ((half.x + half.y) * 24.0) as usize;
        let edge = half - Vec2::splat(set_back(prop));
        let ends = (0..steps.max(4)).map(|step| {
            crate::stone::around(edge, step as f32 / steps.max(4) as f32)
                + UP * (prop.size.y - thick(prop))
        });
        let ends: Vec<Vec3> = ends.collect();
        icicles(shape, prop, &ends);
    }
}

/// From 0 at a joined side to 1 where nobody sees that something ends there.
fn away_from_joints(prop: &Prop, at: Vec3) -> f32 {
    let half = prop.size * 0.5;
    let far = [at.x + half.x, half.x - at.x, at.z + half.z, half.z - at.z];
    let near = joined(prop)
        .into_iter()
        .zip(far)
        .filter(|(joined, _)| *joined)
        .fold(f32::MAX, |near, (_, far)| near.min(far));
    let part = (near / 0.45).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

fn soft(shape: &mut Shape, prop: &Prop, way: Way) {
    let size = prop.size;
    let thick = thick(prop);
    let half = Vec2::new(size.x, size.z) * 0.5;
    let sides = joined(prop);
    let round = (thick * 0.62).min(half.min_element() * 0.3);
    let start = shape.dice.between(0.0, 40.0);

    // The flat part, whose edges stand back where the topping bends down.
    let back = sides.map(|joined| if joined { 0.0 } else { round });
    let low = Vec2::new(back[0] - half.x, back[2] - half.y);
    let high = Vec2::new(half.x - back[1], half.y - back[3]);
    let area = (high - low).element_product();
    let step = shape_step(shape.fine, area);
    let count = ((high - low) / step).ceil().max(Vec2::ONE);
    let [wide, deep] = [count.x as usize, count.y as usize];
    let place = |x: usize, z: usize| {
        low + (high - low) * Vec2::new(x as f32 / wide as f32, z as f32 / deep as f32)
    };
    let fine = shape.fine;
    let level = |at: Vec2| {
        let hills = match fine {
            true => noise(Vec3::new(at.x, start, at.y) / way.hill),
            false => 0.6 * noise(Vec3::new(at.x, start, at.y) / way.hill),
        };
        let steady = away_from_joints(prop, Vec3::new(at.x, 0.0, at.y));
        size.y - thick * way.bump * (0.5 - 0.5 * hills * steady)
    };

    // All around: left, front, right and back, each from corner to corner.
    let mut edges: Vec<Vec<Edge>> = Vec::new();
    let runs: [(usize, usize, usize, usize); 4] = [
        // Its own side, the side it starts at, the one it ends at, its steps.
        (0, 3, 2, deep),
        (2, 0, 1, wide),
        (1, 2, 3, deep),
        (3, 1, 0, wide),
    ];
    for (side, first, last, steps) in runs {
        if sides[side] {
            continue;
        }
        let node = |step: usize| match side {
            0 => place(0, deep - step),
            2 => place(step, 0),
            1 => place(wide, step),
            _ => place(wide - step, deep),
        };
        let out = [-Vec2::X, Vec2::X, -Vec2::Y, Vec2::Y][side];
        let long = node(0).distance(node(steps));
        let drops = ((long / way.drop).round() as usize).max(1);
        let uneven = prop.uneven.clamp(0.0, 1.0);
        let lengths: Vec<f32> = (0..drops)
            .map(|_| {
                let own = shape.dice.between(0.02, 1.0).powf(way.point.max(0.7));
                0.6 + (own - 0.6) * uneven
            })
            .collect();
        // Some are wide and some narrow. Where each of them ends:
        let mut ends = vec![0.0];
        for _ in 0..drops {
            let wide = 1.0 + shape.dice.about(0.62) * uneven;
            ends.push(ends[ends.len() - 1] + wide);
        }
        let all = ends[drops];
        let mut run: Vec<Edge> = (0..=steps)
            .map(|step| {
                let part = step as f32 / steps as f32;
                let drop = part * all;
                let own = ends.partition_point(|end| *end <= drop).clamp(1, drops) - 1;
                let across = (drop - ends[own]) / (ends[own + 1] - ends[own]);
                let across = (across * 2.0 - 1.0).abs().min(1.0);
                let tip = (1.0 - across * across).max(0.0).powf(way.point);
                // At a joint both blocks hang down as little.
                let mut near = 1.0f32;
                if sides[first] {
                    near = near.min(part * long / way.drop);
                }
                if sides[last] {
                    near = near.min((1.0 - part) * long / way.drop);
                }
                Edge {
                    at: node(step),
                    out,
                    down: lengths[own] * tip * near.clamp(0.0, 1.0),
                }
            })
            .collect();
        // Around the corner to the next side.
        if !sides[last] {
            let next = Vec2::new(-out.y, out.x);
            let bend = if fine { 6 } else { 2 };
            for part in 1..bend {
                let turn = part as f32 / bend as f32 * FRAC_PI_2;
                run.push(Edge {
                    at: node(steps),
                    out: out * turn.cos() + next * turn.sin(),
                    down: 0.0,
                });
            }
            run.push(Edge {
                at: node(steps),
                out: next,
                down: 0.0,
            });
        }
        edges.push(run);
    }

    let hang = prop.hang.clamp(0.0, 1.0) * way.long.min(size.y * 0.62);
    let least = thick * 0.95;
    // From the flat part around the edge, down and back in to the block.
    let bends = if fine { 5 } else { 1 };
    let straight = if fine { 5 } else { 1 };
    let rows = bends + straight + 1;
    let inward = set_back(prop) + 0.01;
    let point = |edge: &Edge, row: usize| {
        let top = level(edge.at);
        let flat = |out: f32, up: f32| {
            let at = edge.at + edge.out * out;
            Vec3::new(at.x, up, at.y)
        };
        if row == 0 {
            return flat(0.0, top);
        }
        let end = size.y - least - hang * edge.down;
        if row <= bends {
            let turn = row as f32 / bends as f32 * FRAC_PI_2;
            let (out, down) = match fine {
                true => (turn.sin(), 1.0 - turn.cos()),
                false => (1.0, 0.35),
            };
            return flat(round * out, top - round * down);
        }
        let from = top - round * if fine { 1.0 } else { 0.35 };
        if row <= bends + straight {
            let part = (row - bends) as f32 / straight as f32;
            // Drops are thin at their tips.
            let thin = (part * part * edge.down * 0.55 + part.powi(4) * 0.2) * inward;
            return flat(round - thin, from + (end - from) * part);
        }
        flat(round - inward, end + inward * 0.3)
    };

    let paint = painter(prop, start, thick + hang);
    let colored = |at: Vec3| {
        let uv = Vec2::new(at.x + at.y * 0.7, at.z + at.y * 0.7);
        (at, uv, paint(at))
    };
    // Faces of the simple version have one color each.
    let face = |corners: [Vec3; 4]| {
        let corners = match fine {
            true => corners.map(colored),
            false => {
                let color = paint(corners.iter().sum::<Vec3>() * 0.25);
                corners.map(|at| (at, colored(at).1, color))
            }
        };
        Face { corners }
    };
    let mut faces = Vec::new();
    let top = |x: usize, z: usize| {
        let at = place(x, z);
        Vec3::new(at.x, level(at), at.y)
    };
    for x in 0..wide {
        for z in 0..deep {
            faces.push(face([
                top(x, z),
                top(x, z + 1),
                top(x + 1, z + 1),
                top(x + 1, z),
            ]));
        }
    }
    for pair in edges.iter().flat_map(|run| run.windows(2)) {
        for row in 0..rows {
            faces.push(face([
                point(&pair[0], row),
                point(&pair[1], row),
                point(&pair[1], row + 1),
                point(&pair[0], row + 1),
            ]));
        }
    }
    shape.faces(way.skin, &faces);

    // Flat where another block goes on, in case none does.
    let mut walls = Vec::new();
    let floor = size.y - thick * 0.95;
    for (side, first, last, steps) in runs {
        if !sides[side] {
            continue;
        }
        let node = |step: usize| match side {
            0 => top(0, deep - step),
            2 => top(step, 0),
            1 => top(wide, step),
            _ => top(wide - step, deep),
        };
        for step in 0..steps {
            let (a, b) = (node(step), node(step + 1));
            walls.push(face([a, b, b.with_y(floor), a.with_y(floor)]));
        }
        // The ends of the sides beside it that hang over.
        for (end, neighbor) in [(0, first), (steps, last)] {
            if sides[neighbor] {
                continue;
            }
            let at = node(end);
            let edge = Edge {
                at: Vec2::new(at.x, at.z),
                out: [-Vec2::X, Vec2::X, -Vec2::Y, Vec2::Y][neighbor],
                down: 0.0,
            };
            let middle = at.with_y(floor);
            for row in 0..rows {
                let (a, b) = (point(&edge, row), point(&edge, row + 1));
                walls.push(face(match end {
                    0 => [middle, b, a, a],
                    _ => [middle, a, b, b],
                }));
            }
        }
    }
    shape.faces(way.skin, &walls);

    grow(shape, prop, &edges, |edge, row| point(edge, row), level);
}

/// How large the faces on top are. Large blocks have larger ones.
fn shape_step(fine: bool, area: f32) -> f32 {
    match fine {
        true => (area / 2600.0).sqrt().max(0.08),
        false => (area / 220.0).sqrt().max(0.30),
    }
}

fn painter(prop: &Prop, start: f32, reach: f32) -> impl Fn(Vec3) -> Vec3 {
    let prop = *prop;
    let color = prop.top_color;
    let shift = Vec3::splat(start);
    move |at: Vec3| {
        let steady = away_from_joints(&prop, at);
        let broad = noise(at * 0.9 + shift) * steady;
        let light = 1.0 + 0.24 * rough(at * 1.5 + shift) * steady;
        let low = ((prop.size.y - 0.03 - at.y) / reach.max(0.05)).clamp(0.0, 1.0);
        let shade = 1.05 - 0.42 * low;
        match prop.top {
            Topping::Grass => {
                let yellow = Vec3::ONE.lerp(Vec3::new(1.35, 1.08, 0.9), broad.max(0.0));
                color * light * shade * yellow
            }
            Topping::Snow => {
                let blue = Vec3::new(0.70, 0.85, 1.02);
                color * Vec3::ONE.lerp(blue, low * 0.8 + 0.12 * (0.5 - broad))
            }
            Topping::Sand => {
                // Ripples of the wind.
                let bend = rough(at * 0.8 + shift) * 5.0;
                let wave = ((at.x * 0.45 + at.z) * 21.0 + bend).sin() * steady;
                color * (1.0 + 0.09 * wave * (1.0 - low)) * (light * 0.4 + 0.6) * shade
            }
            Topping::Earth => color * (1.0 + (light - 1.0) * 1.7) * shade,
            Topping::Moss => {
                let cushions = 1.0 + 0.34 * noise(at * 3.8 + shift) * steady;
                color * cushions * shade * Vec3::new(1.0 + 0.25 * broad, 1.0, 1.0)
            }
            Topping::Leaves => {
                let red = Vec3::new(1.25, 0.72, 0.7);
                color * (1.0 + (light - 1.0) * 1.8) * shade * Vec3::ONE.lerp(red, broad.max(0.0))
            }
            Topping::Lava => {
                // Brightest where it is thick and runs down.
                color
                    * Vec3::ONE.lerp(
                        Vec3::new(1.0, 1.9, 1.6),
                        (broad * 0.6 + low).clamp(0.0, 1.0),
                    )
            }
            _ => color * 1.5 * (0.88 + 0.12 * light) * Vec3::ONE.lerp(Vec3::splat(1.25), low),
        }
    }
}

/// One thing that lies or grows somewhere.
#[derive(Clone, Copy)]
enum Item {
    Tuft { tall: f32, color: Vec3 },
    Flower,
    Stone { wide: f32, color: Vec3 },
    Leaf,
    Mushroom,
    Crystal { color: Vec3 },
}

/// The colors of leaves in autumn.
const AUTUMN: [Vec3; 4] = [
    Vec3::new(0.62, 0.075, 0.018),
    Vec3::new(0.80, 0.26, 0.022),
    Vec3::new(0.84, 0.48, 0.035),
    Vec3::new(0.34, 0.12, 0.030),
];

impl Item {
    fn put(self, shape: &mut Shape, at: Vec3, tall: f32) {
        let light = shape.dice.between(0.85, 1.25);
        match self {
            Self::Tuft { tall: more, color } => shape.tuft(at, tall * more * light, color),
            Self::Stone { wide, color } => {
                let wide = wide * shape.dice.between(0.6, 1.2);
                let size = Vec3::new(wide, wide * 0.7, wide * 0.8);
                let cuts = shape.block_cuts(size, 0.3, 5);
                let turn = Quat::from_rotation_y(shape.dice.about(3.0));
                let detail = shape.many(3, 1);
                let paint = |_: Vec3, _: Vec3, near: f32| color * (1.0 + near * 0.4);
                shape.stone(
                    size,
                    &cuts,
                    wide * 0.1,
                    detail,
                    Skin::Stone,
                    paint,
                    |place| at + turn * place,
                );
            }
            Self::Flower => {
                let stem = Vec3::new(0.10, 0.30, 0.03);
                let top = at + UP * tall * 1.25 * light;
                shape.tube(&[(at, 0.008), (top, 0.006)], 4, Skin::Soft, |_| stem);
                let colors = [
                    Vec3::new(0.90, 0.86, 0.80),
                    Vec3::new(0.88, 0.60, 0.05),
                    Vec3::new(0.46, 0.16, 0.72),
                    Vec3::new(0.86, 0.16, 0.26),
                ];
                let color = colors[(shape.dice.roll() * 3.99) as usize];
                let out = Vec3::new(shape.dice.about(0.5), 1.0, shape.dice.about(0.5));
                shape.blossom(top, out, tall * 0.42 * light, color);
            }
            Self::Leaf => {
                let color = AUTUMN[(shape.dice.roll() * 3.99) as usize] * light;
                let long = (tall * 0.75).min(0.105) * shape.dice.between(0.75, 1.3);
                let turn = Quat::from_rotation_y(shape.dice.about(3.1))
                    * Quat::from_rotation_x(shape.dice.about(0.35));
                let up = 0.012 + shape.dice.roll() * 0.012;
                // Folded along its middle, with a point at each end.
                let place = |x: f32, y: f32, z: f32| at + UP * up + turn * Vec3::new(x, y, z);
                let (stem, tip) = (place(0.0, 0.0, -long), place(0.0, 0.004, long));
                let wide = long * 0.52;
                let (left, right) = (place(-wide, 0.016, -0.01), place(wide, 0.016, -0.01));
                shape.triangle(Skin::Soft, [stem, left, tip], color);
                shape.triangle(Skin::Soft, [stem, tip, right], color * 0.8);
            }
            Self::Mushroom => {
                let tall = tall * 0.75 * light;
                let lean = Vec3::new(shape.dice.about(0.2), 1.0, shape.dice.about(0.2));
                let top = at + lean * tall;
                let pale = Vec3::new(0.78, 0.68, 0.52);
                let sides = shape.many(9, 5);
                shape.tube(
                    &[(at, tall * 0.18), (top, tall * 0.13)],
                    sides,
                    Skin::Soft,
                    |_| pale,
                );
                let cap = [
                    (0.0, 0.0),
                    (-0.04, 0.50),
                    (0.04, 0.60),
                    (0.26, 0.48),
                    (0.42, 0.22),
                    (0.46, 0.0),
                ];
                let cap = cap.map(|(up, out)| (up * tall, out * tall));
                let color = Vec3::new(0.66, 0.24, 0.05) * light;
                let sides = shape.many(14, 6);
                let turn = Quat::from_rotation_arc(UP, lean.normalize());
                shape.turned(top, turn, &cap, sides, Skin::Soft, |row, _| match row {
                    0 => pale * 0.7,
                    _ => color,
                });
            }
            Self::Crystal { color } => {
                // A tall one in the middle, and smaller ones that lean away from it.
                let count = if shape.fine { 5 } else { 3 };
                let start = shape.dice.between(0.0, TAU);
                for one in 0..count {
                    let turn = start + one as f32 / (count - 1) as f32 * TAU;
                    let (out, long) = match one {
                        0 => (0.10, tall * shape.dice.between(1.7, 2.4)),
                        _ => (0.75, tall * shape.dice.between(0.6, 1.4)),
                    };
                    let aside = Vec3::new(turn.cos(), 0.0, turn.sin());
                    let way = (UP + aside * out).normalize();
                    let wide = long * 0.13 + tall * 0.10;
                    let from = at + aside * tall * out * 0.5;
                    let line = [
                        (from - way * 0.03, wide * 0.8),
                        (from + way * long * 0.70, wide),
                        (from + way * long, wide * 0.05),
                    ];
                    shape.tube(&line, 6, Skin::Ice, |row| {
                        color * [1.6, 2.6][row.min(1)] * light
                    });
                }
            }
        }
    }
}

/// How many things lie on a square meter, how many at most, and which one is next.
type Litters = (f32, f32, Box<dyn Fn(usize) -> Item>);

fn litters(prop: &Prop) -> Option<Litters> {
    let (color, stone) = (prop.top_color, prop.color);
    let green = match prop.top {
        Topping::Grass => color * 1.45,
        _ => MOSS * 1.5,
    };
    let tuft = move |tall: f32, color: Vec3| Item::Tuft { tall, color };
    let gray = Vec3::new(0.36, 0.35, 0.35);
    let pebble = |wide: f32, color: Vec3| Item::Stone { wide, color };
    let crystal = Vec3::new(0.42, 0.78, 0.95);
    let same = |one: Item| -> Box<dyn Fn(usize) -> Item> { Box::new(move |_| one) };
    Some(match prop.litter {
        Litter::Icicles => return None,
        Litter::Grass => (17.0, 230.0, same(tuft(1.0, green))),
        Litter::Flowers => (
            13.0,
            190.0,
            Box::new(move |one| match one % 3 {
                0 => Item::Flower,
                _ => tuft(0.9, green),
            }),
        ),
        Litter::Pebbles => (3.4, 70.0, same(pebble(0.12, gray))),
        Litter::Leaves => (26.0, 340.0, same(Item::Leaf)),
        Litter::Mushrooms => (2.6, 40.0, same(Item::Mushroom)),
        Litter::Crystals => (1.6, 34.0, same(Item::Crystal { color: crystal })),
        Litter::Usual => match prop.top {
            Topping::Grass => (17.0, 230.0, same(tuft(1.0, green))),
            Topping::Moss => (3.0, 50.0, same(tuft(0.8, color * 1.6))),
            Topping::Earth => (
                1.7,
                34.0,
                Box::new(move |one| match one % 3 {
                    0 => tuft(1.0, MOSS * 1.2),
                    _ => pebble(0.13, stone * 0.9),
                }),
            ),
            Topping::Sand => (
                1.7,
                34.0,
                Box::new(move |one| match one % 2 {
                    0 => tuft(1.3, Vec3::new(0.50, 0.44, 0.10)),
                    _ => pebble(0.10, color * 0.85),
                }),
            ),
            Topping::Snow => (1.1, 24.0, same(tuft(1.2, Vec3::new(0.42, 0.34, 0.16)))),
            Topping::Ice => (1.1, 24.0, same(Item::Crystal { color })),
            Topping::Lava => (1.1, 24.0, same(pebble(0.17, Vec3::new(0.05, 0.036, 0.034)))),
            Topping::Leaves => (95.0, 900.0, same(Item::Leaf)),
            // Green grows in their gaps.
            Topping::Bare | Topping::Slabs | Topping::Planks => return None,
        },
    })
}

/// Puts things on a topping that is as high as `level` says.
fn scatter(shape: &mut Shape, prop: &Prop, half: Vec2, level: impl Fn(Vec2) -> Option<f32>) {
    let much = prop.tufts.clamp(0.0, 1.0);
    let Some((dense, most, item)) = litters(prop) else {
        return;
    };
    let count = (half.element_product() * 4.0 * dense).min(most) * much;
    let count = if shape.fine { count } else { count * 0.35 };
    // At least one, also on a small block.
    let count = count.max(if much > 0.0 { 1.0 } else { 0.0 }) as usize;
    let tall = (thick(prop) * 0.8).clamp(0.05, 0.22);
    for one in 0..count {
        let at = Vec2::new(shape.dice.about(half.x), shape.dice.about(half.y));
        let Some(up) = level(at) else {
            continue;
        };
        item(one).put(shape, Vec3::new(at.x, up - 0.01, at.y), tall);
    }
}

/// Icicles below the edges, each from where the topping ends.
fn icicles(shape: &mut Shape, prop: &Prop, from: &[Vec3]) {
    let count = (from.len() as f32 * prop.tufts * 0.5).min(150.0) as usize;
    let count = if shape.fine { count } else { count / 2 };
    for _ in 0..count {
        let at = from[(shape.dice.roll() * from.len() as f32) as usize % from.len()];
        let long = shape.dice.between(0.25, 1.0).powi(2) * (prop.size.y * 0.5).min(0.42);
        let wide = 0.012 + long * 0.075;
        let line = [
            (at + UP * 0.03, wide),
            (at - UP * long * 0.35, wide * 0.72),
            (at - UP * long, wide * 0.04),
        ];
        let sides = shape.many(7, 4);
        let light = shape.dice.between(0.9, 1.3);
        shape.tube(&line, sides, Skin::Ice, |_| {
            Vec3::new(0.55, 0.84, 0.98) * light
        });
    }
}

/// What grows or lies on something soft.
fn grow(
    shape: &mut Shape,
    prop: &Prop,
    edges: &[Vec<Edge>],
    point: impl Fn(&Edge, usize) -> Vec3,
    level: impl Fn(Vec2) -> f32,
) {
    let much = prop.tufts.clamp(0.0, 1.0);
    let color = prop.top_color;
    let size = prop.size;
    let thick = thick(prop);
    let half = Vec2::new(size.x, size.z) * 0.5 - Vec2::splat(thick.min(size.x * 0.2) * 0.7);
    scatter(shape, prop, half, |at| Some(level(at)));
    if prop.top == Topping::Lava {
        crust(shape, prop, &level);
    }
    if prop.litter == Litter::Icicles {
        let last = if shape.fine { 10 } else { 2 };
        let ends = edges.iter().flatten().map(|edge| point(edge, last));
        let ends: Vec<Vec3> = ends.collect();
        if !ends.is_empty() {
            icicles(shape, prop, &ends);
        }
    }
    if prop.top != Topping::Grass || much <= 0.0 {
        return;
    }
    // Blades that hang over the edge, in front of the drops.
    let long: usize = edges.iter().map(|run| run.len()).sum();
    let every = (long as f32 / (260.0 * much)).max(if shape.fine { 1.0 } else { 2.0 });
    let mut next = 0.0;
    for (index, edge) in edges.iter().flatten().enumerate() {
        if (index as f32) < next {
            continue;
        }
        next += every;
        let row = if shape.fine { 3 } else { 1 };
        let from = point(edge, row);
        let out = Vec3::new(edge.out.x, 0.0, edge.out.y);
        let side = Vec3::new(-out.z, 0.0, out.x);
        let long =
            (thick * 0.5 + prop.hang * 0.24 * (0.4 + edge.down)) * shape.dice.between(0.6, 1.25);
        let lean = side * shape.dice.about(0.4) * long;
        let wide = shape.dice.between(0.013, 0.024) * if shape.fine { 1.0 } else { 1.9 };
        let line = [
            (from - UP * 0.01 - out * 0.02, wide),
            (
                from + out * 0.035 + lean * 0.4 - UP * long * 0.5,
                wide * 0.85,
            ),
            (from + out * 0.02 + lean - UP * long, wide * 0.06),
        ];
        let light = shape.dice.between(0.85, 1.5);
        shape.tube(&line, 3, Skin::Soft, |row| {
            color * light * [1.15, 0.9][row.min(1)]
        });
    }
}

/// The topping of a part of a thing: a box of a size whose upper side is at `at`.
pub fn cover_part(shape: &mut Shape, prop: &Prop, size: Vec3, at: Vec3) {
    if prop.top == Topping::Bare {
        return;
    }
    let goes_on = prop.kind == crate::PropKind::Jetty;
    let part = Prop {
        size,
        join_left: goes_on && prop.join_left,
        join_right: goes_on && prop.join_right,
        join_front: goes_on && prop.join_front,
        join_back: goes_on && prop.join_back,
        ..*prop
    };
    let mut own = Shape::new(shape.fine, prop.seed ^ 0x7093);
    cover(&mut own, &part);
    own.place_all(|local| at + local - UP * size.y, |normal| normal);
    for (skin, mesh) in crate::shape::ALL.into_iter().zip(own.meshes) {
        crate::wood::append(shape, mesh, skin);
    }
}

/// The topping of something round and uneven, such as a rock. `height` is where it
/// ends above a place, if it is there, and `far` how far out it goes that way
/// before it gets steep.
pub fn drape(
    shape: &mut Shape,
    prop: &Prop,
    height: impl Fn(Vec2) -> Option<f32>,
    far: impl Fn(Vec2) -> f32,
) {
    if prop.top == Topping::Bare {
        return;
    }
    let thick = prop.thick.clamp(0.02, prop.size.min_element() * 0.3);
    // Nothing goes on beside it.
    let prop = &Prop {
        join_left: false,
        join_right: false,
        join_front: false,
        join_back: false,
        ..*prop
    };
    let start = shape.dice.between(0.0, 40.0);
    let skin = match prop.top.way() {
        Some(way) => way.skin,
        None if prop.top == Topping::Planks => Skin::Wood,
        None => Skin::Stone,
    };
    let sides = shape.many(72, 18);
    let rings = shape.many(12, 4);
    // How far it reaches in each direction, in tongues of different lengths.
    let uneven = 0.10 + 0.5 * prop.uneven;
    let reaches: Vec<f32> = (0..sides)
        .map(|side| {
            let turn = side as f32 / sides as f32 * std::f32::consts::TAU;
            let way = Vec2::from_angle(turn);
            let wave = noise(Vec3::new(way.x * 2.6, start, way.y * 2.6))
                + 0.5 * noise(Vec3::new(way.x * 6.0, start, way.y * 6.0));
            let most = far(way);
            most * (0.62 + 0.38 * prop.hang + 0.34 * uneven * wave).clamp(0.25, 1.0)
        })
        .collect();
    let line: Vec<(f32, f32)> = (0..=rings)
        .rev()
        .map(|ring| (ring as f32, if ring == 0 { 0.0 } else { 1.0 }))
        .collect();
    let mark = shape.mark(skin);
    let on = |at: Vec2| height(at).unwrap_or(0.0);
    let fine = shape.fine;
    let lift = |part: f32| match fine {
        true => (1.0 - part.powi(6)).max(0.0).sqrt(),
        false => 1.0 - part.powi(4),
    };
    let place = |ring: f32, out: Vec2| {
        let part = ring / rings as f32;
        let turn = out.y.atan2(out.x).rem_euclid(std::f32::consts::TAU);
        let side = (turn / std::f32::consts::TAU * sides as f32).round() as usize % sides;
        let at = out * reaches[side] * part;
        let bump = 1.0 + 0.25 * noise(Vec3::new(at.x, start, at.y) * 4.0);
        // Its edge goes a little into the stone, so nothing looks in below it.
        let up = thick * bump * lift(part) - 0.02 * part.powi(8);
        Vec3::new(at.x, on(at) + up, at.y)
    };
    shape.lathe(&line, sides, skin, |_, _| Vec3::ONE, place);
    let paint = painter(prop, start, thick * 4.0);
    let size = prop.size;
    shape.tint(skin, mark, |at, _, _| {
        // The painter wants the top at the height of the thing.
        let top = on(Vec2::new(at.x, at.z)) + thick;
        paint(at.with_y(size.y - (top - at.y).max(0.0) * 2.0))
    });
    let half = Vec2::new(size.x, size.z) * 0.36;
    scatter(shape, prop, half, |at| {
        let way = at.normalize_or(Vec2::X);
        let is_on = at.length() < far(way) * 0.62;
        is_on
            .then(|| height(at).map(|up| up + thick * 0.85))
            .flatten()
    });
}

/// Dark plates that swim on lava, with the glow between them.
fn crust(shape: &mut Shape, prop: &Prop, level: &impl Fn(Vec2) -> f32) {
    let edge = thick(prop) * 0.75;
    let sides = joined(prop).map(|joined| if joined { 0.03 } else { edge });
    let half = Vec2::new(prop.size.x, prop.size.z) * 0.5;
    let low = Vec2::new(sides[0], sides[2]) - half;
    let high = half - Vec2::new(sides[1], sides[3]);
    if low.cmpge(high).any() {
        return;
    }
    let wanted = 0.62f32.max(((high - low).element_product() / 90.0).sqrt());
    let count = ((high - low) / wanted).round().max(Vec2::ONE);
    let cell = (high - low) / count;
    for x in 0..count.x as usize {
        for z in 0..count.y as usize {
            let shift = Vec2::new(shape.dice.about(0.10), shape.dice.about(0.10));
            let middle = low + cell * (Vec2::new(x as f32 + 0.5, z as f32 + 0.5) + shift);
            let wide = cell * shape.dice.between(0.46, 0.58);
            let light = shape.dice.between(0.7, 1.5);
            let color = Vec3::new(0.050, 0.036, 0.034) * light;
            let detail = shape.many(22, 8);
            let tall = thick(prop) * 0.16;
            shape.patch(0.16, detail, Skin::Rock, color, |out, up| {
                // Corners are filled better by something between round and square.
                let far = out.length();
                let most = out.abs().max_element().max(1e-4);
                let square = 1.0 + 0.55 * (far / most - 1.0);
                let at = (middle + out * square * wide).clamp(low, high);
                Vec3::new(at.x, level(at) - 0.02 + up * tall, at.y)
            });
        }
    }
}

/// Where something flat lies: from where to where it goes and what stands back.
fn room(prop: &Prop) -> (Vec2, Vec2) {
    let half = Vec2::new(prop.size.x, prop.size.z) * 0.5;
    (-half, half)
}

/// Cuts a length into about equal pieces of a wanted length.
fn pieces(shape: &mut Shape, from: f32, to: f32, wanted: f32, uneven: f32) -> Vec<f32> {
    let count = ((to - from) / wanted).round().clamp(1.0, 40.0) as usize;
    let one = (to - from) / count as f32;
    (0..=count)
        .map(|cut| {
            let shift = match cut {
                0 => 0.0,
                last if last == count => 0.0,
                _ => shape.dice.about(one * uneven),
            };
            from + one * cut as f32 + shift
        })
        .collect()
}

/// What lies below slabs and planks, so that nobody looks through their gaps.
fn bed(shape: &mut Shape, prop: &Prop, color: Vec3) {
    let thick = thick(prop);
    let back = set_back(prop) + 0.02;
    let size = Vec3::new(
        prop.size.x - back * 2.0,
        thick * 0.7,
        prop.size.z - back * 2.0,
    );
    let tone = Tone::new(Skin::Stone, color).edge(0.0);
    let middle = UP * (prop.size.y - thick * 0.62);
    shape.board(size, 1, tone, |at| middle + at);
}

/// A floor that a picture shows, with so many stones or boards of a wanted width.
fn drawn_floor(shape: &mut Shape, prop: &Prop, skin: Skin, color: Vec3) {
    let (low, high) = room(prop);
    let sides = joined(prop);
    // How far it stands back where it does not hang over.
    let stay = match prop.top {
        Topping::Bare => 0.0,
        _ => set_back(prop) * (1.0 - prop.hang.clamp(0.0, 1.0)) + 0.01,
    };
    let [left, right, front, back] = sides.map(|joined| if joined { 0.0 } else { stay });
    let (low, high) = (low + Vec2::new(left, front), high - Vec2::new(right, back));
    let long = high - low;
    let fit = |long: f32, one: f32| (long / one).round().max(1.0);
    let is_wood = skin == Skin::Boards;
    let many = match is_wood {
        true => {
            let across = fit(long.x, 0.24) / covering::BOARDS as f32;
            Vec2::new(covering::along_boards(long.y), across)
        }
        false => {
            let [along, across] = covering::PAVING.map(|count| count as f32);
            Vec2::new(fit(long.x, 0.84) / along, fit(long.y, 0.62) / across)
        }
    };
    let floor = covering::Floor {
        low,
        high,
        top: prop.size.y,
        thick: thick(prop),
        joined: sides,
    };
    // Boards lie from front to back.
    let picture = |part: Vec2| match is_wood {
        true => Vec2::new(part.y, part.x) * many,
        false => part * many,
    };
    covering::floor(shape, skin, floor, picture, color * 1.22);
}

/// The same from single ones, for the low-poly look.
fn built_floor(shape: &mut Shape, prop: &Prop, skin: Skin, build: fn(&mut Shape, &Prop)) {
    let mut built = Shape::new(false, prop.seed);
    build(&mut built, prop);
    covering::stand_in(shape, built, skin);
}

/// Green that comes up in the gaps.
fn sprouts(shape: &mut Shape, prop: &Prop) {
    let area = prop.size.x * prop.size.z;
    for _ in 0..(prop.tufts * area * 3.0).min(160.0) as usize {
        let at = Vec3::new(
            shape.dice.about(prop.size.x * 0.46),
            prop.size.y - 0.02,
            shape.dice.about(prop.size.z * 0.46),
        );
        let tall = shape.dice.between(0.06, 0.13);
        shape.tuft(at, tall, MOSS * 1.25);
    }
}

fn slabs(shape: &mut Shape, prop: &Prop) {
    let thick = thick(prop);
    let is_bare = prop.top == Topping::Bare;
    let color = if is_bare { prop.color } else { prop.top_color };
    bed(shape, prop, color * 0.2);
    let (low, high) = room(prop);
    let [left, right, front, back] = joined(prop);
    let wanted = 0.62f32.max((high - low).max_element() / 22.0);
    let gap = if is_bare { 0.008 } else { 0.016 };
    let rows = pieces(shape, low.y, high.y, wanted, 0.08);
    for (row, across) in rows.windows(2).enumerate() {
        let cuts = pieces(shape, low.x, high.x, wanted * 1.35, 0.2);
        for (own, along) in cuts.windows(2).enumerate() {
            let mut ends = [along[0], along[1], across[0], across[1]];
            // Edges that hang over are not in one line, but never stick out.
            let is_end = [
                own == 0 && !left,
                own + 2 == cuts.len() && !right,
                row == 0 && !front,
                row + 2 == rows.len() && !back,
            ];
            for (side, end) in ends.iter_mut().enumerate() {
                if is_end[side] && !is_bare {
                    let way = [1.0, -1.0][side % 2];
                    let stay = 1.0 - prop.hang.clamp(0.0, 1.0);
                    *end += way * set_back(prop) * (stay + shape.dice.roll() * 0.45);
                }
            }
            let [x, z] = [[ends[0], ends[1]], [ends[2], ends[3]]];
            let sink = shape.dice.roll() * thick * 0.08;
            let size = Vec3::new(x[1] - x[0] - gap, thick - sink, z[1] - z[0] - gap);
            let middle = Vec3::new(
                (x[0] + x[1]) * 0.5,
                prop.size.y - sink - size.y * 0.5,
                (z[0] + z[1]) * 0.5,
            );
            let light = shape.dice.between(0.84, 1.16);
            let tone = Tone::new(Skin::Stone, color * light).edge(0.12);
            shape.board(size, 1, tone, |at| middle + at);
        }
        if is_bare {
            continue;
        }
        // Green in the gaps.
        let count = (prop.tufts * prop.size.x * 2.6).min(12.0);
        for _ in 0..if shape.fine { count } else { count * 0.4 } as usize {
            let at = Vec3::new(
                shape.dice.about(high.x * 0.94),
                prop.size.y - 0.03,
                across[0].max(low.y * 0.95),
            );
            let tall = shape.dice.between(0.06, 0.13);
            shape.tuft(at, tall, MOSS * 1.25);
        }
    }
}

fn planks(shape: &mut Shape, prop: &Prop) {
    let thick = thick(prop);
    bed(shape, prop, prop.top_color * 0.16);
    let (low, high) = room(prop);
    let [left, right, front, back] = joined(prop);
    let wanted = 0.24f32.max((high - low).max_element() / 44.0);
    let cuts = pieces(shape, low.x, high.x, wanted, 0.06);
    let boards = cuts.len() - 1;
    let deep = thick.min(0.11);
    for (own, pair) in cuts.windows(2).enumerate() {
        let gap = 0.012;
        let stay = |shape: &mut Shape, joined: bool| match joined {
            true => 0.0,
            false => {
                let hang = 1.0 - prop.hang.clamp(0.0, 1.0);
                set_back(prop) * (hang + shape.dice.roll() * 0.8)
            }
        };
        let from = low.y + stay(shape, front);
        let to = high.y - stay(shape, back);
        let mut x = [pair[0], pair[1]];
        if own == 0 && !left {
            x[0] += set_back(prop) * 0.3;
        }
        if own + 1 == boards && !right {
            x[1] -= set_back(prop) * 0.3;
        }
        let light = shape.dice.between(0.78, 1.18);
        let mut tone = Tone::new(Skin::Wood, prop.top_color * light);
        tone.edge = 0.18 + prop.wear * 0.3;
        tone.end = 0.3;
        let sink = shape.dice.roll() * deep * 0.12;
        let size = Vec3::new(to - from, deep, x[1] - x[0] - gap);
        let middle = Vec3::new(
            (x[0] + x[1]) * 0.5,
            prop.size.y - sink - deep * 0.5,
            (from + to) * 0.5,
        );
        let turn = Quat::from_rotation_y(FRAC_PI_2);
        shape.board(size, 3, tone, |at| middle + turn * at);
        // Nails near both ends.
        for end in [from + 0.12, to - 0.12] {
            let at = Vec3::new(middle.x, prop.size.y - sink - 0.004, end);
            let line = [(0.0, 0.017), (0.008, 0.013), (0.011, 0.0)];
            let sides = shape.many(8, 4);
            let iron = Vec3::new(0.12, 0.125, 0.14);
            shape.turned(at, Quat::IDENTITY, &line, sides, Skin::Iron, |_, _| iron);
        }
        // Grass that comes up between them.
        if shape.dice.roll() < prop.tufts * 0.5 {
            let along = shape.dice.about(high.y * 0.9);
            let at = Vec3::new(x[0], prop.size.y - deep * 0.6, along);
            shape.tuft(at, deep * 0.7 + 0.08, MOSS * 1.25);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PropKind;

    #[test]
    fn another_topping_brings_its_color() {
        let read = |text: &str| -> Prop { ron::from_str(text).unwrap() };
        assert_eq!(
            read("(kind: Block, top: Snow)").top_color,
            Topping::Snow.color()
        );
        let grass = "top_color: (0.17, 0.46, 0.025)";
        let changed = read(&format!("(kind: Block, top: Sand, {grass})"));
        assert_eq!(changed.top_color, Topping::Sand.color());
        let own = read("(kind: Block, top: Sand, top_color: (0.9, 0.2, 0.7))");
        assert_eq!(own.top_color, Vec3::new(0.9, 0.2, 0.7));
    }

    /// It fills the block's box, whatever its size, and never stands out where
    /// another block goes on.
    #[test]
    fn toppings_stay_within_their_block() {
        for top in Topping::ALL {
            for size in [[3.2, 1.6, 3.2], [16.0, 0.6, 1.5], [0.4, 0.4, 0.4]] {
                let prop = Prop {
                    size: size.into(),
                    join_right: true,
                    tufts: 0.0,
                    moss: 0.0,
                    ..Prop::of(PropKind::Block).topped(top)
                };
                // The fine ones take long, so only one of them.
                for low in [true, false] {
                    if !low && size[0] > 1.0 {
                        continue;
                    }
                    let model = prop.model(low);
                    let places = model.meshes.iter().flat_map(|(_, mesh)| &mesh.vertices);
                    let (least, most) = places.fold((Vec3::MAX, Vec3::MIN), |(low, high), one| {
                        let at = Vec3::from(one.position);
                        (low.min(at), high.max(at))
                    });
                    let half = prop.size * 0.5;
                    assert!(most.x < half.x + 0.06, "{top:?} {size:?}: {most}");
                    assert!(
                        (most.y - prop.size.y).abs() < 0.09,
                        "{top:?} {size:?}: {most}"
                    );
                    assert!(least.x > -half.x - 0.1, "{top:?} {size:?}: {least}");
                }
            }
        }
    }
}
