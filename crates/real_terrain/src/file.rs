//! Ground in files and saved games.
//!
//! A file is `REALGRND`, version `u32` (1), the number of blocks along X, Y and
//! Z as `u32`, the size of a cell and the depth below zero as `f32`, all
//! little-endian. What follows is packed with zlib: for every block one byte (0
//! air, 1 ground, 2 mixed), then the depths of all mixed blocks, each stored as
//! the difference to the sample before it, then what they are made of.

use std::io::{Read, Write};
use std::sync::Arc;

use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use real_engine::glam::UVec3;

use crate::volume::{Block, Samples, Volume, MOST_BLOCKS, SIDE};

const START: &[u8; 8] = b"REALGRND";
const VERSION: u32 = 1;
const SAMPLES: usize = (SIDE * SIDE * SIDE) as usize;
/// What saved changes start with.
const CHANGES: &str = "g1:";

fn pack(bytes: &[u8]) -> Vec<u8> {
    let mut packer = ZlibEncoder::new(Vec::new(), Compression::best());
    packer
        .write_all(bytes)
        .and_then(|()| packer.finish())
        .expect("writing to memory works")
}

/// `most` keeps a damaged file from filling the memory.
fn unpack(bytes: &[u8], most: usize) -> Result<Vec<u8>, String> {
    let mut content = Vec::new();
    ZlibDecoder::new(bytes)
        .take(most as u64 + 1)
        .read_to_end(&mut content)
        .map_err(|error| error.to_string())?;
    match content.len() > most {
        true => Err("there is too much in it".into()),
        false => Ok(content),
    }
}

/// Neighbors are alike, so their differences are mostly the same few numbers.
fn write_depths(content: &mut Vec<u8>, samples: &Samples) {
    let mut before = 0u8;
    for &depth in samples.depth.iter() {
        content.push((depth as u8).wrapping_sub(before));
        before = depth as u8;
    }
}

fn read_samples(depths: &[u8], layers: &[u8]) -> Samples {
    let mut before = 0u8;
    let depth = depths.iter().map(|step| {
        before = before.wrapping_add(*step);
        // The lowest number is never written.
        (before as i8).max(-127)
    });
    Samples {
        depth: depth.collect(),
        layer: layers.into(),
    }
}

fn number(bytes: &[u8], at: usize) -> Result<[u8; 4], String> {
    let part = bytes.get(at..at + 4).ok_or("the file is cut off")?;
    Ok(part.try_into().expect("has four bytes"))
}

impl Volume {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut file = START.to_vec();
        file.extend(VERSION.to_le_bytes());
        for blocks in self.blocks().to_array() {
            file.extend(blocks.to_le_bytes());
        }
        file.extend(self.cell().to_le_bytes());
        file.extend(self.below().to_le_bytes());
        let kinds = self.content.iter().map(|block| match block {
            Block::Air => 0,
            Block::Solid => 1,
            Block::Mixed(_) => 2,
        });
        let mut content: Vec<u8> = kinds.collect();
        let mixed = || {
            self.content.iter().filter_map(|block| match block {
                Block::Mixed(samples) => Some(samples),
                _ => None,
            })
        };
        mixed().for_each(|samples| write_depths(&mut content, samples));
        mixed().for_each(|samples| content.extend(samples.layer.iter()));
        file.extend(pack(&content));
        file
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        if !bytes.starts_with(START) {
            return Err("this is not a file with ground".into());
        }
        let version = u32::from_le_bytes(number(bytes, 8)?);
        if version != VERSION {
            return Err(format!("it was made by a newer engine (version {version})"));
        }
        let size = [12, 16, 20].map(|at| number(bytes, at).map(u32::from_le_bytes));
        let [x, y, z] = size;
        let blocks = UVec3::new(x?, y?, z?);
        if blocks.cmpeq(UVec3::ZERO).any() || blocks.cmpgt(MOST_BLOCKS).any() {
            return Err(format!("it has a size that does not work: {blocks}"));
        }
        let cell = f32::from_le_bytes(number(bytes, 24)?);
        let below = f32::from_le_bytes(number(bytes, 28)?);
        let mut volume = Self::empty(blocks, cell, below);
        let count = volume.content.len();
        let content = unpack(&bytes[32..], count * (1 + 2 * SAMPLES))?;
        let kinds = content.get(..count).ok_or("the file is cut off")?;
        let mixed = kinds.iter().filter(|kind| **kind == 2).count();
        if content.len() != count + mixed * 2 * SAMPLES {
            return Err("the file is cut off".into());
        }
        let (depths, layers) = content[count..].split_at(mixed * SAMPLES);
        let mut parts = depths.chunks(SAMPLES).zip(layers.chunks(SAMPLES));
        for (block, kind) in volume.content.iter_mut().zip(kinds) {
            *block = match kind {
                0 => Block::Air,
                1 => Block::Solid,
                _ => {
                    let (depths, layers) = parts.next().ok_or("the file is cut off")?;
                    Block::Mixed(Arc::new(read_samples(depths, layers)))
                }
            };
        }
        Ok(volume)
    }

    /// [`Self::to_bytes`] as text.
    pub fn to_text(&self) -> String {
        base64::encode(self.to_bytes())
    }

    pub fn from_text(text: &str) -> Result<Self, String> {
        Self::from_bytes(&base64::decode(text).map_err(|error| error.to_string())?)
    }

    /// What is different from `before`, as text for a saved game. Empty when
    /// nothing is.
    pub fn changes_since(&self, before: &Self) -> String {
        if !self.is_alike(before) {
            log::warn!("this ground has another size than before, so changes were not saved");
            return String::new();
        }
        let mut content = Vec::new();
        for (index, (now, then)) in self.content.iter().zip(&before.content).enumerate() {
            if now == then {
                continue;
            }
            content.extend((index as u32).to_le_bytes());
            match now {
                Block::Air => content.push(0),
                Block::Solid => content.push(1),
                Block::Mixed(samples) => {
                    content.push(2);
                    write_depths(&mut content, samples);
                    content.extend(samples.layer.iter());
                }
            }
        }
        match content.is_empty() {
            true => String::new(),
            false => format!("{CHANGES}{}", base64::encode(pack(&content))),
        }
    }

    /// `self` with changes from [`Self::changes_since`].
    pub fn with_changes(&self, changes: &str) -> Result<Self, String> {
        let mut volume = self.clone();
        if changes.is_empty() {
            return Ok(volume);
        }
        let packed = changes
            .strip_prefix(CHANGES)
            .ok_or("these are not changes of the ground")?;
        let packed = base64::decode(packed).map_err(|error| error.to_string())?;
        let count = volume.content.len();
        let content = unpack(&packed, count * (5 + 2 * SAMPLES))?;
        let mut at = 0;
        while at < content.len() {
            let index = u32::from_le_bytes(number(&content, at)?) as usize;
            let kind = *content.get(at + 4).ok_or("the changes are cut off")?;
            at += 5;
            let block = volume
                .content
                .get_mut(index)
                .ok_or("the changes belong to another ground")?;
            *block = match kind {
                0 => Block::Air,
                1 => Block::Solid,
                _ => {
                    let part = content
                        .get(at..at + 2 * SAMPLES)
                        .ok_or("the changes are cut off")?;
                    at += 2 * SAMPLES;
                    let (depths, layers) = part.split_at(SAMPLES);
                    Block::Mixed(Arc::new(read_samples(depths, layers)))
                }
            };
        }
        Ok(volume)
    }
}
