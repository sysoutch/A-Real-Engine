//! Turns pictures into pixel art: few pixels, few colors, and a dark line
//! around everything.

use std::collections::BTreeMap;

use image::{Rgba, RgbaImage};

use crate::shrink::{Area, Sheet};
use crate::PixelArt;

/// Averages of many colors are dull and flat, so they get stronger again.
const COLORFUL: f32 = 1.25;
const CONTRAST: f32 = 1.18;
const MIDDLE: f32 = 0.53;
/// How the line is mixed: a part of the color below it, and a dark blue.
const LINE_KEEPS: f32 = 0.45;
const LINE: [f32; 3] = [7.0, 6.3, 11.9];
/// How often colors move to the middle of what they stand for.
const ROUNDS: usize = 10;

/// A picture as pixel art of this size.
pub fn pixel_art(picture: &RgbaImage, size: (u32, u32), art: &PixelArt) -> RgbaImage {
    let whole = Area {
        left: 0.0,
        top: 0.0,
        right: picture.width() as f32,
        bottom: picture.height() as f32,
    };
    let small = Sheet::read(picture).shrink(whole, size);
    let mut made = draw(&[small], art, [false; 4]);
    made.pop().expect("one goes in, one comes out")
}

/// Pictures that already have the right size, all in the same colors.
/// `lines` says on which sides of a picture a thing that touches the side ends
/// there and gets its line: left, top, right and bottom.
pub(crate) fn draw(pictures: &[Sheet], art: &PixelArt, lines: [bool; 4]) -> Vec<RgbaImage> {
    let strong = |pixel: &[f32; 4]| {
        let color = [0, 1, 2].map(|part| pixel[part] / pixel[3].max(1e-3));
        let gray = color.iter().sum::<f32>() / 3.0;
        color.map(|part| {
            let part = (gray + (part - gray) * COLORFUL).clamp(0.0, 1.0);
            let part = (part - 0.5) * CONTRAST + MIDDLE + art.brightness;
            (part * 255.0).clamp(0.0, 255.0) as u8
        })
    };
    let solid = |pixel: &[f32; 4]| pixel[3] > 0.5;
    let mut used = BTreeMap::new();
    let all = pictures.iter().flat_map(|picture| &picture.pixels);
    for pixel in all.filter(|pixel| solid(pixel)) {
        *used.entry(strong(pixel)).or_insert(0u32) += 1;
    }
    let palette = choose_colors(&used, art.colors.max(1) as usize);
    let known: BTreeMap<[u8; 3], [f32; 3]> = used
        .keys()
        .map(|color| (*color, palette[nearest(&palette, as_numbers(*color)).0]))
        .collect();
    let draw = |picture: &Sheet| {
        let (width, height) = (picture.width as i64, picture.height as i64);
        let is_solid = |x: i64, y: i64| {
            let ends = [x < 0, y < 0, x >= width, y >= height];
            match ends.iter().position(|outside| *outside) {
                Some(side) => !lines[side],
                None => solid(&picture.pixels[(y * width + x) as usize]),
            }
        };
        RgbaImage::from_fn(picture.width, picture.height, |x, y| {
            let pixel = &picture.pixels[(y * picture.width + x) as usize];
            if !solid(pixel) {
                return Rgba([0; 4]);
            }
            let mut color = known[&strong(pixel)];
            let (x, y) = (x as i64, y as i64);
            let around = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)];
            if art.outline && !around.iter().all(|(x, y)| is_solid(*x, *y)) {
                for (part, line) in color.iter_mut().zip(LINE) {
                    *part = *part * LINE_KEEPS + line;
                }
            }
            let [red, green, blue] = color.map(|part| part.round() as u8);
            Rgba([red, green, blue, 255])
        })
    };
    pictures.iter().map(draw).collect()
}

fn as_numbers(color: [u8; 3]) -> [f32; 3] {
    color.map(|part| part as f32)
}

fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum()
}

fn nearest(palette: &[[f32; 3]], color: [f32; 3]) -> (usize, f32) {
    let all = palette.iter().map(|other| distance(*other, color));
    all.enumerate()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((0, 0.0))
}

