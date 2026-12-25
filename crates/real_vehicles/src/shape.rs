//! Puts meshes together from bent sheets, round things and boxes. The same
//! calls make the fine mesh, and one with few flat facets.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use real_engine::prelude::*;
use real_engine::render::Vertex;

/// What a face is covered with. Each is one material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Skin {
    /// Smooth paint that mirrors a little.
    Paint,
    /// Rubber, plastic, wood and what is dark inside.
    Matte,
    Metal,
    Glass,
    Lamp,
    RearLamp,
    /// Windows and lanterns with a warm light behind.
    Candle,
    /// Seen from both sides.
    Cloth,
    /// Cloth that the wind moves.
    Flag,
    /// The sign of the pirates, cut out.
    Skull,
    /// The blades of a quick propeller.
    Blur,
}

pub const SKINS: usize = 11;

/// In the order of their numbers.
pub const ALL: [Skin; SKINS] = [
    Skin::Paint,
    Skin::Matte,
    Skin::Metal,
    Skin::Glass,
    Skin::Lamp,
    Skin::RearLamp,
    Skin::Candle,
    Skin::Cloth,
    Skin::Flag,
    Skin::Skull,
    Skin::Blur,
];

/// A color with its material.
pub type Look = (Skin, Vec3);

pub fn matte(shade: f32) -> Look {
    (Skin::Matte, Vec3::splat(shade))
}

pub struct Kit {
    pub fine: bool,
    pub meshes: [Mesh; SKINS],
}

fn bytes(color: Vec3) -> [u8; 4] {
    let [r, g, b] = (color.clamp(Vec3::ZERO, Vec3::ONE) * 255.0 + 0.5).to_array();
    [r as u8, g as u8, b as u8, 255]
}

/// The same for places that are as good as the same.
fn spot(place: Vec3) -> [i32; 3] {
    (place * 4000.0).round().as_ivec3().to_array()
}

/// A value along a line of known ones, without corners.
pub fn curve(known: &[(f32, f32)], at: f32) -> f32 {
    let next = known.iter().position(|(place, _)| *place > at);
    let next = match next {
        Some(0) => return known[0].1,
        None => return known[known.len() - 1].1,
        Some(next) => next,
    };
    let ((from, low), (to, high)) = (known[next - 1], known[next]);
    let part = (at - from) / (to - from);
    let slope = |index: usize| {
        if index == 0 || index + 1 >= known.len() {
            return 0.0;
        }
        let (before, after) = (known[index - 1], known[index + 1]);
        let (left, right) = (known[index].1 - before.1, after.1 - known[index].1);
        // Level at the top of a hill, so it never shoots over.
        if left * right <= 0.0 {
            return 0.0;
        }
        (after.1 - before.1) / (after.0 - before.0)
    };
    let (square, cube) = (part * part, part * part * part);
    let wide = to - from;
    low * (2.0 * cube - 3.0 * square + 1.0)
        + slope(next - 1) * wide * (cube - 2.0 * square + part)
        + high * (3.0 * square - 2.0 * cube)
        + slope(next) * wide * (cube - square)
}

/// So many equal steps from one value to another, both included.
pub fn steps(from: f32, to: f32, count: usize) -> Vec<f32> {
    let part = |step| from + (to - from) * step as f32 / count as f32;
    (0..=count).map(part).collect()
}

