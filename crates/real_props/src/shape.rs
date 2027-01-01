//! Puts meshes together from boards, stones and round things. The same calls
//! make the fine mesh, with soft edges and a place in a drawn picture, and the
//! one with few flat facets.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use real_engine::dice::Dice;
use real_engine::prelude::*;
use real_engine::render::Vertex;
use serde::{Deserialize, Serialize};

/// What a face is covered with. Each is one material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Skin {
    /// With drawn grain, along the length of a board.
    Wood,
    /// With drawn cracks and spots.
    Stone,
    /// Raw stone, with large cracks.
    Rock,
    /// Dull metal with dents.
    Iron,
    /// Bright metal, for coins and fittings.
    Gold,
    /// Smooth paint and plastic.
    Paint,
    /// Grass, cloth, rope and skin.
    Soft,
    Ice,
    Glass,
    /// Embers.
    Glow,
    /// The warm light behind a window.
    Lamp,
    /// A whole wall of hewn stones, drawn with their heights.
    Bricks,
    /// The same of raw stones.
    Boulders,
    /// A floor of slabs.
    Paving,
    /// Boards side by side.
    Boards,
    /// Strips with strands of hair on them.
    Hair,
    /// Locks covered with hairs, drawn in layers like fur.
    Strands,
}

impl Skin {
    /// Whether a picture shows its stones and boards, and not the mesh.
    pub fn is_drawn(self) -> bool {
        matches!(
            self,
            Self::Bricks | Self::Boulders | Self::Paving | Self::Boards
        )
    }
}

pub const SKINS: usize = 17;

/// In the order of their numbers.
pub const ALL: [Skin; SKINS] = [
    Skin::Wood,
    Skin::Stone,
    Skin::Rock,
    Skin::Iron,
    Skin::Gold,
    Skin::Paint,
    Skin::Soft,
    Skin::Ice,
    Skin::Glass,
    Skin::Glow,
    Skin::Lamp,
    Skin::Bricks,
    Skin::Boulders,
    Skin::Paving,
    Skin::Boards,
    Skin::Hair,
    Skin::Strands,
];

/// How many kinds of strips are beside each other in the picture of hair.
pub const HAIR_COLUMNS: usize = 4;

/// How many meters one of the drawn pictures covers.
const PICTURE: f32 = 1.0;

/// The colors of a board or a stone.
#[derive(Clone, Copy)]
pub struct Tone {
    pub skin: Skin,
    pub color: Vec3,
    /// How much lighter its edges are, where it is worn.
    pub edge: f32,
    /// How much its ends differ, where wood is cut.
    pub end: f32,
}

/// A place on a sheet, where it faces there, and the ways across and along it.
type Spot = (Vec3, Vec3, Vec3, Vec3);

impl Tone {
    pub fn new(skin: Skin, color: Vec3) -> Self {
        Self {
            skin,
            color,
            edge: 0.22,
            end: 0.0,
        }
    }

    pub fn edge(self, edge: f32) -> Self {
        Self { edge, ..self }
    }

    pub fn lit(self, by: f32) -> Self {
        Self {
            color: self.color * by,
            ..self
        }
    }
}

pub struct Shape {
    pub fine: bool,
    pub meshes: [Mesh; SKINS],
    pub dice: Dice,
}

pub fn bytes(color: Vec3) -> [u8; 4] {
    let [r, g, b] = (color.clamp(Vec3::ZERO, Vec3::ONE) * 255.0 + 0.5).to_array();
    [r as u8, g as u8, b as u8, 255]
}

/// The same for places that are as good as the same.
fn spot(place: Vec3) -> [i32; 3] {
    (place * 8000.0).round().as_ivec3().to_array()
}

/// A face with four corners: where they are, in the picture, and their color.
pub struct Face {
    pub corners: [(Vec3, Vec2, Vec3); 4],
}

/// Leaves out vertices that no triangle uses.
fn tidy(mesh: &mut Mesh) {
    let mut own = vec![u32::MAX; mesh.vertices.len()];
    let mut kept = Vec::new();
    for index in &mut mesh.indices {
        let new = &mut own[*index as usize];
        if *new == u32::MAX {
            *new = kept.len() as u32;
            kept.push(mesh.vertices[*index as usize]);
        }
        *index = *new;
    }
    mesh.vertices = kept;
}

