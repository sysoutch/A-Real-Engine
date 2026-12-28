//! Sends images to the graphics card.

use std::ops::Range;
use std::sync::Arc;

use super::blocks::{self, Family, Kind, Loss};
use super::compress::loses_too_much;
use super::Image;

/// What an image is needed for. The same one can have several uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Purpose {
    /// Shown flat. Has no smaller copies, because parts of an image that lie
    /// next to each other would mix in them.
    Picture,
    /// Color on a mesh.
    Color,
    /// Numbers on a mesh, such as how rough it is.
    Data,
    /// The directions in a normal map. Only red and green count, because blue
    /// follows from them.
    Normals,
    /// Directions with a depth in alpha, of pictures from all around. Blocks would
    /// blur the depth where one thing ends in front of another, and what sticks into
    /// it would show jagged edges.
    Depth,
}

/// Images are not made smaller than this to save memory.
pub(super) const SMALLEST: u32 = 256;
/// So many pixels are made in one step, which takes a millisecond or two in a
/// browser.
const PIXELS_PER_STEP: u32 = 1 << 16;
/// So many pixels are put into blocks in one step, for the same reason.
const PACKED_PER_STEP: u32 = 1 << 14;
/// So many rows of blocks are one piece of work for a processor.
const ROWS_AT_ONCE: u32 = 16;

/// The whole image right away. `steps` says how many times width and height are
/// halved to save memory. With a `family` it is kept in blocks, if that does
/// it no harm: the second value says whether it is.
pub(super) fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    image: Arc<Image>,
    purpose: Purpose,
    steps: u32,
    family: Option<Family>,
) -> (wgpu::TextureView, bool) {
    let limit = device.limits().max_texture_dimension_2d;
    let mut levels = Levels::new(image, purpose, steps, limit);
    while !levels.step() {}
    if let Some(family) = family {
        levels.pack(family);
        levels.pack_all();
    }
    let is_packed = levels.is_packed();
    let mut sending = Sending::new(device, levels);
    sending.go_on(queue, usize::MAX);
    let view = sending.texture.create_view(&Default::default());
    (view, is_packed)
}

/// How large the first level of an image gets, and how many times it is halved
/// for that.
pub(super) fn first_size(
    image: &Image,
    purpose: Purpose,
    steps: u32,
    limit: u32,
) -> ((u32, u32), u32) {
    let flat = purpose == Purpose::Picture || image.nearest;
    let mut left = if flat { 0 } else { steps };
    let mut size = (image.width, image.height);
    let mut shrink = 0;
    // Small images hardly take any memory, and would lose what they show.
    while size.0 > limit || size.1 > limit || (left > 0 && size.0.min(size.1) > SMALLEST) {
        left = left.saturating_sub(1);
        size = half(size);
        shrink += 1;
    }
    (size, shrink)
}

/// An image together with its smaller copies. From far away, reading only the
/// full image would flicker.
pub(super) struct Levels {
    image: Arc<Image>,
    purpose: Purpose,
    halver: Halver,
    /// How large the first level is.
    size: (u32, u32),
    /// How many levels there will be.
    count: usize,
    /// How many times the image still has to be halved until its first level.
    shrink: u32,
    /// The first one is missing here if it is the image as it is.
    made: Vec<Level>,
    /// The one that is being made.
    next: Option<Level>,
    blocks: Option<Blocks>,
}

/// The levels in blocks, as far as they are done.
struct Blocks {
    kind: Kind,
    done: Vec<Vec<u8>>,
    next: Vec<u8>,
    loss: Loss,
}

struct Level {
    size: (u32, u32),
    rgba: Vec<u8>,
}

fn half((width, height): (u32, u32)) -> (u32, u32) {
    ((width / 2).max(1), (height / 2).max(1))
}

impl Levels {
    pub fn new(image: Arc<Image>, purpose: Purpose, steps: u32, limit: u32) -> Self {
        let flat = purpose == Purpose::Picture || image.nearest;
        let (size, shrink) = first_size(&image, purpose, steps, limit);
        let count = match flat {
            true => 1,
            false => size.0.max(size.1).ilog2() as usize + 1,
        };
        Self {
            halver: Halver::new(purpose),
            image,
            purpose,
            size,
            count,
            shrink,
            made: Vec::new(),
            next: None,
            blocks: None,
        }
    }

    /// Puts the levels into blocks as well, once they are there.
    pub fn pack(&mut self, family: Family) {
        // Only the kinds for old phones differ, so this is quick for others.
        let is_clear = family == Family::Etc2
            && self.purpose != Purpose::Normals
            && self.image.rgba.iter().skip(3).step_by(4).any(|&a| a < 255);
        self.blocks = Some(Blocks {
            kind: family.kind(self.purpose == Purpose::Normals, is_clear),
            done: Vec::with_capacity(self.count),
            next: Vec::new(),
            loss: Loss::default(),
        });
    }

