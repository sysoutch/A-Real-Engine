//! The shapes of the four ready-made weapons. All look along the negative Z
//! axis, and one is as long as a forearm.

use std::f32::consts::TAU;

use real_engine::prelude::*;
use real_engine::render::Vertex;

use super::weapon::MeltWeaponKind;

const BODY: Vec3 = Vec3::new(0.055, 0.058, 0.066);
const DARK: Vec3 = Vec3::new(0.014, 0.015, 0.018);
const STEEL: Vec3 = Vec3::new(0.19, 0.20, 0.22);
const YELLOW: Vec3 = Vec3::new(0.62, 0.30, 0.02);

/// What a face is made of.
#[derive(Clone, Copy)]
enum Skin {
    Plain(Vec3),
    /// Shines in the color of the weapon.
    Glow,
}

/// The image that says where a weapon shines: left dark, right bright.
pub(super) fn glow_image() -> Image {
    Image {
        width: 2,
        height: 1,
        rgba: vec![0, 0, 0, 255, 255, 255, 255, 255],
        nearest: true,
    }
}

struct Shape(Mesh);

impl Shape {
    fn point(&mut self, at: Vec3, normal: Vec3, skin: Skin) -> u32 {
        let (color, u) = match skin {
            Skin::Plain(color) => (color, 0.25),
            Skin::Glow => (Vec3::splat(0.02), 0.75),
        };
        let mut vertex = Vertex::new(at, normal, Vec2::new(u, 0.5));
        let part = |value: f32| (value * 255.0).round() as u8;
        vertex.color = [part(color.x), part(color.y), part(color.z), 255];
        self.0.vertices.push(vertex);
        self.0.vertices.len() as u32 - 1
    }

    /// A flat face that looks away from `middle`.
    fn face(&mut self, corners: &[Vec3], middle: Vec3, skin: Skin) {
        let mut normal = (corners[1] - corners[0])
            .cross(corners[2] - corners[0])
            .normalize_or(Vec3::Y);
        let is_back = normal.dot(corners[0] - middle) < 0.0;
        if is_back {
            normal = -normal;
        }
        let first = self.0.vertices.len() as u32;
        for corner in corners {
            self.point(*corner, normal, skin);
        }
        for next in 1..corners.len() as u32 - 1 {
            let (a, b) = match is_back {
                true => (next + 1, next),
                false => (next, next + 1),
            };
            self.0.indices.extend([first, first + a, first + b]);
        }
    }

    /// A box whose edges are cut off by `cut`, tilted forward by `tilt`.
    fn block(&mut self, middle: Vec3, size: Vec3, cut: f32, tilt: f32, skin: Skin) {
        let half = size * 0.5;
        let turn = Quat::from_rotation_x(tilt);
        let signs = [-1.0, 1.0];
        // The corner in this direction, pulled in on all axes but one.
        let corner = |way: Vec3, axis: usize| {
            let mut at = (half - cut) * way;
            at[axis] = half[axis] * way[axis];
            middle + turn * at
        };
        for axis in 0..3 {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            let way = |a: f32, b: f32, c: f32| {
                let mut way = Vec3::ZERO;
                (way[axis], way[u], way[v]) = (a, b, c);
                way
            };
            for side in signs {
                let around = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
                let face = around.map(|(b, c)| corner(way(side, b, c), axis));
                self.face(&face, middle, skin);
                for other in signs {
                    let edge = [
                        corner(way(-1.0, side, other), u),
                        corner(way(1.0, side, other), u),
                        corner(way(1.0, side, other), v),
                        corner(way(-1.0, side, other), v),
                    ];
                    self.face(&edge, middle, skin);
                }
            }
        }
        for x in signs {
            for y in signs {
                for z in signs {
                    let way = Vec3::new(x, y, z);
                    self.face(&[0, 1, 2].map(|axis| corner(way, axis)), middle, skin);
                }
            }
        }
    }

