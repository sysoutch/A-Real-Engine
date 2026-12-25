//! Paints the pictures of boughs, leaves and bark. They are painted larger and
//! then made smaller, which gives smooth edges.

use std::f32::consts::{PI, TAU};

use real_engine::prelude::*;

use real_engine::dice::Dice;

/// The width and height of one picture of leaves, in pixels. Two of them stand
/// next to each other.
const LEAVES: usize = 512;
const BARK: (usize, usize) = (256, 512);
/// How much larger it is painted.
const FINER: usize = 2;
/// Kept free around each picture, so that small versions do not mix them.
const MARGIN: f32 = 0.02;
/// Turned by this much, every leaf grows into the largest gap.
pub const GOLDEN: f32 = 2.399_963;

/// Colors from the shade (0) to the sun (1), as numbers of a picture.
#[derive(Clone, Copy)]
pub struct Shades([Vec3; 5]);

impl Shades {
    /// Shade is cooler than the color itself, and what the sun shines on is
    /// warmer.
    pub fn leaves(color: Vec3) -> Self {
        let own = to_picture(color);
        let cool = Vec3::new(0.72, 0.98, 1.14);
        let warm = Vec3::new(1.12, 1.03, 0.76);
        Self([
            own * 0.40 * cool,
            own * 0.66 * cool.lerp(Vec3::ONE, 0.4),
            own,
            (own * 1.24 * Vec3::ONE.lerp(warm, 0.6)).min(Vec3::ONE),
            (own * 1.42 * warm + 0.09).min(Vec3::ONE),
        ])
    }

    pub fn wood(color: Vec3) -> Self {
        let own = to_picture(color);
        Self([0.42, 0.68, 1.0, 1.26, 1.55].map(|light| (own * light).min(Vec3::ONE)))
    }

    pub fn snow() -> Self {
        Self([
            Vec3::new(0.52, 0.64, 0.80),
            Vec3::new(0.68, 0.78, 0.90),
            Vec3::new(0.82, 0.89, 0.96),
            Vec3::new(0.92, 0.95, 0.99),
            Vec3::ONE,
        ])
    }

    pub fn at(&self, light: f32) -> Vec3 {
        let light = light.clamp(0.0, 1.0) * 4.0;
        let low = (light as usize).min(3);
        self.0[low].lerp(self.0[low + 1], light - low as f32)
    }

    /// The same as light, for the corners of a mesh.
    pub fn light(&self, light: f32) -> Vec3 {
        let color = self.at(light);
        srgb(color.x, color.y, color.z).truncate()
    }
}

/// From light to the numbers of a picture, 0 to 1.
fn to_picture(light: Vec3) -> Vec3 {
    let part = |c: f32| match c.clamp(0.0, 1.0) {
        c if c <= 0.003_130_8 => c * 12.92,
        c => 1.055 * c.powf(1.0 / 2.4) - 0.055,
    };
    Vec3::new(part(light.x), part(light.y), part(light.z))
}

struct Canvas {
    size: (usize, usize),
    /// What is painted over an edge comes back at the other side.
    around: bool,
    rgba: Vec<[u8; 4]>,
}

impl Canvas {
    fn new(width: usize, height: usize, around: bool) -> Self {
        let size = (width * FINER, height * FINER);
        Self {
            size,
            around,
            rgba: vec![[0; 4]; size.0 * size.1],
        }
    }

