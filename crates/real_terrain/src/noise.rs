//! Random numbers that belong to a place.

use real_engine::glam::{IVec3, Vec2, Vec3};

pub(crate) fn hash(at: IVec3, seed: u32) -> f32 {
    let mut h = seed ^ 0x9E37_79B9;
    for part in at.to_array() {
        h = (h ^ part as u32).wrapping_mul(0x85EB_CA6B);
        h ^= h >> 13;
    }
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 16;
    (h >> 8) as f32 / (1 << 24) as f32
}

/// Soft hills between -1 and 1.
pub(crate) fn noise(place: Vec3, seed: u32) -> f32 {
    let first = place.floor();
    let part = place - first;
    let smooth = part * part * part * (part * (part * 6.0 - 15.0) + 10.0);
    let first = first.as_ivec3();
    let mut sum = 0.0;
    for corner in 0..8 {
        let step = IVec3::new(corner & 1, corner >> 1 & 1, corner >> 2);
        let weight = (Vec3::ONE - smooth) + step.as_vec3() * (2.0 * smooth - 1.0);
        sum += hash(first + step, seed) * weight.element_product();
    }
    sum * 2.0 - 1.0
}

pub(crate) fn fbm(place: Vec3, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut size, mut total) = (0.0, 1.0, 0.0);
    let mut at = place;
    for octave in 0..octaves {
        sum += noise(at, seed + octave * 101) * size;
        total += size;
        size *= 0.5;
        // Turned a little, or the grid would show.
        at = Vec3::new(
            at.x * 1.6 + at.z * 1.2,
            at.y * 2.03,
            at.z * 1.6 - at.x * 1.2,
        ) + 17.3;
    }
    sum / total
}

pub(crate) fn fbm2(place: Vec2, octaves: u32, seed: u32) -> f32 {
    fbm(Vec3::new(place.x, 0.37, place.y), octaves, seed)
}
