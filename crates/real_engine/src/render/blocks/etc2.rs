//! The blocks of phones that have no ASTC, and those for directions of all
//! phones: ETC2 and EAC. Their pixels are counted downwards first.

use super::Block;

/// How much brighter or darker than its half of the block a pixel can be.
const SHADES: [[f32; 2]; 8] = [
    [2.0, 8.0],
    [5.0, 17.0],
    [9.0, 29.0],
    [13.0, 42.0],
    [18.0, 60.0],
    [24.0, 80.0],
    [33.0, 106.0],
    [47.0, 183.0],
];

type Rgb = [f32; 3];

/// Eight pixels around one color.
#[derive(Clone, Copy)]
struct Half {
    /// The color as it is written, and what the card makes of it.
    kept: [i32; 3],
    color: Rgb,
}

impl Half {
    /// `bits` for each number.
    fn new(mean: Rgb, bits: u32) -> Self {
        let most = ((1 << bits) - 1) as f32;
        let kept = mean.map(|c| (c * most / 255.0 + 0.5) as i32);
        let color = kept.map(|c| (c << (8 - bits) | c >> (2 * bits - 8)) as f32);
        Self { kept, color }
    }
}

/// Which half a pixel is in, if they lie side by side or on top of each other.
fn half_of(index: usize, on_top: bool) -> usize {
    match on_top {
        true => index / 8,
        false => index % 4 / 2,
    }
}

/// The best shades for a half, by number, and how far off it is. Leaves out
/// that nothing gets darker than black, which hardly changes the choice.
fn shades(pixels: &[Rgb; 8], color: Rgb) -> (usize, f32) {
    let away = pixels.map(|pixel| {
        let away: Rgb = std::array::from_fn(|c| pixel[c] - color[c]);
        let square: f32 = away.iter().map(|c| c * c).sum();
        (away.iter().sum::<f32>().abs(), square)
    });
    let mut best = (0, f32::MAX);
    for (number, [small, large]) in SHADES.into_iter().enumerate() {
        let error: f32 = away
            .iter()
            .map(|(sum, square)| {
                let with = |shade: f32| square + shade * (3.0 * shade - 2.0 * sum);
                with(small).min(with(large))
            })
            .sum();
        if error < best.1 {
            best = (number, error);
        }
    }
    best
}

/// One way to cut a block into halves.
struct Cut {
    error: f32,
    head: u64,
    colors: [Half; 2],
    tables: [usize; 2],
    on_top: bool,
}