    /// Something round along Z or, with `across`, along X: how far along and
    /// how wide, from one end to the other.
    fn round(&mut self, middle: Vec3, outline: &[(f32, f32)], across: bool, skin: Skin) {
        const SIDES: u32 = 20;
        let turn = |along: f32, out: Vec2| match across {
            true => Vec3::new(along, out.x, out.y),
            false => Vec3::new(out.x, out.y, -along),
        };
        for pair in outline.windows(2) {
            let [(from, r), (to, s)] = [pair[0], pair[1]];
            let slope = Vec2::new(to - from, s - r).normalize_or(Vec2::X);
            let first = self.0.vertices.len() as u32;
            for side in 0..=SIDES {
                let (sin, cos) = (side as f32 / SIDES as f32 * TAU).sin_cos();
                let out = Vec2::new(cos, sin);
                let normal = turn(-slope.y, out * slope.x);
                self.point(middle + turn(from, out * r), normal, skin);
                self.point(middle + turn(to, out * s), normal, skin);
            }
            for side in 0..SIDES {
                let [a, b, c, d] = [0, 1, 2, 3].map(|add| first + side * 2 + add);
                self.0.indices.extend(match across {
                    true => [a, d, b, a, c, d],
                    false => [a, b, d, a, d, c],
                });
            }
        }
    }
}