/// Smooth and random, from -1 to 1, about one hill to a meter.
pub fn noise(at: Vec3) -> f32 {
    let hash = |cell: Vec3| -> f32 {
        let [x, y, z] = cell.as_ivec3().to_array();
        let mut mixed = (x as u32).wrapping_mul(0x8DA6_B343)
            ^ (y as u32).wrapping_mul(0xD816_3841)
            ^ (z as u32).wrapping_mul(0xCB1A_B31F);
        mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x2C1B_3C6D);
        mixed = (mixed ^ (mixed >> 12)).wrapping_mul(0x297A_2D39);
        ((mixed ^ (mixed >> 15)) & 0xFFFF) as f32 / 32767.5 - 1.0
    };
    let cell = at.floor();
    let part = at - cell;
    let part = part * part * (Vec3::splat(3.0) - part * 2.0);
    let mut sum = 0.0;
    for corner in 0..8 {
        let side = |bit: u32| (corner >> bit & 1) as f32;
        let side = Vec3::new(side(0), side(1), side(2));
        let near = Vec3::ONE - (side - part).abs();
        sum += hash(cell + side) * near.x * near.y * near.z;
    }
    sum
}

impl Shape {
    pub fn new(fine: bool, seed: u32) -> Self {
        Self {
            fine,
            meshes: Default::default(),
            dice: Dice::new(seed),
        }
    }

    /// How finely something is divided in this version.
    pub fn many(&self, fine: usize, plain: usize) -> usize {
        if self.fine {
            fine
        } else {
            plain
        }
    }

    /// Adds faces that belong together. Where they meet they look round, but
    /// large faces keep flat, so narrow ones between them look like soft edges.
    pub fn faces(&mut self, skin: Skin, faces: &[Face]) {
        let mut normals: HashMap<[i32; 3], Vec3> = HashMap::new();
        for face in faces {
            let [a, b, c, d] = face.corners.map(|corner| corner.0);
            // As long as the face is large.
            let normal = (c - a).cross(d - b);
            for (index, corner) in [a, b, c, d].into_iter().enumerate() {
                // Fans have the same corner twice.
                if index == 0 || corner != face.corners[index - 1].0 {
                    *normals.entry(spot(corner)).or_default() += normal;
                }
            }
        }
        let mesh = &mut self.meshes[skin as usize];
        type Key = ([i32; 3], [i32; 2], [u8; 4]);
        let mut known: HashMap<Key, u32> = HashMap::new();
        for face in faces {
            let [a, b, c, d] = face.corners.map(|(place, uv, color)| {
                let color = bytes(color);
                let key = (
                    spot(place),
                    (uv * 4000.0).round().as_ivec2().to_array(),
                    color,
                );
                *known.entry(key).or_insert_with(|| {
                    let normal = normals[&spot(place)].normalize_or(Vec3::Y);
                    let mut vertex = Vertex::new(place, normal, uv);
                    vertex.color = color;
                    mesh.vertices.push(vertex);
                    mesh.vertices.len() as u32 - 1
                })
            });
            for three in [[a, b, c], [a, c, d]] {
                let [x, y, z] = three.map(|at| Vec3::from(mesh.vertices[at as usize].position));
                if (y - x).cross(z - x).length_squared() > 1e-16 {
                    mesh.indices.extend(three);
                }
            }
        }
    }

