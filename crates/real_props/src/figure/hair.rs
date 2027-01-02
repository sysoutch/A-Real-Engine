//! Hair in three looks. A style is a list of locks, which are lines over the head. The look says
//! what each lock becomes: one smooth shape that ends in a point, many strips with strands on
//! them, some thin locks covered with hairs, or a few flat sides.

use std::f32::consts::{PI, TAU};

use real_engine::dice::Dice;
use real_engine::prelude::*;
use real_engine::render::Vertex;

use super::body::{bytes, only, Body, Part};
use super::dress::Stuff;
use super::field::{ball, cut, egg};
use super::person::{mirrored, scalp, wound};
use super::{Figure, Hair, HairLook, Hat};
use crate::shape::{Skin, HAIR_COLUMNS};

/// The bone of the head.
const HEAD: usize = 2;
/// The middle of the hair and how far out it is, as in `scalp`.
const MIDDLE: Vec3 = Vec3::new(0.0, 1.580, 0.020);
const SIZE: Vec3 = Vec3::new(0.284, 0.284, 0.270);
/// Hair ends here below most hats, and lies flat below the strap of goggles.
const HAT_LINE: f32 = 1.690;
const STRAP: f32 = 1.722;

/// A place on the way of a lock, and which way is out there.
pub type Spot = (Vec3, Vec3);

/// How wide a lock is along its way, from its root at 0 to its end at 1.
#[derive(Clone, Copy, PartialEq)]
pub enum Cut {
    /// Ends in a point.
    Point,
    /// The same, but only near its end, for long hair.
    Long,
    /// As wide as before up to nearly its end.
    Blunt,
    /// Comes out of the skin as a point, and ends in one, for beards.
    Root,
    /// Thin at both ends, for what is tied together.
    Both,
}

#[derive(Clone)]
pub struct Lock {
    line: Vec<Spot>,
    /// Half of its width, and how thick it is.
    wide: f32,
    thick: f32,
    /// How far it is turned around its way, so that its edge lies on its neighbor.
    roll: f32,
    cut: Cut,
}

impl Lock {
    pub fn new(line: Vec<Spot>, wide: f32, thick: f32) -> Self {
        Self {
            line,
            wide,
            thick,
            roll: 0.0,
            cut: Cut::Point,
        }
    }

    pub fn roll(self, roll: f32) -> Self {
        Self { roll, ..self }
    }

    pub fn cut(self, cut: Cut) -> Self {
        Self { cut, ..self }
    }

    /// How much of its width is there.
    fn share(&self, t: f32) -> f32 {
        let end = |t: f32, power: f32| (1.0 - t.clamp(0.0, 1.0).powf(power)).max(0.0);
        match self.cut {
            Cut::Point => (0.72 + 0.28 * (t * 3.0).min(1.0)) * end((t - 0.35) / 0.65, 1.9),
            Cut::Long => (0.72 + 0.28 * (t * 3.0).min(1.0)) * end((t - 0.58) / 0.42, 1.7),
            Cut::Blunt => (0.72 + 0.28 * (t * 3.0).min(1.0)) * end(t, 7.0),
            Cut::Root => (t * 3.6).min(1.0).powf(0.6) * end((t - 0.45) / 0.55, 1.9),
            Cut::Both => (t * PI).sin().max(0.0).powf(0.55),
        }
    }

    /// The place, and the ways along, across and out, at a part of its length.
    fn at(&self, t: f32) -> (Vec3, Vec3, Vec3, Vec3) {
        let last = self.line.len() - 1;
        let step = t.clamp(0.0, 1.0) * last as f32;
        let from = (step as usize).min(last.saturating_sub(1));
        let part = step - from as f32;
        let spot = |index: usize| self.line[index.min(last)];
        let before = spot(from.saturating_sub(1)).0;
        let ((a, out_a), (b, out_b), after) = (spot(from), spot(from + 1), spot(from + 2).0);
        let (place, along) = bend(before, a, b, after, part);
        let along = along.normalize_or(Vec3::NEG_Y);
        let out = out_a.lerp(out_b, part);
        let out = (out - along * out.dot(along)).normalize_or(Vec3::Y);
        let turn = Quat::from_axis_angle(along, self.roll);
        let (out, across) = (turn * out, turn * along.cross(out));
        (place, along, across, out)
    }
}

