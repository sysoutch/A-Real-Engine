//! The blocks of phones for color: ASTC.

use super::line::{fit, own_line, Color, Ends, Line, WORTH_ANOTHER};
use super::{Bits, Block};

/// How far the steps are, in 64 parts, of blocks with 16 and with 8 of them.
const fn shares<const N: usize>(bits: u32) -> [f32; N] {
    let mut shares = [0.0; N];
    let mut index = 0;
    while index < N {
        let step = index as u32;
        // Repeated until six bits are full.
        let full = match bits {
            4 => step << 2 | step >> 2,
            _ => step << 3 | step,
        };
        let parts = if full > 32 { full + 1 } else { full };
        shares[index] = parts as f32 / 64.0;
        index += 1;
    }
    shares
}

const STEPS_SOLID: [f32; 16] = shares(4);
const STEPS_CLEAR: [f32; 8] = shares(3);
const STEPS_APART: [f32; 4] = [0.0, 21.0 / 64.0, 43.0 / 64.0, 1.0];

/// Says that a block has 4 x 4 steps, of four and of three bits.
const MODE_SOLID: u32 = 0x242;
const MODE_CLEAR: u32 = 0x053;
/// Two times 4 x 4 steps, of two bits: the second ones for a number of their
/// own.
const MODE_APART: u32 = 0x442;
/// Two ends with three or four numbers, written as they are.
const ENDS_RGB: u32 = 8;
const ENDS_RGBA: u32 = 12;

/// Numbers are kept as some bits and one of three thirds. How many bits there
/// are follows from the room that the steps leave: 192 levels usually, and 48
/// next to two sets of steps.
const FINE: u32 = 6;
const COARSE: u32 = 4;

/// What the card makes of a level, which is `third << count | bits`.
const fn read(level: usize, count: u32) -> u8 {
    let (third, bits) = (level >> count, level & ((1 << count) - 1));
    let all = if bits & 1 == 1 { 0x1FF } else { 0 };
    let rest = bits >> 1;
    let (high, times) = match count {
        FINE => (rest << 4 | rest >> 4, 5),
        _ => (rest << 6 | rest, 22),
    };
    let mixed = (third * times + high) ^ all;
    ((all & 0x80) | mixed >> 2) as u8
}

const NEAREST_FINE: [u8; 256] = nearest(FINE);
const NEAREST_COARSE: [u8; 256] = nearest(COARSE);

/// The nearest level for every number.
const fn nearest(count: u32) -> [u8; 256] {
    let mut nearest = [0; 256];
    let mut value = 0;
    while value < 256 {
        let mut least = 256;
        let mut level = 0;
        while level < 3 << count {
            let away = (read(level, count) as usize).abs_diff(value);
            if away < least {
                least = away;
                nearest[value] = level as u8;
            }
            level += 1;
        }
        value += 1;
    }
    nearest
}

const fn thirds_of(byte: usize) -> [usize; 5] {
    let (rest, t3, t4);
    if byte >> 2 & 7 == 7 {
        rest = (byte >> 5) << 2 | byte & 3;
        (t3, t4) = (2, 2);
    } else {
        rest = byte & 31;
        if byte >> 5 & 3 == 3 {
            (t3, t4) = (byte >> 7, 2);
        } else {
            (t3, t4) = (byte >> 5 & 3, byte >> 7);
        }
    }
    let (low, middle, top) = (rest & 3, rest >> 2 & 3, rest >> 4);
    if low == 3 {
        [middle & 2 | middle & 1 & !(middle >> 1), top, 2, t3, t4]
    } else if middle == 3 {
        [low, 2, 2, t3, t4]
    } else {
        [low & 2 | low & 1 & !(low >> 1), middle, top, t3, t4]
    }
}

/// Five thirds fit into one byte. The place is `t0 + 3 * t1 + 9 * t2 ...`.
const THIRDS: [u8; 243] = {
    let mut bytes = [0; 243];
    let mut byte = 256;
    // Downwards, so that the lowest of several stays: what is cut off at the
    // end of a row counts as 0.
    while byte > 0 {
        byte -= 1;
        let [a, b, c, d, e] = thirds_of(byte);
        bytes[a + 3 * b + 9 * c + 27 * d + 81 * e] = byte as u8;
    }
    bytes
};

/// Which bits of the byte follow each of the five numbers: from where, and how
/// many.
const BETWEEN: [(u32, u32); 5] = [(0, 2), (2, 2), (4, 1), (5, 2), (7, 1)];

