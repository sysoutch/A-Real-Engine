//! Firs: boughs around a straight trunk, each a bent sheet with a picture.

use std::f32::consts::{PI, TAU};

use real_engine::prelude::*;

use crate::paint::{Half, Shades, GOLDEN};
use crate::shape::Shape;
use crate::Plant;
use real_engine::dice::Dice;

/// How a bough grows.
struct Bough {
    high: f32,
    turn: f32,
    long: f32,
    wide: f32,
    /// How steeply it starts, and how far its end hangs down.
    rise: f32,
    droop: f32,
    half: Half,
    /// How bright it is at the trunk. At its end it has the color `tint`.
    shade: f32,
    tint: Vec3,
}

/// Where the middle of the trunk is, from its foot (0) to the top (1).
fn middle(plant: &Plant, at: f32) -> Vec3 {
    let lean = plant.lean * plant.height;
    Vec3::new(lean * at * at, 0.0, lean * 0.3 * (at * 3.0).sin())
}

/// Bent sheets, like roofs along their stems.
fn bough(shape: &mut Shape, foot: Vec3, bough: &Bough) {
    const STEPS: usize = 4;
    let out = Vec3::new(bough.turn.cos(), 0.0, bough.turn.sin());
    let across = Vec3::new(-out.z, 0.0, out.x);
    let mut before = [0; 3];
    for step in 0..=STEPS {
        let along = step as f32 / STEPS as f32;
        let up = bough.high + bough.long * (bough.rise - bough.droop * along) * along;
        let place = foot + out * bough.long * along + Vec3::Y * up;
        // The sides hang lower than the stem, more so further out.
        let low = bough.wide * (0.16 + 0.16 * along);
        let light = bough.tint * (bough.shade + (1.0 - bough.shade) * along.powf(0.8));
        let row = [-1.0f32, 0.0, 1.0].map(|side| {
            let at = place + across * side * bough.wide * 0.5 - Vec3::Y * low * side.abs();
            let normal = out * (0.45 + 0.35 * along) + Vec3::Y * 0.75 + across * side * 0.45;
            let uv = bough.half.uv(0.5 + 0.5 * side, 1.0 - along);
            shape.point(at, normal, uv, light * (1.0 - 0.08 * side.abs()))
        });
        if step > 0 {
            for side in 0..2 {
                shape.sheet([before[side], before[side + 1], row[side + 1]]);
                shape.sheet([before[side], row[side + 1], row[side]]);
            }
        }
        before = row;
    }
}

pub fn trunk(plant: &Plant) -> Mesh {
    let mut dice = Dice::new(plant.seed);
    let mut shape = Shape::new();
    let start = plant.height * plant.bare;
    let line = [
        (-0.03, 1.4),
        (0.06, 1.02),
        (0.2, 0.85),
        (0.5, 0.55),
        (0.96, 0.10),
    ]
    .map(|(at, wide): (f32, f32)| {
        let place = middle(plant, at.max(0.0)) + Vec3::Y * plant.height * at;
        (place, plant.trunk * wide)
    });
    let ridges: Vec<f32> = (0..9).map(|_| dice.about(0.05)).collect();
    // Dark where the boughs hide it.
    let light = |place: Vec3| if place.y < start * 1.1 { 0.95 } else { 0.34 };
    shape.tube(&line, 9, &ridges, light);
    shape.roots(&mut dice, plant.trunk, 6, 5);
    shape.mesh
}

pub fn crown(plant: &Plant) -> Mesh {
    let mut dice = Dice::new(plant.seed.wrapping_add(1));
    let mut shape = Shape::new();
    let (tall, reach) = (plant.height, plant.width * 0.5);
    let start = tall * plant.bare;
    let count = (92.0 * plant.fullness.clamp(0.1, 2.0)) as u32;
    let spin = dice.between(0.0, TAU);
    for index in 0..count {
        let rise = ((index as f32 + 0.5) / count as f32).powf(0.92);
        let high = start + (tall * 0.965 - start) * rise;
        let long = reach * ((1.0 - rise).powf(0.80) * 0.90 + 0.13) * dice.between(0.84, 1.13);
        let tone = dice.between(0.94, 1.08) * (0.94 + 0.12 * rise);
        let hue = Vec3::new(1.0 + dice.about(0.09), 1.0, 1.0 + dice.about(0.09));
        let half = if dice.roll() < 0.5 {
            Half::First
        } else {
            Half::Second
        };
        let upper = Bough {
            high,
            turn: spin + index as f32 * GOLDEN + dice.about(0.25),
            long,
            wide: long * (0.74 + 0.16 * rise) + reach * 0.10,
            rise: 0.02 + 0.45 * rise * rise + dice.about(0.07),
            droop: 0.52 - 0.12 * rise + dice.between(-0.05, 0.08),
            half,
            shade: 0.42,
            tint: hue * tone,
        };
        let foot = middle(plant, high / tall);
        bough(&mut shape, foot, &upper);
        // A shorter one below it closes the gaps with shade.
        if rise < 0.86 {
            let lower = Bough {
                high: high - 0.10 * long,
                turn: upper.turn + 0.5 * GOLDEN,
                long: long * 0.74,
                wide: upper.wide * 0.95,
                rise: upper.rise - 0.12,
                half: half.other(),
                shade: 0.16,
                tint: upper.tint * 0.62,
                ..upper
            };
            bough(&mut shape, foot, &lower);
        }
    }
    // The top is one shoot that stands up.
    for index in 0..3 {
        let small = Bough {
            high: tall * 0.93,
            turn: index as f32 * TAU / 3.0 + 0.4,
            long: tall * 0.010,
            wide: tall * 0.042,
            rise: 7.5,
            droop: 0.5,
            half: Half::First,
            shade: 0.75,
            tint: Vec3::new(1.0, 1.0, 0.95),
        };
        bough(&mut shape, middle(plant, 0.95), &small);
    }
    shape.mesh
}

