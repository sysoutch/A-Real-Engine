//! Leafy trees and bushes: round bunches of leaves, each made of many sheets
//! with a picture of leaves.

use std::f32::consts::{PI, TAU};

use real_engine::prelude::*;

use crate::paint::{Half, Shades, GOLDEN};
use crate::shape::{ball, Shape};
use crate::{Plant, PlantKind};
use real_engine::dice::Dice;

/// A bunch of leaves at the end of a branch.
struct Bunch {
    middle: Vec3,
    size: Vec3,
    /// Small ones make the outline uneven, and have no branch.
    small: bool,
}

impl Bunch {
    fn holds(&self, place: Vec3, share: f32) -> bool {
        ((place - self.middle) / self.size).length() < share
    }
}

/// Where the bunches are. Trunk and crown both ask for them.
fn bunches(plant: &Plant) -> Vec<Bunch> {
    let mut dice = Dice::new(plant.seed.wrapping_mul(31).wrapping_add(5));
    let reach = plant.width * 0.5;
    let bush = plant.kind == PlantKind::Bush;
    let low = if bush { 0.0 } else { plant.height * plant.bare };
    let room = plant.height - low;
    let lean = Vec3::X * plant.lean * plant.height;
    // How many in a ring, how far out, how high, and how large.
    let rings: &[(u32, f32, f32, f32, f32)] = if bush {
        &[(5, 0.54, 0.30, 0.44, 0.34), (2, 0.20, 0.58, 0.46, 0.40)]
    } else {
        &[
            (5, 0.55, 0.28, 0.47, 0.27),
            (3, 0.30, 0.55, 0.52, 0.29),
            (1, 0.05, 0.77, 0.40, 0.22),
        ]
    };
    let mut all = Vec::new();
    for &(count, far, high, wide, tall) in rings {
        let start = dice.between(0.0, TAU);
        for index in 0..count {
            let turn = start + (index as f32 + dice.about(0.2)) / count as f32 * TAU;
            let out = Vec3::new(turn.cos(), 0.0, turn.sin()) * reach * far;
            let high = high + dice.about(if bush { 0.03 } else { 0.055 });
            let size = dice.between(0.88, 1.10);
            all.push(Bunch {
                middle: out * dice.between(0.88, 1.08)
                    + Vec3::Y * (low + room * high)
                    + lean * (low + room * high) / plant.height,
                size: Vec3::new(reach * wide, room * tall, reach * wide) * size,
                small: false,
            });
        }
    }
    let large = all.len();
    for _ in 0..if bush { 4 } else { 7 } {
        let at = &all[(dice.roll() * large as f32) as usize];
        let mut way = dice.way();
        way.y = way.y.abs() * 0.8 + if bush { 0.2 } else { -0.15 };
        let middle = at.middle + way.normalize_or(Vec3::Y) * at.size * 0.86;
        let size = at.size * dice.between(0.40, 0.58);
        all.push(Bunch {
            middle,
            size,
            small: true,
        });
    }
    all
}

/// Where the trunk ends and its branches begin, and how it is bent.
fn stem(plant: &Plant, at: f32) -> Vec3 {
    let bow = Vec3::new(1.0, 0.0, -0.5) * plant.height * 0.05;
    let top = plant.height * (plant.bare + 0.04);
    let way = Dice::new(plant.seed).between(0.0, TAU);
    let up = top * at;
    Vec3::Y * up
        + Quat::from_rotation_y(way) * bow * (at.clamp(0.0, 1.0) * PI).sin()
        + Vec3::X * plant.lean * up
}

const TRUNK: [(f32, f32); 5] = [
    (-0.08, 1.5),
    (0.12, 1.08),
    (0.35, 0.88),
    (0.68, 0.78),
    (1.0, 0.72),
];