    /// A long piece with soft edges. In its own space it lies along X, `size`
    /// is its length, height and depth, and `place` says where each of its
    /// points comes, which can also bend it. The grain runs along it.
    pub fn board(&mut self, size: Vec3, steps: usize, tone: Tone, place: impl Fn(Vec3) -> Vec3) {
        let half = size * 0.5;
        let shift = Vec2::new(self.dice.roll(), self.dice.roll());
        let steps = steps.max(1);
        let soft = match self.fine {
            true => (half.min_element() * 0.42).min(0.028),
            false => 0.0,
        };
        // Around it: the corners of a rectangle, cut off when they are soft.
        let ring: Vec<Vec2> = match self.fine {
            true => [
                (-1.0, -1.0, 0.0, 1.0),
                (-1.0, -1.0, 1.0, 0.0),
                (1.0, -1.0, 1.0, 0.0),
                (1.0, -1.0, 0.0, 1.0),
                (1.0, 1.0, 0.0, 1.0),
                (1.0, 1.0, 1.0, 0.0),
                (-1.0, 1.0, 1.0, 0.0),
                (-1.0, 1.0, 0.0, 1.0),
            ]
            .map(|(y, z, less_y, less_z): (f32, f32, f32, f32)| {
                Vec2::new(y * (half.y - less_y * soft), z * (half.z - less_z * soft))
            })
            .into(),
            false => vec![
                Vec2::new(-half.y, -half.z),
                Vec2::new(half.y, -half.z),
                Vec2::new(half.y, half.z),
                Vec2::new(-half.y, half.z),
            ],
        };
        let sides = ring.len();
        let mut around = vec![0.0];
        for side in 0..sides {
            let next = ring[side].distance(ring[(side + 1) % sides]);
            around.push(around[side] + next);
        }
        let worn = tone.color * (1.0 + tone.edge);
        let cut = tone.color * (1.0 + tone.end);
        // Places along it. The ends are a little smaller, for their edge.
        let mut rows: Vec<(f32, f32)> = (0..=steps)
            .map(|step| {
                let x = -half.x + soft + (size.x - 2.0 * soft) * step as f32 / steps as f32;
                (x, 0.0)
            })
            .collect();
        if soft > 0.0 {
            rows.insert(0, (-half.x, soft));
            rows.push((half.x, soft));
        }
        let at = |(x, less): (f32, f32), side: usize| {
            let shrink = Vec2::new(1.0 - less / half.y, 1.0 - less / half.z);
            let point = ring[side % sides] * shrink.max(Vec2::ZERO);
            place(Vec3::new(x, point.x, point.y))
        };
        let uv = |x: f32, side: usize| shift + Vec2::new(x, around[side]) / PICTURE;
        let mut faces = Vec::new();
        for (row, pair) in rows.windows(2).enumerate() {
            let at_end = soft > 0.0 && (row == 0 || row + 2 == rows.len());
            for side in 0..sides {
                let is_edge = self.fine && side % 2 == 0;
                let color = if is_edge || at_end { worn } else { tone.color };
                faces.push(Face {
                    corners: [
                        (at(pair[0], side), uv(pair[0].0, side), color),
                        (at(pair[1], side), uv(pair[1].0, side), color),
                        (at(pair[1], side + 1), uv(pair[1].0, side + 1), color),
                        (at(pair[0], side + 1), uv(pair[0].0, side + 1), color),
                    ],
                });
            }
        }
        for (row, turned) in [(rows[0], false), (rows[rows.len() - 1], true)] {
            // Across the grain, a small part of the picture is enough.
            let corner = |side: usize| {
                let place = at(row, side);
                (place, shift + ring[side] * 0.35 / PICTURE, cut)
            };
            for first in (1..sides - 1).step_by(2) {
                let mut corners = [
                    corner(0),
                    corner(first),
                    corner(first + 1),
                    corner((first + 2).min(sides - 1)),
                ];
                if turned {
                    corners.reverse();
                }
                faces.push(Face { corners });
            }
        }
        // They were put together looking inward.
        faces.iter_mut().for_each(|face| face.corners.reverse());
        self.turn_out(&mut faces, &place);
        self.faces(tone.skin, &faces);
    }

    /// A board can be bent so that its inside is outside.
    fn turn_out(&self, faces: &mut [Face], place: &impl Fn(Vec3) -> Vec3) {
        let middle = place(Vec3::ZERO);
        let step = 1e-3;
        let [x, y, z] = [Vec3::X, Vec3::Y, Vec3::Z].map(|way| place(way * step) - middle);
        if x.cross(y).dot(z) < 0.0 {
            faces.iter_mut().for_each(|face| face.corners.reverse());
        }
    }