    /// Fills a shape without dents.
    fn fill(&mut self, corners: &[Vec2], color: Vec3) {
        let paint = (color.clamp(Vec3::ZERO, Vec3::ONE) * 255.0).to_array();
        let paint = [paint[0] as u8, paint[1] as u8, paint[2] as u8, 255];
        let low = corners.iter().fold(f32::MAX, |low, c| low.min(c.y));
        let high = corners.iter().fold(f32::MIN, |high, c| high.max(c.y));
        let (width, height) = (self.size.0 as i32, self.size.1 as i32);
        for row in low.round() as i32..high.round() as i32 {
            let y = row as f32 + 0.5;
            let (mut left, mut right) = (f32::MAX, f32::MIN);
            for (index, a) in corners.iter().enumerate() {
                let b = corners[(index + 1) % corners.len()];
                if (a.y <= y) != (b.y <= y) {
                    let x = a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y);
                    left = left.min(x);
                    right = right.max(x);
                }
            }
            if left > right || !(self.around || (0..height).contains(&row)) {
                continue;
            }
            let start = (row.rem_euclid(height) * width) as usize;
            for column in left.round() as i32..right.round() as i32 {
                if self.around || (0..width).contains(&column) {
                    self.rgba[start + column.rem_euclid(width) as usize] = paint;
                }
            }
        }
    }

    /// A pointed leaf or needle: one half in the light, one in the shade.
    fn leaf(&mut self, stem: Vec2, way: Vec2, long: f32, wide: f32, shades: &Shades, light: f32) {
        let way = way.normalize_or(Vec2::Y);
        let side = Vec2::new(-way.y, way.x);
        // The half that looks up and to the left is the lighter one.
        let side = if side.dot(Vec2::new(-0.5, -0.85)) > 0.0 {
            side
        } else {
            -side
        };
        let tip = stem + way * long;
        for (half, extra) in [(-1.0, -0.10), (1.0, 0.09)] {
            let edge = side * wide * half;
            self.fill(
                &[
                    stem,
                    stem + way * long * 0.42 + edge,
                    stem + way * long * 0.72 + edge * 0.72,
                    tip,
                ],
                shades.at(light + extra),
            );
        }
    }

    /// The picture in its real size. Colors run out into what is see-through,
    /// or dark edges would show around the leaves.
    fn finish(self) -> Image {
        let (width, height) = (self.size.0 / FINER, self.size.1 / FINER);
        let mut colors = vec![Vec3::ZERO; width * height];
        let mut alphas = vec![0.0f32; width * height];
        for y in 0..self.size.1 {
            for x in 0..self.size.0 {
                let [r, g, b, a] = self.rgba[y * self.size.0 + x];
                if a > 0 {
                    let at = y / FINER * width + x / FINER;
                    colors[at] += Vec3::new(r as f32, g as f32, b as f32);
                    alphas[at] += 1.0;
                }
            }
        }
        let mut known: Vec<bool> = alphas.iter().map(|&count| count > 0.0).collect();
        let (mut mean, mut painted) = (Vec3::ZERO, 0.0f32);
        for (color, &count) in colors.iter_mut().zip(&alphas) {
            if count > 0.0 {
                *color /= count;
                mean += *color;
                painted += 1.0;
            }
        }
        mean /= painted.max(1.0);
        const SPREAD: usize = 6;
        for _ in 0..SPREAD {
            let before = known.clone();
            for y in 0..height {
                for x in 0..width {
                    if before[y * width + x] {
                        continue;
                    }
                    let mut near = [None; 4];
                    near[0] = (x > 0).then(|| y * width + x - 1);
                    near[1] = (x + 1 < width).then(|| y * width + x + 1);
                    near[2] = (y > 0).then(|| (y - 1) * width + x);
                    near[3] = (y + 1 < height).then(|| (y + 1) * width + x);
                    let found = near.into_iter().flatten().filter(|&at| before[at]);
                    let (sum, count) = found.fold((Vec3::ZERO, 0.0), |(sum, n), at| {
                        (sum + colors[at], n + 1.0)
                    });
                    if count > 0.0 {
                        colors[y * width + x] = sum / count;
                        known[y * width + x] = true;
                    }
                }
            }
        }
        let whole = (FINER * FINER) as f32;
        let mut rgba = Vec::with_capacity(width * height * 4);
        for ((color, alpha), known) in colors.into_iter().zip(alphas).zip(known) {
            let color = if known { color } else { mean };
            let alpha = alpha / whole * 255.0;
            rgba.extend([color.x, color.y, color.z, alpha].map(|part| (part + 0.5) as u8));
        }
        Image {
            width: width as u32,
            height: height as u32,
            rgba,
            nearest: false,
        }
    }
}

/// One of the two pictures that share an image.
#[derive(Clone, Copy, PartialEq)]
pub enum Half {
    First,
    Second,
}

impl Half {
    /// From a place in the picture to one in the image, both 0 to 1.
    pub fn uv(self, x: f32, y: f32) -> Vec2 {
        let start = if self == Self::First { 0.0 } else { 0.5 };
        let inside = |at: f32| MARGIN + at * (1.0 - 2.0 * MARGIN);
        Vec2::new(start + inside(x) * 0.5, inside(y))
    }

    pub fn other(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }

    fn pixel(self, x: f32, y: f32) -> Vec2 {
        self.uv(x, y) * Vec2::new(2.0, 1.0) * (LEAVES * FINER) as f32
    }
}