/// A smooth way through four places, between the two in the middle, and where it goes.
fn bend(a: Vec3, b: Vec3, c: Vec3, d: Vec3, t: f32) -> (Vec3, Vec3) {
    let (one, two, three) = (
        c - a,
        a * 2.0 - b * 5.0 + c * 4.0 - d,
        b * 3.0 - a + d - c * 3.0,
    );
    let place = b + (one * t + two * t * t + three * t * t * t) * 0.5;
    (place, one + two * 2.0 * t + three * 3.0 * t * t)
}

/// A direction from the middle of the head: how far around from the face, and how far up.
fn way(around: f32, up: f32) -> Vec3 {
    Vec3::new(around.sin() * up.cos(), up.sin(), -around.cos() * up.cos())
}

/// A place over the scalp.
fn over(way: Vec3, far: f32) -> Spot {
    (MIDDLE + way * SIZE * far, (way / SIZE).normalize())
}

/// Over the head from one direction to another. `far` is how far out it is at its start, in
/// the middle and at its end, where 1 is on the scalp.
fn arc(from: (f32, f32), to: (f32, f32), far: [f32; 3]) -> Vec<Spot> {
    const STEPS: usize = 8;
    let (from, to) = (way(from.0, from.1), way(to.0, to.1));
    let angle = from.angle_between(to).max(1e-3);
    (0..=STEPS)
        .map(|step| {
            let t = step as f32 / STEPS as f32;
            let way = (from * ((1.0 - t) * angle).sin() + to * (t * angle).sin()) / angle.sin();
            let middle = far[1] * 2.0 - (far[0] + far[2]) * 0.5;
            let far =
                far[0] * (1.0 - t) * (1.0 - t) + middle * 2.0 * t * (1.0 - t) + far[2] * t * t;
            over(way.normalize_or(Vec3::Y), far)
        })
        .collect()
}

/// Through places over the head: how far around, how far up, and how far out.
fn through(places: &[(f32, f32, f32)]) -> Vec<Spot> {
    places
        .iter()
        .map(|(around, up, far)| over(way(*around, *up), *far))
        .collect()
}

/// Lets a lock hang down from its end to a height, moved by `aside` there.
fn fall(mut line: Vec<Spot>, low: f32, aside: Vec3) -> Vec<Spot> {
    const STEPS: usize = 6;
    let (from, out) = line[line.len() - 1];
    for step in 1..=STEPS {
        let t = step as f32 / STEPS as f32;
        let place = from.with_y(from.y + (low - from.y) * t) + aside * t * t;
        let out = Vec3::new(out.x, 0.1, out.z).normalize_or(Vec3::Z);
        line.push((place, out));
    }
    line
}

/// Winds a lock around its own way, for curls.
fn curl(line: &[Spot], radius: f32, turns: f32, start: f32) -> Vec<Spot> {
    const STEPS: usize = 30;
    let way = Lock::new(line.to_vec(), 1.0, 1.0);
    (0..=STEPS)
        .map(|step| {
            let t = step as f32 / STEPS as f32;
            let (place, _, across, out) = way.at(t);
            let turn = start + t * turns * TAU;
            let round = across * turn.cos() + out * turn.sin();
            let open = radius * (0.5 + 0.5 * (t * 4.0).min(1.0));
            (place + round * open, round)
        })
        .collect()
}

/// A seeded side: to the left or to the right.
fn side(dice: &mut Dice) -> f32 {
    if dice.roll() < 0.5 {
        -1.0
    } else {
        1.0
    }
}

/// Rows over the back of the head, from the neck up, each over the one below it.
/// `low` is the height where they end, if they hang down further than the head.
fn back(dice: &mut Dice, low: Option<f32>, inward: f32) -> Vec<Lock> {
    let mut all = Vec::new();
    let rows: [(usize, f32, f32, f32); 3] = [
        (7, 0.35, -0.62, 1.00),
        (7, 0.95, -0.34, 1.05),
        (6, 1.40, -0.02, 1.09),
    ];
    for (row, (count, from, to, far)) in rows.into_iter().enumerate() {
        for index in 0..count {
            let part = (index as f32 + if row == 1 { 0.5 } else { 0.0 }) / (count - 1) as f32;
            if part > 1.0 {
                continue;
            }
            // From behind one ear to behind the other one.
            let around = 1.90 + part * (TAU - 3.80);
            let end = around + dice.about(0.08);
            let to = if low.is_some() { to.max(-0.25) } else { to } + dice.about(0.06);
            let out = [
                far - 0.05,
                far + 0.03,
                far + if low.is_some() { 0.0 } else { 0.04 },
            ];
            let mut line = arc((around, from), (end, to), out);
            if let Some(low) = low {
                let (_, out) = line[line.len() - 1];
                let in_or_out = out.with_y(0.0) * (inward + 0.02 * row as f32);
                line = fall(
                    line,
                    low + 0.030 * row as f32 + dice.about(0.018),
                    in_or_out,
                );
            }
            let wide = if low.is_some() { 0.082 } else { 0.088 };
            let cut = if low.is_some() { Cut::Long } else { Cut::Point };
            all.push(
                Lock::new(line, wide, 0.030)
                    .roll(0.10 + dice.about(0.05))
                    .cut(cut),
            );
        }
    }
    all
}

