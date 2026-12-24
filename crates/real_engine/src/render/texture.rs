//! Sends images to the graphics card.

use std::ops::Range;
use std::sync::Arc;

use super::Image;

/// What an image is needed for. The same one can have several uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Purpose {
    /// Shown flat. Has no smaller copies, because parts of an image that lie
    /// next to each other would mix in them.
    Picture,
    /// Color on a mesh.
    Color,
    /// Numbers on a mesh, such as the directions in a normal map.
    Data,
}

/// Images are not made smaller than this to save memory.
pub(super) const SMALLEST: u32 = 256;
/// So many pixels are made in one step, which takes a millisecond or two in a
/// browser.
const PIXELS_PER_STEP: u32 = 1 << 16;

/// The whole image right away. `steps` says how many times width and height are
/// halved to save memory.
pub(super) fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    image: Arc<Image>,
    purpose: Purpose,
    steps: u32,
) -> wgpu::TextureView {
    let limit = device.limits().max_texture_dimension_2d;
    let mut levels = Levels::new(image, purpose, steps, limit);
    while !levels.step() {}
    let mut sending = Sending::new(device, levels);
    sending.go_on(queue, usize::MAX);
    sending.texture.create_view(&Default::default())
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
        let mut left = if flat { 0 } else { steps };
        let mut size = (image.width, image.height);
        let mut shrink = 0;
        // Small images hardly take any memory, and would lose what they show.
        while size.0 > limit || size.1 > limit || (left > 0 && size.0.min(size.1) > SMALLEST) {
            left = left.saturating_sub(1);
            size = half(size);
            shrink += 1;
        }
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
        }
    }

    /// Whether the image itself is the first level.
    fn starts_whole(&self) -> bool {
        self.size == (self.image.width, self.image.height)
    }

    /// Goes on a little. Gives whether all levels are there.
    pub fn step(&mut self) -> bool {
        let ready = self.made.len() + usize::from(self.starts_whole());
        if self.shrink == 0 && ready >= self.count {
            return true;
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
            format: match levels.purpose {
                Purpose::Data => wgpu::TextureFormat::Rgba8Unorm,
                _ => wgpu::TextureFormat::Rgba8UnormSrgb,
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
            let ((width, height), rgba) = self.levels.level(self.level);
            let line = width as usize * 4;
            let rows = ((most - sent) / line).clamp(1, (height - self.row) as usize);
            let start = self.row as usize * line;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: self.level as u32,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: self.row,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &rgba[start..start + rows * line],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(line as u32),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width,
                    height: rows as u32,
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
        if purpose == Purpose::Data {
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