/// A branch into every larger bunch: its line, with a radius.
fn branches(plant: &Plant, dice: &mut Dice) -> Vec<[(Vec3, f32); 3]> {
    let all = bunches(plant);
    let large = all.iter().filter(|bunch| !bunch.small);
    large
        .map(|bunch| {
            let start = stem(plant, dice.between(0.78, 0.96));
            let end = bunch.middle - Vec3::Y * bunch.size.y * 0.25;
            let out = Vec3::new(end.x, 0.0, end.z) * 0.12;
            let knee = start.lerp(end, 0.55) + out - Vec3::Y * plant.height * 0.03;
            [
                (start, plant.trunk * 0.52),
                (knee, plant.trunk * 0.34),
                (end, plant.trunk * 0.14),
            ]
        })
        .collect()
}

pub fn trunk(plant: &Plant) -> Mesh {
    let mut dice = Dice::new(plant.seed.wrapping_add(3));
    let mut shape = Shape::new();
    let line = TRUNK.map(|(at, wide)| (stem(plant, at), plant.trunk * wide));
    let ridges: Vec<f32> = (0..11).map(|_| dice.about(0.07)).collect();
    shape.tube(&line, 11, &ridges, |_| 1.0);
    shape.roots(&mut dice, plant.trunk, 6, 6);
    for line in branches(plant, &mut dice) {
        shape.tube(&line, 6, &[], |_| 0.8);
    }
    shape.mesh
}

pub fn crown(plant: &Plant) -> Mesh {
    let mut dice = Dice::new(plant.seed.wrapping_add(1));
    let mut shape = Shape::new();
    let all = bunches(plant);
    let (low, high) = ends(&all);
    let core = ball(1);
    let heart = Vec3::new(
        plant.lean * plant.height * 0.6,
        low + (high - low) * 0.35,
        0.0,
    );
    for (number, bunch) in all.iter().enumerate() {
        // What shows between the leaves is dark. The middle of the picture has
        // no gaps.
        let base = shape.mesh.vertices.len() as u32;
        for &way in &core.0 {
            let uv = Half::First.uv(0.5 + way.x * 0.14, 0.5 - way.y * 0.14);
            let light = Vec3::splat(0.26 + 0.14 * way.y);
            let place = bunch.middle + way * bunch.size * 0.74;
            shape.point(place, way + Vec3::Y * 0.2, uv, light);
        }
        let faces = core.1.iter().flatten().map(|corner| base + corner);
        shape.mesh.indices.extend(faces);

        let share = if bunch.small { 11.0 } else { 27.0 };
        let count = (share * plant.fullness.clamp(0.1, 2.0)) as u32;
        for index in 0..count {
            let y = 1.0 - 2.0 * (index as f32 + 0.5) / count as f32;
            let turn = index as f32 * GOLDEN + number as f32;
            let flat = (1.0 - y * y).sqrt();
            let way = Vec3::new(flat * turn.cos(), y, flat * turn.sin()) + dice.way() * 0.2;
            let way = way.normalize_or(Vec3::Y);
            let place = bunch.middle + way * bunch.size * dice.between(0.74, 1.04);
            // The same numbers are thrown for all of them, hidden or not.
            let face = (way + dice.way() * 0.75).normalize_or(Vec3::Y);
            let spin = dice.between(0.0, TAU);
            let half = bunch.size.element_sum() / 3.0 * dice.between(0.56, 0.70);
            let tone = dice.about(0.09);
            let hue = Vec3::new(1.0 + dice.about(0.08), 1.0, 1.0 + dice.about(0.10));
            // Not where another bunch is anyway.
            let mut others = all.iter().enumerate().filter(|(other, _)| *other != number);
            if others.any(|(_, other)| other.holds(place, 0.72)) || place.y < 0.0 {
                continue;
            }
            let right = face.any_orthonormal_vector();
            let front = face.cross(right);
            let (sin, cos) = spin.sin_cos();
            let (right, front) = (right * cos + front * sin, front * cos - right * sin);
            let rise = (place.y - low) / (high - low);
            let light = 0.56 + 0.18 * (way.y * 0.5 + 0.5) + 0.36 * rise + tone;
            let first = match plant.snow > 0.0 {
                // The first picture is the snowy one, which lies on top.
                true => way.y + dice.about(0.35) > 0.25,
                false => index % 2 == 0,
            };
            let picture = if first { Half::First } else { Half::Second };
            let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| {
                let corner = place + (right * x + front * z) * half - face * half * 0.34;
                // Round like the bunch and the whole crown, not flat like the
                // sheet, or each bunch would look like a ball of its own.
                let normal = (corner - bunch.middle).normalize_or(way) * 0.7
                    + (corner - heart).normalize_or(way) * 0.9
                    + Vec3::Y * 0.2;
                let uv = picture.uv(0.5 + 0.5 * x, 0.5 + 0.5 * z);
                shape.point(corner, normal, uv, hue * light * 0.88)
            });
            let peak = shape.point(
                place + face * half * 0.10,
                way * 0.7 + (place - heart).normalize_or(way) * 0.9 + Vec3::Y * 0.2,
                picture.uv(0.5, 0.5),
                hue * light * 1.05,
            );
            for corner in 0..4 {
                shape.sheet([peak, corners[corner], corners[(corner + 1) % 4]]);
            }
        }
    }
    shape.mesh
}