pub(super) fn gun(kind: MeltWeaponKind) -> Mesh {
    use Skin::{Glow, Plain};
    let mut gun = Shape(Mesh::default());
    let at = Vec3::new;
    let (body, dark, steel, yellow) = (Plain(BODY), Plain(DARK), Plain(STEEL), Plain(YELLOW));

    // What all of them have.
    gun.block(Vec3::ZERO, at(0.06, 0.065, 0.19), 0.007, 0.0, body);
    gun.block(
        at(0.0, 0.04, -0.01),
        at(0.036, 0.018, 0.15),
        0.004,
        0.0,
        dark,
    );
    gun.block(
        at(0.0, -0.062, 0.016),
        at(0.03, 0.078, 0.038),
        0.007,
        -0.26,
        yellow,
    );
    gun.block(
        at(0.0, -0.037, -0.024),
        at(0.008, 0.022, 0.008),
        0.002,
        0.3,
        dark,
    );
    // The guard around the trigger.
    gun.block(
        at(0.0, -0.053, -0.024),
        at(0.012, 0.004, 0.05),
        0.001,
        0.0,
        dark,
    );
    gun.block(
        at(0.0, -0.043, -0.048),
        at(0.012, 0.024, 0.004),
        0.001,
        0.0,
        dark,
    );
    for side in [-1.0, 1.0] {
        gun.block(
            at(side * 0.0302, 0.011, -0.03),
            at(0.003, 0.012, 0.09),
            0.001,
            0.0,
            Glow,
        );
    }

    let barrel = at(0.0, 0.0075, 0.0);
    match kind {
        MeltWeaponKind::HeatBeam => {
            gun.block(at(0.0, 0.0025, 0.066), Vec3::splat(0.078), 0.012, 0.0, dark);
            for side in [-1.0, 1.0] {
                let place = at(side * 0.0395, 0.0025, 0.066);
                gun.block(place, at(0.003, 0.05, 0.046), 0.001, 0.0, Glow);
            }
            let pipe = [(0.09, 0.0), (0.09, 0.015), (0.15, 0.015), (0.153, 0.019)];
            gun.round(barrel, &pipe, false, steel);
            let mouth = [
                (0.153, 0.019),
                (0.17, 0.019),
                (0.172, 0.012),
                (0.164, 0.012),
            ];
            gun.round(barrel, &mouth, false, dark);
            gun.round(barrel, &[(0.165, 0.012), (0.166, 0.0)], false, Glow);
        }
        MeltWeaponKind::Laser => {
            gun.block(at(0.0, 0.0, 0.056), at(0.05, 0.056, 0.06), 0.008, 0.0, dark);
            let pipe = [(0.09, 0.0), (0.09, 0.0075), (0.25, 0.0075), (0.25, 0.005)];
            gun.round(barrel, &pipe, false, steel);
            gun.round(barrel, &[(0.248, 0.005), (0.249, 0.0)], false, Glow);
            for ring in 0..4 {
                let from = 0.104 + ring as f32 * 0.02;
                let fin = [
                    (from, 0.0),
                    (from, 0.017),
                    (from + 0.008, 0.017),
                    (from + 0.008, 0.0),
                ];
                gun.round(barrel, &fin, false, dark);
            }
            // A sight on top.
            let sight = at(0.0, 0.066, 0.0);
            let tube = [
                (-0.05, 0.0),
                (-0.05, 0.013),
                (0.04, 0.013),
                (0.05, 0.016),
                (0.062, 0.016),
            ];
            gun.round(sight, &tube, false, dark);
            gun.round(sight, &[(0.062, 0.016), (0.0615, 0.0)], false, Glow);
            gun.block(
                at(0.0, 0.052, 0.0),
                at(0.012, 0.012, 0.05),
                0.002,
                0.0,
                dark,
            );
        }
        MeltWeaponKind::Plasma => {
            gun.block(at(0.0, 0.0, 0.07), at(0.07, 0.074, 0.05), 0.012, 0.0, dark);
            let pipe = [(0.09, 0.0), (0.09, 0.022), (0.186, 0.022)];
            gun.round(barrel, &pipe, false, dark);
            for ring in 0..3 {
                let from = 0.1 + ring as f32 * 0.027;
                let coil = [
                    (from, 0.02),
                    (from + 0.004, 0.029),
                    (from + 0.01, 0.029),
                    (from + 0.014, 0.02),
                ];
                gun.round(barrel, &coil, false, Glow);
            }
            let mouth = [
                (0.18, 0.022),
                (0.184, 0.031),
                (0.202, 0.031),
                (0.202, 0.02),
                (0.188, 0.018),
            ];
            gun.round(barrel, &mouth, false, steel);
            gun.round(barrel, &[(0.189, 0.018), (0.19, 0.0)], false, Glow);
        }
        MeltWeaponKind::Thermite => {
            // The drum with the next charges.
            let drum = at(0.0, -0.036, -0.066);
            let wide = [
                (-0.031, 0.0),
                (-0.031, 0.03),
                (-0.027, 0.034),
                (0.027, 0.034),
                (0.031, 0.03),
                (0.031, 0.0),
            ];
            gun.round(drum, &wide, true, yellow);
            for side in [-1.0, 1.0] {
                let near: f32 = side * 0.0312;
                let far = side * 0.034;
                let cap = [
                    (near.min(far), 0.0),
                    (near.min(far), 0.014),
                    (near.max(far), 0.014),
                    (near.max(far), 0.0),
                ];
                gun.round(drum, &cap, true, Glow);
            }
            gun.block(at(0.0, 0.0, 0.066), at(0.052, 0.06, 0.056), 0.01, 0.0, dark);
            let pipe = [
                (0.09, 0.0),
                (0.09, 0.026),
                (0.178, 0.026),
                (0.18, 0.031),
                (0.2, 0.031),
                (0.2, 0.023),
                (0.12, 0.021),
            ];
            gun.round(barrel, &pipe, false, steel);
            gun.round(barrel, &[(0.125, 0.022), (0.126, 0.0)], false, Glow);
        }
    }
    gun.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guns_look_outward_and_end_at_their_muzzle() {
        for kind in MeltWeaponKind::ALL {
            let mesh = gun(kind);
            let front = mesh.vertices.iter().map(|vertex| -vertex.position[2]);
            let front = front.fold(0.0, f32::max);
            assert!((front + kind.muzzle().z).abs() < 0.012, "{kind:?} {front}");
            for three in mesh.indices.as_chunks::<3>().0 {
                let corners = three.map(|index| mesh.vertices[index as usize]);
                let [a, b, c] = corners.map(|corner| Vec3::from(corner.position));
                let way = (b - a).cross(c - a);
                let normals: Vec3 = corners.iter().map(|v| Vec3::from(v.normal)).sum();
                assert!(way.dot(normals) >= -1e-9, "{kind:?} {a} {b} {c}");
            }
        }
    }
}