/// Beside the face, from the parting down in front of and over the ears.
fn beside(dice: &mut Dice, parting: f32, low: Option<f32>, inward: f32) -> Vec<Lock> {
    let mut all = Vec::new();
    for side in [-1.0f32, 1.0] {
        let ends: [(f32, f32, f32); 4] = [
            (2.05, -0.22, 1.05),
            (1.72, 0.02, 1.07),
            (1.44, -0.08, 1.07),
            (1.16, 0.00, 1.08),
        ];
        for (index, (around, up, far)) in ends.into_iter().enumerate() {
            let from = (parting + side * (0.5 + 0.2 * index as f32), 1.22);
            let around = (around + dice.about(0.04)) * side;
            let up = if low.is_some() { up.max(-0.05) } else { up };
            let mut line = arc(from, (around, up), [1.02, far + 0.03, far]);
            if let Some(low) = low {
                let out = line[line.len() - 1].1.with_y(0.0);
                line = fall(line, low + dice.about(0.016), out * inward);
            }
            let cut = if low.is_some() { Cut::Long } else { Cut::Point };
            all.push(Lock::new(line, 0.074, 0.030).roll(-0.12 * side).cut(cut));
        }
    }
    all
}

/// Everything back to a knot, tight on the head.
fn pulled_back(dice: &mut Dice, knot: Vec3) -> Vec<Lock> {
    let to = ((knot - MIDDLE) / SIZE).normalize();
    let to = (to.x.atan2(-to.z), to.y.asin());
    // Along the hairline, all the way around.
    (0..15)
        .map(|index| {
            let around = (index as f32 / 15.0 - 0.5) * TAU + 0.01;
            let front = (around.cos() * 0.5 + 0.5).powf(0.8);
            let up = -0.62 + front * 0.98;
            let from = (around, up);
            let far = [1.01, 1.06 + dice.about(0.012), 1.03];
            let lock = Lock::new(arc(from, to, far), 0.082, 0.024);
            lock.roll(0.16 * around.signum()).cut(Cut::Both)
        })
        .collect()
}

fn short(dice: &mut Dice) -> Vec<Lock> {
    let to_side = side(dice);
    let mut all = back(dice, None, 0.0);
    all.extend(beside(dice, -0.3 * to_side, None, 0.0));
    // Over the top to the back, with ends that stand off.
    for index in 0..4 {
        let part = index as f32 / 3.0 * 2.0 - 1.0;
        let from = (part * 0.9 - 0.2 * to_side, 0.95);
        let to = (PI - part * 0.75, 0.70 + dice.about(0.1));
        let lock = Lock::new(arc(from, to, [1.05, 1.13, 1.15]), 0.092, 0.036);
        all.push(lock.roll(0.14 * to_side));
    }
    // Swept over the forehead from the parting.
    let ends = [
        (-0.92, 0.20),
        (-0.45, 0.27),
        (0.02, 0.29),
        (0.48, 0.25),
        (0.92, 0.10),
    ];
    for (index, (around, up)) in ends.into_iter().enumerate() {
        let from = ((-0.9 + 0.22 * index as f32) * to_side, 1.02);
        let far = 1.10 + 0.015 * index as f32;
        let to = (around * to_side, up + dice.about(0.03));
        let lock = Lock::new(arc(from, to, [1.04, far + 0.07, far]), 0.072, 0.038);
        all.push(lock.roll(0.22 * to_side));
    }
    all
}

