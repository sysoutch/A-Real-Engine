//! The images that [`Surface::Terrain`](super::Surface::Terrain) lays on the
//! ground. They are made when a game first shows some, and repeat without a
//! seam: bumps in red and green, height in blue, brightness in alpha.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, Vec4};

use super::mesh::Random;
use super::{Image, Material};

/// Pixels along each side.
const SIZE: usize = 512;

fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = seed.wrapping_mul(0x9E37_79B9);
    for part in [x, y] {
        h = (h ^ part as u32).wrapping_mul(0x85EB_CA6B);
        h ^= h >> 13;
    }
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 16;
    (h >> 8) as f32 / (1 << 24) as f32
}

/// Between 0 and 1, and the same again after `period`.
fn noise(at: Vec2, period: i32, seed: u32) -> f32 {
    let first = at.floor();
    let part = at - first;
    let part = part * part * (3.0 - 2.0 * part);
    let corner = |x: i32, y: i32| {
        let wrap = |along: f32, step: i32| (along as i32 + step).rem_euclid(period);
        hash(wrap(first.x, x), wrap(first.y, y), seed)
    };
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * part.x;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * part.x;
    top + (bottom - top) * part.y
}

/// `at` goes from 0 to 1 over the image.
fn fbm(at: Vec2, period: i32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut size, mut total) = (0.0, 1.0, 0.0);
    for octave in 0..octaves {
        let period = period << octave;
        sum += noise(at * period as f32, period, seed + octave) * size;
        total += size;
        size *= 0.5;
    }
    sum / total
}

/// Broken stone: cells that each lie a little tilted, `periods` of them along
/// each side. Gives how high a place is, how far the next cell is, and a number
/// for the cell.
fn facets(at: Vec2, periods: (i32, i32), seed: u32) -> (f32, f32, f32) {
    let at = at * Vec2::new(periods.0 as f32, periods.1 as f32);
    let cell = at.floor();
    let mut best = (f32::MAX, Vec2::ZERO, 0, 0);
    let mut second = f32::MAX;
    for y in -1..=1 {
        for x in -1..=1 {
            let there = cell + Vec2::new(x as f32, y as f32);
            let (x, y) = (
                (there.x as i32).rem_euclid(periods.0),
                (there.y as i32).rem_euclid(periods.1),
            );
            let point = there + Vec2::new(hash(x, y, seed), hash(x, y, seed + 1)) * 0.8 + 0.1;
            let far = point.distance(at);
            if far < best.0 {
                second = best.0;
                best = (far, at - point, x, y);
            } else {
                second = second.min(far);
            }
        }
    }
    let (far, offset, x, y) = best;
    let tilt = Vec2::from_angle(hash(x, y, seed + 2) * TAU) * (0.3 + 0.7 * hash(x, y, seed + 3));
    (offset.dot(tilt), second - far, hash(x, y, seed + 4))
}

/// Heights and brightness, both roughly from 0 to 1. `steep` is how high the
/// highest place is, as a part of the width of the image.
fn image(steep: f32, mut place: impl FnMut(Vec2) -> (f32, f32)) -> Image {
    let mut heights = Vec::with_capacity(SIZE * SIZE);
    let mut tones = Vec::with_capacity(SIZE * SIZE);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (height, tone) = place(Vec2::new(x as f32, y as f32) / SIZE as f32);
            heights.push(height);
            tones.push(tone);
        }
    }
    finish(steep, &soften(&heights), &tones)
}

/// Rounds hard steps off. They would look like strings of pearls close up,
/// where a pixel of the image is larger than one on the screen.
fn soften(heights: &[f32]) -> Vec<f32> {
    let mut soft = heights.to_vec();
    for (right, down) in [(1, 0), (0, 1), (1, 0), (0, 1)] {
        let before = soft.clone();
        let at = |x: usize, y: usize| before[y % SIZE * SIZE + x % SIZE];
        for (index, height) in soft.iter_mut().enumerate() {
            let (x, y) = (index % SIZE, index / SIZE);
            let near = |step: usize| {
                let back = SIZE - step;
                at(x + step * right, y + step * down) + at(x + back * right, y + back * down)
            };
            *height = (at(x, y) * 6.0 + near(1) * 4.0 + near(2)) / 16.0;
        }
    }
    soft
}

fn finish(steep: f32, heights: &[f32], tones: &[f32]) -> Image {
    let range = |all: &[f32]| {
        let low = all.iter().copied().fold(f32::MAX, f32::min);
        let high = all.iter().copied().fold(f32::MIN, f32::max);
        (low, 1.0 / (high - low).max(1e-6))
    };
    let (low, scale) = range(heights);
    let (dark, bright) = range(tones);
    let height = |x: usize, y: usize| (heights[y % SIZE * SIZE + x % SIZE] - low) * scale;
    let steep = steep * SIZE as f32 * 0.5;
    let mut rgba = Vec::with_capacity(SIZE * SIZE * 4);
    let byte = |part: f32| (part.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let slope = Vec2::new(
                height(x + SIZE - 1, y) - height(x + 1, y),
                height(x, y + SIZE - 1) - height(x, y + 1),
            ) * steep;
            let slope = slope / (1.0 + slope.length_squared()).sqrt();
            // Smaller versions of an image forget colors where alpha is zero, so
            // it only uses the upper half.
            let tone = (tones[y * SIZE + x] - dark) * bright;
            rgba.extend([
                byte(slope.x * 0.5 + 0.5),
                byte(slope.y * 0.5 + 0.5),
                byte(height(x, y)),
                byte(0.5 + tone * 0.5),
            ]);
        }
    }
    Image {
        width: SIZE as u32,
        height: SIZE as u32,
        rgba,
        nearest: false,
    }
}

