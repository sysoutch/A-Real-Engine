//! Turns pictures into pixel art: few pixels, few colors, and a dark line
//! around everything. Colors between two others can be mixed as patterns.

use std::collections::BTreeMap;

use image::{Rgba, RgbaImage};

use crate::palette::{as_seen, ready_made, Color, Palette};
use crate::shrink::{Area, Sheet};
use crate::{Dither, PixelArt};

/// Averages of many colors are dull and flat, so they get stronger again.
const COLORFUL: f32 = 1.25;
const CONTRAST: f32 = 1.18;
const MIDDLE: f32 = 0.53;
/// How the line is mixed: a part of the color below it, and a dark blue.
const LINE_KEEPS: f32 = 0.45;
const LINE: [f32; 3] = [7.0, 6.3, 11.9];
/// How often colors move to the middle of what they stand for.
const ROUNDS: usize = 10;
/// In which order the pixels of a pattern get the other color.
const PATTERN: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
/// A pattern of two colors that are far from each other looks like noise.
const FAR_APART: f32 = 0.06;
/// A shadow on yellow may turn gray or brown, but not green: another hue counts
/// this many times.
const HUE: f32 = 3.0;
/// And one with another hue than what it stands for looks like confetti.
const MOTLEY: f32 = 6.0;
/// All colors of a palette with one hue are closer in it than this.
const ONE_HUE: f32 = 260.0;
/// A lonely pixel closer than this to those around it is a mistake of making
/// the picture small. One further away is an eye or a button.
const LONELY: f32 = 70.0;

/// A picture as pixel art of this size. A palette from a file is not known
/// here, so it counts as an automatic one.
pub fn pixel_art(picture: &RgbaImage, size: (u32, u32), art: &PixelArt) -> RgbaImage {
    let whole = Area {
        left: 0.0,
        top: 0.0,
        right: picture.width() as f32,
        bottom: picture.height() as f32,
    };
    let small = Sheet::read(picture).shrink(whole, size);
    let colors = match &art.palette {
        Palette::Ready(name) => ready_made(name),
        _ => None,
    };
    let mut made = draw(&[small], art, colors.as_deref(), [false; 4]);
    made.pop().expect("one goes in, one comes out")
}

/// The colors that pixels may have.
struct Colors {
    all: Vec<[f32; 3]>,
    /// Where they are among those that they are compared with.
    places: Vec<[f32; 3]>,
    /// Fixed colors rarely fit exactly, so the one that looks closest counts.
    /// Automatic ones are averages of numbers, and are compared as numbers.
    fixed: bool,
    /// They are shades of one color, so only how bright they are counts.
    shades: bool,
}

impl Colors {
    fn new(all: Vec<[f32; 3]>, fixed: bool) -> Self {
        let mut colors = Self {
            all,
            places: Vec::new(),
            fixed,
            shades: false,
        };
        colors.places = colors
            .all
            .iter()
            .map(|color| colors.place(*color))
            .collect();
        let places = colors.places.iter();
        let mut pairs = places.flat_map(|a| colors.places.iter().map(move |b| (*a, *b)));
        colors.shades = fixed && pairs.all(|(a, b)| colors.hue(a, b) < ONE_HUE);
        colors
    }

    fn place(&self, color: [f32; 3]) -> [f32; 3] {
        match self.fixed {
            true => as_seen(color).map(|part| part * 255.0),
            false => color,
        }
    }

    /// The part of the difference between two places that is their hue. What is
    /// brighter and what is stronger does not count.
    fn hue(&self, a: [f32; 3], b: [f32; 3]) -> f32 {
        if !self.fixed {
            return 0.0;
        }
        let strength = |[_, x, y]: [f32; 3]| x.hypot(y);
        let rest = (a[0] - b[0]).powi(2) + (strength(a) - strength(b)).powi(2);
        (distance(a, b) - rest).max(0.0)
    }

    /// How different two places look, squared.
    fn apart(&self, a: [f32; 3], b: [f32; 3]) -> f32 {
        match self.shades {
            true => (a[0] - b[0]).powi(2),
            false => distance(a, b) + self.hue(a, b) * (HUE - 1.0),
        }
    }

    fn closest(&self, wanted: [f32; 3]) -> usize {
        let all = self.places.iter().map(|place| self.apart(*place, wanted));
        let closest = all.enumerate().min_by(|a, b| a.1.total_cmp(&b.1));
        closest.map_or(0, |(index, _)| index)
    }

    fn nearest(&self, color: [f32; 3]) -> usize {
        self.closest(self.place(color))
    }