    /// A straight board around `middle`, turned from lying along X, not quite
    /// even as if made by hand.
    pub fn plank(&mut self, middle: Vec3, size: Vec3, turn: Quat, tone: Tone) {
        let (uneven, bow) = (size.y.min(size.z) * 0.10, size.y * 0.05);
        let corners: [Vec3; 8] = std::array::from_fn(|_| self.dice.way() * uneven);
        let bow = self.dice.about(bow);
        let light = 1.0 + self.dice.about(0.10);
        let steps = self.many(2, 1);
        self.board(size, steps, tone.lit(light), |at| {
            let part = at / size + Vec3::splat(0.5);
            let mut moved = at + Vec3::Y * bow * (1.0 - (2.0 * part.x - 1.0).powi(2));
            for (corner, off) in corners.iter().enumerate() {
                let side = |bit: usize, part: f32| match corner >> bit & 1 {
                    0 => 1.0 - part,
                    _ => part,
                };
                moved += *off * side(0, part.x) * side(1, part.y) * side(2, part.z);
            }
            middle + turn * moved
        });
    }

    /// A board that broke off at its far end (positive X), which ends in
    /// splinters.
    pub fn broken_plank(&mut self, middle: Vec3, size: Vec3, turn: Quat, left: f32, tone: Tone) {
        let long = size.x * left.clamp(0.1, 1.0);
        let start = middle - turn * Vec3::X * size.x * 0.5;
        let splinters = self.many(4, 2);
        let wide = size.z / splinters as f32;
        for index in 0..splinters {
            let own = long * self.dice.between(0.72, 1.08);
            let light = 1.0 + self.dice.about(0.07);
            let slant = self.dice.about(0.45);
            let z = -size.z * 0.5 + wide * (index as f32 + 0.5);
            let one = Tone {
                // Fresh wood where it broke.
                end: 0.7,
                ..tone.lit(light)
            };
            let steps = self.many(2, 1);
            self.board(Vec3::new(own, size.y, wide * 1.01), steps, one, |at| {
                let part = (at.x / own + 0.5).clamp(0.0, 1.0);
                // Thin towards where it broke.
                let thin = 1.0 - 0.62 * (part * 3.2 - 2.2).max(0.0);
                let slanted = part.powi(3) * slant * at.z;
                let local = Vec3::new(
                    at.x + own * 0.5 + slanted,
                    at.y * thin,
                    z + at.z * thin + slant * 0.1 * wide * part.powi(4),
                );
                start + turn * local
            });
        }
    }

    /// Turned like on a potter's wheel: places along `up` with a distance from
    /// it. The color is given by row and side.
    pub fn turned(
        &mut self,
        foot: Vec3,
        turn: Quat,
        line: &[(f32, f32)],
        sides: usize,
        skin: Skin,
        color: impl Fn(usize, usize) -> Vec3,
    ) {
        self.lathe(line, sides, skin, color, |up, out| {
            foot + turn * Vec3::new(out.x, up, out.y)
        });
    }

    /// Like [`Self::turned`], for things that are not quite round: `place` gets
    /// the height and where it is around that.
    pub fn lathe(
        &mut self,
        line: &[(f32, f32)],
        sides: usize,
        skin: Skin,
        color: impl Fn(usize, usize) -> Vec3,
        place: impl Fn(f32, Vec2) -> Vec3,
    ) {
        let widest = line.iter().fold(0.0f32, |most, (_, out)| most.max(*out));
        let times = (widest * TAU / PICTURE).round().max(1.0);
        let shift = self.dice.roll();
        let mut long = vec![0.0];
        for pair in line.windows(2) {
            let way = Vec2::new(pair[1].0 - pair[0].0, pair[1].1 - pair[0].1).length();
            long.push(long[long.len() - 1] + way);
        }
        // Grain runs along pieces of wood, so along the height.
        let at = |row: usize, side: usize| {
            let turn = (side % sides) as f32 / sides as f32 * TAU;
            let (up, out) = line[row];
            let uv = Vec2::new(
                shift + long[row] / PICTURE,
                side as f32 / sides as f32 * times,
            );
            (place(up, Vec2::new(turn.cos(), turn.sin()) * out), uv)
        };
        let mut faces = Vec::new();
        for row in 0..line.len() - 1 {
            for side in 0..sides {
                let color = color(row, side);
                let corners = [
                    at(row, side),
                    at(row + 1, side),
                    at(row + 1, side + 1),
                    at(row, side + 1),
                ];
                faces.push(Face {
                    corners: corners.map(|(place, uv)| (place, uv, color)),
                });
            }
        }
        self.faces(skin, &faces);
    }

