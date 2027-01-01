//! Beards, made of the same locks as hair, in the same looks.

use std::f32::consts::{PI, TAU};

use real_engine::dice::Dice;
use real_engine::prelude::*;

use super::field::touch;
use super::hair::{self, Cut, Lock, Spot};
use super::person::skull;
use super::{Beard, Figure};

/// Beards grow around this place inside the head.
const MIDDLE: Vec3 = Vec3::new(0.0, 1.430, -0.040);
/// The end of a long beard and of a braid, when nothing is in the way.
const LOW: f32 = 1.060;

/// A place on the face: how far around from its middle, how far up, and how far off the skin.
fn on_face(around: f32, up: f32, off: f32) -> Spot {
    let way = Vec3::new(around.sin() * up.cos(), up.sin(), -around.cos() * up.cos());
    let place = touch(MIDDLE + way * 0.6, -way, skull);
    (place + way * off, way)
}

fn over_face(places: &[(f32, f32, f32)]) -> Vec<Spot> {
    places
        .iter()
        .map(|(around, up, off)| on_face(*around, *up, *off))
        .collect()
}

/// How much of the skin is colored by hair that is just coming out, from 0 to 1.
pub fn shadow(beard: Beard, at: Vec3) -> f32 {
    if beard == Beard::None || at.z > 0.11 {
        return 0.0;
    }
    let ramp = |from: f32, to: f32, x: f32| ((x - from) / (to - from)).clamp(0.0, 1.0);
    let aside = at.x.abs();
    // From below the nose down to the chin, and up to the ears at the sides.
    let ear = ramp(-0.15, 0.0, at.z) * ramp(0.16, 0.24, aside);
    let cheek = 1.405 + 0.070 * ramp(0.13, 0.25, aside) + 0.100 * ear;
    // The ears stay bare.
    let bare = ramp(0.268, 0.258, aside);
    let jaw = ramp(cheek + 0.014, cheek - 0.014, at.y) * ramp(1.235, 1.275, at.y) * bare;
    let lip = ramp(0.125, 0.095, aside) * ramp(1.478, 1.460, at.y) * ramp(1.405, 1.425, at.y);
    // Free around the mouth.
    let mouth = Vec2::new(aside / 0.100, (at.y - 1.402) / 0.022).length();
    let free = ramp(0.8, 1.3, mouth);
    let chin = jaw * ramp(0.105, 0.080, aside);
    match beard {
        Beard::None => 0.0,
        Beard::Stubble => jaw.max(lip) * free * 0.72,
        Beard::Mustache => 0.0,
        Beard::Goatee => chin * free * 0.8,
        Beard::Sideburns => jaw * ramp(0.175, 0.205, aside) * 0.9,
        Beard::Full | Beard::Long | Beard::Braided => jaw.max(lip * 0.6) * free * 0.9,
    }
}

/// Over the lip, from its middle to both sides. `up` lets its ends turn up.
fn mustache(dice: &mut Dice, up: f32) -> Vec<Lock> {
    let mut all = Vec::new();
    for side in [-1.0f32, 1.0] {
        for row in 0..3 {
            let row = row as f32;
            let line = over_face(&[
                (0.015 * side, 0.155 - 0.020 * row, 0.006),
                (0.17 * side, 0.135 - 0.034 * row, 0.022),
                (0.36 * side, 0.060 - 0.040 * row, 0.021),
                (
                    (0.54 - 0.05 * row) * side,
                    0.010 - 0.055 * row + up * (1.0 - 0.3 * row) + dice.about(0.010),
                    0.013 + 0.10 * up,
                ),
            ]);
            all.push(Lock::new(line, 0.024, 0.017).roll(0.15 * side));
        }
    }
    all
}

/// Below the mouth to the tip of the chin. `long` is how far it stands off at its end.
fn chin(dice: &mut Dice, low: f32) -> Vec<Lock> {
    let mut all = Vec::new();
    for (row, count) in [(0, 5), (1, 4)] {
        for index in 0..count {
            let part = index as f32 / (count - 1) as f32 * 2.0 - 1.0;
            let row = row as f32;
            let mut line = over_face(&[
                (part * 0.34, -0.155 - 0.08 * row, 0.002),
                (part * 0.33, -0.36 - 0.08 * row, 0.018 + 0.006 * row),
                (part * 0.26, -0.62 - 0.08 * row, 0.026 + 0.006 * row),
            ]);
            let (end, _) = line[line.len() - 1];
            let tip = Vec3::new(
                end.x * 0.35,
                low + 0.03 * part.abs() + dice.about(0.008),
                end.z + 0.010,
            );
            line.push((end.lerp(tip, 0.55) + Vec3::NEG_Z * 0.008, Vec3::NEG_Z));
            line.push((tip, Vec3::NEG_Z));
            all.push(Lock::new(line, 0.034, 0.022).roll(0.12).cut(Cut::Root));
        }
    }
    all
}

