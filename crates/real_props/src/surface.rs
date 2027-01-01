//! Draws the pictures of wood, stone and metal, and their bumps. All of them
//! repeat. They are nearly white, because the color comes from the mesh.

use std::f32::consts::TAU;
use std::sync::Mutex;

use bevy_ecs::prelude::World;
use real_engine::dice::Dice;
use real_engine::model::ModelMaterial;
use real_engine::prelude::*;

use crate::shape::{Skin, HAIR_COLUMNS};

/// Along the grain and across it.
const SIZE: usize = 512;

/// Smooth chance that repeats after `cells`.
pub(crate) struct Hills {
    cells: [usize; 2],
    heights: Vec<f32>,
}

impl Hills {
    pub(crate) fn new(cells: [usize; 2], dice: &mut Dice) -> Self {
        Self {
            cells,
            heights: (0..cells[0] * cells[1]).map(|_| dice.about(1.0)).collect(),
        }
    }

    /// From -1 to 1, at a place from 0 to 1.
    pub(crate) fn at(&self, x: f32, y: f32) -> f32 {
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

/// A picture and its bumps, from a color and a height for every place.
fn drawn(draw: impl Fn(f32, f32) -> (Vec3, f32), steep: f32) -> Vec<Image> {
    drawn_with(SIZE, draw, steep).0
}

/// The same in another size, with the heights.
fn drawn_with(
    size: usize,
    draw: impl Fn(f32, f32) -> (Vec3, f32),
    steep: f32,
) -> (Vec<Image>, Vec<f32>) {
    let mut colors = Vec::with_capacity(size * size * 4);
    let mut heights = Vec::with_capacity(size * size);
    for row in 0..size {
        for column in 0..size {
            let (color, height) = draw(
                (column as f32 + 0.5) / size as f32,
                (row as f32 + 0.5) / size as f32,
            );
            let color = color.clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
            colors.extend(color.to_array().map(|part| (part + 0.5) as u8));
            colors.push(255);
            heights.push(height);
        }
    }
    let at = |x: usize, y: usize| heights[(y % size) * size + x % size];
    let mut bumps = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let right = at(x + 1, y) - at(x + size - 1, y);
            let down = at(x, y + 1) - at(x, y + size - 1);
            let way = Vec3::new(-right * steep, down * steep, 1.0).normalize();
            bumps.extend(
                way.to_array()
                    .map(|part| ((part * 0.5 + 0.5) * 255.0 + 0.5) as u8),
            );
            bumps.push(255);
        }
    }
    let image = |rgba| Image {
        width: size as u32,
        height: size as u32,
        rgba,
        nearest: false,
    };
    (vec![image(colors), image(bumps)], heights)
}

/// How deep the gaps between drawn stones and boards are, in meters.
const DEEP: f32 = 0.045;
/// How many pixels a picture with many stones has along a side.
const LARGE: usize = 1024;

/// Color, bumps and heights of a picture that covers so many meters. Heights go from 0, the
/// ground of the gaps, to about 1.
fn deep(meters: f32, draw: impl Fn(f32, f32) -> (Vec3, f32)) -> Vec<Image> {
    let steep = DEEP * LARGE as f32 / (meters * 2.0);
    let (mut images, heights) = drawn_with(LARGE, draw, steep);
    // Half as large is enough for the heights.
    let half = LARGE / 2;
    let gray = (0..half * half).flat_map(|index| {
        let (x, y) = (index % half * 2, index / half * 2);
        let four = [(0, 0), (1, 0), (0, 1), (1, 1)];
        let sum: f32 = four
            .map(|(a, b)| heights[(y + b) * LARGE + x + a])
            .iter()
            .sum();
        let level = (sum * 0.25).clamp(0.0, 1.0) * 255.0;
        [level as u8, level as u8, level as u8, 255]
    });
    images.push(Image {
        width: half as u32,
        height: half as u32,
        rgba: gray.collect(),
        nearest: false,
    });
    images
}

/// Hewn stones in rows, each a little different.
struct Laid {
    /// Along a row, and rows.
    count: [usize; 2],
    /// How large a picture is, in meters.
    meters: Vec2,
    /// How wide the gaps are and how round the corners, in meters.
    gap: f32,
    round: f32,
    /// How far a stone rises from its edge to its flat part, in meters.
    slope: f32,
    /// How uneven they are cut, as a share of their length.
    uneven: f32,
    /// How far the next row is shifted, as a share of a stone.
    shift: fn(usize, &mut Dice) -> f32,
    seed: u32,
}