    /// The two colors that make this one together, the first being the
    /// closest, and how much of the second one is in it, up to a half.
    fn pair(&self, color: [f32; 3]) -> (usize, usize, f32) {
        let wanted = self.place(color);
        let first = self.closest(wanted);
        let start = self.places[first];
        let away = |to: [f32; 3]| [0, 1, 2].map(|part| to[part] - start[part]);
        let to = away(wanted);
        let mut best = (first, 0.0, self.apart(wanted, start));
        for (index, place) in self.places.iter().enumerate() {
            let way = away(*place);
            let long: f32 = way.iter().map(|part| part * part).sum();
            if long < 1e-3 {
                continue;
            }
            let along: f32 = way.iter().zip(to).map(|(way, to)| way * to).sum();
            let along = match self.shades {
                // As much of it as makes it as bright.
                true => to[0] / way[0] * long,
                false => along,
            };
            let share = (along / long).clamp(0.0, 0.5);
            let mixed = [0, 1, 2].map(|part| start[part] + way[part] * share);
            let stranger = match self.shades {
                true => 0.0,
                false => (self.hue(wanted, *place) - self.hue(wanted, start)).max(0.0),
            };
            let far = long * FAR_APART + stranger * MOTLEY;
            let off = self.apart(wanted, mixed) + far * share;
            if off < best.2 {
                best = (index, share, off);
            }
        }
        (first, best.0, best.1)
    }

    /// The line around something of this color.
    fn line(&self, color: [f32; 3]) -> [f32; 3] {
        let mut dark = color;
        for (part, line) in dark.iter_mut().zip(LINE) {
            *part = *part * LINE_KEEPS + line;
        }
        if !self.fixed {
            return dark;
        }
        // One of the palette that is darker, or there would be no line.
        let limit = self.place(color)[0] - 1.0;
        let wanted = self.place(dark);
        let darker = self.places.iter().zip(&self.all);
        let darker = darker.filter(|(place, _)| place[0] < limit);
        darker
            .min_by(|a, b| {
                self.apart(*a.0, wanted)
                    .total_cmp(&self.apart(*b.0, wanted))
            })
            .map_or(color, |(_, color)| *color)
    }
}

/// Pictures that already have the right size, all in the same colors: `fixed`
/// ones, or those that fit best. `lines` says on which sides of a picture a
/// thing that touches the side ends there and gets its line: left, top, right
/// and bottom.
pub(crate) fn draw(
    pictures: &[Sheet],
    art: &PixelArt,
    fixed: Option<&[Color]>,
    lines: [bool; 4],
) -> Vec<RgbaImage> {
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
    let colors = match fixed {
        Some(fixed) => Colors::new(fixed.iter().copied().map(as_numbers).collect(), true),
        None => Colors::new(choose_colors(&used, art.colors.max(1) as usize), false),
    };
    let mixes = !matches!(art.dither, Dither::Off | Dither::Scattered) && art.dithering > 0.0;
    let known: BTreeMap<[u8; 3], (usize, usize, f32)> = used
        .keys()
        .map(|color| {
            let color_as_numbers = as_numbers(*color);
            let mix = match mixes {
                true => colors.pair(color_as_numbers),
                false => (colors.nearest(color_as_numbers), 0, 0.0),
            };
            (*color, mix)
        })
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
        let mut chosen: Vec<Option<usize>> = match art.dither {
            Dither::Scattered if art.dithering > 0.0 => {
                let wanted = picture.pixels.iter();
                let wanted = wanted.map(|pixel| solid(pixel).then(|| as_numbers(strong(pixel))));
                scatter(
                    wanted.collect(),
                    picture.width as usize,
                    &colors,
                    art.dithering,
                )
            }
            _ => {
                let place = |index: usize| (index % width as usize, index / width as usize);
                let pixels = picture.pixels.iter().enumerate();
                let pick = |(index, pixel): (usize, &[f32; 4])| {
                    let mix = known[&strong(pixel)];
                    mixed(mix, place(index), art)
                };
                pixels
                    .map(|pixel| solid(pixel.1).then(|| pick(pixel)))
                    .collect()
            }
        };
        if art.calm {
            // Patterns are made of single pixels.
            let plain = art.dither == Dither::Off;
            calm(
                &mut chosen,
                picture.width as usize,
                plain.then_some(&colors),
            );
        }
        RgbaImage::from_fn(picture.width, picture.height, |x, y| {
            let Some(index) = chosen[(y * picture.width + x) as usize] else {
                return Rgba([0; 4]);
            };
            let mut color = colors.all[index];
            let (x, y) = (x as i64, y as i64);
            let around = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)];
            if art.outline && !around.iter().all(|(x, y)| is_solid(*x, *y)) {
                color = colors.line(color);
            }
            let [red, green, blue] = color.map(|part| part.round() as u8);
            Rgba([red, green, blue, 255])
        })
    };
    pictures.iter().map(draw).collect()
}

