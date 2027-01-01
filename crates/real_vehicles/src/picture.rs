//! Draws what vehicles are covered with: flakes in paint, rubber, leather, metal,
//! planks and canvas. The pictures are nearly white, because the colors are in the
//! meshes, and they repeat. So all vehicles share a few small ones.

use std::f32::consts::{PI, TAU};

use real_engine::background::each;
use real_engine::dice::Dice;
use real_engine::prelude::*;

use crate::shape::{Band, Skin};

/// Smooth chance that repeats after `cells`.
struct Hills {
    cells: [usize; 2],
    heights: Vec<f32>,
}

impl Hills {
    fn new(cells: [usize; 2], dice: &mut Dice) -> Self {
        Self {
            cells,
            heights: (0..cells[0] * cells[1]).map(|_| dice.about(1.0)).collect(),
        }
    }

    /// From -1 to 1, at a place from 0 to 1.
    fn at(&self, x: f32, y: f32) -> f32 {
        let [wide, high] = self.cells;
        let (x, y) = ((x - x.floor()) * wide as f32, (y - y.floor()) * high as f32);
        let (column, row) = (x.floor(), y.floor());
        let soft = |part: f32| part * part * (3.0 - 2.0 * part);
        let (right, down) = (soft(x - column), soft(y - row));
        let height = |column: usize, row: usize| self.heights[row % high * wide + column % wide];
        let (column, row) = (column as usize, row as usize);
        let up = height(column, row) * (1.0 - right) + height(column + 1, row) * right;
        let low = height(column, row + 1) * (1.0 - right) + height(column + 1, row + 1) * right;
        up * (1.0 - down) + low * down
    }
}