fn laid(own: Laid) -> Vec<Image> {
    let mut dice = Dice::new(own.seed);
    let [along, rows] = own.count;
    let shifts: Vec<f32> = (0..rows).map(|row| (own.shift)(row, &mut dice)).collect();
    let cuts: Vec<f32> = (0..along * rows).map(|_| dice.about(own.uneven)).collect();
    struct Stone {
        light: f32,
        warm: f32,
        lean: Vec2,
        high: f32,
        grain: Vec2,
    }
    let stones: Vec<Stone> = (0..along * rows)
        .map(|_| Stone {
            light: dice.between(0.80, 1.0),
            warm: dice.about(0.025),
            lean: Vec2::new(dice.about(0.12), dice.about(0.12)),
            high: dice.between(0.72, 0.88),
            grain: Vec2::new(dice.roll(), dice.roll()),
        })
        .collect();
    let edges = [23, 61].map(|cells| Hills::new([cells, cells], &mut dice));
    let grain = stone_grain();
    deep(own.meters.x, move |x, y| {
        let row = ((y * rows as f32) as usize).min(rows - 1);
        let place = x * along as f32 + shifts[row];
        let cut = |index: i32| {
            let wrapped = index.rem_euclid(along as i32) as usize;
            index as f32 + cuts[row * along + wrapped]
        };
        let mut index = place.floor() as i32;
        if place < cut(index) {
            index -= 1;
        } else if place >= cut(index + 1) {
            index += 1;
        }
        let one = Vec2::new(own.meters.x / along as f32, own.meters.y / rows as f32);
        let (from, to) = (cut(index), cut(index + 1));
        let half = Vec2::new((to - from) * one.x, one.y) * 0.5;
        let at = Vec2::new(
            (place - (from + to) * 0.5) * one.x,
            (y * rows as f32 - row as f32 - 0.5) * one.y,
        );
        let stone = &stones[row * along + index.rem_euclid(along as i32) as usize];
        // How far inside of the stone it is. Its edges are chipped.
        let chipped = edges[0].at(x, y) * 0.011 + edges[1].at(x, y) * 0.007;
        let corner = at.abs() - (half - Vec2::splat(own.gap * 0.5 + own.round));
        let outside = corner.max(Vec2::ZERO).length() + corner.max_element().min(0.0) - own.round;
        let inside = -outside + chipped;
        let up = ramp(0.0, own.slope, inside);
        let (color, bump) = grain(x + stone.grain.x, y + stone.grain.y);
        // Lighter where edges are worn, and dark in the gaps.
        let worn = up * (1.0 - ramp(own.slope * 0.8, own.slope * 2.6, inside));
        let light = stone.light * (1.0 + worn * 0.20);
        let warm = Vec3::new(1.0 + stone.warm, 1.0, 1.0 - stone.warm);
        let mortar = Vec3::splat(0.20 + 0.06 * edges[1].at(x, y));
        let color = mortar.lerp(color * light * warm, ramp(0.05, 0.75, up));
        let lean = stone.lean.dot(at / half);
        let height = 0.10 + 0.03 * edges[1].at(x, y);
        let top = stone.high + lean + bump * 0.045;
        (color, height + (top - height) * up)
    })
}

/// Hewn stones, every other row shifted by half of one.
pub fn bricks() -> Vec<Image> {
    laid(Laid {
        count: crate::covering::BRICKS,
        meters: Vec2::splat(3.2),
        gap: 0.026,
        round: 0.035,
        slope: 0.030,
        uneven: 0.07,
        shift: |row, _| if row % 2 == 0 { 0.0 } else { 0.5 },
        seed: 71,
    })
}

/// Slabs of a floor.
pub fn paving() -> Vec<Image> {
    laid(Laid {
        count: crate::covering::PAVING,
        meters: Vec2::splat(2.5),
        gap: 0.022,
        round: 0.030,
        slope: 0.018,
        uneven: 0.13,
        shift: |row, dice| row as f32 * 0.43 + dice.about(0.08),
        seed: 73,
    })
}

