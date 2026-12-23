//! The pictures of the platformer that are drawn in code: what is in the sky,
//! water, shadows and the plate of the counter. Most of them come twice, smooth
//! and in pixel art, in this order.

use real_engine::prelude::*;

/// Pixels of pixel art in one meter of the level.
pub const PIXELS: u32 = 16;
/// How many smooth pixels take the place of one of pixel art.
const FINE: u32 = 6;

type Rgba = [u8; 4];

const CLEAR: Rgba = [0, 0, 0, 0];

/// A picture that is still being drawn.
struct Canvas {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl Canvas {
    fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            rgba: vec![0; (width * height * 4) as usize],
        }
    }

    /// Pixels outside the picture are ignored.
    fn put(&mut self, x: i32, y: i32, color: Rgba) {
        if x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height {
            let at = ((y as u32 * self.width + x as u32) * 4) as usize;
            self.rgba[at..at + 4].copy_from_slice(&color);
        }
    }

    /// Hard pixels for art, soft ones for the sky and the sun.
    fn image(self, nearest: bool) -> Image {
        Image {
            width: self.width,
            height: self.height,
            rgba: self.rgba,
            nearest,
        }
    }
}

fn mix(a: Rgba, b: Rgba, amount: f32) -> Rgba {
    std::array::from_fn(|part| {
        let (a, b) = (a[part] as f32, b[part] as f32);
        (a + (b - a) * amount.clamp(0.0, 1.0)) as u8
    })
}

fn white(alpha: f32) -> Rgba {
    [255, 255, 255, (alpha.clamp(0.0, 1.0) * 255.0) as u8]
}

/// The part of a picture that holds one of `count` cells side by side. It is
/// a hair smaller than the cell, so that the neighbors never show at its edge.
pub fn cell(index: u32, count: u32) -> Vec4 {
    let inset = 0.0005 / count as f32;
    let left = index as f32 / count as f32;
    Vec4::new(left + inset, 0.0, left + 1.0 / count as f32 - inset, 1.0)
}

/// Draws the same thing smooth and in pixel art. `size` is in pixels of the
/// art, and `color` gets places in between.
fn twice(size: (u32, u32), color: impl Fn(Vec2, bool) -> Rgba) -> [Image; 2] {
    [FINE, 1].map(|fine| {
        let mut canvas = Canvas::new(size.0 * fine, size.1 * fine);
        for y in 0..canvas.height as i32 {
            for x in 0..canvas.width as i32 {
                let place = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / fine as f32;
                canvas.put(x, y, color(place, fine == 1));
            }
        }
        canvas.image(fine == 1)
    })
}

/// White that is solid at the bottom and gone at the top. Pixel art gets steps.
pub fn fade() -> [Image; 2] {
    [(1, 128, false), (1, 22, true)].map(|(width, height, hard)| {
        let mut canvas = Canvas::new(width, height);
        for y in 0..height as i32 {
            let down = y as f32 / (height - 1) as f32;
            canvas.put(0, y, white(down * down * (3.0 - 2.0 * down)));
        }
        canvas.image(hard)
    })
}

/// A disc with a glow around it, in white.
pub fn sun() -> [Image; 2] {
    let size = 96;
    twice((size, size), |place, hard| {
        let middle = size as f32 * 0.5;
        let far = place.distance(Vec2::splat(middle)) / middle;
        let soft = if hard { 200.0 } else { 50.0 };
        let core = 1.0 - ((far - 0.2) * soft).clamp(0.0, 1.0);
        let mut glow = (1.0 - far).max(0.0).powf(2.4) * 0.6;
        if hard {
            glow = (glow * 10.0).floor() / 10.0;
        }
        white(core.max(glow))
    })
}

/// Stars on a clear sky. Repeats sideways.
pub fn stars() -> [Image; 2] {
    let size = (320, 140);
    let mut random = 7u32;
    let mut next = || {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        random as f32 / u32::MAX as f32
    };
    let stars: Vec<(Vec2, f32)> = (0..110)
        .map(|_| {
            let place = Vec2::new(next() * 316.0 + 2.0, next() * 136.0 + 2.0);
            (place.floor() + 0.5, 0.25 + 0.75 * next())
        })
        .collect();
    twice(size, |place, hard| {
        let near = stars.iter().map(|(star, bright)| {
            let far = place.distance(*star);
            match hard {
                true => (far < 0.5) as u32 as f32 * bright,
                false => bright * (1.0 - far / (0.5 + bright * 0.7)).max(0.0),
            }
        });
        white(near.fold(0.0, f32::max))
    })
}

/// A dark spot for the ground under things.
pub fn blot() -> [Image; 2] {
    twice((16, 4), |place, hard| {
        let far = ((place - Vec2::new(8.0, 2.0)) / Vec2::new(8.0, 2.0)).length();
        let dark = match hard {
            true => (far < 1.0) as u32 as f32 * 0.45,
            false => (1.0 - far).clamp(0.0, 1.0).powf(0.8) * 0.75,
        };
        [0, 0, 0, (dark * 255.0) as u8]
    })
}