impl Kit {
    pub fn new(fine: bool) -> Self {
        Self {
            fine,
            meshes: Default::default(),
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

    /// A sheet of `rows` by `columns` faces. `look` says what covers each, or
    /// that there is a hole. It faces away from `inside`.
    pub fn sheet(
        &mut self,
        rows: usize,
        columns: usize,
        inside: Vec3,
        place: impl Fn(usize, usize) -> Vec3,
        look: impl Fn(usize, usize) -> Option<Look>,
    ) {
        let wide = columns + 1;
        let places: Vec<Vec3> = (0..=rows)
            .flat_map(|row| (0..wide).map(move |column| (row, column)))
            .map(|(row, column)| place(row, column))
            .collect();
        let at = |row: usize, column: usize| row * wide + column;
        // Flat facets keep hard edges, so they need no normals of corners.
        let mut normals: HashMap<[i32; 3], Vec3> = HashMap::new();
        let mut outward = 0.0;
        let mut faces = Vec::with_capacity(rows * columns);
        for row in 0..rows {
            for column in 0..columns {
                let corners = [
                    at(row, column),
                    at(row + 1, column),
                    at(row + 1, column + 1),
                    at(row, column + 1),
                ];
                let [a, b, c, d] = corners.map(|corner| places[corner]);
                let normal = (c - a).cross(d - b);
                outward += normal.dot((a + b + c + d) * 0.25 - inside);
                for corner in [a, b, c, d] {
                    *normals.entry(spot(corner)).or_default() += normal;
                }
                faces.push((corners, look(row, column)));
            }
        }
        let turned = outward < 0.0;
        let mut known: HashMap<(usize, Skin, [u8; 4]), u32> = HashMap::new();
        for (corners, look) in faces {
            let Some((skin, color)) = look else {
                continue;
            };
            let mesh = &mut self.meshes[skin as usize];
            let color = bytes(color);
            let [a, b, c, d] = corners.map(|corner| {
                *known.entry((corner, skin, color)).or_insert_with(|| {
                    let place = places[corner];
                    let normal = normals[&spot(place)].normalize_or(Vec3::Y);
                    let normal = if turned { -normal } else { normal };
                    let (row, column) = (corner / wide, corner % wide);
                    let uv = Vec2::new(column as f32 / columns as f32, row as f32 / rows as f32);
                    let mut vertex = Vertex::new(place, normal, uv);
                    vertex.color = color;
                    mesh.vertices.push(vertex);
                    mesh.vertices.len() as u32 - 1
                })
            });
            match turned {
                false => mesh.indices.extend([a, b, c, a, c, d]),
                true => mesh.indices.extend([a, c, b, a, d, c]),
            }
        }
    }

    /// Something round around a line of places with a radius.
    pub fn tube(&mut self, line: &[(Vec3, f32)], sides: usize, look: Look) {
        let sides = self.many(sides, (sides / 2).max(4));
        let mut right = Vec3::ZERO;
        let mut rings = Vec::new();
        for (index, &(middle, radius)) in line.iter().enumerate() {
            let before = line[index.saturating_sub(1)].0;
            let ahead = (line[(index + 1).min(line.len() - 1)].0 - before).normalize_or(Vec3::Y);
            if index == 0 {
                right = ahead.any_orthonormal_vector();
            }
            right = (right - ahead * right.dot(ahead)).normalize_or(Vec3::X);
            let front = right.cross(ahead);
            rings.push((middle, radius, right, front));
        }
        // Each piece faces away from its own middle.
        for pair in rings.windows(2) {
            let inside = (pair[0].0 + pair[1].0) * 0.5;
            let place = |row: usize, column: usize| {
                let (middle, radius, right, front) = pair[row];
                let turn = column as f32 / sides as f32 * TAU;
                middle + (right * turn.cos() + front * turn.sin()) * radius
            };
            self.sheet(1, sides, inside, place, |_, _| Some(look));
        }
    }

    /// Turned like on a potter's wheel: places along an axis and how far from it
    /// the surface is there.
    pub fn turned(
        &mut self,
        foot: Vec3,
        axis: Vec3,
        line: &[(f32, f32)],
        sides: usize,
        look: impl Fn(usize) -> Look,
    ) {
        let right = axis.any_orthonormal_vector();
        let front = axis.cross(right);
        let middle = line.iter().map(|(up, _)| *up).sum::<f32>() / line.len() as f32;
        let place = |row: usize, column: usize| {
            let (up, radius) = line[row];
            let turn = column as f32 / sides as f32 * TAU;
            foot + axis * up + (right * turn.cos() + front * turn.sin()) * radius
        };
        let rows = line.len() - 1;
        self.sheet(rows, sides, foot + axis * middle, place, |row, _| {
            Some(look(row))
        });
    }

    pub fn ball(&mut self, middle: Vec3, size: Vec3, look: Look) {
        let (rows, sides) = (self.many(8, 4), self.many(14, 7));
        let place = |row: usize, column: usize| {
            let up = row as f32 / rows as f32 * PI;
            let turn = column as f32 / sides as f32 * TAU;
            let out = Vec3::new(up.sin() * turn.cos(), up.cos(), up.sin() * turn.sin());
            middle + out * size
        };
        self.sheet(rows, sides, middle, place, |_, _| Some(look));
    }

    /// A box with edges that catch the light. `turn` is around its middle.
    pub fn block(&mut self, middle: Vec3, size: Vec3, turn: Quat, look: Look) {
        let half = size * 0.5;
        let edge = half.min_element() * if self.fine { 0.3 } else { 0.0 };
        let inner = half - Vec3::splat(edge);
        let sides = [
            (Vec3::X, Vec3::Y, Vec3::Z),
            (Vec3::Y, Vec3::Z, Vec3::X),
            (Vec3::Z, Vec3::X, Vec3::Y),
        ];
        let mut put = |corners: [Vec3; 4]| {
            let place = |row: usize, column: usize| {
                let corner = match (row, column) {
                    (0, 0) => 0,
                    (1, 0) => 1,
                    (1, _) => 2,
                    _ => 3,
                };
                middle + turn * corners[corner]
            };
            self.sheet(1, 1, middle, place, |_, _| Some(look));
        };
        for (out, across, up) in sides {
            for sign in [-1.0, 1.0] {
                let face = out * half * sign;
                let (across, up) = (across * inner, up * inner);
                put([
                    face - across - up,
                    face + across - up,
                    face + across + up,
                    face - across + up,
                ]);
                // The slanted edge to the next side, along the third way.
                if edge > 0.0 {
                    for other in [-1.0, 1.0] {
                        let low = out * half * sign + across * other;
                        let high = out * inner * sign + across.normalize() * other * half;
                        put([low - up, low + up, high + up, high - up]);
                    }
                }
            }
        }
        if edge > 0.0 {
            for corner in 0..8 {
                let sign = |bit: u32| if corner >> bit & 1 == 0 { 1.0 } else { -1.0 };
                let signs = Vec3::new(sign(0), sign(1), sign(2));
                let [x, y, z] =
                    [Vec3::X, Vec3::Y, Vec3::Z].map(|out| (inner + out * (half - inner)) * signs);
                put([x, y, z, z]);
            }
        }
    }

    /// A round flat plate that looks along `out`.
    pub fn plate(&mut self, middle: Vec3, out: Vec3, radius: f32, sides: usize, look: Look) {
        let sides = self.many(sides, (sides / 2).max(6));
        self.turned(middle, out, &[(0.0, radius), (0.001, 0.0)], sides, |_| look);
    }

    /// The finished meshes: hard edges in the plain version.
    pub fn done(self) -> [Mesh; SKINS] {
        let fine = self.fine;
        self.meshes
            .map(|mesh| if fine { mesh } else { faceted(mesh) })
    }
}

fn faceted(mesh: Mesh) -> Mesh {
    let mut plain = Mesh::default();
    for three in mesh.indices.chunks_exact(3) {
        let corners = [0, 1, 2].map(|corner| mesh.vertices[three[corner] as usize]);
        let [a, b, c] = corners.map(|corner| Vec3::from(corner.position));
        let normal = (b - a).cross(c - a);
        // Points of fans.
        if normal.length_squared() < 1e-14 {
            continue;
        }
        let first = plain.vertices.len() as u32;
        plain.indices.extend([first, first + 1, first + 2]);
        plain.vertices.extend(corners.map(|corner| {
            let mut vertex =
                Vertex::new(corner.position.into(), normal.normalize(), corner.uv.into());
            vertex.color = corner.color;
            vertex
        }));
    }
    plain
}