/// Raw stones that were put on each other as they were found.
pub fn boulders() -> Vec<Image> {
    let mut dice = Dice::new(77);
    let [along, rows] = crate::covering::BOULDERS;
    const METERS: f32 = 3.2;
    struct Stone {
        at: Vec2,
        light: f32,
        lean: Vec2,
        /// Where its broken sides meet.
        ridge: Vec2,
        high: f32,
    }
    let stones: Vec<Stone> = (0..along * rows)
        .map(|index| {
            let shift = if index / along % 2 == 0 { 0.25 } else { 0.75 };
            Stone {
                at: Vec2::new(shift + dice.about(0.20), 0.5 + dice.about(0.17)),
                light: dice.between(0.74, 1.0),
                lean: Vec2::from_angle(dice.between(0.0, TAU)) * dice.between(0.10, 0.26),
                ridge: Vec2::from_angle(dice.between(0.0, TAU)),
                high: dice.between(0.72, 0.92),
            }
        })
        .collect();
    let bend = [(); 2].map(|_| Hills::new([13, 13], &mut dice));
    let rough = [9, 21, 60].map(|cells| Hills::new([cells, cells], &mut dice));
    let count = Vec2::new(along as f32, rows as f32);
    deep(METERS, move |x, y| {
        let bent = Vec2::new(bend[0].at(x, y), bend[1].at(x, y)) * 0.055;
        let place = Vec2::new(x, y) * count + bent;
        let cell = place.floor();
        let mut near: Vec<(f32, Vec2, usize)> = Vec::with_capacity(25);
        for down in -2..=2 {
            for right in -2..=2 {
                let other = cell + Vec2::new(right as f32, down as f32);
                let wrapped = |value: f32, most: usize| value.rem_euclid(most as f32) as usize;
                let index = wrapped(other.y, rows) * along + wrapped(other.x, along);
                let at = other + stones[index].at;
                near.push((at.distance_squared(place), at, index));
            }
        }
        let first =
            near.iter().copied().fold(
                (f32::MAX, Vec2::ZERO, 0),
                |a, b| if b.0 < a.0 { b } else { a },
            );
        // How far the line in the middle to the next stone is, rounded at the corners.
        let mut edge = 1.0f32;
        for (_, at, _) in &near {
            let way = *at - first.1;
            if way.length_squared() > 1e-6 {
                let far = ((*at + first.1) * 0.5 - place).dot(way.normalize());
                let soft = (0.10 - (edge - far).abs()).max(0.0) / 0.10;
                edge = edge.min(far) - soft * soft * 0.025;
            }
        }
        let stone = &stones[first.2];
        let hills = rough[0].at(x, y) * 0.5 + rough[1].at(x, y) * 0.32 + rough[2].at(x, y) * 0.2;
        let up = ramp(0.006, 0.075, edge + hills * 0.015);
        let away = place - first.1;
        // Two flat sides that meet in a blunt ridge.
        let side = (away.dot(stone.ridge) + hills * 0.04).abs();
        let lean = stone.lean.dot(away) - side * 0.22;
        let which = ramp(-0.02, 0.02, away.dot(stone.ridge) + hills * 0.04);
        let crest = 1.0 - ramp(0.0, 0.035, side);
        let worn = up * (1.0 - ramp(0.08, 0.19, edge));
        let light = stone.light * (0.87 + 0.10 * which + hills * 0.12 + worn * 0.14 + crest * 0.05);
        let gap = Vec3::splat(0.15 + hills * 0.03);
        let color = gap.lerp(Vec3::new(0.985, 0.99, 1.0) * light, ramp(0.05, 0.8, up));
        let top = stone.high + lean + hills * 0.07;
        (color, 0.06 + (top - 0.06) * up)
    })
}

