//! Uneven numbers that are always the same at the same place.

use real_engine::glam::Vec3;

fn hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = 0x9E37_79B9u32;
    for part in [x, y, z] {
        h = (h ^ part as u32).wrapping_mul(0x85EB_CA6B);
        h ^= h >> 13;
    }
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 16;
    (h >> 8) as f32 / (1 << 24) as f32
}

/// Between 0 and 1.
pub(crate) fn noise(at: Vec3) -> f32 {
    let first = at.floor();
    let part = at - first;
    let part = part * part * (3.0 - 2.0 * part);
    let (x, y, z) = (first.x as i32, first.y as i32, first.z as i32);
    let mix = |a: f32, b: f32, share: f32| a + (b - a) * share;
    let row = |y: i32, z: i32| mix(hash(x, y, z), hash(x + 1, y, z), part.x);
    let face = |z: i32| mix(row(y, z), row(y + 1, z), part.y);
    mix(face(z), face(z + 1), part.z)
}

pub(crate) fn smoothstep(low: f32, high: f32, x: f32) -> f32 {
    let part = ((x - low) / (high - low)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}
