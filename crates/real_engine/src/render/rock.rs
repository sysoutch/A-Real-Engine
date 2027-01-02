//! Boulders, made from a ball that many flat cuts and noise turn into stone.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3};

use super::mesh::Random;
use super::Mesh;

const CUTS: usize = 28;
const CUT_DEPTH: f32 = 0.3;
const LEDGES: f32 = 7.0;
/// Where the ball is cut off, as a share of half its height.
const FLOOR: f32 = 0.6;

fn hash(at: Vec3) -> f32 {
    let mut h = 0x9E37_79B9u32;
    for part in [at.x, at.y, at.z] {
        h = (h ^ part as i32 as u32).wrapping_mul(0x85EB_CA6B);
        h ^= h >> 13;
    }
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 16;
    (h >> 8) as f32 / (1 << 24) as f32
}

fn noise(at: Vec3) -> f32 {
    let first = at.floor();
    let part = at - first;
    let part = part * part * (3.0 - 2.0 * part);
    let mix = |a: f32, b: f32, share: f32| a + (b - a) * share;
    let corner = |x: f32, y: f32, z: f32| hash(first + Vec3::new(x, y, z));
    let row = |y, z| mix(corner(0.0, y, z), corner(1.0, y, z), part.x);
    let face = |z| mix(row(0.0, z), row(1.0, z), part.y);
    mix(face(0.0), face(1.0), part.z)
}

fn fbm(mut at: Vec3) -> f32 {
    let (mut sum, mut size, mut all) = (0.0, 0.5, 0.0);
    for _ in 0..5 {
        sum += noise(at) * size;
        all += size;
        at = at * 2.03 + 11.7;
        size *= 0.5;
    }
    sum / all
}

impl Mesh {
    /// A boulder of about this size with ledges and flat broken faces. It
    /// stands on the ground, and every `seed` makes another one. `finer` cuts
    /// all triangles into four that many times: 4 is usual.
    pub fn rock(size: Vec3, seed: u32, finer: u32) -> Self {
        let mut random = Random::new(seed.wrapping_mul(0x9E37_79B9) | 1);
        // The first ones are alike.
        (0..4).for_each(|_| {
            random.next();
        });
        let mut any = || random.next();
        let cuts: [(Vec3, f32); CUTS] = std::array::from_fn(|_| {
            let way = Vec3::new(any(), any(), any()) * 2.0 - 1.0;
            let far = 1.0 - CUT_DEPTH + CUT_DEPTH * any();
            (way.normalize_or(Vec3::X), far)
        });
        let offset = Vec3::new(17.13, 3.71, 9.37) * (seed % 1000) as f32;
        let mut mesh = Self::icosphere(1.0, finer);
        for vertex in &mut mesh.vertices {
            let way = Vec3::from(vertex.position);
            let cut = cuts
                .iter()
                .fold(1.0f32, |least, (normal, far)| match way.dot(*normal) {
                    along if along > 1e-3 => least.min(far / along),
                    _ => least,
                });
            let at = way * 1.8 + offset;
            let ridge = 1.0 - (noise(at * 2.1 + 7.0) * 2.0 - 1.0).abs();
            let far = cut * (1.0 + (fbm(at) - 0.5) * 0.28 + ridge * ridge * 0.1);
            let mut place = way * far * size * 0.5;
            // Layers that go in and out.
            let around = Vec3::new(way.x, 0.0, way.z) * 3.0 + offset;
            let band = place.y / size.y * LEDGES + noise(around) * 0.6;
            let step = ((band.rem_euclid(1.0) - 0.5) * 2.0).abs();
            let ledge = 1.0 - 0.08 * step * step * (3.0 - 2.0 * step);
            place.x *= ledge;
            place.z *= ledge;
            let floor = -size.y * 0.5 * FLOOR;
            if place.y < floor {
                place.y += (floor - place.y) * 0.9;
            }
            place.y -= floor;
            vertex.uv = Vec2::new(way.z.atan2(way.x) / TAU + 0.5, place.y / size.y).into();
            vertex.position = place.into();
        }
        let mut normals = vec![Vec3::ZERO; mesh.vertices.len()];
        for three in mesh.indices.as_chunks::<3>().0 {
            let corners = [0, 1, 2].map(|i| Vec3::from(mesh.vertices[three[i] as usize].position));
            let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
            for index in three {
                normals[*index as usize] += normal;
            }
        }
        for (vertex, normal) in mesh.vertices.iter_mut().zip(normals) {
            vertex.normal = normal.normalize_or(Vec3::Y).into();
        }
        mesh
    }
}