/// Two boughs of a fir from above. They grow from the lower edge upwards.
/// `snow` is how much of them is white.
pub fn boughs(shades: &Shades, snow: f32) -> Image {
    let mut canvas = Canvas::new(LEAVES * 2, LEAVES, false);
    let mut dice = Dice::new(7);
    for half in [Half::First, Half::Second] {
        bough(&mut canvas, &mut dice, half, shades, snow);
    }
    canvas.finish()
}

fn bough(canvas: &mut Canvas, dice: &mut Dice, half: Half, shades: &Shades, snow: f32) {
    const TWIGS: u32 = 26;
    let white = Shades::snow();
    let unit = (LEAVES * FINER) as f32;
    let (from, to) = (half.pixel(0.5, 1.0), half.pixel(0.5, 0.04));
    let bow = dice.about(0.05) * unit;
    let stem = |at: f32| from.lerp(to, at) + Vec2::X * (at * PI).sin() * bow;
    // The ones close to the trunk lie below the others.
    for index in 0..=TWIGS {
        let last = index == TWIGS;
        let at = (0.05 + 0.86 * (index as f32 + dice.about(0.3)) / TWIGS as f32).clamp(0.0, 0.9);
        let side = if index % 2 == 0 { -1.0 } else { 1.0 };
        // Longest a third of the way out, which gives the bough its shape.
        let reach = ((at * 1.15 + 0.32).min(1.0) * PI).sin().max(0.0).powf(0.75) * 0.40 + 0.07;
        let reach = if last {
            0.11
        } else {
            reach * dice.between(0.84, 1.12)
        } * unit;
        let angle = (dice.between(44.0, 56.0) - 14.0 * at).to_radians() * side;
        let way = if last {
            Vec2::NEG_Y
        } else {
            Vec2::new(angle.sin(), -angle.cos())
        };
        let start = stem(at);
        let across = Vec2::new(-way.y, way.x);
        let tone = dice.about(0.08);
        let count = ((reach / unit * 62.0) as u32).max(6);
        for (shift, longer, top) in [(-0.24, 1.12, false), (0.0, 1.0, true)] {
            for number in 0..count {
                let along = (number as f32 + dice.between(0.0, 0.6)) / count as f32;
                let place = start + way * reach * along + Vec2::Y * 0.08 * along * along * reach;
                let turned = if number % 2 == 0 { across } else { -across };
                let lean = way * dice.between(0.75, 1.1) + turned * (1.0 - 0.45 * along);
                let long = unit * dice.between(0.052, 0.072) * longer * (1.05 - 0.25 * along);
                let mut light = 0.14 + 0.24 * at + 0.44 * along + shift + tone + dice.about(0.07);
                let mut kind = shades;
                if top && dice.roll() < snow * (0.65 + 0.6 * along) {
                    kind = &white;
                    light = 0.60 + 0.4 * along + dice.about(0.15);
                }
                canvas.leaf(place, lean, long, long * 0.18, kind, light);
            }
        }
    }
}

