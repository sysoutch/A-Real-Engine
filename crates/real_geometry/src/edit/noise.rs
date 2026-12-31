//! Smooth values that look random and are the same for the same seed.

use glam::IVec3;
use real_engine::prelude::*;

/// Each finer layer is so much smaller and weaker than the one before.
const FINER: f32 = 2.0;
const WEAKER: f32 = 0.5;

/// From -1 to 1, with about one hill to a meter. Each layer adds finer ones.
pub fn noise(at: Vec3, layers: usize, seed: u32) -> f32 {
    let (mut at, mut strength) = (at, 1.0);
    let (mut sum, mut most) = (0.0, 0.0);
    for layer in 0..layers.max(1) as u32 {
        sum += single(at, seed.wrapping_add(layer.wrapping_mul(0x9E37_79B9))) * strength;
        most += strength;
        at *= FINER;
        strength *= WEAKER;
    }
    sum / most
}

/// A random value in each corner of a grid, and soft steps between them.
fn single(at: Vec3, seed: u32) -> f32 {
    let cell = at.floor();
    let part = at - cell;
    let part = part * part * (Vec3::splat(3.0) - part * 2.0);
    let cell = cell.as_ivec3();
    let mut sum = 0.0;
    for corner in 0..8 {
        let side = IVec3::new(corner & 1, corner >> 1 & 1, corner >> 2 & 1);
        let near = Vec3::ONE - (side.as_vec3() - part).abs();
        sum += random(cell.wrapping_add(side), seed) * near.x * near.y * near.z;
    }
    sum
}

/// From -1 to 1. The large odd numbers only mix the bits well.
fn random(cell: IVec3, seed: u32) -> f32 {
    let [x, y, z] = cell.to_array().map(|part| part as u32);
    let mut mixed = x.wrapping_mul(0x8DA6_B343)
        ^ y.wrapping_mul(0xD816_3841)
        ^ z.wrapping_mul(0xCB1A_B31F)
        ^ seed.wrapping_mul(0x9E37_79B9);
    mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x2C1B_3C6D);
    mixed = (mixed ^ (mixed >> 12)).wrapping_mul(0x297A_2D39);
    ((mixed ^ (mixed >> 15)) & 0xFFFF) as f32 / 32767.5 - 1.0
}