/// Rises from 0 to 1 between two values.
fn ramp(from: f32, to: f32, value: f32) -> f32 {
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// From 0 in the middle of a line that comes back after `every`, in the same measure.
fn to_line(at: f32, every: f32) -> f32 {
    let part = at / every;
    let part = part - part.floor();
    part.min(1.0 - part) * every
}

/// What is drawn in one place.
#[derive(Clone, Copy)]
struct Dot {
    color: Vec3,
    /// In millimeters.
    height: f32,
    /// Multiplied with how rough the material is.
    rough: f32,
    /// From 0 to 1, multiplied with how much the material is metal.
    metal: f32,
    /// Multiplied with the light it gives.
    glow: Vec3,
}

fn dot(light: f32, height: f32, rough: f32) -> Dot {
    Dot {
        color: Vec3::splat(light),
        height,
        rough,
        metal: 0.0,
        glow: Vec3::ONE,
    }
}

/// How light the pictures are. Their materials make up for it.
pub const LIGHT: f32 = 0.80;
/// Browsers draw them on one processor, which phones would notice.
const SMALLER: usize = if cfg!(target_arch = "wasm32") { 2 } else { 1 };
/// How far black lies below the surface in height maps, in meters.
pub const DEEP: f32 = 0.008;

/// A picture that is being put together from its top.
struct Sheet {
    wide: usize,
    color: Vec<u8>,
    bumps: Vec<u8>,
    surface: Vec<u8>,
    glow: Vec<u8>,
    /// In meters.
    heights: Vec<f32>,
}

fn bytes(color: Vec3) -> [u8; 4] {
    let [r, g, b] = (color.clamp(Vec3::ZERO, Vec3::ONE) * 255.0 + 0.5).to_array();
    [r as u8, g as u8, b as u8, 255]
}

impl Sheet {
    fn new(wide: usize) -> Self {
        Self {
            wide: wide / SMALLER,
            color: Vec::new(),
            bumps: Vec::new(),
            surface: Vec::new(),
            glow: Vec::new(),
            heights: Vec::new(),
        }
    }

    /// Adds `high` rows, which cover so many meters. `draw` gets a place from 0 to 1.
    /// Bumps end at the edges of a band, and go on where the whole picture repeats.
    /// It becomes as light as all others, so that colors stay as they were chosen.
    fn add(self, high: usize, meters: Vec2, draw: impl Fn(f32, f32) -> Dot + Sync) -> Self {
        let first = self.color.len();
        let mut sheet = self.add_as_is(high, meters, draw);
        let own = &mut sheet.color[first..];
        let linear: [f32; 256] = std::array::from_fn(|value| (value as f32 / 255.0).powf(2.2));
        let mean = own
            .iter()
            .skip(1)
            .step_by(4)
            .map(|value| linear[*value as usize]);
        let mean = mean.sum::<f32>() / (own.len() / 4) as f32;
        let lift = (LIGHT / mean).powf(1.0 / 2.2);
        for (index, value) in own.iter_mut().enumerate() {
            if index % 4 < 3 {
                *value = (*value as f32 * lift + 0.5).min(255.0) as u8;
            }
        }
        sheet
    }

    /// The same for what has dark and light places of its own.
    fn add_as_is(
        mut self,
        high: usize,
        meters: Vec2,
        draw: impl Fn(f32, f32) -> Dot + Sync,
    ) -> Self {
        let (wide, high) = (self.wide, high / SMALLER);
        let is_band = high < wide / 2;
        let mut heights = Vec::with_capacity(wide * high);
        let rows = each(high, |row| -> Vec<Dot> {
            let down = (row as f32 + 0.5) / high as f32;
            (0..wide)
                .map(|column| draw((column as f32 + 0.5) / wide as f32, down))
                .collect()
        });
        for dot in rows.iter().flatten() {
            self.color.extend(bytes(dot.color));
            self.surface
                .extend(bytes(Vec3::new(1.0, dot.rough, dot.metal)));
            self.glow.extend(bytes(dot.glow));
            heights.push(dot.height * 0.001);
        }
        let pixel = meters / Vec2::new(wide as f32, high as f32);
        let bumps = each(high, |y| {
            let (above, below) = match is_band {
                true => (y.saturating_sub(1), (y + 1).min(high - 1)),
                false => ((y + high - 1) % high, (y + 1) % high),
            };
            let bump = |x: usize| {
                let at = |x: usize, y: usize| heights[y * wide + x % wide];
                let right = (at(x + 1, y) - at(x + wide - 1, y)) / (pixel.x * 2.0);
                let down = (at(x, below) - at(x, above)) / (pixel.y * 2.0);
                let way = Vec3::new(-right, down, 1.0).normalize();
                let [r, g, b, _] = bytes(way * 0.5 + 0.5);
                [r, g, b, openness(&heights, wide, pixel, is_band, [x, y])]
            };
            (0..wide).map(bump).collect::<Vec<_>>()
        });
        let first = self.surface.len() - wide * high * 4;
        for (index, [r, g, b, open]) in bumps.into_iter().flatten().enumerate() {
            self.bumps.extend([r, g, b, 255]);
            self.surface[first + index * 4] = open;
        }
        self.heights.extend(heights);
        self
    }

    /// With a height map, whose white is the surface and whose black is [`DEEP`] below
    /// it. Only for what has gaps as deep as one sees, and repeats in both ways: in
    /// others, neighbors would come into view.
    fn done_deep(self) -> Drawn {
        let top = self.heights.iter().copied().fold(f32::MIN, f32::max);
        let gray = self.heights.iter().flat_map(|height| {
            let level = ((1.0 - (top - height) / DEEP).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            [level, level, level, 255]
        });
        let rgba = gray.collect();
        let drawn = self.done(false);
        Drawn {
            heights: Some(Image {
                rgba,
                ..drawn.color.clone()
            }),
            ..drawn
        }
    }

    fn done(self, glows: bool) -> Drawn {
        let high = self.color.len() / 4 / self.wide;
        let image = |rgba| Image {
            width: self.wide as u32,
            height: high as u32,
            rgba,
            nearest: false,
        };
        Drawn {
            color: image(self.color),
            bumps: image(self.bumps),
            surface: image(self.surface),
            glow: glows.then(|| image(self.glow)),
            heights: None,
        }
    }
}

/// How much of the sky a place sees, for the red of a surface picture (ambient
/// occlusion): gaps are darker than what rises beside them.
fn openness(heights: &[f32], wide: usize, pixel: Vec2, is_band: bool, [x, y]: [usize; 2]) -> u8 {
    let high = heights.len() / wide;
    let own = heights[y * wide + x];
    let wrapped = |value: i32, count: usize| match value {
        _ if value < 0 => (value + count as i32) as usize,
        _ if value >= count as i32 => value as usize - count,
        _ => value as usize,
    };
    let mut hidden = 0.0;
    for (right, down) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
        // The steepest way up to what stands there.
        let mut steep = 0.0f32;
        for far in [1i32, 3, 6] {
            let column = wrapped(x as i32 + right * far, wide);
            let row = y as i32 + down * far;
            let row = match is_band {
                true => row.clamp(0, high as i32 - 1) as usize,
                false => wrapped(row, high),
            };
            let there = heights[row * wide + column];
            let long = (right.abs() as f32 * pixel.x + down.abs() as f32 * pixel.y) * far as f32;
            steep = steep.max((there - own) / long);
        }
        hidden += steep * steep / (1.0 + steep * steep);
    }
    ((1.0 - hidden * 0.25) * 255.0 + 0.5) as u8
}

/// The pictures of one material.
#[derive(Clone)]
pub struct Drawn {
    color: Image,
    bumps: Image,
    surface: Image,
    glow: Option<Image>,
    heights: Option<Image>,
}

impl Drawn {
    /// Color, bumps, its shading with how rough and metallic it is, what gives light, and
    /// heights.
    pub fn all(self) -> [Option<Image>; 5] {
        [
            Some(self.color),
            Some(self.bumps),
            Some(self.surface),
            self.glow,
            self.heights,
        ]
    }
}

/// Fine flakes below clear paint, which is a little wavy and was wiped many times.
fn paint() -> Drawn {
    let mut dice = Dice::new(101);
    const CELLS: usize = 256;
    let flakes: Vec<(f32, f32)> = (0..CELLS * CELLS)
        .map(|_| (dice.roll(), dice.about(1.0)))
        .collect();
    let waves = Hills::new([44, 44], &mut dice);
    let broad = [5, 11].map(|cells| Hills::new([cells, cells], &mut dice));
    let wiped = Hills::new([90, 7], &mut dice);
    let specks = Hills::new([150, 150], &mut dice);
    let draw = |x: f32, y: f32| {
        let cell = |part: f32| ((part * CELLS as f32) as usize).min(CELLS - 1);
        let (flake, lean) = flakes[cell(y) * CELLS + cell(x)];
        let bright = ramp(0.80, 1.0, flake);
        let haze = broad[0].at(x, y) * 0.6 + broad[1].at(x, y) * 0.4;
        let wipe = wiped.at(x + broad[0].at(y, x) * 0.05, y).abs();
        let speck = ramp(0.72, 0.95, specks.at(x, y)) * ramp(-0.2, 0.6, haze);
        let light = 0.925 + bright * 0.075 + lean * 0.014 - speck * 0.05;
        let height = waves.at(x, y) * 0.018 + lean * bright * 0.03;
        let rough = 0.70 + haze * 0.15 + wipe * 0.10 + speck * 0.2;
        Dot {
            // More would look like dark specks where nothing shines.
            metal: bright * 0.15,
            ..dot(light, height, rough)
        }
    };
    Sheet::new(512).add(512, Vec2::splat(0.5), draw).done(false)
}

/// Painted plates of an airplane: lines between them, rivets along those, and streaks
/// that the wind drew behind.
fn panel() -> Drawn {
    const METERS: f32 = 1.6;
    let mut dice = Dice::new(103);
    // Rows of plates: where each ends, how many lie in it, and where the first begins.
    const ROWS: [(f32, usize, f32); 4] = [
        (0.34, 2, 0.0),
        (0.49, 1, 0.31),
        (0.83, 2, 0.62),
        (1.0, 1, 0.83),
    ];
    let tones: Vec<(f32, f32)> = (0..8)
        .map(|_| (dice.between(0.945, 1.0), dice.between(0.85, 1.0)))
        .collect();
    let bulge = Hills::new([9, 9], &mut dice);
    let broad = Hills::new([4, 5], &mut dice);
    let streaks = Hills::new([5, 120], &mut dice);
    let fine = Hills::new([170, 170], &mut dice);
    let draw = move |x: f32, y: f32| {
        let row = ROWS.iter().position(|(end, ..)| y < *end).unwrap_or(3);
        let begin = if row == 0 { 0.0 } else { ROWS[row - 1].0 };
        let (end, count, shift) = ROWS[row];
        let long = METERS / count as f32;
        let place = (x + 1.0 - shift) * count as f32;
        let plate = tones[row * 2 + place as usize % count];
        let at = Vec2::new(place * long, y * METERS);
        let edge = Vec2::new(to_line(at.x, long), (y - begin).min(end - y) * METERS);
        let near = edge.min_element();
        let gap = 1.0 - ramp(0.0010, 0.0026, near);
        let rivet =
            |line: f32, along: f32| Vec2::new(line - 0.017, to_line(along + 0.02, 0.04)).length();
        let rivet = rivet(edge.x, at.y).min(rivet(edge.y, at.x));
        let head = 1.0 - ramp(0.0026, 0.0042, rivet);
        let ring = (1.0 - ramp(0.0040, 0.0062, rivet)) * (1.0 - head);
        // Dirt that gathers at the lines and is drawn along.
        let grime = (1.0 - ramp(0.0, 0.05, near)) * ramp(-0.5, 0.7, streaks.at(x, y));
        let haze = broad.at(x, y);
        let light = plate.0 - gap * 0.30 - ring * 0.10 - grime * 0.05 + haze * 0.015;
        let pillow = ramp(0.0, 0.10, near) * 0.8 + bulge.at(x, y) * 0.35;
        let height = pillow - gap * 0.9 + head * 0.55 + fine.at(x, y) * 0.006;
        let rough = plate.1 * 0.82 + haze * 0.10 + grime * 0.14 + gap * 0.2;
        dot(light, height, rough)
    };
    Sheet::new(1024)
        .add(1024, Vec2::splat(METERS), draw)
        .done(false)
}

/// Linen over ribs, sewn and painted.
fn fabric() -> Drawn {
    const METERS: f32 = 0.68;
    let mut dice = Dice::new(107);
    let threads = Hills::new([128, 128], &mut dice);
    let broad = Hills::new([6, 4], &mut dice);
    let draw = move |x: f32, y: f32| {
        let weave = woven(x * 128.0, y * 128.0);
        let uneven = threads.at(x, y);
        // A tape over each rib, with its stitches.
        let rib = to_line((y - 0.25) * METERS, METERS * 0.5);
        let zigzag = to_line(x * METERS, 0.008) * 0.5;
        let tape = 1.0 - ramp(0.0165, 0.0180, rib + zigzag);
        let rim = (1.0 - ramp(0.0, 0.0016, (rib + zigzag - 0.0172).abs())) * 0.8;
        let knot = Vec2::new(to_line(x * METERS, METERS / 12.0), rib).length();
        let stitch = 1.0 - ramp(0.0025, 0.0050, knot);
        let sag = ramp(0.0, 0.17, rib);
        let haze = broad.at(x, y);
        let light = 0.955 + weave * 0.03 + uneven * 0.02 - rim * 0.10 - stitch * 0.05 + tape * 0.02
            - sag * 0.02
            + haze * 0.02;
        let height = weave * 0.10 * (1.0 - tape * 0.4) + uneven * 0.05 + tape * 0.35 - sag * 3.0
            + stitch * 0.8;
        dot(light, height, 0.86 + haze * 0.10 - weave * 0.05)
    };
    Sheet::new(512)
        .add(512, Vec2::splat(METERS), draw)
        .done(false)
}

/// Threads that go over and below each other, from -1 to 1.
fn woven(x: f32, y: f32) -> f32 {
    let (column, row) = (x.floor() as i32, y.floor() as i32);
    let (x, y) = (x.rem_euclid(1.0) - 0.5, y.rem_euclid(1.0) - 0.5);
    let (over, along) = match (column + row).rem_euclid(2) {
        0 => (x, y),
        _ => (y, x),
    };
    let round = (1.0 - over * over * 4.0).max(0.0).sqrt();
    round * (0.55 + 0.45 * (along * PI).cos()) * 2.0 - 1.0
}

/// Canvas of sails: threads, seams between its pieces, and folds.
fn canvas() -> Drawn {
    const METERS: f32 = 1.28;
    let mut dice = Dice::new(109);
    let threads = [
        Hills::new([256, 20], &mut dice),
        Hills::new([20, 256], &mut dice),
    ];
    let folds = Hills::new([14, 5], &mut dice);
    let broad = [4, 9].map(|cells| Hills::new([cells, cells], &mut dice));
    let draw = move |x: f32, y: f32| {
        let weave = woven(x * 256.0, y * 256.0);
        let uneven = threads[0].at(x, y) + threads[1].at(x, y);
        let stain = broad[0].at(x, y) * 0.6 + broad[1].at(x, y) * 0.4;
        let seam = to_line(x * METERS, METERS * 0.5);
        let flat = 1.0 - ramp(0.016, 0.018, seam);
        let edge = 1.0 - ramp(0.0, 0.003, (seam - 0.017).abs());
        let thread = (1.0 - ramp(0.0012, 0.0028, (seam - 0.012).abs()))
            * ramp(0.0016, 0.0032, to_line(y * METERS, 0.016));
        let fold = folds.at(x, y);
        let light = 0.935 + weave * 0.03 + uneven * 0.025 + stain * 0.05
            - edge * 0.16
            - thread * 0.16
            - flat * 0.03;
        let warm = Vec3::new(
            1.0,
            1.0 - stain.max(0.0) * 0.015,
            1.0 - stain.max(0.0) * 0.06,
        );
        let height = weave * 0.25 + uneven * 0.10 + fold * 2.2 + flat * 0.7 - thread * 0.5;
        Dot {
            color: warm * light,
            ..dot(1.0, height, 0.95 + weave * 0.03 + stain * 0.05)
        }
    };
    Sheet::new(1024)
        .add(1024, Vec2::splat(METERS), draw)
        .done(false)
}

/// Grain that flows around knots, with strokes and cracks along it.
struct Grain {
    sway: Hills,
    broad: Hills,
    lines: Hills,
    fine: Hills,
    breaks: Hills,
    knots: Vec<(Vec2, f32)>,
}

impl Grain {
    /// `dense` is how many strokes there are across.
    fn new(seed: u32, dense: usize, knots: usize) -> Self {
        let mut dice = Dice::new(seed);
        Self {
            sway: Hills::new([3, 5], &mut dice),
            broad: Hills::new([2, dense / 4], &mut dice),
            lines: Hills::new([2, dense], &mut dice),
            fine: Hills::new([14, dense * 3], &mut dice),
            breaks: Hills::new([3, dense * 2 / 3], &mut dice),
            knots: (0..knots)
                .map(|_| {
                    let at = Vec2::new(dice.roll(), dice.roll());
                    (at, dice.between(0.013, 0.024))
                })
                .collect(),
        }
    }

    /// Its color and height from about -1 to 0.5.
    fn at(&self, x: f32, y: f32) -> (Vec3, f32) {
        let mut across = y + self.sway.at(x, y) * 0.022;
        let mut knot = 0.0f32;
        for &(at, size) in &self.knots {
            let off = |a: f32, b: f32| (a - b + 1.5) % 1.0 - 0.5;
            let away = Vec2::new(off(x, at.x) * 0.9, off(y, at.y));
            let far = away.length() / size;
            across += away.y.signum() * size * 0.75 * (-far * far * 0.22).exp();
            knot = knot.max(1.0 - ramp(0.45, 1.15, far));
        }
        let broad = self.broad.at(x, across);
        let line = self.lines.at(x, across);
        let stroke = ramp(0.10, 0.75, line) * ramp(-0.9, 0.5, self.breaks.at(x, across));
        let hair = self.fine.at(x, across);
        let crack = ramp(0.80, 0.90, line);
        let light = 0.90 + broad * 0.08 + hair * 0.06 - stroke * 0.13 - crack * 0.10 - knot * 0.26;
        let warm = Vec3::new(
            1.0,
            0.985 - stroke * 0.03 - knot * 0.05,
            0.96 - stroke * 0.07,
        );
        let height = broad * 0.25 + hair * 0.16 - stroke * 0.45 - crack * 0.5 - knot * 0.5;
        (warm * light, height)
    }
}

/// Wood of ships, worn by salt and water.
fn weathered(x: f32, y: f32, grain: &Grain, worn: &[Hills; 2]) -> Dot {
    let (color, height) = grain.at(x, y);
    let worn = worn[0].at(x, y) * 0.6 + worn[1].at(x, y) * 0.4;
    let gray = Vec3::new(0.97, 0.98, 1.0) * color.x;
    Dot {
        color: color.lerp(gray, ramp(0.0, 0.7, worn) * 0.7) * (1.0 + worn * 0.07),
        ..dot(1.0, height * 1.3, 0.90 + worn * 0.10)
    }
}

/// Four planks with tar between them, held by wooden nails.
fn planks() -> Drawn {
    let grain = Grain::new(131, 72, 3);
    let mut dice = Dice::new(132);
    let worn = [
        Hills::new([5, 4], &mut dice),
        Hills::new([12, 11], &mut dice),
    ];
    let uneven = Hills::new([24, 8], &mut dice);
    // Each is cut from another place.
    let cuts: Vec<Vec3> = (0..4)
        .map(|_| Vec3::new(dice.roll(), dice.roll(), dice.between(0.95, 1.05)))
        .collect();
    let size = Vec2::new(1.6, 1.0);
    let draw = move |x: f32, y: f32| {
        let index = ((y * 4.0) as usize).min(3);
        let cut = cuts[index];
        let own = weathered(
            (x + cut.x).rem_euclid(1.0),
            (y + cut.y).rem_euclid(1.0),
            &grain,
            &worn,
        );
        let edge = to_line(y * size.y, size.y * 0.25) + uneven.at(x, y) * 0.0012;
        let gap = 1.0 - ramp(0.0032, 0.0058, edge);
        let round = 1.0 - ramp(0.004, 0.018, edge);
        let along = to_line((x + index as f32 * 0.17) * size.x, size.x * 0.5);
        let side = (to_line(y * size.y, size.y * 0.25) - 0.055).abs();
        let nail = Vec2::new(along, side).length();
        let ring = 1.0 - ramp(0.0010, 0.0028, (nail - 0.0095).abs());
        let inside = 1.0 - ramp(0.0085, 0.0100, nail);
        let light = cut.z * (1.0 - round * 0.10) * (1.0 - ring * 0.30 - inside * 0.10);
        Dot {
            color: (own.color * light).lerp(Vec3::splat(0.20), gap * 0.92),
            height: own.height - round * 1.4 - gap * 4.0 - ring * 0.5,
            ..own
        }
    };
    Sheet::new(1024).add(512, size, draw).done_deep()
}

fn wood() -> Drawn {
    let grain = Grain::new(113, 64, 2);
    let mut dice = Dice::new(114);
    let worn = [
        Hills::new([5, 4], &mut dice),
        Hills::new([12, 11], &mut dice),
    ];
    let draw = move |x: f32, y: f32| weathered(x, y, &grain, &worn);
    Sheet::new(1024)
        .add(512, Vec2::new(1.6, 0.8), draw)
        .done(false)
}

/// Three bands: polished, brushed, and cast.
fn metal() -> Drawn {
    let mut dice = Dice::new(127);
    let smudge = [5, 13].map(|cells| Hills::new([cells, cells], &mut dice));
    let hairs = Hills::new([6, 110], &mut dice);
    let brush = [
        Hills::new([5, 85], &mut dice),
        Hills::new([11, 170], &mut dice),
    ];
    let pits = [40, 90].map(|cells| Hills::new([cells, cells / 3], &mut dice));
    let size = Vec2::new(0.5, 0.2);
    let polished = |x: f32, y: f32| {
        let smudge = smudge[0].at(x, y) * 0.6 + smudge[1].at(x, y) * 0.4;
        let hair = ramp(0.55, 0.85, hairs.at(x, y));
        Dot {
            metal: 1.0,
            ..dot(
                0.965 + smudge * 0.03 - hair * 0.04,
                hair * -0.012,
                0.56 + smudge * 0.15 + hair * 0.14,
            )
        }
    };
    let brushed = |x: f32, y: f32| {
        let line = brush[0].at(x, y) * 0.5 + brush[1].at(x, y) * 0.5;
        let cloud = smudge[0].at(y, x);
        Dot {
            metal: 1.0,
            ..dot(
                0.90 + line * 0.11 + cloud * 0.025,
                line * 0.05,
                0.80 + line * 0.14 + cloud * 0.05,
            )
        }
    };
    let cast = |x: f32, y: f32| {
        let grain = pits[0].at(x, y) * 0.6 + pits[1].at(x, y) * 0.5;
        let cloud = smudge[1].at(x, y);
        let pit = ramp(0.45, 0.8, pits[0].at(x, y));
        Dot {
            metal: 0.95 - pit * 0.1,
            ..dot(
                0.90 + grain * 0.05 + cloud * 0.025 - pit * 0.08,
                grain * 0.30 - pit * 0.45,
                0.95 + cloud * 0.03,
            )
        }
    };
    Sheet::new(512)
        .add(171, size, polished)
        .add(171, size, brushed)
        .add(170, size, cast)
        .done(false)
}

/// Strokes of a letter, in a field that is 1 wide and 1.6 high.
fn strokes(letter: char) -> &'static [&'static [(f32, f32)]] {
    match letter {
        'A' => &[
            &[(0.0, 1.6), (0.5, 0.0), (1.0, 1.6)],
            &[(0.18, 1.08), (0.82, 1.08)],
        ],
        'E' => &[
            &[(0.9, 0.0), (0.0, 0.0), (0.0, 1.6), (0.9, 1.6)],
            &[(0.0, 0.78), (0.75, 0.78)],
        ],
        'G' => &[&[
            (0.95, 0.28),
            (0.72, 0.0),
            (0.28, 0.0),
            (0.0, 0.3),
            (0.0, 1.3),
            (0.28, 1.6),
            (0.72, 1.6),
            (1.0, 1.3),
            (1.0, 0.85),
            (0.55, 0.85),
        ]],
        'I' => &[&[(0.5, 0.0), (0.5, 1.6)]],
        'L' => &[&[(0.0, 0.0), (0.0, 1.6), (0.9, 1.6)]],
        'N' => &[&[(0.0, 1.6), (0.0, 0.0), (1.0, 1.6), (1.0, 0.0)]],
        'R' => &[
            &[
                (0.0, 1.6),
                (0.0, 0.0),
                (0.65, 0.0),
                (0.95, 0.2),
                (0.95, 0.6),
                (0.65, 0.82),
                (0.0, 0.82),
            ],
            &[(0.5, 0.82), (1.0, 1.6)],
        ],
        '2' => &[&[
            (0.0, 0.32),
            (0.25, 0.0),
            (0.75, 0.0),
            (1.0, 0.3),
            (0.95, 0.65),
            (0.0, 1.6),
            (1.0, 1.6),
        ]],
        '7' => &[&[(0.0, 0.0), (1.0, 0.0), (0.38, 1.6)]],
        _ => &[],
    }
}