fn write_levels(bits: &mut Bits, levels: &[u8], low: u32) {
    for five in levels.chunks(5) {
        let place = five
            .iter()
            .rev()
            .fold(0, |sum, &level| sum * 3 + (level >> low));
        let byte = THIRDS[place as usize] as u32;
        for (&level, (from, count)) in five.iter().zip(BETWEEN) {
            bits.add(level as u32 & ((1 << low) - 1), low);
            bits.add(byte >> from & ((1 << count) - 1), count);
        }
    }
}

struct Levels {
    solid: bool,
    /// [`FINE`] or [`COARSE`].
    bits: u32,
}

impl Ends for Levels {
    type Kept = [[u8; 4]; 2];

    fn keep(&self, ends: [Color; 2]) -> (Self::Kept, [Color; 2]) {
        let nearest = match self.bits {
            FINE => &NEAREST_FINE,
            _ => &NEAREST_COARSE,
        };
        let mut kept = ends.map(|end| end.map(|c| nearest[(c + 0.5) as usize]));
        let mut read = kept.map(|end| end.map(|level| read(level as usize, self.bits) as u32));
        // The darker one first. The card takes the other order for a sign to
        // mix the numbers.
        let sum = |end: &[u32; 4]| end[0] + end[1] + end[2];
        if sum(&read[0]) > sum(&read[1]) {
            kept.reverse();
            read.reverse();
        }
        if self.solid {
            for end in &mut read {
                end[3] = 255;
            }
        }
        (kept, read.map(|end| end.map(|c| c as f32)))
    }
}

pub(super) fn color(block: &Block) -> ([u8; 16], f32) {
    if block.iter().all(|pixel| pixel[3] == 255) {
        let bits = FINE;
        let line = fit(block, &STEPS_SOLID, &Levels { solid: true, bits });
        return (written(&line, MODE_SOLID, 4, true), line.error);
    }
    let levels = Levels {
        solid: false,
        bits: FINE,
    };
    let line = fit(block, &STEPS_CLEAR, &levels);
    if line.error > WORTH_ANOTHER {
        let other = apart(block);
        if other.1 < line.error {
            return other;
        }
    }
    (written(&line, MODE_CLEAR, 3, false), line.error)
}

/// The head of a block and the ends of its line.
fn head(mode: u32, ends: [[u8; 4]; 2], solid: bool, low: u32) -> Bits {
    let mut bits = Bits::default();
    bits.add(mode, 11);
    // One line for the whole block.
    bits.add(0, 2);
    bits.add(if solid { ENDS_RGB } else { ENDS_RGBA }, 4);
    let mut levels = [0; 8];
    for (c, pair) in levels.chunks_mut(2).enumerate() {
        pair.copy_from_slice(&[ends[0][c], ends[1][c]]);
    }
    write_levels(&mut bits, &levels[..if solid { 6 } else { 8 }], low);
    bits
}

fn written(line: &Line<[[u8; 4]; 2]>, mode: u32, count: u32, solid: bool) -> [u8; 16] {
    // The steps come from the other end, backwards.
    let mut steps = Bits::default();
    for step in line.steps {
        steps.add(step as u32, count);
    }
    let head = head(mode, line.ends, solid, FINE);
    (head.all | steps.all.reverse_bits()).to_le_bytes()
}

/// The see-through part has steps of its own. For the edges of leaves, where
/// it has nothing to do with the color.
fn apart(block: &Block) -> ([u8; 16], f32) {
    let color = block.map(|[r, g, b, _]| [r, g, b, 0]);
    let levels = Levels {
        solid: false,
        bits: COARSE,
    };
    let line = fit(&color, &STEPS_APART, &levels);
    let ((clear, clear_steps), _) = own_line(block.map(|pixel| pixel[3]));
    let clear = clear.map(|end| NEAREST_COARSE[end as usize]);
    let [from, to] = clear.map(|end| read(end as usize, COARSE) as f32);
    let clear_error: f32 = (block.iter().zip(clear_steps))
        .map(|(pixel, step)| {
            let share = STEPS_APART[step as usize];
            let missed = from + (to - from) * share - pixel[3] as f32;
            missed * missed
        })
        .sum();
    let mut ends = line.ends;
    (ends[0][3], ends[1][3]) = (clear[0], clear[1]);
    let mut steps = Bits::default();
    for (step, clear) in line.steps.into_iter().zip(clear_steps) {
        steps.add(step as u32, 2);
        steps.add(clear as u32, 2);
    }
    // Which number the second steps are for, right below the steps.
    let which = 3u128 << 62;
    let head = head(MODE_APART, ends, false, COARSE);
    let all = head.all | which | steps.all.reverse_bits();
    (all.to_le_bytes(), line.error + clear_error)
}