/// Boards with their grain along the picture, and nails where they end.
pub fn boards() -> Vec<Image> {
    const METERS: f32 = 1.92;
    let mut dice = Dice::new(79);
    struct Board {
        light: f32,
        shift: Vec2,
        end: f32,
        high: f32,
        lean: f32,
    }
    let all: Vec<Board> = (0..crate::covering::BOARDS)
        .map(|_| Board {
            light: dice.between(0.76, 1.0),
            shift: Vec2::new(dice.roll(), dice.roll()),
            end: dice.roll(),
            high: dice.between(0.74, 0.90),
            lean: dice.about(0.08),
        })
        .collect();
    let edges = Hills::new([19, 40], &mut dice);
    let grain = wood_grain();
    let one = METERS / all.len() as f32;
    deep(METERS, move |x, y| {
        let row = ((y * all.len() as f32) as usize).min(all.len() - 1);
        let board = &all[row];
        let across = (y * all.len() as f32 - row as f32 - 0.5) * one;
        let along = ((x - board.end + 1.5).rem_euclid(1.0) - 0.5) * METERS;
        let uneven = edges.at(x, y) * 0.0035;
        let inside = (one * 0.5 - across.abs() - 0.005).min(along.abs() - 0.004) + uneven;
        let up = ramp(0.0, 0.010, inside);
        let (color, bump) = grain(x + board.shift.x, y * 0.5 + board.shift.y);
        let worn = up * (1.0 - ramp(0.010, 0.026, inside));
        let mut light = board.light * (1.0 + worn * 0.16);
        // Two nails on each side of an end.
        let nail = Vec2::new(along.abs() - 0.055, across.abs() - one * 0.24).length();
        let is_nail = 1.0 - ramp(0.0085, 0.0115, nail);
        light *= 1.0 - 0.35 * (1.0 - ramp(0.010, 0.022, nail));
        let gap = Vec3::new(0.16, 0.145, 0.13);
        let color = gap.lerp(color * light, ramp(0.05, 0.8, up));
        let color = color.lerp(Vec3::new(0.30, 0.31, 0.34), is_nail);
        let top = board.high + board.lean * across / one * 2.0 + bump * 0.07 + is_nail * 0.08;
        (color, 0.08 + (top - 0.08) * up)
    })
}