/// How far a place is from the next stroke of a word whose first letter begins at 0,
/// where every letter is 1 wide.
fn to_word(word: &str, at: Vec2) -> f32 {
    const STEP: f32 = 1.42;
    let mut near = f32::MAX;
    for (index, letter) in word.chars().enumerate() {
        let at = at - Vec2::X * index as f32 * STEP;
        if at.x < -1.0 || at.x > 2.0 {
            continue;
        }
        for line in strokes(letter) {
            for pair in line.windows(2) {
                let (from, to) = (Vec2::from(pair[0]), Vec2::from(pair[1]));
                let way = to - from;
                let part = ((at - from).dot(way) / way.length_squared()).clamp(0.0, 1.0);
                near = near.min((from + way * part).distance(at));
            }
        }
    }
    near
}

fn long(word: &str) -> f32 {
    word.chars().count() as f32 * 1.42 - 0.42
}

/// Small bumps of skin or plastic: how far the next middle of a cell is, and the
/// next but one.
struct Cells {
    count: [usize; 2],
    middles: Vec<Vec2>,
}

impl Cells {
    fn new(count: [usize; 2], dice: &mut Dice) -> Self {
        let middles = (0..count[0] * count[1]).map(|_| Vec2::new(dice.roll(), dice.roll()));
        Self {
            count,
            middles: middles.collect(),
        }
    }

    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        let [wide, high] = self.count;
        let place = Vec2::new(x * wide as f32, y * high as f32);
        let cell = place.floor();
        let (mut first, mut second) = (9.0f32, 9.0f32);
        for down in -1..=1 {
            for right in -1..=1 {
                let other = cell + Vec2::new(right as f32, down as f32);
                let wrapped = |value: f32, most: usize| value.rem_euclid(most as f32) as usize;
                let index = wrapped(other.y, high) * wide + wrapped(other.x, wide);
                let middle = self.middles[index] * 0.8 + 0.1;
                let far = (other + middle).distance(place);
                if far < first {
                    (second, first) = (first, far);
                } else {
                    second = second.min(far);
                }
            }
        }
        (first, second)
    }
}