    /// Something round along a line of places with a radius, closed at its ends.
    pub fn tube(
        &mut self,
        line: &[(Vec3, f32)],
        sides: usize,
        skin: Skin,
        color: impl Fn(usize) -> Vec3,
    ) {
        let mut right = Vec3::ZERO;
        let mut rings = Vec::new();
        for (index, &(middle, radius)) in line.iter().enumerate() {
            let before = line[index.saturating_sub(1)].0;
            let ahead = (line[(index + 1).min(line.len() - 1)].0 - before).normalize_or(Vec3::Y);
            if index == 0 {
                right = ahead.any_orthonormal_vector();
            }
            right = (right - ahead * right.dot(ahead)).normalize_or(Vec3::X);
            rings.push((middle, radius, right, right.cross(ahead)));
        }
        let mut long = 0.0;
        let mut faces = Vec::new();
        let at = |ring: &(Vec3, f32, Vec3, Vec3), side: usize| {
            let turn = (side % sides) as f32 / sides as f32 * TAU;
            ring.0 + (ring.2 * turn.cos() + ring.3 * turn.sin()) * ring.1
        };
        for (row, pair) in rings.windows(2).enumerate() {
            let next = long + pair[0].0.distance(pair[1].0);
            let color = color(row);
            for side in 0..sides {
                let uv = |long: f32, side: usize| {
                    let times = (pair[0].1 * TAU / PICTURE).max(0.05);
                    Vec2::new(long / PICTURE, side as f32 / sides as f32 * times)
                };
                faces.push(Face {
                    corners: [
                        (at(&pair[0], side), uv(long, side), color),
                        (at(&pair[1], side), uv(next, side), color),
                        (at(&pair[1], side + 1), uv(next, side + 1), color),
                        (at(&pair[0], side + 1), uv(long, side + 1), color),
                    ],
                });
            }
            long = next;
        }
        for (ring, row, turned) in [(&rings[0], 0, false), (&rings[rings.len() - 1], 1, true)] {
            if ring.1 < 1e-4 {
                continue;
            }
            let color = color(if row == 0 { 0 } else { rings.len() - 2 });
            for side in 0..sides {
                let corner = |side: usize| (at(ring, side), Vec2::ZERO, color);
                let middle = (ring.0, Vec2::ZERO, color);
                let mut corners = [middle, corner(side), corner(side + 1), corner(side + 1)];
                if turned {
                    corners = [middle, corner(side + 1), corner(side), corner(side)];
                }
                faces.push(Face { corners });
            }
        }
        self.faces(skin, &faces);
    }

