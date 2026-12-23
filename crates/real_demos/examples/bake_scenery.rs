//! Builds a cottage, trees and a bush for the platformer out of single planks,
//! straws and leaves, and turns them into pictures:
//!
//! `cargo run --release -p real_demos --example bake_scenery -- <folder> [name...]`
//!
//! `<name>.png` has [`DENSITY`] pixels in a meter, `<name>_normal.png` half of it.

use std::f32::consts::{PI, TAU};

use real_engine::prelude::*;
use real_engine::render::{Renderer, Vertex};
use real_scene::{spawn_one, SceneEntity};
use real_sprites::cutout::{cut_out, normals};

const DENSITY: f32 = 192.0;

/// Numbers that look random and are the same every time.
struct Dice(u32);

impl Dice {
    /// From 0 to 1.
    fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.roll()
    }

    /// A direction, every one as likely as any other.
    fn way(&mut self) -> Vec3 {
        let (y, turn) = (self.between(-1.0, 1.0), self.between(0.0, TAU));
        let wide = (1.0 - y * y).sqrt();
        Vec3::new(wide * turn.cos(), y, wide * turn.sin())
    }
}

fn wobble(place: Vec3) -> f32 {
    ((place.x * 1.7 + place.y * 0.9).sin()
        + (place.y * 2.3 - place.z * 1.3).sin()
        + (place.z * 2.1 + place.x * 0.7).cos())
        / 3.0
}

/// One mesh that everything is added to. Colors are linear.
#[derive(Default)]
struct Builder {
    mesh: Mesh,
    parts: Vec<Part>,
}

/// A model that belongs to a thing, from the folder `models`.
struct Part {
    model: &'static str,
    /// Where the middle of its lower edge is.
    foot: Vec3,
    turn: f32,
    height: f32,
    /// Its colors are multiplied with this.
    paint: Vec3,
}

impl Builder {
    fn point(&mut self, place: Vec3, normal: Vec3, color: Vec3) -> u32 {
        let mut vertex = Vertex::new(place, normal.normalize_or(Vec3::Z), Vec2::ZERO);
        let color = (color * 255.0).clamp(Vec3::ZERO, Vec3::splat(255.0));
        vertex.color = [color.x as u8, color.y as u8, color.z as u8, 255];
        self.mesh.vertices.push(vertex);
        self.mesh.vertices.len() as u32 - 1
    }

    /// Seen from both sides, with the same light on both.
    fn sheet(&mut self, [a, b, c]: [u32; 3]) {
        self.mesh.indices.extend([a, b, c, a, c, b]);
    }

    /// A leaf from its stem to its tip, folded a little along its middle.
    /// `face` is where the light sees it from.
    fn leaf(&mut self, stem: Vec3, along: Vec3, face: Vec3, wide: f32, color: Vec3) {
        let side = along.cross(face).normalize_or(Vec3::X);
        let up = side.cross(along).normalize_or(Vec3::Y);
        let long = along.length();
        let middle = stem + along * 0.42;
        let points = [
            (stem, face, 0.62),
            (
                middle - side * wide - up * long * 0.05,
                face - side * 0.55,
                0.80,
            ),
            (middle + up * long * 0.06, face, 0.92),
            (
                middle + side * wide - up * long * 0.05,
                face + side * 0.55,
                1.12,
            ),
            (stem + along - up * long * 0.10, face, 1.05),
        ];
        let [stem, left, rib, right, tip] =
            points.map(|(place, normal, light)| self.point(place, normal, color * light));
        for corners in [
            [stem, left, rib],
            [stem, rib, right],
            [left, tip, rib],
            [rib, tip, right],
        ] {
            self.sheet(corners);
        }
    }

    /// Something long and round, such as a trunk: points with a radius.
    /// `look` gives the color, and how far the surface stands out, for a place
    /// along it and around it, both from 0 to 1.
    fn tube(
        &mut self,
        line: &[(Vec3, f32)],
        sides: u32,
        look: impl Fn(f32, f32, Vec3) -> (Vec3, f32),
    ) {
        let rings = line.len();
        let mut places = Vec::new();
        let mut colors = Vec::new();
        for (index, (middle, radius)) in line.iter().enumerate() {
            let ahead = line[(index + 1).min(rings - 1)].0 - line[index.saturating_sub(1)].0;
            let ahead = ahead.normalize_or(Vec3::Y);
            let other = if ahead.z.abs() > 0.9 {
                Vec3::X
            } else {
                Vec3::Z
            };
            let right = ahead.cross(other).normalize();
            let front = right.cross(ahead);
            for step in 0..=sides {
                let around = step as f32 / sides as f32;
                let (sin, cos) = (around * TAU).sin_cos();
                let out = right * cos + front * sin;
                let (color, bump) = look(index as f32 / (rings - 1) as f32, around, *middle);
                places.push(middle + out * radius * (1.0 + bump));
                colors.push(color);
            }
        }
        self.grid(&places, &colors, sides as usize + 1);
    }

    /// Rows of points that hang together. Normals come from their neighbors.
    fn grid(&mut self, places: &[Vec3], colors: &[Vec3], across: usize) {
        let rows = places.len() / across;
        let base = self.mesh.vertices.len() as u32;
        let round = places[0].distance(places[across - 1]) < 1e-4;
        for row in 0..rows {
            for column in 0..across {
                let at = |c: usize, r: usize| places[r * across + c];
                let (before, after) = if round && (column == 0 || column == across - 1) {
                    (at(across - 2, row), at(1, row))
                } else {
                    (
                        at(column.saturating_sub(1), row),
                        at((column + 1).min(across - 1), row),
                    )
                };
                let up = at(column, (row + 1).min(rows - 1)) - at(column, row.saturating_sub(1));
                let normal = up.cross(after - before);
                self.point(at(column, row), normal, colors[row * across + column]);
            }
        }
        for row in 0..rows as u32 - 1 {
            for column in 0..across as u32 - 1 {
                let a = base + row * across as u32 + column;
                let (b, c, d) = (a + 1, a + across as u32 + 1, a + across as u32);
                self.sheet([a, b, c]);
                self.sheet([a, c, d]);
            }
        }
    }