/// Down to a height, parted in the middle.
fn long(dice: &mut Dice) -> Vec<Lock> {
    let mut all = back(dice, Some(1.190), 0.015);
    all.extend(beside(dice, 0.0, Some(1.215), 0.010));
    for side in [-1.0f32, 1.0] {
        // Curtains beside the forehead.
        for (around, up, low, far) in [(0.98, 0.16, 1.27, 1.09), (0.76, 0.30, 1.36, 1.11)] {
            let line = arc(
                (0.10 * side, 1.02),
                (around * side, up),
                [1.05, far + 0.05, far],
            );
            let line = match low > 1.3 {
                true => line,
                false => {
                    let out = line[line.len() - 1].1.with_y(0.0);
                    fall(line, low, out * 0.01 + Vec3::Z * 0.05)
                }
            };
            all.push(Lock::new(line, 0.060, 0.032).roll(-0.2 * side));
        }
    }
    all
}

/// To the chin, with a straight fringe.
fn bob(dice: &mut Dice) -> Vec<Lock> {
    let mut all = back(dice, Some(1.315), -0.060);
    all.extend(beside(dice, 0.0, Some(1.325), -0.045));
    for index in 0..6 {
        let part = index as f32 / 5.0 * 2.0 - 1.0;
        let to = (part * 0.84, 0.215 + 0.02 * part * part + dice.about(0.012));
        let line = arc((part * 0.5, 1.15), to, [1.04, 1.16, 1.09]);
        all.push(Lock::new(line, 0.060, 0.034).roll(0.16).cut(Cut::Blunt));
    }
    all
}

fn tail(dice: &mut Dice) -> Vec<Lock> {
    let knot = Vec3::new(0.0, 1.655, 0.300);
    let mut all = pulled_back(dice, knot);
    let middle = Vec3::new(0.0, 1.45, 0.36);
    for index in 0..7 {
        let turn = index as f32 / 7.0 * TAU + 0.3;
        let round = Vec3::new(turn.cos(), 0.0, turn.sin());
        let long = 1.235 + dice.about(0.035);
        let places = [
            knot,
            knot + Vec3::new(0.0, 0.030, 0.045) + round * 0.030,
            Vec3::new(0.0, 1.600, 0.400) + round * 0.052,
            Vec3::new(0.0, 1.480, 0.425) + round * 0.058,
            Vec3::new(0.0, 1.360, 0.410) + round * 0.042,
            Vec3::new(0.0, long, 0.415) + round * 0.022,
        ];
        let out =
            |at: Vec3| (round + (at - middle).with_x(0.0).normalize_or_zero() * 0.2).normalize();
        let line = places.map(|at| (at, out(at))).to_vec();
        all.push(Lock::new(line, 0.046, 0.024));
    }
    loose(&mut all);
    all
}

/// Two thin locks that fell out of what is tied back.
fn loose(all: &mut Vec<Lock>) {
    for side in [-1.0f32, 1.0] {
        let line = arc((0.62 * side, 0.62), (1.10 * side, 0.02), [1.02, 1.14, 1.10]);
        let line = fall(line, 1.44, Vec3::ZERO);
        all.push(Lock::new(line, 0.022, 0.016));
    }
}

fn bun(dice: &mut Dice) -> Vec<Lock> {
    let knot = Vec3::new(0.0, 1.835, 0.150);
    let mut all = pulled_back(dice, knot);
    let middle = knot + Vec3::new(0.0, 0.050, 0.030);
    const WIDE: f32 = 0.088;
    // Wound around itself: each lock goes around in a plane of its own.
    for index in 0..7 {
        let tilt = Quat::from_rotation_y(index as f32 / 7.0 * PI)
            * Quat::from_rotation_z(0.35 + dice.about(0.15));
        let line = (0..=10)
            .map(|step| {
                let turn = step as f32 / 10.0 * PI * 1.15 - 0.25;
                let way = tilt * Vec3::new(turn.cos(), turn.sin(), 0.18).normalize();
                (middle + way * WIDE * Vec3::new(1.0, 0.86, 1.0), way)
            })
            .collect();
        all.push(Lock::new(line, 0.050, 0.034).roll(0.15).cut(Cut::Both));
    }
    // One end that slipped out of it.
    let top = middle + Vec3::new(0.030, WIDE * 0.80, 0.030);
    let line = [
        (top, Vec3::Y),
        (top + Vec3::new(0.045, 0.030, 0.020), Vec3::Y),
        (top + Vec3::new(0.090, 0.018, 0.045), Vec3::Y),
        (top + Vec3::new(0.115, -0.020, 0.060), Vec3::X),
    ];
    all.push(Lock::new(line.to_vec(), 0.018, 0.014));
    loose(&mut all);
    all
}

