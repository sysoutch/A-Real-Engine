//! Finds the two colors of a block between which all of its pixels lie, more or
//! less. BC7 and ASTC then only keep how far along that way each pixel is.

use super::Block;

pub(super) type Color = [f32; 4];

/// How a kind of block keeps the ends of a line.
pub(super) trait Ends {
    /// As it is written.
    type Kept: Copy;
    /// The nearest that can be kept, and what the card makes of it.
    fn keep(&self, ends: [Color; 2]) -> (Self::Kept, [Color; 2]);
}

pub(super) struct Line<K> {
    pub ends: K,
    /// The step of each pixel, from the first end to the second.
    pub steps: [u8; 16],
    pub error: f32,
}

/// Each time, the ends move to where they fit the steps best.
const ROUNDS: usize = 2;
/// Enough to find the way in which the colors differ most.
const TURNS: usize = 4;

/// `shares` says how far from the first end each step is, from 0 to 1.
pub(super) fn fit<E: Ends, const N: usize>(
    block: &Block,
    shares: &[f32; N],
    ends: &E,
) -> Line<E::Kept> {
    let pixels: [Color; 16] = block.map(|pixel| pixel.map(f32::from));
    let mut best = place(&pixels, shares, ends.keep(spread(&pixels)));
    for _ in 1..ROUNDS {
        if best.error == 0.0 {
            break;
        }
        let Some(moved) = settle(&pixels, shares, &best.steps) else {
            break;
        };
        let line = place(&pixels, shares, ends.keep(moved));
        if line.error >= best.error {
            break;
        }
        best = line;
    }
    best
}

/// The outermost points on the line through the middle of all pixels.
fn spread(pixels: &[Color; 16]) -> [Color; 2] {
    let mut mean = [0.0; 4];
    let mut low = [f32::MAX; 4];
    let mut high = [f32::MIN; 4];
    for pixel in pixels {
        for c in 0..4 {
            mean[c] += pixel[c] / 16.0;
            low[c] = low[c].min(pixel[c]);
            high[c] = high[c].max(pixel[c]);
        }
    }
    if low == high {
        return [mean; 2];
    }
    let mut spread = [[0.0f32; 4]; 4];
    for pixel in pixels {
        let away: Color = std::array::from_fn(|c| pixel[c] - mean[c]);
        for (row, a) in spread.iter_mut().zip(away) {
            for (sum, b) in row.iter_mut().zip(away) {
                *sum += a * b;
            }
        }
    }
    // Starts with the row of what differs most, as that is never at a right
    // angle to the way that is looked for.
    let most = (0..4).max_by(|&a, &b| spread[a][a].total_cmp(&spread[b][b]));
    let mut way = spread[most.unwrap_or(0)];
    for _ in 0..TURNS {
        let next: Color = std::array::from_fn(|c| dot(&spread[c], &way));
        let most = next.iter().fold(0.0f32, |most, c| most.max(c.abs()));
        if most <= 0.0 {
            break;
        }
        way = next.map(|c| c / most);
    }
    let length = dot(&way, &way).max(f32::MIN_POSITIVE);
    let (mut from, mut to) = (f32::MAX, f32::MIN);
    for pixel in pixels {
        let away: Color = std::array::from_fn(|c| pixel[c] - mean[c]);
        let at = dot(&away, &way) / length;
        (from, to) = (from.min(at), to.max(at));
    }
    [from, to].map(|at| std::array::from_fn(|c| (mean[c] + way[c] * at).clamp(0.0, 255.0)))
}

/// With less error than this, a block is not worth a second try: two steps of
/// 255 in each number.
pub(super) const WORTH_ANOTHER: f32 = 16.0 * 4.0 * 2.0 * 2.0;

/// The line of a single number: its ends, and four steps between them.
pub(super) fn own_line(values: [u8; 16]) -> (([u8; 2], [u8; 16]), f32) {
    let low = values.into_iter().min().unwrap_or(0);
    let high = values.into_iter().max().unwrap_or(0);
    let range = (high - low).max(1) as u32;
    let mut error = 0.0;
    let steps = values.map(|value| {
        let step = ((value - low) as u32 * 6 + range) / (range * 2);
        let missed = (value - low) as f32 - (step * range) as f32 / 3.0;
        error += missed * missed;
        step as u8
    });
    (([low, high], steps), error)
}

fn dot(a: &Color, b: &Color) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
}

/// Gives each pixel its step.
fn place<K, const N: usize>(
    pixels: &[Color; 16],
    shares: &[f32; N],
    (ends, [from, to]): (K, [Color; 2]),
) -> Line<K> {
    let way: Color = std::array::from_fn(|c| to[c] - from[c]);
    let length = dot(&way, &way);
    let scale = match length > 0.0 {
        true => (N - 1) as f32 / length,
        false => 0.0,
    };
    let mut steps = [0; 16];
    let mut error = 0.0;
    for (pixel, step) in pixels.iter().zip(&mut steps) {
        let away: Color = std::array::from_fn(|c| pixel[c] - from[c]);
        let at = (dot(&away, &way) * scale + 0.5).clamp(0.0, (N - 1) as f32) as usize;
        *step = at as u8;
        let share = shares[at];
        let missed: Color = std::array::from_fn(|c| away[c] - way[c] * share);
        error += dot(&missed, &missed);
    }
    Line { ends, steps, error }
}

/// The ends that fit best if every pixel keeps its step (least squares).
fn settle<const N: usize>(
    pixels: &[Color; 16],
    shares: &[f32; N],
    steps: &[u8; 16],
) -> Option<[Color; 2]> {
    let (mut aa, mut ab, mut bb) = (0.0, 0.0, 0.0);
    let (mut a_sum, mut b_sum) = ([0.0; 4], [0.0; 4]);
    for (pixel, &step) in pixels.iter().zip(steps) {
        let b = shares[step as usize];
        let a = 1.0 - b;
        aa += a * a;
        ab += a * b;
        bb += b * b;
        for c in 0..4 {
            a_sum[c] += pixel[c] * a;
            b_sum[c] += pixel[c] * b;
        }
    }
    let whole = aa * bb - ab * ab;
    if whole.abs() < 1e-3 {
        return None;
    }
    let from = std::array::from_fn(|c| ((a_sum[c] * bb - b_sum[c] * ab) / whole).clamp(0.0, 255.0));
    let to = std::array::from_fn(|c| ((b_sum[c] * aa - a_sum[c] * ab) / whole).clamp(0.0, 255.0));
    Some([from, to])
}