    /// A box with soft edges. `turn` is applied around its middle.
    fn block(
        &mut self,
        middle: Vec3,
        size: Vec3,
        turn: Quat,
        soft: f32,
        look: impl Fn(Vec3) -> Vec3,
    ) {
        const STEPS: i32 = 10;
        let half = size * 0.5;
        let soft = soft.min(half.min_element());
        for (axis, sign) in [0, 1, 2]
            .into_iter()
            .flat_map(|axis| [(axis, 1.0), (axis, -1.0)])
        {
            let normal =
                Vec3::from_array(std::array::from_fn(|i| if i == axis { sign } else { 0.0 }));
            let u = Vec3::from_array(std::array::from_fn(|i| (i == (axis + 1) % 3) as u32 as f32));
            let v = normal.cross(u);
            let base = self.mesh.vertices.len() as u32;
            // More points close to the edges, where it is round.
            let spread = |step: i32| -(step as f32 / STEPS as f32 * PI).cos();
            for row in 0..=STEPS {
                for column in 0..=STEPS {
                    let place = (normal + u * spread(column) + v * spread(row)) * half;
                    let core = place.clamp(-(half - soft), half - soft);
                    let out = (place - core).normalize_or(normal);
                    let place = core + out * soft;
                    self.point(middle + turn * place, turn * out, look(place));
                }
            }
            let across = STEPS as u32 + 1;
            for row in 0..STEPS as u32 {
                for column in 0..STEPS as u32 {
                    let a = base + row * across + column;
                    let (b, c, d) = (a + 1, a + across + 1, a + across);
                    self.mesh.indices.extend([a, b, c, a, c, d]);
                }
            }
        }
    }

    /// A plank or a beam with grain along its longest side.
    fn plank(&mut self, dice: &mut Dice, middle: Vec3, size: Vec3, turn: Quat, color: Vec3) {
        let tone = dice.between(0.82, 1.15);
        let shift = dice.between(0.0, 50.0);
        let long = size.max_position();
        let look = |place: Vec3| {
            let (a, b) = (place[(long + 1) % 3], place[(long + 2) % 3]);
            let grain = ((a + b) * 95.0 + (place[long] * 4.0 + shift).sin() * 1.6 + shift).sin();
            color * tone * (0.94 + 0.10 * grain)
        };
        let soft = size.min_element() * 0.28;
        self.block(middle, size, turn, soft, look);
    }

    /// A stone, never quite round.
    fn stone(&mut self, dice: &mut Dice, middle: Vec3, size: Vec3, color: Vec3) {
        let shift = dice.way() * 9.0;
        let tone = dice.between(0.75, 1.2);
        let color = color.lerp(Vec3::new(0.30, 0.27, 0.22), dice.roll() * 0.5) * tone;
        let part = Mesh::sphere(1.0);
        let base = self.mesh.vertices.len() as u32;
        for vertex in &part.vertices {
            let way = Vec3::from(vertex.position);
            // Between a ball and a box.
            let flat = way / way.abs().max_element().max(0.001);
            let shape = way.lerp(flat, 0.45) * (1.0 + 0.09 * wobble(way * 2.0 + shift));
            let moss = ((way.y - 0.45) * 2.0 + wobble(way * 3.0 + shift)).clamp(0.0, 1.0) * 0.55;
            let color = color.lerp(Vec3::new(0.12, 0.24, 0.04), moss);
            self.point(middle + shape * size * 0.5, way / size, color);
        }
        self.mesh
            .indices
            .extend(part.indices.iter().map(|index| base + index));
    }
}

fn bend(from: Vec3, by: Vec3, to: Vec3, at: f32) -> Vec3 {
    from.lerp(by, at).lerp(by.lerp(to, at), at)
}

/// A line with a bend, getting thinner.
fn limb(from: Vec3, by: Vec3, to: Vec3, radii: (f32, f32), steps: usize) -> Vec<(Vec3, f32)> {
    (0..=steps)
        .map(|step| {
            let at = step as f32 / steps as f32;
            (bend(from, by, to, at), radii.0 + (radii.1 - radii.0) * at)
        })
        .collect()
}

fn bark(
    light: Vec3,
    dark: Vec3,
    ridges: f32,
    twist: f32,
) -> impl Fn(f32, f32, Vec3) -> (Vec3, f32) {
    move |along, around, place| {
        let turn = around * TAU * ridges + along * twist + wobble(place * 1.4) * 1.3;
        let ridge = turn.sin() * 0.6 + (turn * 2.0 + place.y * 2.0).sin() * 0.4;
        let crack = (ridge * 0.5 + 0.5).powf(0.7);
        let moss = ((wobble(place * 1.1 + Vec3::X * around * 4.0) - 0.25) * 2.4).clamp(0.0, 0.75);
        let color = dark.lerp(light, crack);
        (
            color.lerp(Vec3::new(0.13, 0.27, 0.04), moss * crack),
            ridge * 0.075,
        )
    }
}

/// Leaves around a ball, as they grow at the end of a branch.
struct Crown {
    middle: Vec3,
    size: Vec3,
    leaves: u32,
    long: f32,
    /// In the shade, in between, and where the sun is.
    colors: [Vec3; 3],
}

fn crown(builder: &mut Builder, dice: &mut Dice, crown: &Crown, whole: (f32, f32)) {
    // What shows between the leaves is dark.
    let core = Mesh::sphere(1.0);
    let base = builder.mesh.vertices.len() as u32;
    for vertex in &core.vertices {
        let way = Vec3::from(vertex.position);
        let place = crown.middle + way * crown.size * 0.80 * (1.0 + 0.10 * wobble(way * 3.0));
        builder.point(
            place,
            way,
            crown.colors[0].lerp(crown.colors[1], 0.18 + 0.22 * way.y.max(0.0)),
        );
    }
    builder
        .mesh
        .indices
        .extend(core.indices.iter().map(|index| base + index));
    for _ in 0..crown.leaves {
        let way = dice.way();
        if way.z < -0.35 {
            continue;
        }
        let deep = dice.between(0.80, 1.06);
        let uneven = 1.0 + 0.10 * wobble(way * 3.0 + crown.middle * 2.0);
        let stem = crown.middle + way * crown.size * deep * uneven;
        // Leaves point outwards and hang down.
        let along = (way * 0.75 + dice.way() * 0.75 - Vec3::Y * 0.42).normalize_or(-Vec3::Y);
        let long = crown.long * dice.between(0.7, 1.25);
        let face = (way + Vec3::new(0.0, 0.25, 0.35) + dice.way() * 0.30).normalize();
        let high = ((stem.y - whole.0) / (whole.1 - whole.0)).clamp(0.0, 1.0);
        let bright = (0.68 * (way.y * 0.5 + 0.5).powf(1.3)
            + 0.20 * high
            + 0.26 * (deep - 0.80) / 0.26
            + dice.between(-0.20, 0.20)
            - 0.08)
            .clamp(0.0, 1.0);
        let [shade, half, sun] = crown.colors;
        let color = if bright < 0.5 {
            shade.lerp(half, bright * 2.0)
        } else {
            half.lerp(sun, bright * 2.0 - 1.0)
        };
        builder.leaf(stem, along * long, face, long * 0.29, color);
    }
}