/// A large wave over the forehead that falls to one side, smooth at the sides and the back.
fn quiff(dice: &mut Dice) -> Vec<Lock> {
    let to_side = side(dice);
    let mut all = back(dice, None, 0.0);
    all.extend(beside(dice, 0.5 * to_side, None, 0.0));
    for index in 0..3 {
        let part = index as f32 - 1.0;
        let from = (0.5 * to_side + part * 0.5, 0.95);
        let to = (PI + part * 0.6, 0.55);
        all.push(Lock::new(arc(from, to, [1.10, 1.20, 1.10]), 0.095, 0.034).roll(0.1));
    }
    // Up from the hairline, over to one side and down in points, each one behind the other.
    for index in 0..6 {
        let part = index as f32 / 5.0;
        let wave = dice.about(0.05);
        let way = [
            (0.95 - 1.05 * part, 0.36 + 0.10 * part, 1.00),
            (0.72 - 0.95 * part, 0.66 + 0.06 * part, 1.16 + 0.06 * part),
            (0.30 - 0.85 * part, 0.90 + wave, 1.36 + 0.08 * part),
            (-0.32 - 0.75 * part, 0.84 + wave, 1.42 + 0.06 * part),
            (-0.82 - 0.62 * part, 0.62 - 0.02 * part, 1.33 + 0.04 * part),
            (-1.08 - 0.58 * part, 0.34 - 0.02 * part, 1.21 + 0.05 * part),
        ];
        let way = way.map(|(around, up, far)| (around * to_side, up, far));
        let wide = 0.082 - 0.010 * part;
        all.push(Lock::new(through(&way), wide, 0.052).roll((-0.10 + dice.about(0.1)) * to_side));
    }
    // A thin one that fell over the forehead.
    let way = [
        (0.25, 0.50, 1.04),
        (-0.02, 0.60, 1.24),
        (-0.30, 0.42, 1.25),
        (-0.40, 0.18, 1.14),
    ];
    let way = way.map(|(around, up, far)| (around * to_side, up, far));
    all.push(Lock::new(through(&way), 0.030, 0.022));
    // Small ones that go back from the forehead below it.
    for index in 0..4 {
        let around = (-0.72 + 0.42 * index as f32) * to_side;
        let line = arc((around, 0.34), (around * 1.1, 1.20), [1.00, 1.10, 1.12]);
        all.push(Lock::new(line, 0.060, 0.026).roll(0.2 * to_side));
    }
    all
}

fn curly(dice: &mut Dice) -> Vec<Lock> {
    let mut all = Vec::new();
    const COUNT: usize = 104;
    for index in 0..COUNT {
        // Spread evenly over the head, without the face, the ears and the neck.
        let up = 1.0 - (index as f32 + 0.5) / COUNT as f32 * 1.55;
        let around = index as f32 * 2.399_963;
        let around = (around + PI).rem_euclid(TAU) - PI;
        let up = up.asin();
        let to_front = around.abs();
        let lowest = match to_front {
            far if far < 1.05 => 0.42,
            far if far < 1.95 => 0.16,
            _ => -0.50,
        };
        if up < lowest {
            continue;
        }
        let end = (around + dice.about(0.30), (up - 0.52).max(lowest - 0.16));
        let far = 1.10 + dice.about(0.04);
        let line = arc((around, up), end, [0.98, far + 0.08, far + 0.06]);
        let turns = dice.between(1.3, 1.9) * side(dice);
        let line = curl(&line, 0.024, turns, dice.between(0.0, TAU));
        all.push(Lock::new(line, 0.025, 0.022));
    }
    all
}