/// Two bunches of leaves that point away from a middle, the lighter ones on
/// top. `blossoms` from 0 to 1 is how many flowers grow between them.
pub fn bunches(shades: &Shades, snow: f32, blossoms: f32, blossom: Vec3) -> Image {
    let mut canvas = Canvas::new(LEAVES * 2, LEAVES, false);
    let mut dice = Dice::new(11);
    let white = Shades::snow();
    let petals = Shades::wood(blossom);
    for (half, leaves) in [(Half::First, 82), (Half::Second, 64)] {
        let middle = half.pixel(0.5, 0.5);
        let size = (LEAVES * FINER) as f32 * (0.5 - MARGIN);
        for index in 0..leaves {
            // From the rim to the middle, each over the ones before.
            let later = index as f32 / leaves as f32;
            let turn = index as f32 * GOLDEN + dice.about(0.3);
            let out = Vec2::new(turn.cos(), turn.sin());
            // The last stems start beyond the middle, or a hole would stay there.
            let far = (1.0 - later).powf(0.62) * 0.76 - 0.11;
            let place = middle + out * size * far;
            let way = out + Vec2::new(dice.about(0.55), dice.about(0.55) + 0.12);
            let long = size * dice.between(0.30, 0.40);
            let light = 0.20 + 0.50 * later - 0.16 * out.y * (1.0 - later) + dice.about(0.12);
            // Only the first one is snowy, for what looks up.
            let snowy = half == Half::First && dice.roll() < snow * 1.1;
            let (kind, light) = match snowy {
                true => (&white, light * 0.7 + 0.42),
                false => (shades, light),
            };
            canvas.leaf(place, way, long, long * 0.29, kind, light);
        }
        for index in 0..(blossoms.clamp(0.0, 1.0) * 14.0).round() as u32 {
            let turn = index as f32 * GOLDEN * 1.7 + dice.about(0.4);
            let far = dice.between(0.1, 0.72);
            let place = middle + Vec2::new(turn.cos(), turn.sin()) * size * far;
            let long = size * dice.between(0.085, 0.125);
            for petal in 0..5 {
                let turn = (petal as f32 / 5.0) * TAU + index as f32;
                let way = Vec2::new(turn.cos(), turn.sin());
                canvas.leaf(
                    place,
                    way,
                    long,
                    long * 0.42,
                    &petals,
                    dice.between(0.55, 0.85),
                );
            }
            let heart: Vec<Vec2> = (0..8)
                .map(|step| Vec2::from_angle(step as f32 / 8.0 * TAU) * long * 0.27 + place)
                .collect();
            canvas.fill(&heart, Vec3::new(0.98, 0.78, 0.22));
        }
    }
    canvas.finish()
}

/// Bark with long ridges and dark cracks, and its bumps. Both repeat.
pub fn bark(shades: &Shades) -> (Image, Image) {
    const RIDGES: u32 = 150;
    let mut dice = Dice::new(23);
    let mut canvas = Canvas::new(BARK.0, BARK.1, true);
    let mut heights = Canvas::new(BARK.0, BARK.1, true);
    let (width, height) = (canvas.size.0 as f32, canvas.size.1 as f32);
    let everything = [
        Vec2::ZERO,
        Vec2::new(width, 0.0),
        Vec2::new(width, height),
        Vec2::new(0.0, height),
    ];
    canvas.fill(&everything, shades.at(0.12));
    heights.fill(&everything, Vec3::ZERO);
    for number in 0..RIDGES {
        let later = number as f32 / RIDGES as f32;
        let from = Vec2::new(dice.roll() * width, dice.roll() * height);
        let long = height * dice.between(0.16, 0.40);
        let thick = width * dice.between(0.022, 0.046);
        let light = 0.26 + 0.44 * later + dice.about(0.10);
        let (sway, start) = (dice.between(0.008, 0.026) * width, dice.between(0.0, TAU));
        const ROWS: usize = 9;
        for (shift, grow, tone, high) in [
            (0.35, 1.35, -0.32, 0.15),
            (0.0, 1.0, 0.0, 0.75),
            (-0.35, 0.40, 0.17, 1.0),
        ] {
            let edge = |row: usize| {
                let at = row as f32 / (ROWS - 1) as f32;
                let half = thick * (at.clamp(0.04, 0.96) * PI).sin().powf(0.6) * grow;
                let x = from.x + (at * 4.0 + start).sin() * sway + shift * thick;
                let y = from.y + at * long;
                [Vec2::new(x - half, y), Vec2::new(x + half, y)]
            };
            for row in 0..ROWS - 1 {
                let ([a, b], [d, c]) = (edge(row), edge(row + 1));
                canvas.fill(&[a, b, c, d], shades.at(light + tone));
                heights.fill(&[a, b, c, d], Vec3::splat(high * (0.55 + 0.45 * later)));
            }
        }
    }
    (canvas.finish(), slopes(heights.finish()))
}

/// Turns heights into directions, with green pointing up.
fn slopes(heights: Image) -> Image {
    const STEEP: f32 = 2.2;
    let (width, height) = (heights.width as usize, heights.height as usize);
    let at =
        |x: usize, y: usize| heights.rgba[((y % height) * width + x % width) * 4] as f32 / 255.0;
    let mut rgba = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let right = at(x + 1, y) - at(x + width - 1, y);
            let down = at(x, y + 1) - at(x, y + height - 1);
            let way = Vec3::new(-right * STEEP, down * STEEP, 1.0).normalize();
            let part = |value: f32| ((value * 0.5 + 0.5) * 255.0 + 0.5) as u8;
            rgba.extend([part(way.x), part(way.y), part(way.z), 255]);
        }
    }
    Image { rgba, ..heights }
}