fn crowns(builder: &mut Builder, dice: &mut Dice, all: &[Crown]) {
    let low = all.iter().map(|crown| crown.middle.y - crown.size.y);
    let high = all.iter().map(|crown| crown.middle.y + crown.size.y);
    let whole = (low.fold(f32::MAX, f32::min), high.fold(f32::MIN, f32::max));
    for part in all {
        crown(builder, dice, part, whole);
    }
}

const SUMMER: [Vec3; 3] = [
    Vec3::new(0.018, 0.090, 0.022),
    Vec3::new(0.085, 0.300, 0.030),
    Vec3::new(0.330, 0.560, 0.050),
];
const DEEP: [Vec3; 3] = [
    Vec3::new(0.012, 0.070, 0.030),
    Vec3::new(0.050, 0.215, 0.040),
    Vec3::new(0.300, 0.520, 0.060),
];

/// Roots that run out into the ground around a trunk.
fn roots(builder: &mut Builder, dice: &mut Dice, radius: f32, count: u32, light: Vec3, dark: Vec3) {
    for index in 0..count {
        let turn = index as f32 / count as f32 * TAU + dice.between(-0.25, 0.25);
        let out = Vec3::new(turn.cos(), 0.0, turn.sin() * 0.6);
        let long = radius * dice.between(2.0, 2.9);
        let line = limb(
            out * radius * 0.45 + Vec3::Y * radius * 1.9,
            out * radius * 1.0 + Vec3::Y * radius * 0.25,
            out * long - Vec3::Y * 0.06,
            (radius * 0.42, radius * 0.10),
            14,
        );
        builder.tube(&line, 14, bark(light, dark, 3.0, 1.0));
    }
}

/// An old tree with a twisted trunk, wide crowns and vines.
fn old_tree(builder: &mut Builder) {
    let mut dice = Dice(77);
    builder.parts.push(Part {
        model: "trunk",
        foot: Vec3::ZERO,
        turn: 0.0,
        height: 4.9,
        paint: Vec3::new(1.9, 1.55, 1.25),
    });
    let mut all = Vec::new();
    for (x, y, z, size) in [
        (-2.25, 3.35, 0.1, 0.80),
        (-1.45, 4.25, 0.0, 0.92),
        (-0.40, 4.95, -0.1, 1.00),
        (0.65, 5.05, 0.0, 1.02),
        (1.60, 4.30, 0.0, 0.95),
        (2.30, 3.35, 0.1, 0.78),
        (0.10, 4.25, -0.35, 0.95),
    ] {
        all.push(Crown {
            middle: Vec3::new(x, y, z),
            size: Vec3::new(1.12, 0.70, 0.75) * size,
            leaves: (1500.0 * size * size) as u32,
            long: 0.27,
            colors: DEEP,
        });
    }
    // Some small tufts make the outline uneven.
    for _ in 0..13 {
        let at = &all[(dice.roll() * 6.9) as usize];
        let way = (dice.way() * Vec3::new(1.0, 0.7, 0.3)).normalize();
        let middle = at.middle + way * at.size * 0.95;
        let size = Vec3::new(1.1, 0.8, 0.9) * dice.between(0.24, 0.42);
        all.push(Crown {
            middle,
            size,
            leaves: 170,
            long: 0.25,
            colors: DEEP,
        });
    }
    crowns(builder, &mut dice, &all);
    // Vines hang from the crowns.
    for (x, high, long) in [
        (-2.45, 3.6, 1.5),
        (-1.75, 3.65, 0.9),
        (1.95, 3.45, 1.3),
        (2.65, 3.45, 0.8),
        (1.15, 4.1, 0.9),
    ] {
        let from = Vec3::new(x, high, 0.75);
        let to = from - Vec3::Y * long;
        let line = limb(
            from,
            from.lerp(to, 0.5) + Vec3::X * 0.10,
            to,
            (0.022, 0.014),
            14,
        );
        builder.tube(&line, 7, |_, _, _| (Vec3::new(0.07, 0.17, 0.03), 0.0));
        for index in 0..(long * 13.0) as u32 {
            let place = line[1 + (index as usize * 13 / (long * 13.0) as usize)].0;
            let side = if index % 2 == 0 { 1.0 } else { -1.0 };
            let along = Vec3::new(side * 0.8, -0.7, 0.3).normalize() * dice.between(0.13, 0.20);
            let color = DEEP[1].lerp(DEEP[2], dice.roll());
            builder.leaf(place, along, Vec3::new(0.0, 0.3, 1.0), 0.052, color);
        }
    }
}

/// A tree with one round crown made of many smaller ones.
fn leafy_tree(builder: &mut Builder) {
    let mut dice = Dice(4242);
    builder.parts.push(Part {
        model: "trunk",
        foot: Vec3::ZERO,
        turn: PI,
        height: 3.5,
        paint: Vec3::new(2.1, 1.75, 1.35),
    });
    let mut all = Vec::new();
    for (x, y, z, size) in [
        (-1.25, 2.60, 0.1, 0.72),
        (1.25, 2.65, 0.1, 0.72),
        (-0.80, 3.35, 0.0, 0.84),
        (0.80, 3.40, 0.0, 0.86),
        (0.0, 3.95, -0.1, 0.86),
        (0.0, 3.05, 0.25, 0.74),
    ] {
        all.push(Crown {
            middle: Vec3::new(x, y, z),
            size: Vec3::new(1.0, 0.80, 0.8) * size,
            leaves: (1500.0 * size) as u32,
            long: 0.21,
            colors: SUMMER,
        });
    }
    for _ in 0..12 {
        let at = &all[(dice.roll() * 5.9) as usize];
        let way = (dice.way() * Vec3::new(1.0, 0.9, 0.3)).normalize();
        let middle = at.middle + way * at.size * 0.92;
        let size = Vec3::new(1.05, 0.85, 0.9) * dice.between(0.2, 0.36);
        all.push(Crown {
            middle,
            size,
            leaves: 130,
            long: 0.20,
            colors: SUMMER,
        });
    }
    crowns(builder, &mut dice, &all);
}