    /// A thin sheet with soft edges, such as leather or cloth. `at` says where
    /// each place of it is, both ways from 0 to 1, and `color` is told whether
    /// it is the side that looks out. With `round` it closes the first way.
    pub fn sheet(
        &mut self,
        (across, along): (usize, usize),
        round: bool,
        thick: f32,
        skin: Skin,
        at: impl Fn(f32, f32) -> Vec3,
        color: impl Fn(Vec3, bool) -> Vec3,
    ) {
        let part = |step: usize, steps: usize| step as f32 / steps as f32;
        // Its middle, and the directions to its outer side, across and along.
        let spot = |u: usize, v: usize| {
            let u = if round { u % across } else { u };
            let (u, v) = (part(u, across), part(v, along));
            let near = |value: f32| ((value - 0.01).max(0.0), (value + 0.01).min(1.0));
            let (left, right) = if round { (u - 0.01, u + 0.01) } else { near(u) };
            let (up, down) = near(v);
            // At a tip, such as the top of a cap, all places across are one.
            let aside = v.clamp(0.02, 0.98);
            let right = at(right, aside) - at(left, aside);
            let down = at(u, down) - at(u, up);
            let out = right.cross(down).normalize_or(Vec3::Y);
            (
                at(u, v),
                out,
                right.normalize_or(Vec3::X),
                down.normalize_or(Vec3::Y),
            )
        };
        let mut faces = Vec::new();
        let mut add = |corners: [Vec3; 4], out: Vec3, color: Vec3| {
            let [a, b, c, d] = corners;
            if a.distance_squared(c) < 1e-10 || b.distance_squared(d) < 1e-10 {
                return;
            }
            let uv = |at: Vec3| Vec2::new(at.x + at.y, at.z + at.y) / PICTURE;
            let mut corners = [a, b, c, d].map(|at| (at, uv(at), color));
            if (c - a).cross(d - b).dot(out) < 0.0 {
                corners.reverse();
            }
            // Fans want their double corner side by side, not at both ends.
            if corners[0].0.distance_squared(corners[3].0) < 1e-10 {
                corners.rotate_left(1);
            }
            faces.push(Face { corners });
        };
        for u in 0..across {
            for v in 0..along {
                let four =
                    [(u, v), (u + 1, v), (u + 1, v + 1), (u, v + 1)].map(|(u, v)| spot(u, v));
                for sign in [1.0, -1.0] {
                    let corners = four.map(|(at, out, ..)| at + out * thick * sign);
                    let middle = (corners[0] + corners[2]) * 0.5;
                    add(corners, four[0].1 * sign, color(middle, sign > 0.0));
                }
            }
        }
        let mut rim = |a: (usize, usize), b: (usize, usize), out: &dyn Fn(&Spot) -> Vec3| {
            let (a, b) = (spot(a.0, a.1), spot(b.0, b.1));
            for sign in [1.0, -1.0] {
                let side = |spot: &Spot| spot.0 + spot.1 * thick * sign;
                let edge = |spot: &Spot| spot.0 + out(spot) * thick * 0.8;
                let corners = [side(&a), side(&b), edge(&b), edge(&a)];
                add(corners, out(&a) + a.1 * sign * 0.5, color(a.0, true));
            }
        };
        for u in 0..across {
            rim((u, 0), (u + 1, 0), &|spot| -spot.3);
            rim((u, along), (u + 1, along), &|spot| spot.3);
        }
        for v in 0..if round { 0 } else { along } {
            rim((0, v), (0, v + 1), &|spot| -spot.2);
            rim((across, v), (across, v + 1), &|spot| spot.2);
        }
        self.faces(skin, &faces);
    }

    pub fn ball(&mut self, middle: Vec3, size: Vec3, detail: usize, skin: Skin, color: Vec3) {
        let rows = detail.max(3);
        let line: Vec<(f32, f32)> = (0..=rows)
            .map(|row| {
                let up = row as f32 / rows as f32 * PI;
                (-up.cos(), up.sin())
            })
            .collect();
        self.lathe(
            &line,
            rows * 2,
            skin,
            |_, _| color,
            |up, out| middle + Vec3::new(out.x, up, out.y) * size,
        );
    }

    /// The head of a nail or a rivet, which looks along `out`.
    pub fn nail(&mut self, at: Vec3, out: Vec3, radius: f32, skin: Skin, color: Vec3) {
        let turn = Quat::from_rotation_arc(Vec3::Y, out);
        match self.fine {
            true => {
                let line = [(0.0, 1.0), (0.32, 0.86), (0.55, 0.45), (0.60, 0.0)];
                let line = line.map(|(up, out)| (up * radius, out * radius));
                self.turned(at, turn, &line, 8, skin, |_, _| color);
            }
            false => {
                let line = [(0.0, radius), (radius * 0.5, 0.0)];
                self.turned(at, turn, &line, 4, skin, |_, _| color);
            }
        }
    }