/// Everything that is neither paint nor metal, in bands.
fn small_things() -> Drawn {
    let mut dice = Dice::new(131);
    let broad = [
        Hills::new([7, 2], &mut dice),
        Hills::new([17, 4], &mut dice),
    ];
    let grit = Hills::new([340, 64], &mut dice);
    let pebbles = Cells::new([230, 44], &mut dice);
    let hide = Cells::new([170, 21], &mut dice);
    let creases = Hills::new([26, 7], &mut dice);
    let veneer = Grain::new(137, 20, 0);
    let haze = move |x: f32, y: f32| broad[0].at(x, y) * 0.6 + broad[1].at(x, y) * 0.4;

    let plastic = |x: f32, y: f32| {
        let (near, _) = pebbles.at(x, y);
        let haze = haze(x, y);
        let light = 0.90 + haze * 0.07 - near * 0.06 + grit.at(x, y) * 0.02;
        dot(light, -near * near * 0.32, 0.86 + haze * 0.12)
    };
    let leather = |x: f32, y: f32| {
        let (near, second) = hide.at(x, y);
        let gap = 1.0 - ramp(0.02, 0.20, second - near);
        let crease = 1.0 - ramp(0.0, 0.13, creases.at(x, y).abs());
        let haze = haze(y, x);
        dot(
            0.91 + haze * 0.08 - gap * 0.16 - crease * 0.06,
            -gap * 0.35 - crease * 0.25,
            0.66 + haze * 0.10 + gap * 0.14,
        )
    };
    let quilt = |x: f32, y: f32| {
        // Folds that are 5 cm wide, with stitches in the gaps.
        let fold = to_line(x * 0.8, 0.05);
        let round = (1.0 - (1.0 - fold / 0.025).powi(2)).max(0.0).sqrt();
        let skin = leather(x, y);
        let stitch = (1.0 - ramp(0.0006, 0.0014, (fold - 0.0026).abs()))
            * ramp(0.0010, 0.0022, to_line(y * 0.1, 0.0067));
        Dot {
            color: skin.color * (0.62 + 0.38 * ramp(0.0, 0.010, fold)) + stitch * 0.25,
            height: skin.height + round * 7.0 + stitch * 0.4,
            ..skin
        }
    };
    let veneer = |x: f32, y: f32| {
        let (color, height) = veneer.at(x, y);
        Dot {
            color: color * 1.04,
            ..dot(1.0, height * 0.18, 0.50 + haze(x, y) * 0.06)
        }
    };
    let tread = |x: f32, y: f32| {
        // Cuts that lean back to both sides, and fine ones in the blocks between.
        let side = (y - 0.5).abs() * 2.0;
        let lean = x + side * side * 0.035 + if y < 0.5 { 0.0 } else { 1.0 / 32.0 };
        let cut = to_line(lean * 0.5, 0.5 / 16.0);
        let deep = 1.0 - ramp(0.0016, 0.0030, cut);
        let deep = deep * ramp(0.10, 0.22, side);
        let small = to_line(lean * 0.5 + 0.0055, 0.5 / 48.0);
        let small = (1.0 - ramp(0.0003, 0.0011, small)) * (1.0 - deep) * 0.6;
        let haze = haze(x, y);
        let light = 0.93 + haze * 0.10 + grit.at(x, y) * 0.04 - deep * 0.50 - small * 0.25;
        let height = -deep * 3.2 - small * 0.9 + grit.at(x, y) * 0.08;
        dot(light, height, 0.98)
    };
    let side_wall = |x: f32, y: f32| {
        // Outside is up. Once around there are two words and some ribs.
        const WORD: &str = "A REAL ENGINE";
        let high = 0.085;
        let at = Vec2::new(x, y * high);
        let size = 0.0155;
        let word = Vec2::new(at.x - 0.5 + long(WORD) * size * 0.5, at.y - 0.034) / size;
        let word = 1.0 - ramp(0.10, 0.17, to_word(WORD, word));
        let ribs = (1.0 - ramp(0.0009, 0.0022, to_line(at.x, 0.0078)))
            * ramp(0.006, 0.010, (at.y - 0.046).abs())
            * (1.0 - ramp(0.014, 0.018, (at.y - 0.046).abs()))
            * ramp(0.20, 0.215, (at.x - 0.5).abs());
        let ring = [0.014, 0.070]
            .map(|line| 1.0 - ramp(0.0008, 0.0022, (at.y - line).abs()))
            .into_iter()
            .fold(0.0, f32::max);
        // The upper edge is a shoulder with cuts that go on from the tread.
        let shoulder = (1.0 - ramp(0.006, 0.010, at.y))
            * (1.0 - ramp(0.0016, 0.0030, to_line(at.x, 1.0 / 32.0)));
        let haze = haze(x, y);
        let raised = word + ribs * 0.7 + ring;
        dot(
            0.80 + haze * 0.09 + word * 0.20 + (ribs + ring) * 0.10 - shoulder * 0.35,
            raised * 0.9 - shoulder * 2.5 + grit.at(x, y) * 0.04,
            0.82 + haze * 0.08 - word * 0.08,
        )
    };
    let grille = |x: f32, y: f32| {
        // Six-sided holes.
        let wide = 1.3 / 48.0;
        let high = 0.16 / 7.0;
        let at = Vec2::new(x * 1.3, y * 0.16);
        let mut near = (f32::MAX, Vec2::ZERO);
        let row = (at.y / high).round();
        for step in -1..=1 {
            let row = row + step as f32;
            let shift = if row.rem_euclid(2.0) < 0.5 { 0.0 } else { 0.5 };
            let column = (at.x / wide - shift).round() + shift;
            let away = at - Vec2::new(column * wide, row * high);
            if away.length_squared() < near.0 {
                near = (away.length_squared(), away.abs());
            }
        }
        let away = near.1;
        let far = away.x.max(away.x * 0.5 + away.y * 0.866) / (wide * 0.5);
        let bar = ramp(0.72, 0.84, far);
        Dot {
            metal: bar * 0.9,
            ..dot(0.10 + bar * 0.90, bar * 4.0, 1.0 - bar * 0.45)
        }
    };
    let signs = |x: f32, y: f32| {
        // A number plate, a round field for a number, a dial, and nothing.
        if x < 0.5 {
            const WORD: &str = "REAL 27";
            let at = Vec2::new(x * 2.0 * 0.40, y * 0.10);
            let corner = (at - Vec2::new(0.20, 0.05)).abs() - Vec2::new(0.190, 0.040);
            let inside = -(corner.max(Vec2::ZERO).length() + corner.max_element().min(0.0));
            let rim = 1.0 - ramp(0.0010, 0.0020, (inside - 0.0005).abs());
            let size = 0.033;
            let word = Vec2::new(at.x - 0.20 + long(WORD) * size * 0.5, at.y - 0.0236) / size;
            let word = 1.0 - ramp(0.115, 0.150, to_word(WORD, word));
            let bolt = Vec2::new((at.x - 0.20).abs() - 0.176, at.y - 0.05).length();
            let bolt = 1.0 - ramp(0.0038, 0.0050, bolt);
            let dark = word.max(rim);
            let light = (1.0 - dark * 0.93 - bolt * 0.45) * (0.96 + haze(x, y) * 0.05);
            return Dot {
                metal: bolt * 0.9,
                ..dot(light, dark * 0.7 + bolt * 1.2, 0.42 + dark * 0.1)
            };
        }
        if x < 0.625 {
            let at = Vec2::new((x - 0.5) * 8.0 - 0.5, y - 0.5) * 2.0;
            let digit = (at - Vec2::new(-0.30, -0.52)) / 0.62;
            let digit = 1.0 - ramp(0.15, 0.19, to_word("7", digit));
            let ring = 1.0 - ramp(0.035, 0.060, (at.length() - 0.90).abs());
            let dark = digit.max(ring);
            return dot(0.99 - dark * 0.95, 0.0, 0.45);
        }
        if x < 0.75 {
            let at = Vec2::new((x - 0.625) * 8.0 - 0.5, y - 0.5) * 2.0;
            let far = at.length();
            let turn = at.y.atan2(at.x);
            // Marks all around but for the lowest part, and a hand.
            let mark = 1.0 - ramp(0.022, 0.050, to_line(turn, TAU / 12.0) * far);
            let mark = mark * ramp(0.60, 0.64, far) * (1.0 - ramp(0.80, 0.84, far));
            let hand = Vec2::from_angle(-2.2);
            let (along, aside) = (at.dot(hand), at.perp_dot(hand).abs());
            let hand = (1.0 - ramp(0.035, 0.065, aside))
                * ramp(-0.20, -0.15, along)
                * (1.0 - ramp(0.66, 0.70, along));
            let hub = 1.0 - ramp(0.10, 0.13, far);
            let rim = ramp(0.86, 0.92, far);
            let light = (mark.max(hand).max(hub * 0.5)).max(rim * 0.55);
            return Dot {
                metal: rim * 0.9,
                ..dot(0.03 + light * 0.95, rim * 1.5, 0.32)
            };
        }
        plastic(x, y)
    };
    let rope = |x: f32, y: f32| {
        // Strands that are wound around each other.
        let at = x * 0.4 / 0.025 + y;
        let strand = 1.0 - (at.rem_euclid(1.0) * 2.0 - 1.0).powi(2);
        let hair = ((x * 0.4 / 0.0031 + y * 4.0) * TAU).sin() * 0.5;
        dot(
            0.55 + strand * 0.40 + hair * 0.07,
            strand * 3.0 + hair * 0.25,
            1.0,
        )
    };
    let strap = |x: f32, y: f32| {
        let weave = woven(x * 150.0, y * 10.0);
        let edge = ramp(0.04, 0.12, y.min(1.0 - y));
        dot(0.80 + weave * 0.10 + edge * 0.08, weave * 0.4, 0.95)
    };
    let mut sheet = Sheet::new(Band::PIXELS);
    for (band, high) in Band::ALL {
        let size = |wide: f32, high: f32| Vec2::new(wide, high);
        sheet = match band {
            Band::Grain => sheet.add(high, size(1.0, 0.19), plastic),
            Band::Leather => sheet.add(high, size(0.8, 0.10), leather),
            Band::Quilt => sheet.add(high, size(0.8, 0.10), quilt),
            Band::Veneer => sheet.add(high, size(0.9, 0.14), veneer),
            Band::Tread => sheet.add(high, size(0.5, 0.22), tread),
            Band::SideWall => sheet.add(high, size(1.0, 0.085), side_wall),
            Band::Grille => sheet.add_as_is(high, size(1.3, 0.16), grille),
            Band::Signs => sheet.add_as_is(high, size(0.8, 0.10), signs),
            Band::Rope => sheet.add(high, size(0.4, 0.11), rope),
            Band::Strap => sheet.add(high, size(0.3, 0.035), strap),
        };
    }
    sheet.done(false)
}