/// The color part of a block.
pub(super) fn color(block: &Block) -> ([u8; 8], f32) {
    let pixels: [Rgb; 16] = block.map(|[r, g, b, _]| [r, g, b].map(f32::from));
    let mut best: Option<Cut> = None;
    for on_top in [false, true] {
        let mut halves = [[[0.0; 3]; 8]; 2];
        let mut used = [0; 2];
        for (index, pixel) in pixels.into_iter().enumerate() {
            let half = half_of(index, on_top);
            halves[half][used[half]] = pixel;
            used[half] += 1;
        }
        let means = halves.map(|half| {
            let sum = half
                .into_iter()
                .reduce(|a, b| std::array::from_fn(|c| a[c] + b[c]));
            sum.unwrap_or_default().map(|c| c / 8.0)
        });
        // The second color says how it differs from the first, which leaves
        // more bits for both. That only works for colors that are alike.
        let mut colors = means.map(|mean| Half::new(mean, 5));
        let apart: [i32; 3] = std::array::from_fn(|c| colors[1].kept[c] - colors[0].kept[c]);
        let alike = apart.iter().all(|apart| (-4..=3).contains(apart));
        let mut head = 0u64;
        if alike {
            for (first, apart) in colors[0].kept.into_iter().zip(apart) {
                head = head << 8 | (first << 3 | apart & 7) as u64;
            }
        } else {
            colors = means.map(|mean| Half::new(mean, 4));
            for c in 0..3 {
                head = head << 8 | (colors[0].kept[c] << 4 | colors[1].kept[c]) as u64;
            }
        }
        let [a, b] = [0, 1].map(|half| shades(&halves[half], colors[half].color));
        let error = a.1 + b.1;
        if best.as_ref().is_none_or(|best| error < best.error) {
            let end = (a.0 << 5 | b.0 << 2 | (alike as usize) << 1 | on_top as usize) as u64;
            best = Some(Cut {
                error,
                head: head << 8 | end,
                colors,
                tables: [a.0, b.0],
                on_top,
            });
        }
    }
    let Cut {
        head,
        colors,
        tables,
        on_top,
        ..
    } = best.expect("there are two ways");
    let mut names = 0u32;
    let mut error = 0.0;
    for (index, pixel) in pixels.iter().enumerate() {
        let half = half_of(index, on_top);
        let color = colors[half].color;
        let sum: f32 = (0..3).map(|c| pixel[c] - color[c]).sum();
        let [small, large] = SHADES[tables[half]];
        let is_large = sum.abs() > 1.5 * (small + large);
        let shade = if is_large { large } else { small };
        let shade = if sum < 0.0 { -shade } else { shade };
        for c in 0..3 {
            let missed = (color[c] + shade).clamp(0.0, 255.0) - pixel[c];
            error += missed * missed;
        }
        let place = index % 4 * 4 + index / 4;
        names |= (is_large as u32) << place | ((sum < 0.0) as u32) << (place + 16);
    }
    let block = head << 32 | names as u64;
    let (slope, slope_error) = slope(&pixels);
    match slope_error < error {
        true => (slope.to_be_bytes(), slope_error),
        false => (block.to_be_bytes(), error),
    }
}

/// A block whose color changes evenly from corner to corner, such as a sky.
fn slope(pixels: &[Rgb; 16]) -> (u64, f32) {
    let mut middle = [0.0; 3];
    let mut right = [0.0; 3];
    let mut down = [0.0; 3];
    for (index, pixel) in pixels.iter().enumerate() {
        let (x, y) = ((index % 4) as f32 - 1.5, (index / 4) as f32 - 1.5);
        for c in 0..3 {
            middle[c] += pixel[c] / 16.0;
            right[c] += pixel[c] * x / 20.0;
            down[c] += pixel[c] * y / 20.0;
        }
    }
    let start: Rgb = std::array::from_fn(|c| middle[c] - 1.5 * (right[c] + down[c]));
    let corners = [
        start,
        std::array::from_fn(|c| start[c] + 4.0 * right[c]),
        std::array::from_fn(|c| start[c] + 4.0 * down[c]),
    ];
    // Green has seven bits, the others six.
    let kept = corners.map(|corner| {
        let most = [63.0, 127.0, 63.0];
        std::array::from_fn::<u64, 3, _>(|c| {
            (corner[c].clamp(0.0, 255.0) * most[c] / 255.0 + 0.5) as u64
        })
    });
    let read = kept.map(|[r, g, b]| [r << 2 | r >> 4, g << 1 | g >> 6, b << 2 | b >> 4]);
    let read = read.map(|corner| corner.map(|c| c as i32));
    let mut error = 0.0;
    for (index, pixel) in pixels.iter().enumerate() {
        let (x, y) = ((index % 4) as i32, (index / 4) as i32);
        for c in 0..3 {
            let [start, right, down] = read.map(|corner| corner[c]);
            let all = x * (right - start) + y * (down - start) + 4 * start + 2;
            let missed = (all >> 2).clamp(0, 255) as f32 - pixel[c];
            error += missed * missed;
        }
    }
    let [[r, g, b], [r_right, g_right, b_right], [r_down, g_down, b_down]] = kept;
    // The card knows this kind by a blue that would be out of range, while red
    // and green must not be. The bits that are free see to that.
    let red_falls = r >> 1 & 1;
    let green_falls = g >> 1 & 1;
    let blue_high = (b >> 3 & 3) + (b >> 1 & 3) >= 4;
    let blue = if blue_high { 7 << 45 } else { 1 << 42 };
    let bits = red_falls << 63
        | r << 57
        | (g >> 6) << 56
        | green_falls << 55
        | (g & 63) << 49
        | (b >> 5) << 48
        | blue
        | (b >> 3 & 3) << 43
        | (b & 7) << 39
        | (r_right >> 1) << 34
        | 1 << 33
        | (r_right & 1) << 32
        | g_right << 25
        | b_right << 19
        | r_down << 13
        | g_down << 6
        | b_down;
    (bits, error)
}