/// The lowest and highest place of all bunches.
fn ends(all: &[Bunch]) -> (f32, f32) {
    let low = all.iter().map(|bunch| bunch.middle.y - bunch.size.y);
    let high = all.iter().map(|bunch| bunch.middle.y + bunch.size.y);
    (low.fold(f32::MAX, f32::min), high.fold(f32::MIN, f32::max))
}

pub fn plain_trunk(plant: &Plant, wood: &Shades) -> Mesh {
    let mut dice = Dice::new(plant.seed.wrapping_add(3));
    let mut shape = Shape::new();
    let line = [TRUNK[0], TRUNK[1], TRUNK[3], TRUNK[4]];
    let line = line.map(|(at, wide)| (stem(plant, at), plant.trunk * wide));
    shape.plain_tube(&mut dice, &line, 7, wood);
    shape.plain_roots(&mut dice, plant.trunk, 6, wood);
    for [start, _, end] in branches(plant, &mut dice) {
        shape.plain_tube(&mut dice, &[start, end], 4, wood);
    }
    shape.mesh
}

pub fn plain_crown(plant: &Plant, leaves: &Shades, blossom: &Shades) -> Mesh {
    let mut dice = Dice::new(plant.seed.wrapping_add(1));
    let mut shape = Shape::new();
    let white = Shades::snow();
    let all = bunches(plant);
    let (low, high) = ends(&all);
    for (number, bunch) in all.iter().enumerate() {
        let (ways, faces) = ball(if bunch.small { 0 } else { 1 });
        let corners: Vec<Vec3> = ways
            .iter()
            .map(|&way| bunch.middle + way * bunch.size * dice.between(0.90, 1.16))
            .collect();
        for face in faces {
            let places = face.map(|corner| corners[corner as usize]);
            let tone = dice.about(0.09);
            let (chance, flower) = (dice.roll(), dice.roll());
            let middle = (places[0] + places[1] + places[2]) / 3.0;
            let mut others = all.iter().enumerate().filter(|(other, _)| *other != number);
            // Only what is inside another one completely, or gaps would show.
            if others.any(|(_, other)| places.iter().all(|&place| other.holds(place, 0.88))) {
                continue;
            }
            let [a, b, c] = places;
            let way = (b - a).cross(c - a).normalize_or(Vec3::Y);
            let rise = (middle.y - low) / (high - low);
            let light = 0.28 + 0.18 * way.y + 0.32 * rise + tone;
            let color = if way.y > 0.35 && chance < plant.snow * 1.3 {
                white.light(light + 0.3)
            } else {
                leaves.light(light)
            };
            shape.facet(places, color);
            // A small pointed flower.
            if way.y > -0.2 && flower < plant.blossoms * 0.5 {
                let size = (plant.width * 0.035).clamp(0.03, 0.14);
                let right = way.any_orthonormal_vector() * size;
                let front = way.cross(right);
                let rim = [right, front, -right, -front].map(|out| middle + out + way * 0.2 * size);
                for step in 0..4 {
                    let light = 0.55 + 0.1 * step as f32;
                    let tip = middle + way * size * 0.9;
                    shape.facet([tip, rim[step], rim[(step + 1) % 4]], blossom.light(light));
                }
            }
        }
    }
    shape.mesh
}