/// Up in the image is up on walls: the rock lies in layers that broke off
/// unevenly.
fn rock() -> Image {
    image(0.075, |at| {
        // Bent, or everything would have straight borders.
        let bend = Vec2::new(fbm(at, 4, 4, 11), fbm(at, 4, 4, 17)) - 0.5;
        let bent = at + bend * Vec2::new(0.16, 0.1);
        let (large, large_gap, number) = facets(bent, (3, 5), 23);
        let (middle, middle_gap, middle_number) = facets(bent + 0.31, (7, 12), 31);
        let (small, _, small_number) = facets(at + bend * 0.05, (17, 26), 37);
        // Hard and soft layers. Each goes along for a while and ends.
        let layer = |rows: i32, seed: u32| {
            let row = Vec2::new(bent.x * 2.0, bent.y * rows as f32);
            let cell = row.floor();
            let part = row - cell;
            let along = part.x * part.x * (3.0 - 2.0 * part.x);
            let one = |x: i32, y: i32| {
                let wrap =
                    |along: f32, step: i32, period: i32| (along as i32 + step).rem_euclid(period);
                hash(wrap(cell.x, x, 2), wrap(cell.y, y, rows), seed)
            };
            let height = |y: i32| one(0, y) + (one(1, y) - one(0, y)) * along;
            // Flat faces with a quick step between them.
            let step = ((part.y - 0.72) / 0.28).clamp(0.0, 1.0);
            height(0) + (height(1) - height(0)) * step * step * (3.0 - 2.0 * step)
        };
        let layers = layer(9, 43) * 0.6 + layer(23, 47) * 0.4;
        let grain = fbm(at, 14, 5, 41);
        let broad = fbm(at, 3, 4, 53);
        // Cracks come and go.
        let open = ((fbm(at, 5, 3, 59) - 0.5) * 7.0).clamp(0.0, 1.0);
        let crack = ((1.0 - large_gap / 0.06).max(0.0) * 0.5
            + (1.0 - middle_gap / 0.07).max(0.0) * 0.2)
            * open;
        let height = large * 0.42
            + number * 0.16
            + middle * 0.2
            + middle_number * 0.07
            + small * 0.07
            + layers * 0.34
            + grain * 0.24
            + broad * 0.4
            - crack * 0.4;
        let tone = number * 0.12
            + middle_number * 0.14
            + small_number * 0.08
            + layers * 0.35
            + grain * 0.75
            + broad * 0.35
            - crack * 0.6;
        (height, tone)
    })
}

fn sand() -> Image {
    image(0.011, |at| {
        let bend = fbm(at, 3, 3, 61);
        // Ripples that the wind left, in some places more than in others.
        let wave = ((at.y * 13.0 + at.x * 2.0 + bend * 2.6) * TAU).sin() * 0.5 + 0.5;
        let strong = fbm(at, 4, 2, 67);
        let grain = noise(at * 256.0, 256, 71) * 0.6 + noise(at * 128.0, 128, 73) * 0.4;
        let broad = fbm(at, 4, 4, 79);
        let ripple = wave.powf(1.4) * (strong * 1.6 - 0.35).clamp(0.0, 1.0);
        (
            ripple * 0.75 + broad * 0.9 + grain * 0.12,
            broad * 0.7 + grain * 0.45 + ripple * 0.25,
        )
    })
}

/// Short blades that lie over each other.
fn turf() -> Image {
    const BLADES: usize = 6500;
    let mut heights = vec![0.0f32; SIZE * SIZE];
    let mut tones = vec![0.0f32; SIZE * SIZE];
    let mut random = Random::new(0x1F3D_5B79);
    for blade in 0..BLADES {
        let root = Vec2::new(random.next(), random.next());
        // Neighbors lean the same way, more or less.
        let angle = fbm(root, 4, 2, 83) * 14.0 + random.next() * 1.6;
        let long = SIZE as f32 * (0.045 + 0.04 * random.next());
        let wide = SIZE as f32 * (0.0045 + 0.0035 * random.next());
        let bow = (random.next() - 0.5) * 1.1;
        let base = blade as f32 / BLADES as f32 * 0.6;
        let bright = random.next();
        let steps = (long * 1.5) as i32;
        for step in 0..steps {
            let along = step as f32 / steps as f32;
            let way = Vec2::from_angle(angle + bow * along);
            let middle = root * SIZE as f32 + way * long * along;
            let half = wide * (1.0 - along).sqrt();
            let across = half.ceil() as i32;
            for side in -across..=across {
                let aside = side as f32 / half.max(0.5);
                if aside.abs() > 1.0 {
                    continue;
                }
                let at = middle + way.perp() * side as f32;
                let wrap = |along: f32| (along.round() as i32).rem_euclid(SIZE as i32) as usize;
                let index = wrap(at.y) * SIZE + wrap(at.x);
                let height = base + along * 0.4 - aside * aside * 0.06;
                if height > heights[index] {
                    heights[index] = height;
                    tones[index] = 0.25 + along * 0.5 + bright * 0.35 + aside * 0.08;
                }
            }
        }
    }
    finish(0.03, &heights, &tones)
}