    /// Whether it is kept in blocks. If they would do the image harm, it is
    /// not.
    pub fn is_packed(&self) -> bool {
        self.blocks.is_some()
    }

    /// Goes on with the blocks. `at_once` says for how many pixels. Gives
    /// whether nothing is left to do.
    fn step_blocks(&mut self, at_once: Option<u32>) -> bool {
        let Some(mut blocks) = self.blocks.take() else {
            return true;
        };
        let index = blocks.done.len();
        if index == self.count {
            self.blocks = Some(blocks);
            return true;
        }
        let (size, rgba) = self.level(index);
        let across = size.0.div_ceil(blocks::SIDE);
        let down = size.1.div_ceil(blocks::SIDE);
        let line = across as usize * blocks.kind.bytes();
        let row = (blocks.next.len() / line) as u32;
        match at_once {
            Some(pixels) => {
                let rows = (pixels / (across * blocks::SIDE * blocks::SIDE)).max(1);
                let rows = row..(row + rows).min(down);
                let Blocks {
                    kind, next, loss, ..
                } = &mut blocks;
                blocks::pack(*kind, rgba, size, rows, next, loss);
            }
            None => {
                let parts = (down - row).div_ceil(ROWS_AT_ONCE) as usize;
                let made = crate::background::each(parts, |part| {
                    let start = row + part as u32 * ROWS_AT_ONCE;
                    let rows = start..(start + ROWS_AT_ONCE).min(down);
                    let (mut bytes, mut loss) = (Vec::new(), Loss::default());
                    blocks::pack(blocks.kind, rgba, size, rows, &mut bytes, &mut loss);
                    (bytes, loss)
                });
                for (bytes, loss) in made {
                    blocks.next.extend(bytes);
                    blocks.loss.add(loss);
                }
            }
        }
        if blocks.next.len() == line * down as usize {
            blocks.done.push(std::mem::take(&mut blocks.next));
            if index == 0 && loses_too_much(blocks.loss, self.purpose) {
                return true;
            }
        }
        self.blocks = Some(blocks);
        false
    }

    /// All blocks right away, on all processors.
    fn pack_all(&mut self) {
        while !self.step_blocks(None) {}
    }

    /// Whether the image itself is the first level.
    fn starts_whole(&self) -> bool {
        self.size == (self.image.width, self.image.height)
    }

    /// Goes on a little. Gives whether all levels are there.
    pub fn step(&mut self) -> bool {
        let ready = self.made.len() + usize::from(self.starts_whole());
        if self.shrink == 0 && ready >= self.count {
            return self.step_blocks(Some(PACKED_PER_STEP));
        }
        let (from, size): (&[u8], _) = match self.made.last() {
            Some(level) => (&level.rgba, level.size),
            None => (&self.image.rgba, (self.image.width, self.image.height)),
        };
        let next = self.next.get_or_insert_with(|| {
            let size = half(size);
            Level {
                size,
                rgba: Vec::with_capacity(size.0 as usize * size.1 as usize * 4),
            }
        });
        let row = next.rgba.len() as u32 / 4 / next.size.0;
        let rows = (PIXELS_PER_STEP / next.size.0).max(1);
        let end = (row + rows).min(next.size.1);
        self.halver.rows(from, size, row..end, &mut next.rgba);
        if end == next.size.1 {
            if self.shrink > 0 {
                // Only the last of these is a level.
                self.shrink -= 1;
                self.made.clear();
            }
            self.made.extend(self.next.take());
        }
        false
    }

    fn level(&self, index: usize) -> ((u32, u32), &[u8]) {
        let before = usize::from(self.starts_whole());
        match index.checked_sub(before) {
            Some(index) => (self.made[index].size, &self.made[index].rgba),
            None => ((self.image.width, self.image.height), &self.image.rgba),
        }
    }
}

/// An image on its way to the graphics card.
pub(super) struct Sending {
    pub texture: wgpu::Texture,
    levels: Levels,
    level: usize,
    row: u32,
}

impl Sending {
    /// All levels have to be made.
    pub fn new(device: &wgpu::Device, levels: Levels) -> Self {
        let (width, height) = levels.size;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("image"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels.count as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: match (&levels.blocks, levels.purpose) {
                (Some(blocks), purpose) => blocks.kind.format(purpose == Purpose::Color),
                (None, Purpose::Data | Purpose::Normals | Purpose::Depth) => {
                    wgpu::TextureFormat::Rgba8Unorm
                }
                (None, _) => wgpu::TextureFormat::Rgba8UnormSrgb,
            },
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        Self {
            texture,
            levels,
            level: 0,
            row: 0,
        }
    }

    pub fn is_done(&self) -> bool {
        self.level == self.levels.count
    }

    /// Sends about so many bytes more, and gives how many it were.
    pub fn go_on(&mut self, queue: &wgpu::Queue, most: usize) -> usize {
        let mut sent = 0;
        while !self.is_done() && sent < most {
            let (size, rgba) = self.levels.level(self.level);
            // A row is one of blocks, if the image is kept in them.
            let (bytes, side, line) = match &self.levels.blocks {
                Some(blocks) => {
                    let line = size.0.div_ceil(blocks::SIDE) as usize * blocks.kind.bytes();
                    (&blocks.done[self.level][..], blocks::SIDE, line)
                }
                None => (rgba, 1, size.0 as usize * 4),
            };
            let height = size.1.div_ceil(side);
            let rows = ((most - sent) / line).clamp(1, (height - self.row) as usize);
            let start = self.row as usize * line;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: self.level as u32,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: self.row * side,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &bytes[start..start + rows * line],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(line as u32),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    // The smallest levels fill a part of a block.
                    width: size.0.next_multiple_of(side),
                    height: rows as u32 * side,
                    depth_or_array_layers: 1,
                },
            );
            sent += rows * line;
            self.row += rows as u32;
            if self.row == height {
                (self.level, self.row) = (self.level + 1, 0);
            }
        }
        sent
    }
}