fn locks(figure: &Figure) -> Vec<Lock> {
    let mut dice = Dice::new(figure.seed ^ 0x4A1);
    let dice = &mut dice;
    let mut all = match figure.hair {
        Hair::None => Vec::new(),
        Hair::Short => short(dice),
        Hair::Long => long(dice),
        Hair::Tail => tail(dice),
        Hair::Curly => curly(dice),
        Hair::Bob => bob(dice),
        Hair::Bun => bun(dice),
        Hair::Quiff => quiff(dice),
    };
    match figure.hat {
        Hat::None => {}
        Hat::Goggles => {
            for (place, _) in all.iter_mut().flat_map(|lock| &mut lock.line) {
                let near = 1.0 - ((place.y - STRAP).abs() / 0.11).min(1.0);
                // The glasses lie flatter on the head than the strap.
                let far = if place.z < -0.10 { 0.90 } else { 0.955 };
                press(place, far, (near * 2.2).min(1.0));
            }
        }
        _ => {
            for lock in &mut all {
                // Only what comes out below it, which starts inside.
                let first = lock.line.iter().rposition(|(at, _)| at.y > HAT_LINE);
                match first {
                    Some(first) if first + 2 >= lock.line.len() => lock.line.clear(),
                    Some(first) => drop(lock.line.drain(..first)),
                    None => {}
                }
                for (place, _) in &mut lock.line {
                    let near = 1.0 - ((HAT_LINE - place.y) / 0.14).clamp(0.0, 1.0);
                    press(place, 0.99, near);
                }
            }
            all.retain(|lock| lock.line.len() > 2);
        }
    }
    all
}

/// Brings a place back to the scalp if it is further out.
fn press(place: &mut Vec3, far: f32, share: f32) {
    let way = (*place - MIDDLE) / SIZE;
    let own = way.length();
    if own > far {
        *place = MIDDLE + way / own * (own + (far - own) * share) * SIZE;
    }
}

/// One shape along a lock. Across, it is round on top and bent like the head below it.
fn sculpted(mesh: &mut Mesh, lock: &Lock, color: Vec3, steps: usize, around: usize, tone: f32) {
    let first = mesh.vertices.len() as u32;
    // Hairs follow these places: meters around and along, and each lock has its own.
    let start = Vec2::new(first as f32 * 0.0137 % 3.0, first as f32 * 0.0291 % 3.0);
    let long: f32 = lock
        .line
        .windows(2)
        .map(|two| two[0].0.distance(two[1].0))
        .sum();
    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        let (place, _, across, out) = lock.at(t);
        let share = lock.share(t).max(0.02);
        let (wide, thick) = (lock.wide * share, lock.thick * share.powf(0.7));
        for side in 0..around {
            let turn = side as f32 / around as f32 * TAU;
            let (up, aside) = turn.sin_cos();
            // Sharper at the sides than an ellipse, so a crease is between two of them.
            let up = up.signum() * up.abs().powf(1.15);
            // A little more than the head, so its edges sink into its neighbors.
            let bent = (aside * wide).powi(2) / (1.25 * SIZE.x);
            // Mirrored below, where nobody looks, so nothing tears where it closes.
            let around_and_along = Vec2::new(-aside * lock.wide * 1.3, t * long);
            let at = place + across * aside * wide + out * (up * thick - bent);
            let mut vertex = Vertex::new(at, Vec3::ZERO, start + around_and_along);
            // Darker at the root, and lighter along the middle.
            let light = (0.84 + 0.20 * t) * (0.92 + 0.10 * up.max(0.0)) * tone;
            vertex.color = bytes(color * light);
            mesh.vertices.push(vertex);
        }
    }
    let ring = around as u32;
    for step in 0..steps as u32 {
        for side in 0..ring {
            let next = (side + 1) % ring;
            let [a, b] = [side, next].map(|side| first + step * ring + side);
            mesh.indices.extend([a, a + ring, b, b, a + ring, b + ring]);
        }
    }
    // Closed at both ends.
    for (row, turned) in [(0, false), (steps as u32, true)] {
        for side in 1..ring - 1 {
            let [a, b, c] = [0, side, side + 1].map(|side| first + row * ring + side);
            mesh.indices
                .extend(if turned { [a, c, b] } else { [a, b, c] });
        }
    }
}

/// The thin locks that one is made of, of different lengths, so it ends in wisps.
fn split(lock: &Lock, dice: &mut Dice) -> Vec<Lock> {
    /// Half of how wide a thin one is, in meters.
    const WIDE: f32 = 0.030;
    const STEPS: usize = 12;
    let count = ((lock.wide / WIDE * 1.5).round() as usize).clamp(1, 5);
    let steps = STEPS.max(lock.line.len() - 1);
    (0..count)
        .map(|index| {
            let aside = (index as f32 + 0.5) / count as f32 * 2.0 - 1.0 + dice.about(0.12);
            let high = (1.0 - aside * aside) * 0.5 + dice.about(0.30);
            let end = dice.between(0.84, 1.0);
            let drift = dice.about(0.22);
            let line = (0..=steps).map(|step| {
                let t = step as f32 / steps as f32;
                let (place, _, across, out) = lock.at(t * end);
                let share = lock.share(t * end).max(0.20);
                let aside = (aside + drift * t) * share * lock.wide * 0.85;
                let bent = aside * aside / (1.6 * SIZE.x);
                let up = high * lock.thick * share - bent;
                (place + across * aside + out * up, out)
            });
            // Thin ones get wide enough by their hairs.
            let own = if lock.wide < 0.030 { 1.0 } else { 1.7 };
            let wide = (lock.wide * own / count as f32).clamp(0.008, WIDE * 1.4);
            let thin = Lock::new(line.collect(), wide, (wide * 0.62).min(lock.thick * 0.55));
            let cut = if lock.cut == Cut::Point {
                Cut::Long
            } else {
                lock.cut
            };
            thin.roll(dice.about(0.28)).cut(cut)
        })
        .collect()
}