/// Rises from 0 to 1 between two values.
pub(crate) fn ramp(from: f32, to: f32, value: f32) -> f32 {
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// Broad strokes of grain, with a few knots and cracks.
fn wood_grain() -> impl Fn(f32, f32) -> (Vec3, f32) {
    let mut dice = Dice::new(31);
    let sway = Hills::new([3, 5], &mut dice);
    let broad = Hills::new([2, 14], &mut dice);
    let lines = Hills::new([4, 58], &mut dice);
    let fine = Hills::new([9, 170], &mut dice);
    let breaks = Hills::new([7, 40], &mut dice);
    let knots: Vec<(f32, f32, f32)> = (0..5)
        .map(|_| (dice.roll(), dice.roll(), dice.between(0.012, 0.024)))
        .collect();
    move |x: f32, y: f32| {
        let mut across = y + sway.at(x, y) * 0.022;
        let mut knot = 0.0f32;
        for &(at_x, at_y, size) in &knots {
            let off = |a: f32, b: f32| (a - b + 1.5).rem_euclid(1.0) - 0.5;
            // Knots are longer along the grain, which flows around them.
            let away = Vec2::new(off(x, at_x) * 0.55, off(y, at_y));
            let far = away.length() / size;
            across += away.y.signum() * size * 0.75 * (-far * far * 0.22).exp();
            knot = knot.max(1.0 - ramp(0.45, 1.15, far));
        }
        let broad = broad.at(x, across);
        let line = lines.at(x, across);
        // Thin dark strokes, broken here and there.
        let stroke = ramp(0.30, 0.62, line) * ramp(-0.5, 0.15, breaks.at(x, across));
        let hair = fine.at(x, across);
        let crack = ramp(0.80, 0.90, line);
        let light =
            0.90 + broad * 0.055 + hair * 0.035 - stroke * 0.17 - crack * 0.20 - knot * 0.34;
        let warm = Vec3::new(
            1.0,
            0.985 - stroke * 0.03 - knot * 0.05,
            0.96 - stroke * 0.07,
        );
        let height = broad * 0.25 + hair * 0.16 - stroke * 0.55 - crack * 0.9 - knot * 0.5;
        (warm * light, height)
    }
}

pub fn wood() -> Vec<Image> {
    drawn(wood_grain(), 1.5)
}

/// Worn stone with spots, small holes and a few thin cracks.
fn stone_grain() -> impl Fn(f32, f32) -> (Vec3, f32) {
    let mut dice = Dice::new(57);
    let layers: Vec<Hills> = [4, 9, 19, 41, 90]
        .map(|cells| Hills::new([cells, cells], &mut dice))
        .into();
    let bend = [Hills::new([5, 5], &mut dice), Hills::new([5, 5], &mut dice)];
    let draw = move |x: f32, y: f32| {
        let shares = [0.42, 0.28, 0.17, 0.09, 0.07];
        let hills = layers.iter().zip(shares);
        let hills: f32 = hills.map(|(hill, share)| hill.at(x, y) * share).sum();
        let (bent_x, bent_y) = (x + bend[0].at(x, y) * 0.05, y + bend[1].at(x, y) * 0.05);
        // Where a slow wave crosses zero there is a crack, but only here and there.
        let wave = layers[0].at(bent_x + 0.31, bent_y + 0.77);
        let somewhere = ramp(0.1, 0.5, layers[1].at(bent_y, bent_x));
        let crack = (1.0 - ramp(0.0, 0.045, wave.abs())) * somewhere;
        let hole = ramp(0.52, 0.80, layers[3].at(y, x)) * ramp(0.0, 0.5, layers[1].at(x, y));
        let light = 0.885 + hills * 0.30 - crack * 0.24 - hole * 0.16;
        let cool = Vec3::new(0.99, 0.99, 1.0 - hills * 0.05);
        (cool * light, hills * 2.4 - crack * 1.5 - hole * 1.1)
    };
    draw
}

pub fn stone() -> Vec<Image> {
    drawn(stone_grain(), 1.6)
}

/// Beaten metal: shallow dents and scratches.
pub fn metal() -> Vec<Image> {
    let mut dice = Dice::new(83);
    const DENTS: usize = 11;
    let dents: Vec<Vec2> = (0..DENTS * DENTS)
        .map(|_| Vec2::new(dice.roll(), dice.roll()))
        .collect();
    let broad = Hills::new([6, 6], &mut dice);
    let grime = Hills::new([23, 23], &mut dice);
    let scratches: Vec<(Vec2, f32, f32)> = (0..26)
        .map(|_| {
            let from = Vec2::new(dice.roll(), dice.roll());
            (from, dice.between(0.0, TAU), dice.between(0.05, 0.16))
        })
        .collect();
    let draw = |x: f32, y: f32| {
        let place = Vec2::new(x, y) * DENTS as f32;
        let cell = place.floor();
        let mut nearest = 9.0f32;
        for down in -1..=1 {
            for right in -1..=1 {
                let other = cell + Vec2::new(right as f32, down as f32);
                let wrapped = |value: f32| value.rem_euclid(DENTS as f32) as usize;
                let dent = dents[wrapped(other.y) * DENTS + wrapped(other.x)];
                nearest = nearest.min((other + dent).distance(place));
            }
        }
        let mut scratch = 0.0f32;
        for &(from, turn, long) in &scratches {
            let off = |a: f32, b: f32| (a - b + 1.5).rem_euclid(1.0) - 0.5;
            let away = Vec2::new(off(x, from.x), off(y, from.y));
            let along = Vec2::from_angle(turn);
            let (far, aside) = (away.dot(along), away.perp_dot(along).abs());
            if far.abs() < long {
                scratch = scratch.max(1.0 - ramp(0.0004, 0.0022, aside));
            }
        }
        let grime = ramp(-0.1, 0.8, broad.at(x, y) * 0.6 + grime.at(x, y) * 0.5);
        let light = 0.93 - grime * 0.16 + scratch * 0.07 - (1.0 - nearest.min(1.0)) * 0.03;
        (
            Vec3::splat(light),
            (nearest * nearest).min(1.0) * 1.3 - scratch * 0.4,
        )
    };
    drawn(draw, 1.0)
}

/// Large plates with cracks between them.
struct Plates {
    middles: Vec<(Vec2, f32)>,
    bend: [Hills; 2],
    cloud: Hills,
}

const PLATES: usize = 3;

impl Plates {
    fn new(seed: u32) -> Self {
        let mut dice = Dice::new(seed);
        let lights = [0.62, 0.95, 0.78, 0.70, 1.0, 0.84, 0.66, 0.90, 0.74];
        let middle =
            |dice: &mut Dice| Vec2::new(dice.between(0.15, 0.85), dice.between(0.15, 0.85));
        let middles = lights.map(|light| (middle(&mut dice), light));
        Self {
            middles: middles.into(),
            bend: [(); 2].map(|_| Hills::new([7, 7], &mut dice)),
            cloud: Hills::new([5, 5], &mut dice),
        }
    }

    /// How far the next crack is, from 0 to about 1, and the light of the plate.
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        let bent = Vec2::new(self.bend[0].at(x, y), self.bend[1].at(x, y)) * 0.012;
        let place = (Vec2::new(x, y) + bent) * PLATES as f32;
        let cell = place.floor();
        let (mut first, mut second, mut own) = (9.0f32, 9.0f32, 0);
        for down in -1..=1 {
            for right in -1..=1 {
                let other = cell + Vec2::new(right as f32, down as f32);
                let wrapped = |value: f32| value.rem_euclid(PLATES as f32) as usize;
                let index = wrapped(other.y) * PLATES + wrapped(other.x);
                let far = (other + self.middles[index].0).distance(place);
                if far < first {
                    (second, first, own) = (first, far, index);
                } else {
                    second = second.min(far);
                }
            }
        }
        (second - first, self.middles[own].1)
    }
}