    /// A stone, or anything else without dents: what is left inside of all
    /// `cuts`, each a direction and how far from the middle it cuts. `soft` is
    /// how round its edges are, in meters. `color` gets a place on it, where
    /// that faces, and from 0 to 1 how close to an edge it is.
    #[allow(clippy::too_many_arguments)]
    pub fn stone(
        &mut self,
        size: Vec3,
        cuts: &[(Vec3, f32)],
        soft: f32,
        detail: usize,
        skin: Skin,
        color: impl Fn(Vec3, Vec3, f32) -> Vec3,
        place: impl Fn(Vec3) -> Vec3,
    ) {
        let half = size * 0.5;
        let shift = Vec2::new(self.dice.roll(), self.dice.roll());
        let soft = soft.max(1e-4);
        // How far out it reaches in a direction, and how close to an edge.
        let reach = |way: Vec3| {
            let far = |(normal, limit): &(Vec3, f32)| {
                let toward = way.dot(*normal);
                (toward > 1e-4).then(|| limit / toward)
            };
            let (mut first, mut second) = (f32::MAX, f32::MAX);
            for far in cuts.iter().filter_map(far) {
                if far < first {
                    (first, second) = (far, first);
                } else {
                    second = second.min(far);
                }
            }
            let near = (1.0 - (second - first) / soft).clamp(0.0, 1.0);
            // Rounded off where two cuts meet.
            (first - near * near * soft * 0.25, near)
        };
        // Which cut is seen in a direction.
        let side = |way: Vec3| {
            let far = |(normal, limit): &(Vec3, f32)| match way.dot(*normal) {
                toward if toward > 1e-4 => limit / toward,
                _ => f32::MAX,
            };
            let all = cuts.iter().enumerate();
            let first = all.min_by(|(_, a), (_, b)| far(a).total_cmp(&far(b)));
            first.map_or((0, Vec3::Y), |(index, (normal, _))| (index, *normal))
        };
        let mut faces = Vec::new();
        let ways = [Vec3::X, Vec3::Y, Vec3::Z];
        for axis in 0..3 {
            for sign in [-1.0, 1.0] {
                let (across, up) = (ways[(axis + 1) % 3], ways[(axis + 2) % 3]);
                let point = |row: usize, column: usize| {
                    // More points close to the edges.
                    let along = |step: usize| {
                        let part = step as f32 / detail as f32 * 2.0 - 1.0;
                        part * (1.35 - 0.35 * part * part)
                    };
                    let on = (ways[axis] * sign + across * along(column) + up * along(row)) * half;
                    let way = on.normalize();
                    let (far, near) = reach(way);
                    (way * far, way, near)
                };
                let mut grid = Vec::new();
                for row in 0..=detail {
                    for column in 0..=detail {
                        grid.push(point(row, column));
                    }
                }
                for row in 0..detail {
                    for column in 0..detail {
                        let at = |row: usize, column: usize| grid[row * (detail + 1) + column];
                        let mut four = [
                            at(row, column),
                            at(row, column + 1),
                            at(row + 1, column + 1),
                            at(row + 1, column),
                        ];
                        if sign < 0.0 {
                            four.reverse();
                        }
                        let normal = (four[2].0 - four[0].0)
                            .cross(four[3].0 - four[1].0)
                            .normalize_or(Vec3::Y);
                        // The picture lies flat on each side, so its seams are at
                        // the edges.
                        let middle = (four[0].1 + four[2].1).normalize();
                        let (own, flat) = side(middle);
                        let across = match flat.y.abs() > 0.8 {
                            true => (Vec3::X - flat * flat.x).normalize(),
                            false => Vec3::Y.cross(flat).normalize(),
                        };
                        let up = flat.cross(across);
                        faces.push(Face {
                            corners: four.map(|(local, _, near)| {
                                let uv = Vec2::new(local.dot(across), local.dot(up));
                                let uv = (uv + Vec2::new(0.37, 0.61) * own as f32) / PICTURE;
                                (place(local), shift + uv, color(local, normal, near))
                            }),
                        });
                    }
                }
            }
        }
        self.turn_out(&mut faces, &place);
        // Colors differ from face to face where they depend on the direction, so
        // corners take the mean of all faces around them.
        let mut mean: HashMap<[i32; 3], (Vec3, f32)> = HashMap::new();
        for corner in faces.iter().flat_map(|face| &face.corners) {
            let sum = mean.entry(spot(corner.0)).or_default();
            *sum = (sum.0 + corner.2, sum.1 + 1.0);
        }
        for corner in faces.iter_mut().flat_map(|face| &mut face.corners) {
            let (sum, count) = mean[&spot(corner.0)];
            corner.2 = sum / count;
        }
        self.faces(skin, &faces);
    }

