//! Puts meshes together: sheets with a picture, bark around a line, and flat
//! facets for the low-poly look.

use std::f32::consts::TAU;

use real_engine::prelude::*;
use real_engine::render::Vertex;

use crate::paint::Shades;
use real_engine::dice::Dice;

/// How many meters of bark one picture shows, along a trunk.
const BARK_LENGTH: f32 = 1.6;

pub struct Shape {
    pub mesh: Mesh,
}

pub fn bytes(color: Vec3) -> [u8; 4] {
    let [r, g, b] = (color.clamp(Vec3::ZERO, Vec3::ONE) * 255.0 + 0.5).to_array();
    [r as u8, g as u8, b as u8, 255]
}

impl Shape {
    pub fn new() -> Self {
        Self {
            mesh: Mesh::default(),
        }
    }

    pub fn point(&mut self, place: Vec3, normal: Vec3, uv: Vec2, color: Vec3) -> u32 {
        let mut vertex = Vertex::new(place, normal.normalize_or(Vec3::Y), uv);
        vertex.color = bytes(color);
        self.mesh.vertices.push(vertex);
        self.mesh.vertices.len() as u32 - 1
    }

    /// Seen from both sides, with the same light on both.
    pub fn sheet(&mut self, [a, b, c]: [u32; 3]) {
        self.mesh.indices.extend([a, b, c, a, c, b]);
    }

    /// Something round along a line of places with a radius, with bark on it.
    pub fn tube(
        &mut self,
        line: &[(Vec3, f32)],
        sides: u32,
        ridges: &[f32],
        color: impl Fn(Vec3) -> f32,
    ) {
        let base = self.mesh.vertices.len() as u32;
        let widest = line
            .iter()
            .fold(0.0f32, |most, (_, radius)| most.max(*radius));
        // The picture goes around a whole number of times, so no seam shows.
        let times = (widest * TAU / (BARK_LENGTH * 0.5)).round().max(1.0);
        let mut right = Vec3::ZERO;
        let mut length = 0.0;
        for (index, &(middle, radius)) in line.iter().enumerate() {
            let before = line[index.saturating_sub(1)].0;
            let ahead = (line[(index + 1).min(line.len() - 1)].0 - before).normalize_or(Vec3::Y);
            length += middle.distance(before);
            if index == 0 {
                right = ahead.any_orthonormal_vector();
            }
            right = (right - ahead * right.dot(ahead)).normalize_or(Vec3::X);
            let front = right.cross(ahead);
            for step in 0..=sides {
                let around = step as f32 / sides as f32;
                let out = right * (around * TAU).cos() + front * (around * TAU).sin();
                let ridge = ridges.get((step % sides) as usize).copied().unwrap_or(0.0);
                let place = middle + out * radius * (1.0 + ridge);
                let uv = Vec2::new(around * times, -length / BARK_LENGTH);
                self.point(place, out, uv, Vec3::splat(color(place)));
            }
        }
        for row in 0..line.len() as u32 - 1 {
            for step in 0..sides {
                let a = base + row * (sides + 1) + step;
                let (b, c, d) = (a + 1, a + sides + 2, a + sides + 1);
                self.mesh.indices.extend([a, d, c, a, c, b]);
            }
        }
    }

    /// Roots that run out into the ground around a trunk.
    pub fn roots(&mut self, dice: &mut Dice, radius: f32, count: u32, sides: u32) {
        let start = dice.between(0.0, TAU);
        for index in 0..count {
            let turn = start + (index as f32 + dice.about(0.22)) / count as f32 * TAU;
            let out = Vec3::new(turn.cos(), 0.0, turn.sin());
            let side = Vec3::new(-out.z, 0.0, out.x) * dice.about(0.5) * radius;
            let reach = radius * dice.between(2.3, 3.4);
            let up = Vec3::Y * radius;
            let line = [
                (out * radius * 0.35 + up * 2.3, radius * 0.30),
                (out * radius * 0.88 + up * 0.95, radius * 0.40),
                (out * reach * 0.60 + side * 0.6 + up * 0.22, radius * 0.30),
                (out * reach + side * 1.4 - up * 0.45, radius * 0.12),
            ];
            self.tube(&line, sides, &[], |_| 0.95);
        }
    }

    // ------------------------------------------------------------- low poly

    /// One flat triangle in one color.
    pub fn facet(&mut self, places: [Vec3; 3], color: Vec3) {
        let [a, b, c] = places;
        let normal = (b - a).cross(c - a);
        let corners = places.map(|place| self.point(place, normal, Vec2::ZERO, color));
        self.mesh.indices.extend(corners);
    }

    pub fn plain_tube(&mut self, dice: &mut Dice, line: &[(Vec3, f32)], sides: u32, wood: &Shades) {
        let rings: Vec<Vec<Vec3>> = line
            .iter()
            .map(|&(middle, radius)| {
                (0..sides)
                    .map(|step| {
                        let turn = step as f32 / sides as f32 * TAU;
                        let out = Vec3::new(turn.cos(), 0.0, turn.sin());
                        middle + out * radius * dice.between(0.92, 1.08)
                    })
                    .collect()
            })
            .collect();
        for pair in rings.windows(2) {
            let (below, above) = (&pair[0], &pair[1]);
            for step in 0..sides as usize {
                let after = (step + 1) % sides as usize;
                let color = wood.light(dice.between(0.30, 0.60));
                self.facet([below[step], above[step], above[after]], color);
                self.facet([below[step], above[after], below[after]], color);
            }
        }
    }

    pub fn plain_roots(&mut self, dice: &mut Dice, radius: f32, count: u32, wood: &Shades) {
        for index in 0..count {
            let turn = (index as f32 + dice.about(0.2)) / count as f32 * TAU;
            let out = Vec3::new(turn.cos(), 0.0, turn.sin());
            let side = Vec3::new(-out.z, 0.0, out.x) * radius * 0.42;
            let low = Vec3::Y * radius * -0.4;
            let tip = out * radius * dice.between(2.3, 3.1) + low;
            let top = out * radius * 0.7 + Vec3::Y * radius * 1.7;
            let foot = out * radius * 0.7 + low;
            let light = dice.between(0.35, 0.55);
            self.facet([top, foot + side, tip].map(|p| p), wood.light(light));
            self.facet([top, tip, foot - side], wood.light(light + 0.12));
        }
    }
}

/// Corners and faces of a round shape with 20 or 80 triangles.
pub fn ball(finer: u32) -> (Vec<Vec3>, Vec<[u32; 3]>) {
    let mesh = Mesh::icosphere(1.0, finer);
    // Corners at the same place become one, so that moving it leaves no gap.
    let mut corners: Vec<Vec3> = Vec::new();
    let order: Vec<u32> = mesh
        .vertices
        .iter()
        .map(|vertex| {
            let place = Vec3::from(vertex.position);
            let known = corners
                .iter()
                .position(|corner| corner.distance(place) < 1e-3);
            known.unwrap_or_else(|| {
                corners.push(place);
                corners.len() - 1
            }) as u32
        })
        .collect();
    let faces = mesh.indices.as_chunks::<3>().0.iter();
    let faces = faces.map(|face| [0, 1, 2].map(|corner| order[face[corner] as usize]));
    (corners, faces.collect())
}