/// Normals from the triangles around each corner.
fn round_off(mesh: &mut Mesh) {
    let mut sums = vec![Vec3::ZERO; mesh.vertices.len()];
    for three in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = [0, 1, 2].map(|at| Vec3::from(mesh.vertices[three[at] as usize].position));
        let normal = (b - a).cross(c - a);
        for index in three {
            sums[*index as usize] += normal;
        }
    }
    for (vertex, sum) in mesh.vertices.iter_mut().zip(sums) {
        vertex.normal = sum.normalize_or(Vec3::Y).to_array();
    }
}

/// Strips along a lock, each with many strands drawn on it.
fn strands(mesh: &mut Mesh, lock: &Lock, color: Vec3, dice: &mut Dice) {
    /// How wide a strip is, in meters.
    const STRIP: f32 = 0.026;
    const STEPS: usize = 10;
    let count = ((lock.wide * 2.0 / STRIP * 3.4).round() as usize).clamp(6, 30);
    for strip in 0..count {
        let level = (strip as f32 + 0.5) / count as f32;
        let aside = dice.about(1.0);
        let high = (level * 1.5 - 0.6) * (1.0 - aside * aside * 0.7);
        let wide = STRIP * dice.between(0.75, 1.15);
        let (start, end) = (
            dice.between(0.0, 0.10) * (1.0 - level),
            dice.between(0.86, 1.04),
        );
        let (sway, phase) = (dice.between(0.05, 0.16), dice.between(0.0, TAU));
        let twist = dice.about(0.35);
        let column = (dice.roll() * HAIR_COLUMNS as f32) as usize % HAIR_COLUMNS;
        let tone = dice.between(0.78, 1.16);
        let first = mesh.vertices.len() as u32;
        for step in 0..=STEPS {
            let v = step as f32 / STEPS as f32;
            let t = start + (end - start) * v;
            let (place, along, across, out) = lock.at(t.min(1.0));
            let place = place + along * (t - 1.0).max(0.0) * 0.25;
            // The strands stay beside each other where the lock gets narrower.
            let share = lock.share(t.min(0.93)).max(0.24);
            let aside = (aside + sway * (v * 5.0 + phase).sin()) * share;
            let bent = (aside * lock.wide).powi(2) / (2.0 * SIZE.x);
            let middle = place
                + across * aside * lock.wide
                + out * (high * lock.thick * share.sqrt() - bent);
            let (across, face) = {
                let turn = Quat::from_axis_angle(along, twist - aside * lock.wide / SIZE.x);
                (turn * across, turn * out)
            };
            // All of a lock is lit like one round thing.
            let normal = (face + across * aside * 0.5).normalize_or(out);
            let light = (0.68 + 0.36 * (v * 2.2).min(1.0)) * tone * (0.84 + 0.28 * level);
            for right in [0.0f32, 1.0] {
                let at = middle + across * (right - 0.5) * wide;
                let u = (column as f32 + 0.03 + 0.94 * right) / HAIR_COLUMNS as f32;
                // Not up to the edges, where the picture begins anew.
                let uv = Vec2::new(u, 0.03 + 0.91 * v);
                let mut vertex = Vertex::new(at, normal, uv);
                vertex.color = bytes(color * light);
                mesh.vertices.push(vertex);
            }
        }
        for step in 0..STEPS as u32 {
            let a = first + step * 2;
            mesh.indices.extend([a, a + 1, a + 2, a + 1, a + 3, a + 2]);
            // From behind it is lit the same: it is a part of something round.
            mesh.indices.extend([a, a + 2, a + 1, a + 1, a + 2, a + 3]);
        }
    }
}