/// A fir: boughs in rings that hang down, each with its needles.
fn pine_tree(builder: &mut Builder) {
    let mut dice = Dice(911);
    let (light, dark) = (Vec3::new(0.27, 0.13, 0.06), Vec3::new(0.08, 0.035, 0.02));
    let trunk = limb(
        Vec3::Y * -0.05,
        Vec3::Y * 2.5,
        Vec3::Y * 4.75,
        (0.24, 0.03),
        30,
    );
    builder.tube(&trunk, 24, bark(light, dark, 5.0, 1.0));
    roots(builder, &mut dice, 0.22, 6, light, dark);
    let shades = [
        Vec3::new(0.012, 0.075, 0.050),
        Vec3::new(0.030, 0.190, 0.085),
        Vec3::new(0.150, 0.420, 0.120),
    ];
    // Seen between the boughs.
    let dark_core = limb(
        Vec3::Y * 1.0,
        Vec3::Y * 3.0,
        Vec3::Y * 4.8,
        (0.85, 0.04),
        20,
    );
    builder.tube(&dark_core, 24, |_, _, _| {
        (Vec3::new(0.020, 0.125, 0.045), 0.0)
    });
    let rings = 13;
    for ring in 0..rings {
        let at = ring as f32 / (rings - 1) as f32;
        let high = 1.55 + 3.35 * at.powf(0.92);
        let reach = 1.45 * (1.0 - at).powf(0.85) + 0.16;
        let count = (17.0 * (1.0 - at) + 6.0) as u32;
        for index in 0..count {
            let turn =
                (index as f32 + dice.between(-0.3, 0.3) + ring as f32 * 0.5) / count as f32 * TAU;
            let out = Vec3::new(turn.cos(), 0.0, turn.sin());
            if out.z < -0.45 {
                continue;
            }
            let long = reach * dice.between(0.84, 1.12);
            let from = Vec3::Y * (high + 0.18);
            let by = out * long * 0.55 + Vec3::Y * (high + 0.10);
            let to = out * long + Vec3::Y * (high - 0.30 - 0.22 * long);
            builder.tube(&limb(from, by, to, (0.03, 0.01), 6), 5, |_, _, _| {
                (shades[1] * 0.7, 0.0)
            });
            let sprigs = (long * 52.0) as u32 + 12;
            for sprig in 0..sprigs {
                let along = (sprig as f32 + dice.roll()) / sprigs as f32;
                let place = bend(from, by, to, 0.12 + 0.88 * along);
                let ahead = (to - by).normalize();
                let across = out.cross(Vec3::Y);
                let side = if sprig % 2 == 0 { 1.0 } else { -1.0 };
                let spread = side * (1.15 - along) * dice.between(0.6, 1.1);
                let way =
                    (ahead + across * spread - Vec3::Y * dice.between(0.05, 0.35)).normalize();
                let size =
                    dice.between(0.20, 0.32) * (1.05 - 0.35 * along) * (0.7 + 0.3 * (1.0 - at));
                let bright =
                    (0.15 + 0.60 * along + 0.18 * at + dice.between(-0.18, 0.18)).clamp(0.0, 1.0);
                let color = if bright < 0.5 {
                    shades[0].lerp(shades[1], bright * 2.0)
                } else {
                    shades[1].lerp(shades[2], bright * 2.0 - 1.0)
                };
                let face = (out * 0.6 + Vec3::new(0.0, 0.75, 0.3) + dice.way() * 0.15).normalize();
                builder.leaf(place, way * size, face, size * 0.21, color);
            }
        }
    }
}