/// The colors that stand best for all that are used, with how often each is.
/// The same pictures always give the same colors.
fn choose_colors(used: &BTreeMap<[u8; 3], u32>, most: usize) -> Vec<[f32; 3]> {
    let colors: Vec<([f32; 3], f32)> = used
        .iter()
        .map(|(color, count)| (as_numbers(*color), *count as f32))
        .collect();
    let Some(common) = colors.iter().max_by(|a, b| a.1.total_cmp(&b.1)) else {
        return vec![[0.0; 3]];
    };
    if colors.len() <= most {
        return colors.into_iter().map(|(color, _)| color).collect();
    }
    // It starts with colors that are far from each other. Rare ones count
    // less, but a small red button on a gray thing still gets its red.
    let mut palette = vec![common.0];
    let mut away: Vec<f32> = colors.iter().map(|c| distance(c.0, common.0)).collect();
    while palette.len() < most {
        let lonely = |index: &usize| away[*index] * colors[*index].1.sqrt();
        let next = (0..colors.len()).max_by(|a, b| lonely(a).total_cmp(&lonely(b)));
        let next = colors[next.expect("there are colors")].0;
        palette.push(next);
        for (away, (color, _)) in away.iter_mut().zip(&colors) {
            *away = away.min(distance(*color, next));
        }
    }
    for _ in 0..ROUNDS {
        let mut sums = vec![([0.0; 3], 0.0); palette.len()];
        for (color, count) in &colors {
            let (sum, all) = &mut sums[nearest(&palette, *color).0];
            for (sum, part) in sum.iter_mut().zip(color) {
                *sum += part * count;
            }
            *all += count;
        }
        for (color, (sum, all)) in palette.iter_mut().zip(sums) {
            if all > 0.0 {
                *color = sum.map(|part| part / all);
            }
        }
    }
    palette
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A round thing that gets brighter to the right, with a red dot.
    fn ball() -> RgbaImage {
        RgbaImage::from_fn(128, 128, |x, y| {
            let from = |x: u32, y: u32, at: (f32, f32)| {
                ((x as f32 - at.0).powi(2) + (y as f32 - at.1).powi(2)).sqrt()
            };
            if from(x, y, (64.0, 64.0)) > 50.0 {
                Rgba([0; 4])
            } else if from(x, y, (50.0, 50.0)) < 9.0 {
                Rgba([220, 30, 20, 255])
            } else {
                let shade = 60 + (x + y / 8) as u8;
                Rgba([shade, shade, shade, 255])
            }
        })
    }

    #[test]
    fn pixel_art_has_few_colors_and_a_line_around() {
        let art = PixelArt {
            colors: 6,
            ..Default::default()
        };
        let plain = PixelArt {
            outline: false,
            ..art
        };
        let without = pixel_art(&ball(), (16, 16), &plain);
        let solid = |picture: &RgbaImage| {
            let pixels = picture.pixels().filter(|pixel| pixel.0[3] > 0);
            pixels.copied().collect::<Vec<_>>()
        };
        let mut colors = solid(&without);
        assert!(without.pixels().all(|p| [0, 255].contains(&p.0[3])));
        colors.sort_by_key(|pixel| pixel.0);
        colors.dedup();
        assert!(colors.len() <= 6, "{colors:?}");
        let is_red = |pixel: &&Rgba<u8>| pixel.0[0] > pixel.0[1].saturating_add(80);
        assert!(colors.iter().any(|pixel| is_red(&pixel)), "{colors:?}");

        let with = pixel_art(&ball(), (16, 16), &art);
        assert_eq!(solid(&with).len(), solid(&without).len());
        // The first solid pixel from the left is part of the line.
        let first = (0..16).find(|x| with.get_pixel(*x, 8).0[3] > 0).unwrap();
        let at = |picture: &RgbaImage, x| picture.get_pixel(x, 8).0[0];
        assert!(at(&with, first) < at(&without, first) / 2 + 10);
        assert_eq!(at(&with, first + 2), at(&without, first + 2));
        assert_eq!(pixel_art(&ball(), (16, 16), &art), with, "always the same");
    }

    #[test]
    fn what_touches_a_side_ends_there_only_if_told() {
        let full = Sheet {
            width: 3,
            height: 3,
            pixels: vec![[0.8, 0.8, 0.8, 1.0]; 9],
        };
        let art = PixelArt::default();
        let made = draw(&[full], &art, [false, false, false, true]).remove(0);
        let middle = made.get_pixel(1, 1).0[0];
        assert_eq!(made.get_pixel(0, 0).0[0], middle);
        assert!(made.get_pixel(1, 2).0[0] < middle);
    }
}
