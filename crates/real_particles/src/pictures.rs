//! The pictures that particles show when the game brings none. All are drawn
//! in code, so they cost nothing to download.

use real_engine::prelude::*;
use serde::{Deserialize, Serialize};

/// What a particle looks like when its emitter has no image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Picture {
    /// Soft and round.
    #[default]
    Dot,
    /// A torn puff, for smoke, dust and clouds. Comes in four kinds.
    Cloud,
    /// A tongue of fire that points up. Comes in four kinds.
    Flame,
    /// A glint with four rays.
    Star,
    /// A small piece of paper, for confetti.
    Paper,
}

/// Pictures with several kinds hold this many across and down.
pub(crate) const KINDS: u32 = 2;
const CELL: u32 = 128;

/// One image for each [`Picture`].
#[derive(Resource, Debug, Clone, Copy)]
pub struct ParticlePictures {
    dot: Handle<Image>,
    cloud: Handle<Image>,
    flame: Handle<Image>,
    star: Handle<Image>,
    paper: Handle<Image>,
}

impl ParticlePictures {
    pub(crate) fn new(images: &mut Assets<Image>) -> Self {
        Self {
            dot: images.add(draw(1, 64, |p, _| (1.0, dot(p)))),
            cloud: images.add(draw(KINDS, CELL, cloud)),
            flame: images.add(draw(KINDS, CELL, flame)),
            star: images.add(draw(1, CELL, |p, _| (1.0, star(p)))),
            paper: images.add(draw(1, 32, |p, _| (1.0, paper(p)))),
        }
    }

    pub fn get(&self, picture: Picture) -> Handle<Image> {
        match picture {
            Picture::Dot => self.dot,
            Picture::Cloud => self.cloud,
            Picture::Flame => self.flame,
            Picture::Star => self.star,
            Picture::Paper => self.paper,
        }
    }
}

impl Picture {
    /// Whether every particle picks one of several kinds.
    pub(crate) fn has_kinds(self) -> bool {
        matches!(self, Self::Cloud | Self::Flame)
    }
}

/// Fills a grid of `kinds` by `kinds` cells. `paint` gets a place from -1 to 1,
/// Y down, and the number of the cell, and returns brightness and opacity.
fn draw(kinds: u32, cell: u32, paint: impl Fn(Vec2, u32) -> (f32, f32)) -> Image {
    let size = kinds * cell;
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let place = Vec2::new((x % cell) as f32 + 0.5, (y % cell) as f32 + 0.5);
            let kind = y / cell * kinds + x / cell;
            let (bright, opacity) = paint(place / cell as f32 * 2.0 - 1.0, kind);
            let bright = (bright.clamp(0.0, 1.0) * 255.0).round() as u8;
            let opacity = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba.extend([bright, bright, bright, opacity]);
        }
    }
    Image {
        width: size,
        height: size,
        rgba,
        nearest: false,
    }
}

fn dot(p: Vec2) -> f32 {
    let inside = (1.0 - p.length_squared()).max(0.0);
    inside * inside
}

/// Several round lumps with a torn edge.
fn cloud(p: Vec2, kind: u32) -> (f32, f32) {
    let seed = kind as f32 * 17.3 + 3.1;
    // Bends the outline, so that it is no circle.
    let bend = Vec2::new(
        layers(p * 1.6 + Vec2::splat(seed)),
        layers(p * 1.6 + Vec2::splat(seed + 40.0)),
    ) - 0.5;
    let q = p + bend * 0.75;
    let body = smooth(1.0, 0.1, q.length());
    let lumps = layers(p * 2.6 + Vec2::new(seed * 2.0, seed));
    let fine = layers(p * 6.5 + Vec2::new(seed, seed * 3.0));
    let torn = (body * 1.35 - (1.0 - lumps) * 0.75 - (1.0 - fine) * 0.22).clamp(0.0, 1.0);
    // Never up to the edge of the cell, which would show as a straight line.
    let room = smooth(1.0, 0.72, p.length());
    let bright = 0.72 + 0.28 * smooth(0.25, 0.75, lumps * 0.7 + fine * 0.3);
    (bright, smooth(0.0, 0.85, torn) * room)
}

/// Wide at the bottom and licking up to a tip.
fn flame(p: Vec2, kind: u32) -> (f32, f32) {
    let seed = kind as f32 * 11.7 + 5.3;
    // 0 at the bottom, 1 at the top.
    let up = (1.0 - p.y) * 0.5;
    let sway = (layers(Vec2::new(seed, up * 2.2 + seed)) - 0.5) * 1.1 * up;
    let width = 0.62 * (up * 3.2).min(1.0).sqrt() * (1.0 - up).max(0.0).powf(0.8) + 0.02;
    let side = (p.x + sway).abs() / width;
    let torn = layers(Vec2::new(p.x * 3.4 + seed, p.y * 2.0 + seed * 2.0));
    let body = smooth(1.15, 0.15, side + (torn - 0.5) * 0.9 * up);
    let ends = smooth(0.03, 0.24, up) * smooth(0.99, 0.62, up);
    (0.8 + 0.2 * body, body * ends)
}

/// Thin rays, up and down and sideways, around a bright heart.
fn star(p: Vec2) -> f32 {
    let ray = |along: f32, across: f32| {
        let reach = (1.0 - along.abs()).max(0.0);
        reach * reach * (-(across / (0.012 + 0.05 * reach * reach)).powi(2)).exp()
    };
    let heart = (-p.length_squared() * 38.0).exp();
    let halo = (1.0 - p.length()).max(0.0).powi(3) * 0.22;
    ray(p.x, p.y) + ray(p.y, p.x) + heart + halo
}

fn paper(p: Vec2) -> f32 {
    let edge = (p.x.abs() / 0.62).max(p.y.abs() / 0.9);
    smooth(1.0, 0.92, edge)
}

/// Goes from 0 at `from` to 1 at `to`, which may be the smaller one.
fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let t = ((value - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Noise of three sizes on top of each other, from 0 to 1.
fn layers(p: Vec2) -> f32 {
    noise(p) * 0.55 + noise(p * 2.1 + 17.0) * 0.3 + noise(p * 4.3 + 41.0) * 0.15
}

fn noise(p: Vec2) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let blend = f * f * (3.0 - 2.0 * f);
    let corner = |x: f32, y: f32| hash(cell + Vec2::new(x, y));
    let top = corner(0.0, 0.0) + (corner(1.0, 0.0) - corner(0.0, 0.0)) * blend.x;
    let bottom = corner(0.0, 1.0) + (corner(1.0, 1.0) - corner(0.0, 1.0)) * blend.x;
    top + (bottom - top) * blend.y
}

/// The same everywhere, because it only uses whole numbers.
fn hash(p: Vec2) -> f32 {
    let mut bits = (p.x as i32 as u32).wrapping_mul(0x9E37_79B1)
        ^ (p.y as i32 as u32).wrapping_mul(0x85EB_CA77);
    bits = (bits ^ (bits >> 15)).wrapping_mul(0x2C1B_3C6D);
    bits = (bits ^ (bits >> 12)).wrapping_mul(0x297A_2D39);
    bits ^= bits >> 15;
    (bits >> 8) as f32 / (1 << 24) as f32
}