/// A palm with fronds of single leaflets. `seed` changes how they hang.
fn palm_tree(builder: &mut Builder, seed: u32, lean: f32, tall: f32) {
    let mut dice = Dice(seed);
    let steps = 90;
    let trunk: Vec<_> = (0..=steps)
        .map(|step| {
            let at = step as f32 / steps as f32;
            // Rings, where old leaves were.
            let ring = (at * 17.0).fract();
            let wide = 0.135 + 0.12 * (1.0 - at).powi(6) + 0.035 * (1.0 - ring).powi(2);
            (Vec3::new(lean * at.powf(1.7), at * tall - 0.05, 0.0), wide)
        })
        .collect();
    builder.tube(&trunk, 24, |along, around, place| {
        let ring = (along * 17.0).fract();
        let grain = (around * TAU * 13.0 + wobble(place * 4.0) * 2.0).sin();
        let light = Vec3::new(0.42, 0.25, 0.12).lerp(Vec3::new(0.30, 0.155, 0.07), ring);
        let shade = if ring > 0.88 { 0.45 } else { 1.0 };
        (light * shade * (0.92 + 0.12 * grain), 0.015 * grain)
    });
    let top = trunk[steps].0;
    let shades = [
        Vec3::new(0.020, 0.120, 0.035),
        Vec3::new(0.080, 0.330, 0.035),
        Vec3::new(0.360, 0.600, 0.060),
    ];
    let count = 17;
    for index in 0..count {
        // Around the trunk, the ones at the back first.
        let turn = PI + (index as f32 + dice.between(-0.25, 0.25)) / count as f32 * TAU;
        let out = Vec3::new(turn.sin(), 0.0, -turn.cos() * 0.7);
        let rise = dice.between(0.15, 1.0);
        let long = dice.between(1.75, 2.35);
        let from = top + out * 0.06 + Vec3::Y * 0.05;
        let by = top + out * long * 0.55 + Vec3::Y * (0.35 + 0.85 * rise);
        let to = top + out * long * (1.0 - 0.12 * rise) + Vec3::Y * (-1.10 + 1.05 * rise);
        let line = limb(from, by, to, (0.040, 0.010), 30);
        let stem = Vec3::new(0.20, 0.34, 0.06);
        builder.tube(&line, 7, |_, _, _| (stem, 0.0));
        let leaflets = 46;
        for number in 0..leaflets * 2 {
            let along = 0.10 + 0.90 * (number / 2) as f32 / leaflets as f32;
            let place = bend(from, by, to, along);
            let ahead = (bend(from, by, to, (along + 0.02).min(1.0))
                - bend(from, by, to, along - 0.02))
            .normalize();
            let across = ahead.cross(Vec3::Y).normalize_or(Vec3::Z);
            let side = if number % 2 == 0 { across } else { -across };
            let up = side.cross(ahead);
            let up = if up.y < 0.0 { -up } else { up };
            // Short at both ends, longest before the middle.
            let size = (along * PI * 0.92 + 0.25).sin().max(0.12) * 0.62 * dice.between(0.88, 1.08);
            let way = (side * 0.85 + ahead * 0.62 - Vec3::Y * (0.38 + 0.25 * along)).normalize();
            let face = (up + Vec3::new(0.0, 0.2, 0.45) + side * 0.25).normalize();
            let front = out.z * 0.5 + 0.5;
            let bright =
                (0.22 + 0.34 * rise + 0.22 * front + 0.20 * along + dice.between(-0.10, 0.10))
                    .clamp(0.0, 1.0);
            let color = if bright < 0.5 {
                shades[0].lerp(shades[1], bright * 2.0)
            } else {
                shades[1].lerp(shades[2], bright * 2.0 - 1.0)
            };
            builder.leaf(place, way * size, face, 0.036, color);
        }
    }
    for (x, y, z) in [
        (-0.20, -0.22, 0.20),
        (0.16, -0.27, 0.24),
        (-0.02, -0.12, 0.34),
        (0.27, -0.10, 0.14),
        (-0.30, -0.06, 0.10),
    ] {
        let place = top + Vec3::new(x, y, z);
        let brown = Vec3::new(0.26, 0.115, 0.045);
        let rows = limb(
            place - Vec3::Y * 0.13,
            place,
            place + Vec3::Y * 0.13,
            (0.13, 0.13),
            14,
        );
        let round: Vec<_> = rows
            .iter()
            .map(|(at, wide)| {
                let up = (at.y - place.y) / 0.135;
                (*at, wide * (1.0 - up * up).max(0.0).sqrt())
            })
            .collect();
        builder.tube(&round, 18, |_, around, at| {
            let grain = (around * TAU * 9.0 + at.y * 30.0).sin();
            (brown * (0.9 + 0.2 * grain), 0.0)
        });
    }
}

fn bush(builder: &mut Builder) {
    let mut dice = Dice(1203);
    let mut all = Vec::new();
    for (x, y, z, size) in [
        (-0.55, 0.30, 0.0, 0.36),
        (0.52, 0.32, 0.0, 0.38),
        (0.0, 0.45, 0.0, 0.46),
        (-0.24, 0.26, 0.3, 0.33),
        (0.27, 0.25, 0.3, 0.32),
    ] {
        all.push(Crown {
            middle: Vec3::new(x, y, z),
            size: Vec3::new(1.05, 0.88, 0.9) * size,
            leaves: 420,
            long: 0.165,
            colors: SUMMER,
        });
    }
    crowns(builder, &mut dice, &all);
    // Flowers with five petals.
    for _ in 0..13 {
        let at = &all[(dice.roll() * 4.9) as usize];
        let mut way = dice.way();
        way.z = way.z.abs() + 0.35;
        way.y = way.y.abs();
        let way = way.normalize();
        let place = at.middle + way * at.size * 1.08 + Vec3::Z * 0.06;
        let color = if dice.roll() < 0.5 {
            Vec3::new(0.95, 0.36, 0.45)
        } else {
            Vec3::new(0.98, 0.90, 0.82)
        };
        for petal in 0..5 {
            let (sin, cos) = (petal as f32 / 5.0 * TAU).sin_cos();
            builder.leaf(
                place,
                Vec3::new(cos, sin, 0.15) * 0.062,
                Vec3::new(0.0, 0.3, 1.0),
                0.026,
                color,
            );
        }
        builder.stone(
            &mut dice,
            place + Vec3::Z * 0.02,
            Vec3::splat(0.034),
            Vec3::new(1.0, 0.62, 0.05),
        );
    }
}

const TIMBER: Vec3 = Vec3::new(0.150, 0.070, 0.032);
const WOOD: Vec3 = Vec3::new(0.42, 0.205, 0.075);

/// Straw in rows that lie over each other, on a slope that hangs from the
/// ridge. `low` is its lower edge, both from their left to their right end.
fn thatch(builder: &mut Builder, dice: &mut Dice, ridge: [Vec3; 2], low: [Vec3; 2], out: Vec3) {
    let rows = 9;
    // What is below the straw.
    let places = [low[0], low[1], ridge[0], ridge[1]].map(|place| place - out * 0.05);
    builder.grid(&places, &[Vec3::new(0.20, 0.075, 0.0); 4], 2);
    for row in 0..rows {
        let from = 1.0 - row as f32 / rows as f32;
        let wide = low[0].distance(low[1]);
        let straws = (wide * 330.0) as u32;
        for index in 0..straws {
            let across = (index as f32 + dice.roll()) / straws as f32;
            let at = |down: f32| {
                // Sags a little between the ends.
                let sag = (across * PI).sin() * 0.05;
                low[0]
                    .lerp(low[1], across)
                    .lerp(ridge[0].lerp(ridge[1], across), down)
                    - Vec3::Y * sag
            };
            // Bundles: straws next to each other end at the same height.
            let bundle = (across * wide * 5.2 + row as f32 * 0.5).floor();
            let inside = (across * wide * 5.2 + row as f32 * 0.5).fract();
            let uneven = ((bundle * 12.9 + row as f32 * 78.2).sin() * 43758.5)
                .fract()
                .abs();
            let round = (inside * PI).sin();
            let end = from
                - 1.0 / rows as f32 * (1.10 + 0.34 * uneven + 0.24 * round)
                - dice.between(0.0, 0.03);
            let thick = 0.055 + 0.075 * round;
            let top = at((from + 0.02).min(1.0)) + out * 0.02;
            let tip = at(end) + out * (thick + dice.between(-0.012, 0.012));
            let gold = Vec3::new(0.70, 0.43, 0.115);
            let old = Vec3::new(0.40, 0.235, 0.070);
            let color = old.lerp(
                gold,
                (0.30 + 0.45 * uneven + dice.between(-0.3, 0.4)).clamp(0.0, 1.0),
            );
            let side = (low[1] - low[0]).normalize();
            let half = side * dice.between(0.006, 0.011);
            let normal = out + side * (inside - 0.5) * 1.3;
            let ends = [
                (top - half, 0.42),
                (top + half, 0.42),
                (tip + half, 1.05),
                (tip - half, 1.05),
            ];
            let [a, b, c, d] =
                ends.map(|(place, light)| builder.point(place, normal, color * light));
            builder.sheet([a, b, c]);
            builder.sheet([a, c, d]);
        }
    }
}

