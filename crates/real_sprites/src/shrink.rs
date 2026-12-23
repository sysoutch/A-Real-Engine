//! Pictures as numbers from 0 to 1, multiplied by how solid they are, so that
//! see-through pixels do not darken their neighbors when they are averaged.

use image::{Rgba, RgbaImage};

#[derive(Debug, Clone)]
pub struct Sheet {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[f32; 4]>,
}

/// A part of a picture in its pixels, which may lie partly outside.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Sheet {
    pub fn read(picture: &RgbaImage) -> Self {
        let pixels = picture.pixels().map(|pixel| {
            let [red, green, blue, alpha] = pixel.0.map(|part| part as f32 / 255.0);
            [red * alpha, green * alpha, blue * alpha, alpha]
        });
        Self {
            width: picture.width(),
            height: picture.height(),
            pixels: pixels.collect(),
        }
    }

    /// The average of what lies below each pixel of the new size.
    pub fn shrink(&self, area: Area, (width, height): (u32, u32)) -> Self {
        let across = parts(area.left, area.right, width, self.width);
        let down = parts(area.top, area.bottom, height, self.height);
        // First the rows, then the columns, which is much less work.
        let mut rows = vec![[0.0; 4]; (width * self.height) as usize];
        let needed = down.iter().flatten().map(|part| part.0);
        let (first, last) = needed.fold((u32::MAX, 0), |(first, last), at| {
            (first.min(at), last.max(at))
        });
        for y in first..=last.min(self.height - 1) {
            for (x, parts) in across.iter().enumerate() {
                let sum = &mut rows[y as usize * width as usize + x];
                for (from, share) in parts {
                    let pixel = &self.pixels[(y * self.width + from) as usize];
                    for (sum, part) in sum.iter_mut().zip(pixel) {
                        *sum += part * share;
                    }
                }
            }
        }
        let mut pixels = vec![[0.0; 4]; (width * height) as usize];
        for (y, parts) in down.iter().enumerate() {
            for x in 0..width as usize {
                let sum = &mut pixels[y * width as usize + x];
                for (from, share) in parts {
                    let pixel = &rows[(from * width) as usize + x];
                    for (sum, part) in sum.iter_mut().zip(pixel) {
                        *sum += part * share;
                    }
                }
            }
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    pub fn picture(&self) -> RgbaImage {
        let byte = |part: f32| (part * 255.0).round().clamp(0.0, 255.0) as u8;
        let mut pixels = self.pixels.iter();
        RgbaImage::from_fn(self.width, self.height, |_, _| {
            let [red, green, blue, alpha] = pixels.next().copied().unwrap_or_default();
            let whole = |part: f32| byte(part / alpha.max(1e-4));
            Rgba([whole(red), whole(green), whole(blue), byte(alpha)])
        })
    }
}

/// Which pixels lie below each of `count` new ones between `low` and `high`,
/// and how much of the new one each covers.
fn parts(low: f32, high: f32, count: u32, all: u32) -> Vec<Vec<(u32, f32)>> {
    let step = (high - low) / count as f32;
    (0..count)
        .map(|index| {
            let start = low + step * index as f32;
            let end = start + step;
            let from = start.floor().max(0.0) as u32;
            let to = (end.ceil().max(0.0) as u32).min(all);
            (from..to)
                .map(|at| {
                    let covered = end.min(at as f32 + 1.0) - start.max(at as f32);
                    (at, covered.max(0.0) / step)
                })
                .filter(|(_, share)| *share > 0.0)
                .collect()
        })
        .collect()
}

/// Lets colors run out into what is see-through. The graphics card mixes
/// neighboring pixels, and would put a dark edge around everything otherwise.
pub fn bleed(picture: &mut RgbaImage) {
    const REACH: u32 = 4;
    let (width, height) = picture.dimensions();
    let mut edge: Vec<bool> = picture.pixels().map(|pixel| pixel.0[3] > 0).collect();
    for _ in 0..REACH {
        let mut filled = Vec::new();
        for y in 0..height {
            for x in 0..width {
                if edge[(y * width + x) as usize] {
                    continue;
                }
                let (mut sum, mut count) = ([0u32; 3], 0);
                for near_y in y.saturating_sub(1)..(y + 2).min(height) {
                    for near_x in x.saturating_sub(1)..(x + 2).min(width) {
                        if edge[(near_y * width + near_x) as usize] {
                            let near = picture.get_pixel(near_x, near_y).0;
                            for (sum, part) in sum.iter_mut().zip(near) {
                                *sum += part as u32;
                            }
                            count += 1;
                        }
                    }
                }
                if count > 0 {
                    filled.push((x, y, sum.map(|part| (part / count) as u8)));
                }
            }
        }
        for (x, y, [red, green, blue]) in filled {
            picture.put_pixel(x, y, Rgba([red, green, blue, 0]));
            edge[(y * width + x) as usize] = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn see_through_pixels_do_not_darken_others() {
        let mut picture = RgbaImage::new(4, 2);
        for y in 0..2 {
            picture.put_pixel(0, y, Rgba([200, 100, 0, 255]));
        }
        let whole = Area {
            left: 0.0,
            top: 0.0,
            right: 4.0,
            bottom: 2.0,
        };
        let small = Sheet::read(&picture).shrink(whole, (2, 1)).picture();
        assert_eq!(small.get_pixel(0, 0).0, [200, 100, 0, 128]);
        assert_eq!(small.get_pixel(1, 0).0[3], 0);

        // Outside of the picture there is nothing.
        let more = Area {
            left: -4.0,
            top: 0.0,
            right: 4.0,
            bottom: 2.0,
        };
        let small = Sheet::read(&picture).shrink(more, (2, 1)).picture();
        assert_eq!(small.get_pixel(0, 0).0[3], 0);
        assert_eq!(small.get_pixel(1, 0).0, [200, 100, 0, 64]);
        bleed(&mut picture);
        assert_eq!(picture.get_pixel(3, 0).0, [200, 100, 0, 0]);
    }
}