/// Ice with white cracks and a few bubbles.
pub fn ice() -> Vec<Image> {
    let plates = Plates::new(19);
    let mut dice = Dice::new(20);
    let bubbles: Vec<(Vec2, f32)> = (0..22)
        .map(|_| {
            (
                Vec2::new(dice.roll(), dice.roll()),
                dice.between(0.004, 0.013),
            )
        })
        .collect();
    let draw = |x: f32, y: f32| {
        let (edge, light) = plates.at(x, y);
        let cloud = plates.cloud.at(x, y);
        // Thick here, thin there.
        let wide = 0.024 + 0.022 * plates.cloud.at(y, x);
        let crack = 1.0 - ramp(wide * 0.4, wide.max(0.006), edge);
        let frost = (1.0 - ramp(0.0, 0.30, edge)) * 0.20;
        let mut bubble = 0.0f32;
        for &(at, size) in &bubbles {
            let off = |a: f32, b: f32| (a - b + 1.5).rem_euclid(1.0) - 0.5;
            let far = Vec2::new(off(x, at.x), off(y, at.y)).length() / size;
            bubble = bubble.max((1.0 - ramp(0.72, 1.0, far)) * 0.5);
        }
        let light = light * 0.80 + cloud * 0.05;
        // The mesh is blue: what is white here is as light as it can be.
        let white = (crack + frost + bubble).min(1.0);
        let color = Vec3::new(light * 0.55, light * 0.88, light).lerp(Vec3::ONE, white);
        (color, -crack * 1.6 + cloud * 0.3)
    };
    drawn(draw, 1.2)
}

/// Raw stone that broke into plates, with dark cracks and light edges.
pub fn rock() -> Vec<Image> {
    let plates = Plates::new(43);
    let mut dice = Dice::new(44);
    let layers = [11, 27, 80].map(|cells| Hills::new([cells, cells], &mut dice));
    let draw = |x: f32, y: f32| {
        let (edge, light) = plates.at(x, y);
        let hills = layers[0].at(x, y) * 0.5 + layers[1].at(x, y) * 0.32 + layers[2].at(x, y) * 0.2;
        // Cracks end here and there.
        let there = ramp(-0.42, 0.05, plates.cloud.at(x, y));
        let wide = (0.050 + 0.030 * plates.cloud.at(y, x)) * there;
        let crack = (1.0 - ramp(wide * 0.35, wide.max(0.004), edge)) * there;
        let rim = (1.0 - ramp(wide, wide + 0.07, edge)) * (1.0 - crack) * there;
        let light = 0.70 + light * 0.17 + hills * 0.10 + rim * 0.16 - crack * 0.58;
        let height = hills * 0.9 - crack * 2.6 + rim * 0.5;
        (Vec3::new(0.985, 0.99, 1.0) * light, height)
    };
    drawn(draw, 1.5)
}

/// Strips with strands, from their roots at the top to their ends. What is between the
/// strands can be seen through.
fn hair() -> Vec<Image> {
    const STRANDS: usize = 17;
    let mut dice = Dice::new(61);
    let wide = SIZE / HAIR_COLUMNS;
    let mut light = vec![0.5f32; SIZE * SIZE];
    let mut alpha = vec![0.0f32; SIZE * SIZE];
    for column in 0..HAIR_COLUMNS {
        for strand in 0..STRANDS {
            let middle = (strand as f32 + 0.5 + dice.about(0.4)) / STRANDS as f32;
            let (sway, phase) = (dice.between(0.004, 0.022), dice.between(0.0, TAU));
            let drift = dice.about(0.05);
            // Those in the middle are the longest, so a strip ends in a tip.
            let end = 1.0 - (middle * 2.0 - 1.0).powi(2) * 0.35 - dice.between(0.0, 0.22);
            let (own, thick) = (dice.between(0.72, 1.0), dice.between(0.036, 0.060));
            for row in 0..SIZE {
                let v = (row as f32 + 0.5) / SIZE as f32;
                let left = ((end - v) / 0.16).clamp(0.0, 1.0);
                let half = thick * left.sqrt();
                let at = 0.5
                    + (middle - 0.5) * (1.0 - 0.80 * v * v * v)
                    + sway * (v * 7.0 + phase).sin()
                    + drift * v;
                for x in 0..wide {
                    let off = ((x as f32 + 0.5) / wide as f32 - at).abs() / half.max(1e-4);
                    if off < 1.0 {
                        let place = row * SIZE + column * wide + x;
                        let round = (1.0 - off * off).sqrt();
                        light[place] = light[place].max(own * (0.72 + 0.28 * round));
                        alpha[place] = alpha[place].max((round * 1.6).min(1.0));
                    }
                }
            }
        }
    }
    let rgba = light.iter().zip(&alpha).flat_map(|(light, alpha)| {
        let gray = (light * 255.0) as u8;
        [gray, gray, gray, (alpha * 255.0) as u8]
    });
    vec![Image {
        width: SIZE as u32,
        height: SIZE as u32,
        rgba: rgba.collect(),
        nearest: false,
    }]
}