/// Water with waves on top, eight meters of it. Repeats sideways.
pub fn water() -> [Image; 2] {
    let width = 128.0;
    twice((128, 24), |place, hard| {
        let turn = place.x / width * std::f32::consts::TAU;
        let wave = |count: f32, shift: f32| (turn * count + shift).sin();
        let mut top = 2.6 + wave(4.0, 0.0) * 1.1 + wave(7.0, 2.0) * 0.7;
        if hard {
            top = top.round();
        }
        let down = place.y - top;
        if down < 0.0 {
            let edge = if hard { 0.0 } else { 1.0 + down * 2.0 };
            return white(edge.max(0.0));
        }
        let (light, deep) = ([112, 214, 226, 215], [22, 84, 140, 235]);
        let mut share = (down / 17.0).sqrt();
        if hard {
            share = (share * 5.0).floor() / 5.0;
        }
        let color = mix(light, deep, share);
        // Foam on the edge, and streaks of light below.
        let foam = 1.0 - (down - 0.9 - wave(11.0, 1.0) * 0.3).max(0.0) * 1.6;
        let lines = wave(3.0, down * 0.5) * wave(8.0, -down * 0.8 + 1.0);
        let streak = ((lines - 0.55) * 1.6).max(0.0) * (1.0 - down / 18.0).max(0.0);
        let shine = if hard {
            (foam > 0.3) as u32 as f32 + (streak > 0.2) as u32 as f32 * 0.4
        } else {
            foam.max(streak)
        };
        mix(color, [236, 252, 255, 245], shine)
    })
}

/// Heaps of white, lit from the upper left. The first number is where a puff
/// is, then how high, and how large it is.
pub fn clouds() -> Vec<[Image; 2]> {
    let shapes: [&[(f32, f32, f32)]; 3] = [
        &[
            (9.0, 15.0, 7.0),
            (18.0, 11.0, 9.5),
            (30.0, 13.0, 8.5),
            (40.0, 16.0, 6.0),
        ],
        &[(9.0, 14.0, 6.0), (17.0, 10.0, 8.0), (27.0, 14.0, 6.5)],
        &[
            (10.0, 16.0, 6.5),
            (20.0, 12.0, 8.5),
            (32.0, 10.0, 9.8),
            (45.0, 13.0, 8.0),
            (55.0, 16.5, 5.5),
        ],
    ];
    shapes
        .into_iter()
        .map(|puffs| {
            let width = puffs.iter().map(|puff| puff.0 + puff.2).fold(0.0, f32::max) as u32 + 4;
            twice((width, 26), |place, hard| {
                // Puffs grow together where they meet.
                let height = |place: Vec2| {
                    let sum: f32 = puffs
                        .iter()
                        .map(|(x, y, size)| {
                            let mut offset = place - Vec2::new(*x, *y);
                            // Flat below.
                            if offset.y > 0.0 {
                                offset.y *= 1.8;
                            }
                            let small = (place.x * 0.55 + y).sin() * (place.y * 0.6 + x).cos();
                            let tiny = (place.x * 1.1 + x).sin() * (place.y * 1.2 - x).sin();
                            let depth =
                                size * (1.0 + small * 0.08 + tiny * 0.035) - offset.length();
                            (depth * 1.1).exp()
                        })
                        .sum();
                    sum.ln() / 1.1
                };
                let out = height(place);
                let slope = Vec2::new(
                    height(place + Vec2::X * 0.4) - height(place - Vec2::X * 0.4),
                    height(place - Vec2::Y * 0.4) - height(place + Vec2::Y * 0.4),
                ) / 0.8;
                let steep = 1.6 / (1.0 + out.max(0.0) * 0.45);
                let way = Vec3::new(-slope.x * steep, -slope.y * steep, 0.8).normalize();
                let alpha = match hard {
                    true => (out > 0.0) as u32 as f32,
                    false => {
                        let soft = (out * 0.8).clamp(0.0, 1.0);
                        soft * soft * (3.0 - 2.0 * soft)
                    }
                };
                if alpha == 0.0 {
                    return CLEAR;
                }
                let mut light = way.dot(Vec3::new(-0.45, 0.8, 0.4).normalize()) * 0.5 + 0.5;
                if hard {
                    light = (light * 4.0).round() / 4.0;
                }
                let mut color = mix([158, 186, 222, 255], [255, 255, 255, 255], light * 1.2);
                color[3] = (alpha * 255.0) as u8;
                color
            })
        })
        .collect()
}

/// A dark plate with round ends for the coin counter, `width` pixels wide.
pub fn plate(width: u32) -> [Image; 2] {
    let height = 14;
    twice((width, height), |place, hard| {
        let radius = height as f32 * 0.5;
        let nearest = place.x.clamp(radius, width as f32 - radius);
        let inside = radius - place.distance(Vec2::new(nearest, radius));
        let (rim, fill) = ([20, 22, 44, 235], [34, 38, 70, 190]);
        if hard {
            return match inside {
                ..0.0 => CLEAR,
                ..1.0 => [214, 178, 92, 255],
                ..2.0 => rim,
                _ => fill,
            };
        }
        let mut color = mix([255, 226, 140, 235], fill, (inside - 0.55) * 4.0);
        color[3] = (color[3] as f32 * (inside * 5.0).clamp(0.0, 1.0)) as u8;
        color
    })
}