pub fn plain_trunk(plant: &Plant, wood: &Shades) -> Mesh {
    let mut dice = Dice::new(plant.seed);
    let mut shape = Shape::new();
    let start = plant.height * plant.bare;
    let line = [
        (Vec3::Y * -plant.trunk * 0.6, plant.trunk * 1.3),
        (Vec3::Y * start * 0.5, plant.trunk),
        (Vec3::Y * (start + plant.height * 0.12), plant.trunk * 0.8),
    ];
    shape.plain_tube(&mut dice, &line, 6, wood);
    shape.plain_roots(&mut dice, plant.trunk, 5, wood);
    shape.mesh
}

/// Rings of folded boughs with a ridge, each with a tip of its own.
pub fn plain_crown(plant: &Plant, leaves: &Shades) -> Mesh {
    let mut dice = Dice::new(plant.seed.wrapping_add(1));
    let mut shape = Shape::new();
    let white = Shades::snow();
    let (tall, reach) = (plant.height, plant.width * 0.5);
    let start = tall * plant.bare;
    let room = tall - start;
    let tiers = (room / reach.max(0.1) * 2.6).round().clamp(4.0, 10.0) as u32;
    let height = |tier: u32| start + room * (tier as f32 / tiers as f32).powf(1.05);
    for tier in 0..tiers {
        let rise = tier as f32 / tiers as f32;
        let low = height(tier);
        let peak = (height(tier + 1) + room / tiers as f32 * 0.75).min(tall);
        let wide = reach * ((1.0 - rise).powf(0.85) * 0.9 + 0.12);
        let count = 9u32.saturating_sub(tier).max(5);
        let foot = middle(plant, low / tall);
        for index in 0..count {
            let turn = (index as f32 + 0.5 * (tier % 2) as f32 + dice.about(0.12)) / count as f32;
            let half = PI / count as f32 * 1.12;
            let spread = [half, 0.0, -half].map(|by| {
                let turn = turn * TAU + by;
                Vec3::new(turn.cos(), 0.0, turn.sin())
            });
            let long = wide * dice.between(0.88, 1.12);
            let at = |way: Vec3, far: f32, high: f32| foot + way * long * far + Vec3::Y * high;
            let tip = at(spread[1], 1.0, low - 0.13 * long + dice.about(0.05) * reach);
            let left = at(spread[0], 0.66, low + 0.16 * long);
            let right = at(spread[2], 0.66, low + 0.16 * long);
            let ridge = at(spread[1], 0.52, low + (peak - low) * 0.46);
            let (top, under) = (
                at(Vec3::ZERO, 0.0, peak),
                at(Vec3::ZERO, 0.0, low + 0.22 * long),
            );
            let tone = 0.40 + 0.26 * rise + dice.about(0.09);
            // Snow lies on the upper halves, and much of it on whole boughs.
            let snowy = dice.roll() < plant.snow * 1.4;
            let deep = dice.roll() < plant.snow * 0.75;
            let lower = |light: f32| match snowy && deep {
                true => white.light(light + 0.25),
                false => leaves.light(light),
            };
            let upper = |light: f32| match snowy {
                true => white.light(light + 0.25),
                false => leaves.light(light),
            };
            shape.facet([ridge, left, tip], lower(tone + 0.14));
            shape.facet([ridge, tip, right], lower(tone + 0.02));
            shape.facet([top, left, ridge], upper(tone + 0.22));
            shape.facet([top, ridge, right], upper(tone + 0.10));
            shape.facet([under, tip, left], leaves.light(tone - 0.30));
            shape.facet([under, right, tip], leaves.light(tone - 0.30));
        }
    }
    shape.mesh
}
