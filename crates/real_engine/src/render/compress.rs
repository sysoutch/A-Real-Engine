//! Which images the graphics card keeps in blocks (see `blocks`), and which
//! exactly as they are.

use std::collections::HashSet;

use bevy_ecs::prelude::Resource;

use super::texture::{first_size, Purpose};
use super::{blocks, Image};
use crate::assets::Handle;

/// Images on models take a quarter of the memory on cards that can read them
/// compressed, with a loss that is hard to see. Flat pictures, pixel art, small
/// images and those that change all the time stay as they are. So does an image
/// that would lose too much. A resource: without it, compression is on.
#[derive(Resource, Debug, Clone, PartialEq)]
pub struct ImageCompression {
    /// Off keeps every image exactly as it is.
    pub on: bool,
    exact: HashSet<u32>,
}

impl Default for ImageCompression {
    fn default() -> Self {
        Self {
            on: true,
            exact: HashSet::new(),
        }
    }
}

impl ImageCompression {
    /// This one image stays as it is, or no longer.
    pub fn keep_exact(&mut self, image: Handle<Image>, exact: bool) {
        if exact {
            self.exact.insert(image.index);
        } else {
            self.exact.remove(&image.index);
        }
    }

    pub fn is_exact(&self, image: Handle<Image>) -> bool {
        self.exact.contains(&image.index)
    }

    pub(super) fn allows(&self, index: u32) -> bool {
        self.on && !self.exact.contains(&index)
    }
}

/// Images with fewer pixels hardly take any memory, and are often palettes,
/// where every pixel counts.
const LEAST_PIXELS: u32 = 128 * 128;
/// If the blocks of an image are further off than this on average, in steps of
/// 255, it stays as it is. Photos and paintings lie at 2 to 8.
const MOST_LOSS: f64 = 9.0;
/// The same for numbers, such as how rough something is.
const MOST_LOSS_OF_NUMBERS: f64 = 6.0;

/// Whether an image can be kept in blocks, once it was halved `steps` times.
pub(super) fn suits(image: &Image, purpose: Purpose, steps: u32, limit: u32) -> bool {
    let ((width, height), _) = first_size(image, purpose, steps, limit);
    !matches!(purpose, Purpose::Picture | Purpose::Depth)
        && !image.nearest
        && width.is_multiple_of(blocks::SIDE)
        && height.is_multiple_of(blocks::SIDE)
        && width * height >= LEAST_PIXELS
}

pub(super) fn loses_too_much(loss: blocks::Loss, purpose: Purpose) -> bool {
    let most = match purpose {
        Purpose::Color | Purpose::Picture => MOST_LOSS,
        Purpose::Data | Purpose::Normals | Purpose::Depth => MOST_LOSS_OF_NUMBERS,
    };
    loss.mean() > most
}

/// The memory a texture takes, with its smaller copies.
pub(super) fn memory_of(texture: &wgpu::Texture) -> u64 {
    let format = texture.format();
    let (across, down) = format.block_dimensions();
    let bytes = format.block_copy_size(None).unwrap_or(4) as u64;
    let level = |level: u32| {
        let width = (texture.width() >> level).max(1).div_ceil(across) as u64;
        let height = (texture.height() >> level).max(1).div_ceil(down) as u64;
        width * height * bytes
    };
    (0..texture.mip_level_count()).map(level).sum()
}

/// The memory it would take exactly as it is.
pub(super) fn exact_memory_of(texture: &wgpu::Texture) -> u64 {
    let pixels = |level: u32| {
        let width = (texture.width() >> level).max(1) as u64;
        width * (texture.height() >> level).max(1) as u64
    };
    (0..texture.mip_level_count()).map(pixels).sum::<u64>() * 4
}
