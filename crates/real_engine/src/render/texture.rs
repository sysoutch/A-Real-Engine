//! Sends images to the graphics card.

use wgpu::util::DeviceExt;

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

/// `steps` says how many times width and height are halved to save memory.
pub(super) fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    image: &Image,
    purpose: Purpose,
    steps: u32,
) -> wgpu::TextureView {
    let limit = device.limits().max_texture_dimension_2d;
    let (mut width, mut height) = (image.width, image.height);
    let mut level = std::borrow::Cow::Borrowed(image.rgba.as_slice());
    let smaller = |level: &[u8], width, height| match purpose {
        Purpose::Data => halve(level, width, height, &|c| c as f32, &|c| (c + 0.5) as u8),
        _ => halve_color(level, width, height),
    };
    let mut left = if purpose == Purpose::Picture || image.nearest {
        0
    } else {
        steps
    };
    // Small images hardly take any memory, and would lose what they show.
    while width > limit || height > limit || (left > 0 && width.min(height) > SMALLEST) {
        left = left.saturating_sub(1);
        level = smaller(&level, width, height).into();
        (width, height) = ((width / 2).max(1), (height / 2).max(1));
    }
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let flat = purpose == Purpose::Picture || image.nearest;
    let levels = if flat {
        1
    } else {
        width.max(height).ilog2() + 1
    };
    // From far away, reading only the full image would flicker.
    let mut data = level.to_vec();
    let mut start = 0;
    for _ in 1..levels {
        let next = smaller(&data[start..], width, height);
        start = data.len();
        data.extend(next);
        (width, height) = ((width / 2).max(1), (height / 2).max(1));
    }
    device
        .create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("image"),
                size,
                mip_level_count: levels,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: match purpose {
                    Purpose::Data => wgpu::TextureFormat::Rgba8Unorm,
                    _ => wgpu::TextureFormat::Rgba8UnormSrgb,
                },
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &data,
        )
        .create_view(&Default::default())
}

/// Averages light instead of the stored numbers, which would get darker.
fn halve_color(level: &[u8], width: u32, height: u32) -> Vec<u8> {
    let light: [f32; 256] = std::array::from_fn(|c| super::srgb(c as f32 / 255.0, 0.0, 0.0).x);
    let back: Vec<u8> = (0..=4096)
        .map(|c| {
            let c = c as f32 / 4096.0;
            let c = if c <= 0.003_130_8 {
                c * 12.92
            } else {
                1.055 * c.powf(1.0 / 2.4) - 0.055
            };
            (c * 255.0 + 0.5) as u8
        })
        .collect();
    halve(level, width, height, &|c| light[c as usize], &|c| {
        back[(c * 4096.0 + 0.5) as usize]
    })
}

fn halve(
    level: &[u8],
    width: u32,
    height: u32,
    read: &dyn Fn(u8) -> f32,
    write: &dyn Fn(f32) -> u8,
) -> Vec<u8> {
    let (width, height) = (width as usize, height as usize);
    let (new_width, new_height) = ((width / 2).max(1), (height / 2).max(1));
    let mut result = Vec::with_capacity(new_width * new_height * 4);
    for y in 0..new_height {
        for x in 0..new_width {
            let corners = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(right, down)| {
                let column = (x * 2 + right).min(width - 1);
                let row = (y * 2 + down).min(height - 1);
                (row * width + column) * 4
            });
            let alpha = corners.map(|at| level[at + 3] as f32);
            let total: f32 = alpha.iter().sum();
            for channel in 0..3 {
                // See-through pixels often have an odd color, so they count less.
                let sum = |weights: [f32; 4]| -> f32 {
                    let pairs = corners.iter().zip(weights);
                    pairs.map(|(at, w)| read(level[at + channel]) * w).sum()
                };
                let mean = if total > 0.0 {
                    sum(alpha.map(|alpha| alpha / total))
                } else {
                    sum([0.25; 4])
                };
                result.push(write(mean));
            }
            result.push((total * 0.25 + 0.5) as u8);
        }
    }
    result
}
