//! Chance that is the same every time, for everything that is made from a seed.

use std::f32::consts::TAU;

use glam::Vec3;

/// Numbers that look random and are the same every time.
#[derive(Debug, Clone)]
pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Self {
        // Neighboring seeds must not give similar things, and zero gives only zeros.
        let mixed = (seed ^ 0x9E37_79B9).wrapping_mul(0x85EB_CA6B);
        Self((mixed ^ (mixed >> 13)).max(1))
    }

    /// From 0 to 1.
    pub fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.roll()
    }

    /// Around zero, up to `most` to both sides.
    pub fn about(&mut self, most: f32) -> f32 {
        self.between(-most, most)
    }

    /// A direction, every one as likely as any other.
    pub fn way(&mut self) -> Vec3 {
        let (y, turn) = (self.about(1.0), self.between(0.0, TAU));
        let wide = (1.0 - y * y).sqrt();
        Vec3::new(wide * turn.cos(), y, wide * turn.sin())
    }
}