/// A frame and glass. `turn` is where the wall faces.
fn window(builder: &mut Builder, dice: &mut Dice, place: Vec3, turn: Quat, size: Vec2) {
    let at = |x: f32, y: f32, z: f32| place + turn * Vec3::new(x, y, z);
    builder.block(
        at(0.0, 0.0, 0.0),
        Vec3::new(size.x, size.y, 0.06),
        turn,
        0.01,
        |place| {
            // Warm light behind it.
            Vec3::new(1.0, 0.60, 0.20).lerp(Vec3::new(1.0, 0.82, 0.42), 0.5 + place.y / size.y)
        },
    );
    let bar = 0.055;
    for (x, y, w, h) in [
        (0.0, size.y * 0.5, size.x + 0.18, 0.09),
        (0.0, -size.y * 0.5, size.x + 0.24, 0.10),
        (-size.x * 0.5, 0.0, 0.08, size.y),
        (size.x * 0.5, 0.0, 0.08, size.y),
        (0.0, 0.0, bar * 0.7, size.y),
        (0.0, 0.04, size.x, bar * 0.7),
    ] {
        builder.plank(
            dice,
            at(x, y, 0.05),
            Vec3::new(w, h, 0.09),
            turn,
            TIMBER * 1.3,
        );
    }
}