/// Along the jaw from ear to ear. `low` says where hair ends at a part of the way from the
/// middle to the ear.
fn jaw(dice: &mut Dice, rows: usize, from: f32, low: impl Fn(f32) -> f32) -> Vec<Lock> {
    let mut all = Vec::new();
    for row in 0..rows {
        let count = 15 - row;
        for index in 0..count {
            let part = index as f32 / (count - 1) as f32 * 2.0 - 1.0;
            let aside = part.abs();
            if aside < from {
                continue;
            }
            let around = part * 1.60;
            // Below the mouth it begins lower than on the cheeks.
            let cheek = ((aside - 0.24) / 0.20).clamp(0.0, 1.0);
            let top = -0.20 + cheek * (0.17 + 0.34 * (aside - 0.3).max(0.0));
            // Up to the hair in front of the ears.
            let ear = ((aside - 0.68) / 0.32).clamp(0.0, 1.0);
            let top = top + 0.05 + 0.26 * ear * ear;
            let top = top - 0.17 * row as f32 + dice.about(0.02);
            let below = top - 0.45 - 0.12 * (1.0 - aside);
            let mut line = over_face(&[
                (around, top, 0.000),
                (
                    around * 0.99,
                    (top + below) * 0.5,
                    0.019 + 0.005 * row as f32,
                ),
                (around * 0.97, below, 0.024 + 0.006 * row as f32),
            ]);
            let (end, out) = line[line.len() - 1];
            let low = low(aside) + 0.030 * row as f32 * 0.5 + dice.about(0.012);
            if low < end.y - 0.01 {
                // Towards the middle on its way down.
                let flat = out.with_y(0.0).normalize_or(Vec3::NEG_Z);
                let narrow = ((end.y - low) * 1.6).min(0.62);
                let tip = Vec3::new(
                    end.x * (1.0 - narrow),
                    low,
                    end.z.min(-0.02) - 0.012 * (1.0 - aside),
                );
                line.push((end.lerp(tip, 0.5) + flat * 0.012, flat));
                line.push((tip, flat));
            }
            let lock = Lock::new(line, 0.040, 0.024).cut(Cut::Root);
            all.push(lock.roll(0.14 * part.signum()));
        }
    }
    all
}

/// Three locks that go over and under each other.
fn braid(from: Vec3, low: f32) -> Vec<Lock> {
    const STEPS: usize = 14;
    (0..3)
        .map(|strand| {
            let start = strand as f32 / 3.0 * TAU;
            let line = (0..=STEPS)
                .map(|step| {
                    let t = step as f32 / STEPS as f32;
                    let turn = start + t * 2.2 * TAU;
                    let size = 1.0 - 0.35 * t;
                    let middle = from.with_y(from.y + (low - from.y) * t);
                    let off = Vec3::new(turn.sin() * 0.026, 0.0, -(turn * 2.0).sin() * 0.013);
                    let out = Vec3::new(turn.sin() * 0.5, 0.0, -1.0).normalize();
                    (middle + off * size, out)
                })
                .collect();
            Lock::new(line, 0.021, 0.018).cut(Cut::Blunt)
        })
        .collect()
}

fn locks(figure: &Figure, dice: &mut Dice) -> Vec<Lock> {
    // It lies on a scarf.
    let low = if figure.scarf { LOW + 0.10 } else { LOW };
    match figure.beard {
        Beard::None | Beard::Stubble => Vec::new(),
        Beard::Mustache => mustache(dice, 0.15),
        Beard::Goatee => {
            let mut all = mustache(dice, 0.0);
            all.extend(chin(dice, 1.215));
            all
        }
        Beard::Sideburns => jaw(dice, 2, 0.52, |_| 1.30),
        Beard::Full => {
            let mut all = jaw(dice, 3, 0.0, |aside| 1.215 + 0.09 * aside);
            all.extend(mustache(dice, 0.0));
            all
        }
        Beard::Long => {
            let mut all = jaw(dice, 3, 0.0, |aside| low + 0.27 * aside.powf(1.3));
            all.extend(mustache(dice, 0.0));
            all
        }
        Beard::Braided => {
            let mut all = jaw(dice, 3, 0.0, |aside| 1.200 + 0.10 * aside);
            all.extend(mustache(dice, 0.0));
            let from = Vec3::new(0.0, 1.265, -0.235);
            all.extend(braid(from, low + 0.045));
            // What is left below the tie.
            for index in 0..4 {
                let turn = index as f32 / 4.0 * TAU + PI * 0.25;
                let round = Vec3::new(turn.cos(), 0.0, turn.sin());
                let top = from.with_y(low + 0.055);
                let line = vec![
                    (top + round * 0.004, round),
                    (top + round * 0.018 + Vec3::NEG_Y * 0.030, round),
                    (top + round * 0.010 + Vec3::NEG_Y * 0.075, round),
                ];
                all.push(Lock::new(line, 0.016, 0.012));
            }
            all
        }
    }
}

pub fn build(body: &mut super::body::Body, figure: &Figure) {
    let mut dice = Dice::new(figure.seed ^ 0xBEA);
    let locks = locks(figure, &mut dice);
    if !locks.is_empty() {
        hair::grow(body, figure, &locks);
    }
}
