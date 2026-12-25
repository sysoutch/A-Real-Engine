//! The blocks of computers: BC7 for color, BC5 for directions.

use super::line::{fit, own_line, Color, Ends, Line, WORTH_ANOTHER};
use super::{Bits, Block};

/// The way from one end to the other, in 64 parts.
const STEPS: [f32; 16] = {
    let parts = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];
    let mut shares = [0.0; 16];
    let mut index = 0;
    while index < 16 {
        shares[index] = parts[index] as f32 / 64.0;
        index += 1;
    }
    shares
};

/// Seven bits for each number, and one more that all numbers of an end share.
struct Shared {
    /// The lowest bit has to be set for what is not see-through at all.
    solid: bool,
}

type KeptEnd = ([u32; 4], u32);

impl Shared {
    fn keep_one(&self, end: Color) -> (KeptEnd, Color) {
        let with = |low: u32| {
            let kept = end.map(|c| ((c - low as f32) * 0.5 + 0.5).clamp(0.0, 127.0) as u32);
            let read = kept.map(|c| (c * 2 + low) as f32);
            let missed = read.iter().zip(end).map(|(a, b)| (a - b) * (a - b));
            (missed.sum::<f32>(), ((kept, low), read))
        };
        let odd = with(1);
        if self.solid {
            return odd.1;
        }
        let even = with(0);
        if even.0 < odd.0 {
            even.1
        } else {
            odd.1
        }
    }
}

impl Ends for Shared {
    type Kept = [KeptEnd; 2];

    fn keep(&self, ends: [Color; 2]) -> (Self::Kept, [Color; 2]) {
        let [(a, from), (b, to)] = ends.map(|end| self.keep_one(end));
        ([a, b], [from, to])
    }
}

/// Seven bits for each number.
struct Plain;

impl Ends for Plain {
    type Kept = [[u32; 3]; 2];

    fn keep(&self, ends: [Color; 2]) -> (Self::Kept, [Color; 2]) {
        let kept = ends.map(|[r, g, b, _]| [r, g, b].map(|c| (c * 127.0 / 255.0 + 0.5) as u32));
        let read = kept.map(|end| end.map(|c| (c << 1 | c >> 6) as f32));
        (kept, read.map(|[r, g, b]| [r, g, b, 0.0]))
    }
}

const FOUR_STEPS: [f32; 4] = [0.0, 21.0 / 64.0, 43.0 / 64.0, 1.0];

/// BC7 has eight ways to write a block. The usual one here is number 6: one line
/// through all four numbers, with 16 steps.
pub(super) fn color(block: &Block) -> ([u8; 16], f32) {
    let solid = block.iter().all(|pixel| pixel[3] == 255);
    let line = fit(block, &STEPS, &Shared { solid });
    if !solid && line.error > WORTH_ANOTHER {
        let other = apart(block);
        if other.1 < line.error {
            return other;
        }
    }
    written(line)
}

/// Number 5: the see-through part has a line of its own, with four steps each.
/// For the edges of leaves, where it has nothing to do with the color.
fn apart(block: &Block) -> ([u8; 16], f32) {
    let color = block.map(|[r, g, b, _]| [r, g, b, 0]);
    let mut color = fit(&color, &FOUR_STEPS, &Plain);
    let (mut clear, clear_error) = own_line(block.map(|pixel| pixel[3]));
    if color.steps[0] >= 2 {
        color.ends.reverse();
        color.steps = color.steps.map(|step| 3 - step);
    }
    if clear.1[0] >= 2 {
        clear.0.reverse();
        clear.1 = clear.1.map(|step| 3 - step);
    }
    let mut bits = Bits::default();
    // The 0 says that no number changes places with the see-through part.
    bits.add(1 << 5, 6);
    bits.add(0, 2);
    for (a, b) in color.ends[0].into_iter().zip(color.ends[1]) {
        bits.add(a, 7);
        bits.add(b, 7);
    }
    bits.add(clear.0[0] as u32, 8);
    bits.add(clear.0[1] as u32, 8);
    for steps in [color.steps, clear.1] {
        for (index, step) in steps.into_iter().enumerate() {
            bits.add(step as u32, if index == 0 { 1 } else { 2 });
        }
    }
    (bits.all.to_le_bytes(), color.error + clear_error)
}

fn written(mut line: Line<[KeptEnd; 2]>) -> ([u8; 16], f32) {
    // The highest bit of the first step is not written: it has to be 0.
    if line.steps[0] >= 8 {
        line.ends.reverse();
        line.steps = line.steps.map(|step| 15 - step);
    }
    let [(from, low_from), (to, low_to)] = line.ends;
    let mut bits = Bits::default();
    bits.add(1 << 6, 7);
    for (a, b) in from.into_iter().zip(to) {
        bits.add(a, 7);
        bits.add(b, 7);
    }
    bits.add(low_from, 1);
    bits.add(low_to, 1);
    for (index, step) in line.steps.into_iter().enumerate() {
        bits.add(step as u32, if index == 0 { 3 } else { 4 });
    }
    (bits.all.to_le_bytes(), line.error)
}

/// BC5: two numbers, each with ends and steps of its own.
pub(super) fn directions(block: &Block) -> ([u8; 16], f32) {
    let (red, a) = single(block.map(|pixel| pixel[0]));
    let (green, b) = single(block.map(|pixel| pixel[1]));
    let mut bytes = [0; 16];
    bytes[..8].copy_from_slice(&red);
    bytes[8..].copy_from_slice(&green);
    (bytes, a + b)
}

/// How the steps from the first end to the second are called.
const NAMES: [u64; 8] = [0, 2, 3, 4, 5, 6, 7, 1];

fn single(values: [u8; 16]) -> ([u8; 8], f32) {
    let low = values.into_iter().min().unwrap_or(0);
    let high = values.into_iter().max().unwrap_or(0);
    let mut bytes = [0; 8];
    // The larger end first means that there are eight steps.
    (bytes[0], bytes[1]) = (high, low);
    if low == high {
        return (bytes, 0.0);
    }
    let range = (high - low) as u32;
    let mut names = 0;
    let mut error = 0.0;
    for (index, value) in values.into_iter().enumerate() {
        let down = (high - value) as u32;
        let step = (down * 14 + range) / (range * 2);
        names |= NAMES[step as usize] << (index * 3);
        let missed = down as f32 - (step * range) as f32 / 7.0;
        error += missed * missed;
    }
    bytes[2..].copy_from_slice(&names.to_le_bytes()[..6]);
    (bytes, error)
}