/// Which of two colors a pixel gets, so that many of them together look like
/// the color between.
fn mixed((first, second, share): (usize, usize, f32), at: (usize, usize), art: &PixelArt) -> usize {
    // The same two colors make the same pattern, whichever is closer.
    let turned = first > second;
    let place = match art.dither {
        Dither::Checks => {
            // Only halves, and everything close to a half counts as one.
            let is_half = share > 0.5 - 0.35 * art.dithering;
            match (is_half, (at.0 + at.1) % 2 == usize::from(turned)) {
                (true, true) => return second,
                _ => return first,
            }
        }
        _ => (PATTERN[at.1 % 4][at.0 % 4] as f32 + 0.5) / 16.0,
    };
    let place = if turned { 1.0 - place } else { place };
    match place < share * art.dithering {
        true => second,
        false => first,
    }
}

/// Gives what is wrong with the color of a pixel to its neighbors, which make
/// up for it. (The way of Floyd and Steinberg.)
fn scatter(
    mut wanted: Vec<Option<[f32; 3]>>,
    width: usize,
    colors: &Colors,
    strength: f32,
) -> Vec<Option<usize>> {
    let mut chosen = vec![None; wanted.len()];
    for index in 0..wanted.len() {
        let Some(color) = wanted[index] else {
            continue;
        };
        let color = color.map(|part| part.clamp(0.0, 255.0));
        let nearest = colors.nearest(color);
        chosen[index] = Some(nearest);
        let given = colors.all[nearest];
        let x = index % width;
        for (is_there, step, share) in [
            (x + 1 < width, 1, 7.0),
            (x > 0, width.saturating_sub(1), 3.0),
            (true, width, 5.0),
            (x + 1 < width, width + 1, 1.0),
        ] {
            let next = wanted.get_mut(index + step).filter(|_| is_there);
            if let Some(Some(next)) = next {
                for part in 0..3 {
                    next[part] += (color[part] - given[part]) * strength * share / 16.0;
                }
            }
        }
    }
    chosen
}

/// Single pixels that differ a little from all around them become like those,
/// and those with nothing around them go: what is left of thin ropes. Without
/// `colors`, only the latter.
fn calm(chosen: &mut [Option<usize>], width: usize, colors: Option<&Colors>) {
    let before = chosen.to_vec();
    let height = before.len() / width.max(1);
    for index in 0..before.len() {
        let Some(own) = before[index] else {
            continue;
        };
        let (x, y) = (index % width, index / width);
        let mut around: Vec<(usize, usize)> = Vec::new();
        for near_y in y.saturating_sub(1)..(y + 2).min(height) {
            for near_x in x.saturating_sub(1)..(x + 2).min(width) {
                let near = near_y * width + near_x;
                let Some(color) = before[near].filter(|_| near != index) else {
                    continue;
                };
                match around.iter_mut().find(|(known, _)| *known == color) {
                    Some((_, count)) => *count += 1,
                    None => around.push((color, 1)),
                }
            }
        }
        if around.is_empty() {
            chosen[index] = None;
        }
        let Some(colors) = colors else {
            continue;
        };
        let is_alone = around.iter().all(|(color, _)| *color != own);
        let most = around.iter().max_by_key(|(color, count)| (*count, *color));
        if let Some((most, _)) = most.filter(|_| is_alone) {
            if distance(colors.all[*most], colors.all[own]) < LONELY * LONELY {
                chosen[index] = Some(*most);
            }
        }
    }
}