/// What covers the head below the locks.
fn cap(body: &mut Body, figure: &Figure, skin: Skin) {
    let has_hat = !matches!(figure.hat, Hat::None | Hat::Goggles);
    let color = figure.hair_color * 0.62;
    body.soft(Part {
        skin,
        low: Vec3::new(-0.30, 1.25, -0.28),
        high: Vec3::new(0.30, 1.88, 0.32),
        cell: body.cell(0.025, 0.075),
        distance: |at: Vec3| {
            let side = mirrored(at);
            // Free for the face, the ears and the neck.
            let face = egg(
                at,
                Vec3::new(0.0, 1.455, -0.270),
                Vec3::new(0.232, 0.235, 0.235),
            );
            let ear = ball(side, Vec3::new(0.300, 1.475, 0.0), 0.085);
            let mut far = cut(cut(scalp(at) + 0.010, face, 0.03), ear, 0.03);
            far = far.max(1.385 + 0.10 * (-at.z * 4.0).max(0.0) - at.y);
            if has_hat {
                far = far.max(at.y - 1.700 - 0.1 * at.z);
            }
            far
        },
        color: |_, _| color,
        weigh: |_| only(HEAD),
    });
}

pub fn build(body: &mut Body, figure: &Figure) {
    if figure.hair == Hair::None {
        return;
    }
    let skin = match look(body, figure) {
        HairLook::Cartoon => Skin::Paint,
        _ => Skin::Soft,
    };
    dress(body, figure);
    cap(body, figure, skin);
    grow(body, figure, &locks(figure));
}

/// The low-poly look of a game has the same hair for all of them.
fn look(body: &Body, figure: &Figure) -> HairLook {
    match body.fine {
        true => figure.hair_look,
        false => HairLook::LowPoly,
    }
}

/// What the skin below hair, and what is smooth of it, is made of.
fn dress(body: &mut Body, figure: &Figure) {
    match look(body, figure) {
        HairLook::Cartoon | HairLook::LowPoly => body.made_of(Stuff::Smooth),
        HairLook::Stylized | HairLook::Realistic => body.dress(Stuff::Hair, wound(0.27)),
    }
}

/// Turns locks into what the look of the figure's hair says.
pub fn grow(body: &mut Body, figure: &Figure, locks: &[Lock]) {
    dress(body, figure);
    let color = figure.hair_color;
    let mut dice = Dice::new(figure.seed ^ 0x7C3);
    let mut mesh = Mesh::default();
    match look(body, figure) {
        HairLook::Cartoon => {
            for lock in locks {
                let curl = lock.line.len() > 16;
                let (steps, around) = if curl { (18, 8) } else { (14, 12) };
                sculpted(
                    &mut mesh,
                    lock,
                    color,
                    steps,
                    around,
                    dice.between(0.93, 1.05),
                );
            }
            round_off(&mut mesh);
            body.mesh(Skin::Paint, mesh, HEAD);
        }
        HairLook::LowPoly => {
            for lock in locks {
                let (steps, around) = match lock.line.len() {
                    ..=9 => (5, 4),
                    10..=16 => (7, 4),
                    _ => (6, 4),
                };
                sculpted(
                    &mut mesh,
                    lock,
                    color,
                    steps,
                    around,
                    dice.between(0.84, 1.12),
                );
            }
            round_off(&mut mesh);
            // Without the low-poly look, its flat sides are in the mesh.
            let mesh = if body.fine { mesh.faceted() } else { mesh };
            // Each part of the usual look has one in the low-poly look.
            let skin = match figure.hair_look {
                HairLook::Stylized => Skin::Hair,
                HairLook::Realistic => Skin::Strands,
                _ => Skin::Soft,
            };
            body.mesh(skin, mesh, HEAD);
        }
        HairLook::Stylized => {
            for lock in locks {
                strands(&mut mesh, lock, color, &mut dice);
            }
            body.mesh(Skin::Hair, mesh, HEAD);
        }
        HairLook::Realistic => {
            for lock in locks {
                let steps = if lock.line.len() > 16 { 22 } else { 12 };
                for thin in split(lock, &mut dice) {
                    let tone = dice.between(0.88, 1.10);
                    sculpted(&mut mesh, &thin, color, steps, 8, tone);
                }
            }
            round_off(&mut mesh);
            body.mesh(Skin::Strands, mesh, HEAD);
        }
    }
}
