//! Packs images for the graphics card in blocks of 4 x 4 pixels, which it reads
//! without unpacking them: a quarter of the memory or less.
//!
//! Computers read BC7 and BC5, phones ASTC and ETC2. All of it is written here,
//! made to be quick, because it happens while a game loads: files stay as small
//! as they are, and every card gets the kind it can read.

mod astc;
mod bc;
mod etc2;
mod line;

use std::ops::Range;

/// Width and height of a block, in pixels.
pub(super) const SIDE: u32 = 4;

/// The pixels of a block, by rows.
type Block = [[u8; 4]; 16];

/// What a graphics card can read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Family {
    /// Computers.
    Bc,
    /// Phones, for color. Their normal maps are [`Kind::Eac`].
    Astc,
    /// Phones from before that.
    Etc2,
}

impl Family {
    /// The best that a card with these features has.
    pub fn of(features: wgpu::Features) -> Option<Self> {
        let has_etc2 = features.contains(wgpu::Features::TEXTURE_COMPRESSION_ETC2);
        if features.contains(wgpu::Features::TEXTURE_COMPRESSION_BC) {
            Some(Self::Bc)
        } else if has_etc2 && features.contains(wgpu::Features::TEXTURE_COMPRESSION_ASTC) {
            Some(Self::Astc)
        } else {
            has_etc2.then_some(Self::Etc2)
        }
    }

    /// All features that are of use here.
    pub fn features() -> wgpu::Features {
        wgpu::Features::TEXTURE_COMPRESSION_BC
            | wgpu::Features::TEXTURE_COMPRESSION_ETC2
            | wgpu::Features::TEXTURE_COMPRESSION_ASTC
    }

    /// `clear` says whether parts of the image are see-through.
    pub fn kind(self, normals: bool, clear: bool) -> Kind {
        match (self, normals, clear) {
            (Self::Bc, true, _) => Kind::Bc5,
            (Self::Bc, ..) => Kind::Bc7,
            (_, true, _) => Kind::Eac,
            (Self::Astc, ..) => Kind::Astc,
            (Self::Etc2, _, false) => Kind::Etc2,
            (Self::Etc2, _, true) => Kind::Etc2Clear,
        }
    }
}

/// How the blocks are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Bc7,
    /// Red and green only: directions, whose third number follows from them.
    Bc5,
    Astc,
    Etc2,
    /// With the see-through part.
    Etc2Clear,
    /// The same as [`Self::Bc5`] for phones.
    Eac,
}

impl Kind {
    /// `srgb` for colors, not for numbers.
    pub fn format(self, srgb: bool) -> wgpu::TextureFormat {
        use wgpu::{AstcBlock, AstcChannel, TextureFormat as Format};
        match (self, srgb) {
            (Self::Bc7, true) => Format::Bc7RgbaUnormSrgb,
            (Self::Bc7, false) => Format::Bc7RgbaUnorm,
            (Self::Bc5, _) => Format::Bc5RgUnorm,
            (Self::Astc, _) => Format::Astc {
                block: AstcBlock::B4x4,
                channel: match srgb {
                    true => AstcChannel::UnormSrgb,
                    false => AstcChannel::Unorm,
                },
            },
            (Self::Etc2, true) => Format::Etc2Rgb8UnormSrgb,
            (Self::Etc2, false) => Format::Etc2Rgb8Unorm,
            (Self::Etc2Clear, true) => Format::Etc2Rgba8UnormSrgb,
            (Self::Etc2Clear, false) => Format::Etc2Rgba8Unorm,
            (Self::Eac, _) => Format::EacRg11Unorm,
        }
    }

    /// The bytes of a block.
    pub fn bytes(self) -> usize {
        match self {
            Self::Etc2 => 8,
            _ => 16,
        }
    }

    /// How many numbers of each pixel it keeps.
    fn channels(self) -> usize {
        match self {
            Self::Bc5 | Self::Eac => 2,
            Self::Etc2 => 3,
            Self::Bc7 | Self::Astc | Self::Etc2Clear => 4,
        }
    }
}

/// How far the blocks are from the image: the sum of all squares.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Loss {
    sum: f64,
    numbers: u64,
}

impl Loss {
    pub fn add(&mut self, other: Self) {
        self.sum += other.sum;
        self.numbers += other.numbers;
    }

    /// The mean difference, in steps of 255.
    pub fn mean(&self) -> f64 {
        (self.sum / self.numbers.max(1) as f64).sqrt()
    }
}

/// Adds some rows of blocks to `result`.
pub(super) fn pack(
    kind: Kind,
    rgba: &[u8],
    (width, height): (u32, u32),
    rows: Range<u32>,
    result: &mut Vec<u8>,
    loss: &mut Loss,
) {
    for row in rows {
        for column in 0..width.div_ceil(SIDE) {
            let block = cut(rgba, (width, height), (column, row));
            let error = match kind {
                Kind::Bc7 => write(result, bc::color(&block)),
                Kind::Bc5 => write(result, bc::directions(&block)),
                Kind::Astc => write(result, astc::color(&block)),
                Kind::Etc2 => write(result, etc2::color(&block)),
                Kind::Etc2Clear => write(result, etc2::clear_color(&block)),
                Kind::Eac => write(result, etc2::directions(&block)),
            };
            loss.sum += error as f64;
        }
        loss.numbers += width.div_ceil(SIDE) as u64 * 16 * kind.channels() as u64;
    }
}

fn write<const N: usize>(result: &mut Vec<u8>, (bytes, error): ([u8; N], f32)) -> f32 {
    result.extend_from_slice(&bytes);
    error
}

/// Past the edge, the last pixels are repeated.
fn cut(rgba: &[u8], (width, height): (u32, u32), (column, row): (u32, u32)) -> Block {
    std::array::from_fn(|index| {
        let x = (column * SIDE + index as u32 % SIDE).min(width - 1);
        let y = (row * SIDE + index as u32 / SIDE).min(height - 1);
        let at = (y as usize * width as usize + x as usize) * 4;
        [rgba[at], rgba[at + 1], rgba[at + 2], rgba[at + 3]]
    })
}

/// Fills 16 bytes from the lowest bit on.
#[derive(Default)]
struct Bits {
    all: u128,
    used: u32,
}

impl Bits {
    fn add(&mut self, value: u32, count: u32) {
        debug_assert!(count == 32 || value >> count == 0);
        self.all |= (value as u128) << self.used;
        self.used += count;
    }
}

#[cfg(test)]
mod tests;