fn as_numbers(color: Color) -> [f32; 3] {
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
pub(crate) fn choose_colors(used: &BTreeMap<[u8; 3], u32>, most: usize) -> Vec<[f32; 3]> {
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
            ..art.clone()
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
        let made = draw(&[full], &art, None, [false, false, false, true]).remove(0);
        let middle = made.get_pixel(1, 1).0[0];
        assert_eq!(made.get_pixel(0, 0).0[0], middle);
        assert!(made.get_pixel(1, 2).0[0] < middle);
    }

    /// A strip that goes from black to white.
    fn ramp() -> Sheet {
        let gray = |index: usize| (index % 64) as f32 / 63.0;
        Sheet {
            width: 64,
            height: 16,
            pixels: (0..64 * 16)
                .map(|index| [gray(index), gray(index), gray(index), 1.0])
                .collect(),
        }
    }

    #[test]
    fn patterns_show_colors_that_a_palette_does_not_have() {
        let two = [[0, 0, 0], [255, 255, 255]];
        let make = |dither| {
            let art = PixelArt {
                dither,
                dithering: 1.0,
                outline: false,
                ..Default::default()
            };
            draw(&[ramp()], &art, Some(&two), [false; 4]).remove(0)
        };
        let bright = |picture: &RgbaImage, from: u32| {
            let pixels = (0..16).flat_map(|y| (from..from + 8).map(move |x| (x, y)));
            pixels
                .filter(|(x, y)| picture.get_pixel(*x, *y).0[0] == 255)
                .count()
        };
        let hard = make(Dither::Off);
        assert!([0, 128].contains(&bright(&hard, 8)) && [0, 128].contains(&bright(&hard, 48)));
        for dither in [Dither::Pattern, Dither::Scattered] {
            let made = make(dither);
            let steps: Vec<usize> = (0..8).map(|part| bright(&made, part * 8)).collect();
            assert!(steps.is_sorted(), "{dither:?}: {steps:?}");
            let between = steps.iter().filter(|count| (8..120).contains(*count));
            assert!(between.count() >= 3, "{dither:?}: {steps:?}");
        }
        let checks = make(Dither::Checks);
        assert!((0..8).any(|part| bright(&checks, part * 8) == 64));
    }

    #[test]
    fn fixed_colors_are_the_only_ones_also_in_the_line() {
        for (name, _) in crate::palette::READY {
            let allowed = ready_made(name).unwrap();
            let art = PixelArt {
                palette: Palette::Ready(name.into()),
                ..Default::default()
            };
            let made = pixel_art(&ball(), (24, 24), &art);
            let solid = made.pixels().filter(|pixel| pixel.0[3] > 0);
            for pixel in solid {
                assert!(allowed.contains(&[pixel.0[0], pixel.0[1], pixel.0[2]]));
            }
        }
    }

    #[test]
    fn shadows_on_yellow_do_not_turn_green() {
        let all = ready_made("PICO-8").unwrap();
        let colors = Colors::new(all.iter().copied().map(as_numbers).collect(), true);
        let is_green = |color: [f32; 3]| color[1] > color[0] + 20.0 && color[1] > color[2] + 20.0;
        for shade in 3..=10 {
            let part = shade as f32 / 10.0;
            let yellow = [250.0 * part, 215.0 * part, 40.0 * part];
            let (first, second, share) = colors.pair(yellow);
            assert!(!is_green(colors.all[first]), "{yellow:?}");
            assert!(share < 0.05 || !is_green(colors.all[second]), "{yellow:?}");
            assert!(!is_green(colors.line(colors.all[first])));
        }
    }

    #[test]
    fn palettes_of_one_hue_show_how_bright_things_are() {
        for (name, is_one) in [("Game Boy", true), ("Four grays", true), ("PICO-8", false)] {
            let all = ready_made(name).unwrap();
            let colors = Colors::new(all.iter().copied().map(as_numbers).collect(), true);
            assert_eq!(colors.shades, is_one, "{name}");
        }
        let art = PixelArt {
            palette: Palette::Ready("Game Boy".into()),
            ..Default::default()
        };
        let blue = RgbaImage::from_fn(64, 16, |x, _| {
            Rgba([x as u8 * 2, x as u8 * 3, 60 + x as u8 * 3, 255])
        });
        let made = pixel_art(&blue, (32, 8), &art);
        let used: std::collections::BTreeSet<_> = made.pixels().map(|pixel| pixel.0).collect();
        assert!(used.len() >= 3, "{used:?}");
    }

    #[test]
    fn lonely_pixels_go_and_eyes_stay() {
        let gray = |shade: f32| [shade, shade, shade];
        let colors = Colors::new(vec![gray(100.0), gray(120.0), gray(250.0)], false);
        let mut chosen = vec![Some(0); 49];
        chosen[16] = Some(1);
        chosen[32] = Some(2);
        calm(&mut chosen, 7, Some(&colors));
        assert_eq!((chosen[16], chosen[32]), (Some(0), Some(2)));
        let mut chosen = vec![None; 49];
        chosen[16] = Some(1);
        chosen[31..33].fill(Some(2));
        calm(&mut chosen, 7, None);
        assert_eq!((chosen[16], chosen[31]), (None, Some(2)));
    }
}