/// A cottage with a stone base, timber frame and a roof of straw.
fn cottage(builder: &mut Builder) {
    let mut dice = Dice(31337);
    let (wide, deep) = (4.1, 2.5);
    let (base, wall) = (0.50, 2.45);
    let front = deep * 0.5;
    let still = Quat::IDENTITY;
    let side = Quat::from_rotation_y(PI * 0.5);
    let plaster = |place: Vec3| {
        let stain = wobble(place * 2.6) * 0.5 + wobble(place * 9.0) * 0.3;
        let low = (0.35 - (place.y + 0.75)).clamp(0.0, 0.35);
        // Warmer on the side that lies in the shade.
        let color = if place.x > wide * 0.5 - 0.03 {
            Vec3::new(0.98, 0.62, 0.30)
        } else {
            Vec3::new(0.80, 0.62, 0.40)
        };
        color * (0.96 + 0.09 * stain - low * 0.7)
    };
    let middle = Vec3::Y * (base + (wall - base) * 0.5);
    builder.block(
        middle,
        Vec3::new(wide, wall - base, deep),
        still,
        0.02,
        plaster,
    );

    // Stones at the foot, in two rows, around the corner as well.
    let mortar = |_: Vec3| Vec3::new(0.13, 0.11, 0.095);
    builder.block(
        Vec3::Y * base * 0.5,
        Vec3::new(wide + 0.10, base, deep + 0.10),
        still,
        0.03,
        mortar,
    );
    for row in 0..3 {
        let y = 0.08 + row as f32 * 0.17;
        for (length, turn, away) in [(wide + 0.25, still, front), (deep + 0.25, side, wide * 0.5)] {
            let mut x = -length * 0.5;
            while x < length * 0.5 {
                let long = dice.between(0.20, 0.36);
                // None where the door is.
                if away == front && row > 0 && (x + long * 0.5).abs() < 0.72 {
                    x += long;
                    continue;
                }
                let place = turn * Vec3::new(x + long * 0.5, y, away + 0.05);
                let size = Vec3::new(long * 1.04, 0.19, 0.20);
                let size = if away == front {
                    size
                } else {
                    Vec3::new(size.z, size.y, size.x)
                };
                builder.stone(&mut dice, place, size, Vec3::new(0.33, 0.33, 0.35));
                x += long;
            }
        }
    }

    // The timber frame, on the front and on the side.
    let high = wall - base;
    for (length, turn, away, posts) in [
        (wide, still, front, vec![-1.0, -0.36, 0.34, 1.0]),
        (deep, side, wide * 0.5, vec![-1.0, 0.0, 1.0]),
    ] {
        let mut beam = |x: f32, y: f32, size: Vec2, lean: f32| {
            let place = turn * Vec3::new(x, y, away + 0.02);
            let turn = turn * Quat::from_rotation_z(lean);
            builder.plank(
                &mut dice,
                place,
                Vec3::new(size.x, size.y, 0.13),
                turn,
                TIMBER,
            );
        };
        for post in &posts {
            beam(
                post * length * 0.5,
                base + high * 0.5,
                Vec2::new(0.16, high),
                0.0,
            );
        }
        for y in [base + 0.05, wall - 0.05] {
            beam(0.0, y, Vec2::new(length + 0.22, 0.17), 0.0);
        }
        // Braces in the outer fields.
        let field = length * 0.5 * (posts[1] + 1.0);
        if away != front {
            for sign in [-1.0, 1.0] {
                let long = (field * field + high * high).sqrt() - 0.12;
                let x = sign * (length * 0.5 - field * 0.5);
                beam(
                    x,
                    base + high * 0.5,
                    Vec2::new(0.11, long),
                    sign * (field / high).atan(),
                );
            }
        }
    }

    // The side under the roof, of boards.
    let peak = 4.05;
    let half = deep * 0.5;
    let boards = 13;
    for board in 0..boards {
        let z = (board as f32 + 0.5) / boards as f32 * 2.0 - 1.0;
        let tall = peak - (peak - 2.20) * z.abs() * half / (half + 0.42) - wall - 0.04;
        let place = Vec3::new(wide * 0.5 - 0.02, wall + tall * 0.5, z * half);
        let size = Vec3::new(0.08, tall.max(0.05), deep / boards as f32 * 0.98);
        builder.plank(&mut dice, place, size, still, WOOD * 0.85);
    }

    // The door, with steps in front.
    let x = -0.02;
    let door = Vec2::new(0.80, 1.42);
    for (y, size) in [
        (0.10, Vec3::new(1.35, 0.20, 0.66)),
        (0.28, Vec3::new(1.12, 0.18, 0.38)),
    ] {
        let look = |place: Vec3| Vec3::new(0.34, 0.33, 0.33) * (0.95 + 0.12 * wobble(place * 9.0));
        builder.block(
            Vec3::new(x, y, front + size.z * 0.5),
            size,
            still,
            0.045,
            look,
        );
    }
    let foot = 0.36;
    let _ = door;
    builder.parts.push(Part {
        model: "door",
        foot: Vec3::new(x, foot - 0.02, front + 0.06),
        turn: 0.0,
        height: 1.72,
        paint: Vec3::new(0.72, 0.66, 0.62),
    });
    for x in [-1.36, 1.36] {
        builder.parts.push(Part {
            model: "window",
            foot: Vec3::new(x, 0.80, front + 0.07),
            turn: 0.0,
            height: 1.22,
            paint: Vec3::new(0.80, 0.72, 0.66),
        });
    }
    window(
        builder,
        &mut dice,
        Vec3::new(wide * 0.5 + 0.03, 3.02, 0.0),
        side,
        Vec2::new(0.42, 0.42),
    );

    // The chimney stands behind the ridge.
    let stack = Vec3::new(-1.05, 3.97, -0.25);
    builder.block(stack, Vec3::new(0.46, 1.5, 0.46), still, 0.03, mortar);
    for row in 0..9 {
        for (turn, away) in [(still, 0.23), (side, 0.23)] {
            for column in 0..2 {
                let x = (column as f32 - 0.5) * 0.24 + if row % 2 == 0 { 0.035 } else { -0.035 };
                let place = stack + turn * Vec3::new(x, row as f32 * 0.155 - 0.56, away);
                let size = turn * Vec3::new(0.25, 0.165, 0.12);
                builder.stone(&mut dice, place, size.abs(), Vec3::new(0.40, 0.30, 0.26));
            }
        }
    }
    let cap = |place: Vec3| Vec3::new(0.26, 0.25, 0.26) * (0.95 + 0.1 * wobble(place * 9.0));
    builder.block(
        stack + Vec3::Y * 0.80,
        Vec3::new(0.62, 0.12, 0.62),
        still,
        0.04,
        cap,
    );

    // The roof reaches far over the walls.
    let over = 0.38;
    let (left, right) = (-wide * 0.5 - over, wide * 0.5 + over);
    let eaves = (2.20, half + 0.42);
    let slope = Vec3::new(0.0, eaves.1, peak - eaves.0).normalize();
    for sign in [1.0, -1.0] {
        let ridge = [
            Vec3::new(left + 0.1, peak + 0.06, 0.0),
            Vec3::new(right - 0.1, peak + 0.06, 0.0),
        ];
        let low = [
            Vec3::new(left, eaves.0, eaves.1 * sign),
            Vec3::new(right, eaves.0, eaves.1 * sign),
        ];
        thatch(
            builder,
            &mut dice,
            ridge,
            low,
            Vec3::new(0.0, slope.y, slope.z * sign),
        );
        // Boards along the edge of the roof.
        for x in [left + 0.10, right - 0.06] {
            let (from, to) = (
                Vec3::new(x, eaves.0 - 0.10, eaves.1 * sign),
                Vec3::new(x, peak + 0.10, -0.12 * sign),
            );
            let turn = Quat::from_rotation_arc(Vec3::Y, (to - from).normalize());
            let size = Vec3::new(0.09, from.distance(to), 0.19);
            builder.plank(&mut dice, (from + to) * 0.5, size, turn, TIMBER * 1.4);
        }
    }
    // A thick bundle on the ridge, held by crossed sticks.
    for index in 0..2600 {
        let x = dice.between(left + 0.04, right - 0.04);
        let turn = dice.between(-1.25, 1.25);
        let out = Vec3::new(0.0, turn.cos(), turn.sin());
        let place = Vec3::new(x, peak + 0.0, 0.0) + out * dice.between(0.13, 0.19);
        let along = Vec3::new(
            0.10 * if index % 2 == 0 { 1.0 } else { -1.0 },
            -0.07,
            0.10 * turn.signum(),
        );
        let gold = Vec3::new(0.40, 0.23, 0.065).lerp(Vec3::new(0.78, 0.49, 0.14), dice.roll());
        builder.leaf(place, along * 1.7, out, 0.011, gold);
    }
    let mut x = left + 0.35;
    while x < right - 0.2 {
        for lean in [-0.55, 0.55] {
            let turn = Quat::from_rotation_x(0.72) * Quat::from_rotation_z(lean);
            let place = Vec3::new(x, peak + 0.03, 0.31);
            builder.plank(
                &mut dice,
                place,
                Vec3::new(0.05, 0.62, 0.05),
                turn,
                TIMBER * 1.7,
            );
        }
        x += 0.62;
    }
    // Ivy climbs up at the corner.
    for index in 0..620 {
        let up = dice.roll();
        let reach = 0.62 * (1.0 - up).powf(0.7) + 0.10;
        let place = Vec3::new(
            -wide * 0.5 - 0.05 + dice.roll() * reach + 0.06 * (up * 14.0).sin(),
            0.05 + up * 1.85,
            front + dice.between(0.10, 0.20),
        );
        let along = Vec3::new(dice.between(-0.8, 0.8), dice.between(-1.0, 0.1), 0.25).normalize();
        let color = DEEP[0].lerp(
            DEEP[2],
            (0.25 + 0.5 * up + dice.between(-0.25, 0.35)).clamp(0.0, 1.0),
        );
        let long = if index % 5 == 0 { 0.17 } else { 0.125 };
        builder.leaf(place, along * long, Vec3::new(0.0, 0.4, 1.0), 0.052, color);
    }
}