/// Above lamps for the front and below those for the back, each round and as a bar.
fn lamps() -> Drawn {
    // Places in the bar are three times as far apart across.
    let split = |x: f32, y: f32| match x < 0.25 {
        true => (Vec2::new(x * 8.0 - 1.0, y * 2.0 - 1.0), 1.0),
        false => (
            Vec2::new(((x - 0.25) / 0.75 * 2.0 - 1.0) * 3.0, y * 2.0 - 1.0),
            3.0,
        ),
    };
    let head = move |x: f32, y: f32| {
        let (at, wide) = split(x, y);
        let (middle, size, edge) = match wide > 1.0 {
            // Two reflectors side by side.
            true => (
                Vec2::new(at.x - 1.25 * at.x.signum(), at.y),
                0.80,
                (wide - at.x.abs()).min(1.0 - at.y.abs()),
            ),
            false => (at, 1.0, 1.0 - at.length()),
        };
        let far = middle.length() / size;
        let bulb = 1.0 - ramp(0.16, 0.24, far);
        let cup = 1.0 - ramp(0.92, 1.0, far);
        let turn = middle.y.atan2(middle.x);
        let facet = (turn * 12.0).sin() * (far * 11.0).sin();
        let flutes = (at.x * 26.0).sin();
        let shell = 0.50 + 0.12 * facet + 0.28 * (1.0 - far) + flutes * 0.04;
        let between = 0.20 + flutes * 0.05;
        let light = between + (shell - between) * cup;
        let light = light.max(bulb) * (0.25 + 0.75 * ramp(0.0, 0.07, edge));
        let glow = cup * (0.20 + 0.45 * (1.0 - far).max(0.0) + 0.08 * facet) + bulb * 0.9 + 0.05;
        Dot {
            glow: Vec3::splat(glow * (0.2 + 0.8 * ramp(0.0, 0.07, edge))),
            ..dot(light, flutes * 0.15 + cup * 0.3, 0.9)
        }
    };
    let rear = move |x: f32, y: f32| {
        let (at, wide) = split(x, y);
        let edge = match wide > 1.0 {
            true => (wide - at.x.abs()).min(1.0 - at.y.abs()),
            false => 1.0 - at.length(),
        };
        // Small prisms, and two lights behind them.
        let prism = (to_line(at.x, 0.25) * 8.0).min(to_line(at.y, 0.25) * 8.0);
        let prism = ramp(0.0, 0.6, prism);
        let lamp = match wide > 1.0 {
            true => Vec2::new(at.x.abs() - 1.6, at.y).length() * 0.8,
            false => at.length(),
        };
        let hot = (-lamp * lamp * 2.6).exp();
        let rim = 0.25 + 0.75 * ramp(0.0, 0.09, edge);
        let light = (0.50 + 0.25 * prism + 0.35 * hot) * rim;
        Dot {
            glow: Vec3::splat((0.12 + 0.20 * prism + hot * 0.85) * rim),
            ..dot(light, prism * 0.5, 0.9)
        }
    };
    let size = Vec2::new(0.5, 0.125);
    Sheet::new(1024)
        .add_as_is(256, size, head)
        .add_as_is(256, size, rear)
        .done(true)
}