/// With how much of it is see-through.
pub(super) fn clear_color(block: &Block) -> ([u8; 16], f32) {
    let (clear, a) = single(block.map(|pixel| pixel[3]), false);
    let (color, b) = color(block);
    (both(clear, color), a + b)
}

/// Two numbers, each with ends and steps of its own.
pub(super) fn directions(block: &Block) -> ([u8; 16], f32) {
    let (red, a) = single(block.map(|pixel| pixel[0]), true);
    let (green, b) = single(block.map(|pixel| pixel[1]), true);
    (both(red, green), a + b)
}

fn both(first: [u8; 8], second: [u8; 8]) -> [u8; 16] {
    let mut bytes = [0; 16];
    bytes[..8].copy_from_slice(&first);
    bytes[8..].copy_from_slice(&second);
    bytes
}

/// The steps around the base value. There are 16 such lists, and these are the
/// ones that serve best for the time they take.
const LISTS: [(u64, [f32; 8]); 5] = [
    (1, [-3.0, -7.0, -10.0, -13.0, 2.0, 6.0, 9.0, 12.0]),
    (5, [-3.0, -7.0, -9.0, -11.0, 2.0, 6.0, 8.0, 10.0]),
    (8, [-2.0, -6.0, -8.0, -10.0, 1.0, 5.0, 7.0, 9.0]),
    (11, [-2.0, -5.0, -7.0, -10.0, 1.0, 4.0, 6.0, 9.0]),
    (13, [-1.0, -2.0, -3.0, -10.0, 0.0, 1.0, 2.0, 9.0]),
];

/// `fine` numbers have eleven bits, the others eight.
fn single(values: [u8; 16], fine: bool) -> ([u8; 8], f32) {
    let low = values.into_iter().min().unwrap_or(0) as f32;
    let high = values.into_iter().max().unwrap_or(0) as f32;
    let values = values.map(f32::from);
    let mut best = (f32::MAX, 0u64);
    for (list, steps) in LISTS {
        let (down, up) = (steps[3], steps[7]);
        let times = ((high - low) / (up - down)).ceil().clamp(1.0, 15.0);
        // The last list also has finer steps in its middle.
        let base = (low + high + times) * 0.5;
        let base = (base + 0.5).clamp(0.0, 255.0).floor();
        let read = steps.map(|step| {
            let value = base + step * times;
            match fine {
                true => (value * 8.0 + 4.0).clamp(0.0, 2047.0) * (255.0 / 2047.0),
                false => value.clamp(0.0, 255.0),
            }
        });
        let mut error = 0.0;
        let mut names = 0u64;
        for (index, value) in values.iter().enumerate() {
            let (mut least, mut name) = (f32::MAX, 0);
            for (step, read) in read.iter().enumerate() {
                let missed = (value - read) * (value - read);
                if missed < least {
                    (least, name) = (missed, step as u64);
                }
            }
            error += least;
            let place = index % 4 * 4 + index / 4;
            names |= name << (45 - place * 3);
        }
        if error < best.0 {
            let head = (base as u64) << 56 | (times as u64) << 52 | list << 48;
            best = (error, head | names);
        }
    }
    (best.1.to_be_bytes(), best.0)
}