/// Makes images half as large.
struct Halver {
    /// What the bytes stand for. Colors are averaged as light and not as the
    /// stored numbers, which would get darker.
    read: [f32; 256],
    /// The way back, for colors.
    back: Vec<u8>,
}

impl Halver {
    fn new(purpose: Purpose) -> Self {
        if matches!(purpose, Purpose::Data | Purpose::Normals | Purpose::Depth) {
            return Self {
                read: std::array::from_fn(|c| c as f32),
                back: Vec::new(),
            };
        }
        let back = (0..=4096).map(|c| {
            let c = c as f32 / 4096.0;
            let c = if c <= 0.003_130_8 {
                c * 12.92
            } else {
                1.055 * c.powf(1.0 / 2.4) - 0.055
            };
            (c * 255.0 + 0.5) as u8
        });
        Self {
            read: std::array::from_fn(|c| super::srgb(c as f32 / 255.0, 0.0, 0.0).x),
            back: back.collect(),
        }
    }

    fn write(&self, value: f32) -> u8 {
        match self.back.is_empty() {
            true => (value + 0.5) as u8,
            false => self.back[(value * 4096.0 + 0.5) as usize],
        }
    }

    /// Adds some rows of the smaller image to `result`.
    fn rows(
        &self,
        level: &[u8],
        (width, height): (u32, u32),
        rows: Range<u32>,
        result: &mut Vec<u8>,
    ) {
        let new_width = half((width, height)).0 as usize;
        let (width, height) = (width as usize, height as usize);
        for y in rows.start as usize..rows.end as usize {
            for x in 0..new_width {
                let corners = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(right, down)| {
                    let column = (x * 2 + right).min(width - 1);
                    let row = (y * 2 + down).min(height - 1);
                    (row * width + column) * 4
                });
                let alpha = corners.map(|at| level[at + 3] as f32);
                let total: f32 = alpha.iter().sum();
                // See-through pixels often have an odd color, so they count
                // less.
                let weights = match total > 0.0 {
                    true => alpha.map(|alpha| alpha / total),
                    false => [0.25; 4],
                };
                for channel in 0..3 {
                    let pairs = corners.iter().zip(weights);
                    let mean = pairs
                        .map(|(at, weight)| self.read[level[at + channel] as usize] * weight)
                        .sum::<f32>();
                    result.push(self.write(mean));
                }
                result.push((total * 0.25 + 0.5) as u8);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn levels(width: u32, height: u32, purpose: Purpose, steps: u32) -> Vec<(u32, u32)> {
        let image = Image {
            width,
            height,
            rgba: vec![200; (width * height * 4) as usize],
            nearest: false,
        };
        let mut levels = Levels::new(Arc::new(image), purpose, steps, 1024);
        while !levels.step() {}
        let all = (0..levels.count).map(|index| {
            let (size, rgba) = levels.level(index);
            assert_eq!(rgba.len(), size.0 as usize * size.1 as usize * 4);
            // One color stays that color, in every copy.
            assert!(rgba.iter().all(|byte| byte.abs_diff(200) <= 1));
            size
        });
        let all: Vec<_> = all.collect();
        assert_eq!(all[0], levels.size);
        all
    }

    #[test]
    fn images_get_all_their_smaller_copies() {
        let small = levels(4, 2, Purpose::Color, 0);
        assert_eq!(small, [(4, 2), (2, 1), (1, 1)]);
        assert_eq!(levels(600, 300, Purpose::Picture, 1), [(600, 300)]);
        // Too large for the graphics card, and once more to save memory.
        let large = levels(2048, 2048, Purpose::Data, 2);
        assert_eq!(large[0], (512, 512));
        assert_eq!(large.len(), 10);
        assert_eq!(levels(2048, 8, Purpose::Picture, 0), [(1024, 4)]);
        // Nothing smaller than this gets smaller.
        assert_eq!(levels(256, 256, Purpose::Color, 2)[0], (256, 256));
    }
}