type Draw = fn() -> Drawn;

/// The name of a material's pictures, and what draws them.
pub fn drawing(skin: Skin) -> Option<(&'static str, Draw)> {
    let (name, draw): (_, Draw) = match skin {
        Skin::Paint => ("Paint", paint),
        Skin::Matte => ("Small things", small_things),
        Skin::Metal => ("Metal", metal),
        Skin::Lamp | Skin::RearLamp => ("Lamps", lamps),
        Skin::Cloth | Skin::Flag => ("Canvas", canvas),
        Skin::Panel => ("Panel", panel),
        Skin::Fabric => ("Fabric", fabric),
        Skin::Wood => ("Wood", wood),
        Skin::Planks => ("Planks", planks),
        _ => return None,
    };
    Some((name, draw))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_hold_what_the_shader_reads() {
        // A round hill in the middle, which is metal, with a deep ditch around it.
        let draw = |x: f32, y: f32| {
            let far = Vec2::new(x - 0.5, y - 0.5).length();
            Dot {
                metal: 1.0 - ramp(0.15, 0.16, far),
                ..dot(0.8, (1.0 - ramp(0.0, 0.3, far)) * 60.0, 0.25)
            }
        };
        let drawn = Sheet::new(64).add(64, Vec2::splat(0.2), draw).done_deep();
        let at = |image: &Image, x: usize, y: usize| {
            let first = (y * 64 + x) * 4;
            [0, 1, 2].map(|part| image.rgba[first + part])
        };
        // Red to the right and green up, away from the hill. Blue out of it.
        assert!(at(&drawn.bumps, 42, 32)[0] > 160 && at(&drawn.bumps, 21, 32)[0] < 95);
        assert!(at(&drawn.bumps, 32, 21)[1] > 160 && at(&drawn.bumps, 32, 42)[1] < 95);
        assert!(at(&drawn.bumps, 2, 2)[2] > 250);
        // Shading, roughness, metal.
        let [foot, rough, metal] = at(&drawn.surface, 49, 32);
        assert!(
            foot < 235 && rough == 64 && metal == 0,
            "{foot} {rough} {metal}"
        );
        assert_eq!(at(&drawn.surface, 32, 32), [255, 64, 255]);
        // White is the top.
        let deep = drawn.heights.unwrap();
        assert_eq!((at(&deep, 32, 32)[0] > 240, at(&deep, 2, 2)[0]), (true, 0));
    }
}