type Drawn = fn() -> Vec<Image>;

/// The name of a skin's pictures, and what draws them.
fn drawing(skin: Skin) -> Option<(&'static str, Drawn)> {
    match skin {
        Skin::Wood => Some(("Wood", wood)),
        Skin::Stone => Some(("Stone", stone)),
        Skin::Rock => Some(("Rock", rock)),
        Skin::Iron => Some(("Metal", metal)),
        Skin::Ice => Some(("Ice", ice)),
        Skin::Bricks => Some(("Bricks", bricks)),
        Skin::Boulders => Some(("Boulders", boulders)),
        Skin::Paving => Some(("Paving", paving)),
        Skin::Boards => Some(("Boards", boards)),
        Skin::Hair => Some(("Hair", hair)),
        _ => None,
    }
}

/// The pictures of a skin, which are drawn only once: color, bumps, and for some heights.
fn pictures(skin: Skin) -> Option<(&'static str, Vec<Image>)> {
    drawing(skin).map(|(name, draw)| remembered(name, draw))
}

fn remembered(name: &'static str, draw: Drawn) -> (&'static str, Vec<Image>) {
    type Known = Vec<(&'static str, Vec<Image>)>;
    static KNOWN: Mutex<Known> = Mutex::new(Vec::new());
    let mut known = KNOWN.lock().unwrap_or_else(|broken| broken.into_inner());
    if let Some(both) = known.iter().find(|(own, _)| *own == name) {
        return both.clone();
    }
    let all = draw();
    known.push((name, all.clone()));
    (name, all)
}

/// What a skin looks like without its pictures. The color is in the meshes.
fn material(skin: Skin, low: bool) -> Material {
    let (metal, rough) = match (skin, low) {
        (Skin::Gold, _) => (0.38, 0.32),
        (Skin::Glass, _) => (0.0, 0.08),
        (Skin::Ice, _) => (0.0, 0.16),
        (Skin::Glow | Skin::Lamp, _) => (0.0, 0.6),
        (_, true) => (0.0, 0.82),
        (Skin::Wood | Skin::Boards, _) => (0.0, 0.72),
        (Skin::Stone | Skin::Rock | Skin::Bricks | Skin::Boulders | Skin::Paving, _) => (0.0, 0.86),
        (Skin::Iron, _) => (0.62, 0.46),
        (Skin::Paint, _) => (0.0, 0.34),
        (Skin::Soft | Skin::Hair | Skin::Strands, _) => (0.0, 0.92),
    };
    let mut material = Material::lit(Vec4::ONE).metallic_roughness(metal, rough);
    if skin == Skin::Hair && !low {
        material.transparency = Transparency::Cutout(0.32);
        material.anisotropy = 0.8;
    }
    if skin == Skin::Strands && !low {
        material.anisotropy = 0.8;
        material.fur = Fur {
            density: 13.0,
            thickness: 0.8,
            tufts: 0.5,
            shade: 0.45,
            shine: 0.5,
            strands: 0.32,
            lay: Vec3::ZERO,
            wind: 0.0,
            ..Fur::new(0.006)
        };
    }
    if skin == Skin::Glow {
        material.emissive = Vec3::new(0.95, 0.135, 0.008);
    }
    if skin == Skin::Lamp {
        material.emissive = Vec3::new(0.62, 0.36, 0.08);
    }
    if skin == Skin::Ice {
        // Light that goes through it comes out everywhere.
        material.emissive = Vec3::new(0.012, 0.06, 0.09);
    }
    material
}

/// The material of a skin in a file, and its pictures. The simple shapes for
/// the low-poly look have none.
pub fn saved(skin: Skin, low: bool, images: &mut Vec<(String, Image)>) -> (String, ModelMaterial) {
    let mut saved = ModelMaterial {
        material: material(skin, low),
        texture: None,
        normal_texture: None,
        height_texture: None,
        surface_texture: None,
        emissive_texture: None,
    };
    if let Some((name, all)) = pictures(skin).filter(|_| !low) {
        let names = [
            name.into(),
            format!("{name} bumps"),
            format!("{name} heights"),
        ];
        let first = images.len();
        let place = |which: usize| (which < all.len()).then_some(first + which);
        [saved.texture, saved.normal_texture, saved.height_texture] = [0, 1, 2].map(place);
        saved.material.extra.y = DEEP;
        images.extend(names.into_iter().zip(all));
    }
    (format!("{skin:?}"), saved)
}

/// The materials that all things in a world share, for the usual and for the
/// low-poly look.
pub fn shared(world: &mut World, skin: Skin) -> [Handle<Material>; 2] {
    let mut full = material(skin, false);
    if let Some((_, all)) = pictures(skin) {
        let mut images = world.resource_mut::<Assets<Image>>();
        let mut all = all.into_iter().map(|image| images.add(image));
        full.texture = all.next();
        full.normal_texture = all.next();
        full.height_texture = all.next();
        full.extra.y = DEEP;
    }
    let mut materials = world.resource_mut::<Assets<Material>>();
    [full, material(skin, true)].map(|material| materials.add(material))
}

/// What the soft and painted parts of a figure look like without their pictures.
fn figure_material(skin: Skin) -> Material {
    let rough = if skin == Skin::Paint { 0.62 } else { 0.95 };
    Material::lit(Vec4::ONE).metallic_roughness(0.0, rough)
}

fn figure_pictures() -> Vec<Image> {
    remembered("Figures", crate::figure::dress::pictures).1
}

/// Like [`saved`], for a figure.
pub fn saved_figure(
    skin: Skin,
    low: bool,
    images: &mut Vec<(String, Image)>,
) -> (String, ModelMaterial) {
    let (name, mut saved) = saved(skin, low, images);
    if low || !matches!(skin, Skin::Soft | Skin::Paint) {
        return (name, saved);
    }
    use crate::figure::dress::NAMES;
    let first = images.iter().position(|(name, _)| name == NAMES[0]);
    let first = first.unwrap_or_else(|| {
        let all = NAMES.map(String::from).into_iter().zip(figure_pictures());
        images.extend(all);
        images.len() - NAMES.len()
    });
    saved.material = figure_material(skin);
    saved.texture = Some(first);
    saved.normal_texture = Some(first + 1);
    saved.surface_texture = Some(first + 2);
    (name, saved)
}

/// The longest hairs of an animal, in meters on one that is a meter high.
const LONGEST_HAIR: f32 = 0.022;

/// The same material with hairs, for animals.
pub fn hairy(world: &mut World, smooth: Handle<Material>) -> Option<Handle<Material>> {
    let mut own = world.resource::<Assets<Material>>().get(smooth)?.clone();
    let long = crate::figure::dress::hairs();
    own.fur_texture = Some(world.resource_mut::<Assets<Image>>().add(long));
    own.fur = Fur {
        density: 7.0,
        lay: Vec3::new(0.0, -0.75, 0.35),
        tufts: 0.35,
        shade: 0.45,
        wind: 0.05,
        ..Fur::new(LONGEST_HAIR)
    };
    Some(world.resource_mut::<Assets<Material>>().add(own))
}

/// Like [`shared`], for figures. `other` are the materials of other parts with the same
/// pictures.
pub fn shared_figure(
    world: &mut World,
    skin: Skin,
    other: Option<[Handle<Material>; 2]>,
) -> [Handle<Material>; 2] {
    let materials = world.resource::<Assets<Material>>();
    let known = other.and_then(|[full, _]| materials.get(full));
    let known = known.map(|full| [full.texture, full.normal_texture, full.surface_texture]);
    let known = known.unwrap_or_else(|| {
        let mut images = world.resource_mut::<Assets<Image>>();
        let mut all = figure_pictures().into_iter().map(|one| images.add(one));
        [all.next(), all.next(), all.next()]
    });
    let mut full = figure_material(skin);
    [full.texture, full.normal_texture, full.surface_texture] = known;
    let mut materials = world.resource_mut::<Assets<Material>>();
    [full, material(skin, true)].map(|material| materials.add(material))
}