    /// Cuts for a block with these sides, not quite even, and with its corners
    /// taken off here and there.
    pub fn block_cuts(&mut self, size: Vec3, uneven: f32, chips: usize) -> Vec<(Vec3, f32)> {
        let half = size * 0.5;
        let mut cuts = Vec::new();
        for (axis, far) in [(Vec3::X, half.x), (Vec3::Y, half.y), (Vec3::Z, half.z)] {
            for sign in [-1.0, 1.0] {
                let tilt = self.dice.way() * uneven;
                cuts.push(((axis * sign + tilt).normalize(), far));
            }
        }
        for _ in 0..chips {
            let side = |dice: &mut Dice| if dice.roll() < 0.5 { -1.0 } else { 1.0 };
            let corner = Vec3::new(
                side(&mut self.dice),
                side(&mut self.dice),
                side(&mut self.dice),
            );
            // Along an edge or at a corner.
            let mut way = corner * Vec3::new(1.0, 1.0, 1.0) / half;
            match self.dice.roll() {
                roll if roll < 0.25 => way.x *= 0.15,
                roll if roll < 0.5 => way.y *= 0.15,
                roll if roll < 0.75 => way.z *= 0.15,
                _ => {}
            }
            let way = (way.normalize() + self.dice.way() * 0.12).normalize();
            let full = (way.abs() * half).element_sum();
            cuts.push((
                way,
                full - half.min_element() * self.dice.between(0.10, 0.34),
            ));
        }
        cuts
    }

    /// One flat triangle, seen from where its corners go around to the left.
    pub fn triangle(&mut self, skin: Skin, corners: [Vec3; 3], color: Vec3) {
        let [a, b, c] = corners;
        let normal = (b - a).cross(c - a).normalize_or(Vec3::Y);
        let mesh = &mut self.meshes[skin as usize];
        for corner in corners {
            let mut vertex = Vertex::new(corner, normal, Vec2::ZERO);
            vertex.color = bytes(color);
            mesh.indices.push(mesh.vertices.len() as u32);
            mesh.vertices.push(vertex);
        }
    }

    /// Moves everything that was built so far.
    pub fn place_all(&mut self, place: impl Fn(Vec3) -> Vec3, turn: impl Fn(Vec3) -> Vec3) {
        for vertex in self.meshes.iter_mut().flat_map(|mesh| &mut mesh.vertices) {
            vertex.position = place(vertex.position.into()).to_array();
            let normal = turn(vertex.normal.into()).normalize_or(Vec3::Y);
            vertex.normal = normal.to_array();
        }
    }

    /// The foot of everything that was built so far, in the middle of its box, and how
    /// many times larger [`Self::fill`] would make it.
    pub fn room(&self, size: Vec3) -> (Vec3, Vec3) {
        let points = || self.meshes.iter().flat_map(|mesh| &mesh.vertices);
        let points = || points().map(|vertex| Vec3::from(vertex.position));
        let low = points().fold(Vec3::INFINITY, Vec3::min);
        let high = points().fold(Vec3::NEG_INFINITY, Vec3::max);
        if !low.is_finite() {
            return (Vec3::ZERO, Vec3::ONE);
        }
        let scale = size / (high - low).max(Vec3::splat(1e-4));
        (((low + high) * 0.5).with_y(low.y), scale)
    }

    /// Makes everything as large as a box, with its lowest point in the middle
    /// of the bottom of that.
    pub fn fill(&mut self, size: Vec3) {
        let (foot, scale) = self.room(size);
        self.place_all(|at| (at - foot) * scale, |normal| normal / scale);
    }

    /// The finished meshes. `floor` is where the ground is, if it stands on some.
    pub fn done(self, floor: Option<f32>) -> [Mesh; SKINS] {
        self.finish(floor, false)
    }

    /// The same with one light on each flat side of the simple shapes, which
    /// suits large sides.
    pub fn done_even(self, floor: Option<f32>) -> [Mesh; SKINS] {
        self.finish(floor, true)
    }

    fn finish(self, floor: Option<f32>, even: bool) -> [Mesh; SKINS] {
        let fine = self.fine;
        let mut meshes = self.meshes;
        if !fine {
            meshes = meshes.map(|mesh| mesh.faceted());
        }
        meshes.iter_mut().for_each(tidy);
        crate::shade::shade(&mut meshes, floor, fine, even);
        if !fine {
            for vertex in meshes.iter_mut().flat_map(|mesh| &mut mesh.vertices) {
                vertex.uv = [0.0; 2];
            }
        }
        meshes
    }
}