type Thing = (&'static str, fn(&mut Builder), f32, f32);

/// What is built, how far it is turned, and how far the camera looks down.
const THINGS: [Thing; 7] = [
    ("hut", cottage, -0.30, 0.16),
    ("tree", old_tree, 0.0, 0.06),
    ("leafy", leafy_tree, 0.0, 0.06),
    ("pine", pine_tree, 0.0, 0.10),
    (
        "palm",
        |builder| palm_tree(builder, 5, 0.75, 3.9),
        0.0,
        0.04,
    ),
    (
        "palm_back",
        |builder| palm_tree(builder, 99, -0.55, 3.2),
        0.0,
        0.04,
    ),
    ("bush", bush, 0.0, 0.10),
];

/// Puts a model into the scene, and its corners into `points`.
fn add_part(
    app: &mut App,
    loaded: &mut Vec<&str>,
    part: &Part,
    turn: Quat,
    points: &mut Vec<Vec3>,
) -> Entity {
    let name = format!("part {}", part.model);
    let world = &mut app.world;
    if !loaded.contains(&part.model) {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/models");
        let path = std::path::Path::new(path).join(format!("{}.glb", part.model));
        let bytes = std::fs::read(&path).expect("cannot read the model");
        real_runtime::add_model(world, &name, &bytes).expect("the model cannot be used");
        loaded.push(part.model);
    }
    let description = SceneEntity {
        prefab: Some(name),
        ..Default::default()
    };
    let root = spawn_one(world, &description).expect("the model cannot be used");
    app.update_transforms();
    let world = &mut app.world;
    let mut family = vec![root];
    let mut corners = Vec::new();
    let mut index = 0;
    while index < family.len() {
        let entity = family[index];
        index += 1;
        if let Some(children) = world.get::<Children>(entity) {
            family.extend(children.iter());
        }
        let (Some(shown), Some(place)) = (
            world.get::<MeshRenderer>(entity).copied(),
            world.get::<GlobalTransform>(entity).copied(),
        ) else {
            continue;
        };
        let mesh = world.resource::<Assets<Mesh>>().get(shown.mesh).unwrap();
        let place = |vertex: &Vertex| place.0.transform_point3(vertex.position.into());
        corners.extend(mesh.vertices.iter().map(place));
        let mut all = world.resource_mut::<Assets<Material>>();
        let mut painted = all.get(shown.material).unwrap().clone();
        painted.color *= part.paint.extend(1.0);
        let painted = all.add(painted);
        world.get_mut::<MeshRenderer>(entity).unwrap().material = painted;
    }
    let low = corners.iter().copied().reduce(Vec3::min).unwrap();
    let high = corners.iter().copied().reduce(Vec3::max).unwrap();
    let scale = part.height / (high.y - low.y);
    let middle = Vec3::new((low.x + high.x) * 0.5, low.y, (low.z + high.z) * 0.5);
    let standing = turn * Quat::from_rotation_y(part.turn);
    let moved = turn * part.foot - standing * middle * scale;
    points.extend(
        corners
            .iter()
            .map(|corner| standing * *corner * scale + moved),
    );
    let mut place = world.get_mut::<Transform>(root).unwrap();
    place.translation = standing * place.translation * scale + moved;
    place.rotation = standing * place.rotation;
    place.scale *= scale;
    root
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (folder, wanted) = arguments
        .split_first()
        .expect("bake_scenery <folder> [name...]");
    std::fs::create_dir_all(folder).expect("cannot make the folder");
    let mut app = App::new();
    app.add_plugin(real_runtime::plugin);
    let world = &mut app.world;
    let mut environment = world.resource_mut::<Environment>();
    environment.fog_density = 0.0;
    environment.shadow_distance = 45.0;
    environment.shadow_resolution = 8192;
    environment.ambient_occlusion = 1.0;
    environment.ambient_occlusion_radius = 0.3;
    environment.ambient *= 1.35;
    world.resource_mut::<Quality>().level = QualityLevel::Ultra;
    world.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(-1.2, 1.7, 2.3).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let material = Material::lit(Vec4::ONE).metallic_roughness(0.0, 0.85);
    let material = world.resource_mut::<Assets<Material>>().add(material);
    let mut renderer =
        pollster::block_on(Renderer::headless(false)).expect("no graphics card available");
    let mut loaded = Vec::new();
    for (name, build, turn, pitch) in THINGS {
        if !wanted.is_empty() && !wanted.iter().any(|wanted| wanted == name) {
            continue;
        }
        let mut builder = Builder::default();
        build(&mut builder);
        let turn = Quat::from_rotation_x(pitch) * Quat::from_rotation_y(turn);
        let mut shown = Vec::new();
        let mut points: Vec<Vec3> = builder
            .mesh
            .vertices
            .iter()
            .map(|vertex| turn * Vec3::from(vertex.position))
            .collect();
        for part in &builder.parts {
            shown.push(add_part(&mut app, &mut loaded, part, turn, &mut points));
        }
        let (low, high) = points.into_iter().fold(
            (Vec3::INFINITY, Vec3::NEG_INFINITY),
            |(low, high), point| (low.min(point), high.max(point)),
        );
        let edge = 0.1;
        let size = high - low + 2.0 * edge;
        let pixels = [size.x, size.y].map(|side| (side * DENSITY / 2.0).ceil() as u32 * 2);
        let world = &mut app.world;
        let triangles = builder.mesh.indices.len() / 3;
        let mesh = world.resource_mut::<Assets<Mesh>>().add(builder.mesh);
        shown.push(
            world
                .spawn((
                    MeshRenderer { mesh, material },
                    Transform::default().with_rotation(turn),
                ))
                .id(),
        );
        let middle = ((low + high) * 0.5).with_z(20.0);
        let camera = world
            .spawn((
                Camera::orthographic(pixels[1] as f32 / DENSITY),
                Transform::from_translation(middle),
            ))
            .id();
        app.update_transforms();
        let world = &mut app.world;
        let size = (pixels[0], pixels[1]);
        cut_out(&mut renderer, world, camera, size)
            .save(format!("{folder}/{name}.png"))
            .expect("could not save the picture");
        normals(&mut renderer, world, camera, size)
            .save(format!("{folder}/{name}_normal.png"))
            .expect("could not save the picture");
        for entity in shown {
            world.despawn(entity);
        }
        world.despawn(camera);
        println!(
            "{name}: {} x {} pixels, {triangles} triangles",
            size.0, size.1
        );
    }
}