/// The same as in `shaders`.
fn shader_noise(at: Vec2) -> f32 {
    let first = at.floor();
    let part = at - first;
    let part = part * part * (3.0 - 2.0 * part);
    let corner = |x: i32, y: i32| {
        let wrap = |along: f32, step: i32| (along as i32 + step).rem_euclid(256) as usize;
        super::gpu::noise_cell(wrap(first.x, x), wrap(first.y, y)) as f32 / 255.0
    };
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * part.x;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * part.x;
    top + (bottom - top) * part.y
}

impl Material {
    /// How green a place on [`Surface::Terrain`](super::Surface::Terrain) is,
    /// from 0 to 1, so that grass can stand exactly there. This is what
    /// `terrain_kinds` in `shaders/surfaces/terrain.wgsl` does for every pixel. `up` is how much
    /// the ground faces up there, `sky` how much of the sky it sees, `bare` how
    /// bare it is, and `painted` how much grass, sand, rock and earth is painted.
    pub fn terrain_green(&self, at: Vec3, up: f32, sky: f32, bare: f32, painted: Vec4) -> f32 {
        let step = |low: f32, high: f32, x: f32| {
            let part = ((x - low) / (high - low)).clamp(0.0, 1.0);
            part * part * (3.0 - 2.0 * part)
        };
        let flat = Vec2::new(at.x, at.z) * 0.55 + at.y * 0.31 + 4.0;
        let uneven = shader_noise(flat) * 0.55
            + shader_noise(flat * 2.1 + 17.0) * 0.3
            + shader_noise(flat * 4.3 + 41.0) * 0.15;
        let uneven = (uneven - 0.5) * 1.6;
        let steep = self.params.w;
        let slope = up + uneven * 0.16;
        let wall = 1.0 - step(steep - 0.05, steep + 0.07, slope);
        let rim = 1.0 - step(steep + 0.05, steep + 0.19, slope);
        let low = 1.0 - step(-0.25, 0.25, at.y - self.params.z + uneven * 0.9);
        let hidden = 1.0 - step(0.3, 0.55, sky + uneven * 0.2);
        let dry = low.max(rim).max(hidden);
        let own = (1.0 - wall) * (1.0 - dry) * (1.0 - bare);
        own * (1.0 - painted.element_sum()).max(0.0) + painted.x
    }
}

/// For `shaders/surfaces/melt.wgsl`: the inside of rock that broke, with how far the next crack
/// is where the others have their height.
pub(super) fn broken_stone() -> Image {
    let mut gaps = Vec::with_capacity(SIZE * SIZE);
    let mut stone = image(0.05, |at| {
        let bend = Vec2::new(fbm(at, 5, 3, 89), fbm(at, 5, 3, 97)) - 0.5;
        let bent = at + bend * 0.13;
        let (chunk, gap, number) = facets(bent, (6, 6), 101);
        let (small, _, small_number) = facets(at + bend * 0.05, (15, 15), 103);
        let grain = fbm(at, 12, 4, 107);
        gaps.push(gap);
        let crack = (1.0 - gap / 0.1).max(0.0);
        (
            chunk * 0.5 + number * 0.15 + small * 0.22 + grain * 0.4 - crack * 0.25,
            grain * 1.1 + number * 0.12 + small_number * 0.1 - crack * 0.25,
        )
    });
    for (pixel, gap) in stone.rgba.as_chunks_mut::<4>().0.iter_mut().zip(gaps) {
        pixel[2] = (gap.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    }
    stone
}

/// In the order of the numbers in `shaders/surfaces/terrain.wgsl`.
pub(super) fn images() -> [Image; 3] {
    [rock(), sand(), turf()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_images_repeat_without_a_seam() {
        for image in images().into_iter().chain([broken_stone()]) {
            let pixel = |x: usize, y: usize| image.rgba[(y * SIZE + x) * 4 + 2] as f32;
            let step =
                |a: (usize, usize), b: (usize, usize)| (pixel(a.0, a.1) - pixel(b.0, b.1)).abs();
            let mean = |from: usize, to: usize| {
                let rows = (0..SIZE).map(|i| step((from, i), (to, i)) + step((i, from), (i, to)));
                rows.sum::<f32>() / SIZE as f32
            };
            let inside = (mean(100, 101) + mean(300, 301) + mean(400, 401)) / 3.0;
            let seam = mean(SIZE - 1, 0);
            assert!(seam < inside * 2.0 + 1.0, "{seam} against {inside}");
        }
    }
}
