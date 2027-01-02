//! Light that bounces off walls and floors, and the shade under tables: found out
//! once for everything that stands still, and kept in a grid of places in the air.
//! Every surface near them reads it, also those of things that move.

mod bake;
mod rays;

use bevy_ecs::prelude::*;
use glam::{UVec3, Vec3, Vec4};

pub use bake::{Bake, BounceScene, Progress};

use crate::assets::Handle;
use crate::transform::Transform;

/// Where bounced light is known: a box around the object. The camera uses the
/// smallest one that it is in, or else the nearest. It is not turned.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(Transform)]
pub struct BouncedLight {
    pub size: Vec3,
    /// How far apart the places of the grid are, in meters. Less shows smaller
    /// shade, and takes longer to find out and more memory.
    pub spacing: f32,
    /// 1 is what was found out.
    pub strength: f32,
    /// Without one, nothing was found out yet, and light comes from the sky alone.
    pub grid: Option<Handle<LightGrid>>,
}

impl Default for BouncedLight {
    fn default() -> Self {
        Self {
            size: Vec3::new(10.0, 4.0, 10.0),
            spacing: 0.25,
            strength: 1.0,
            grid: None,
        }
    }
}

impl BouncedLight {
    /// How many places the grid has along each side.
    pub fn count(&self) -> UVec3 {
        let steps = (self.size.max(Vec3::splat(0.01)) / self.spacing.max(0.02)).ceil();
        let count = steps.max(Vec3::ONE).as_uvec3() + UVec3::ONE;
        count.min(UVec3::new(MOST, MOST_UP, MOST))
    }
}

/// The largest grids that every graphics card takes, with the six directions above
/// each other.
const MOST: u32 = 128;
const MOST_UP: u32 = 256 / DIRECTIONS as u32;
/// Light is kept for what faces along each axis, to both sides.
pub(super) const DIRECTIONS: usize = 6;
pub(super) const AXES: [Vec3; DIRECTIONS] = [
    Vec3::X,
    Vec3::NEG_X,
    Vec3::Y,
    Vec3::NEG_Y,
    Vec3::Z,
    Vec3::NEG_Z,
];

/// What reaches one place: for what faces along each of [`AXES`], the light, and how
/// much of what it sees is sky.
pub(super) type Place = [Vec4; DIRECTIONS];

/// Bounced light that was found out. See [`BouncedLight`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LightGrid {
    pub(super) low: Vec3,
    pub(super) size: Vec3,
    pub(super) count: UVec3,
    /// Along x first, then y, then z.
    pub(super) places: Vec<Place>,
}

const FILE_START: &[u8; 8] = b"REALLIT1";

impl LightGrid {
    pub(super) fn step(&self) -> Vec3 {
        self.size / (self.count - UVec3::ONE).max(UVec3::ONE).as_vec3()
    }

    fn at(&self, cell: UVec3) -> usize {
        ((cell.z * self.count.y + cell.y) * self.count.x + cell.x) as usize
    }

    pub(super) fn place(&self, index: usize) -> Vec3 {
        let index = index as u32;
        let across = UVec3::new(
            index % self.count.x,
            index / self.count.x % self.count.y,
            index / self.count.x / self.count.y,
        );
        self.low + across.as_vec3() * self.step()
    }

    /// The light on what is there and faces this way, and how much sky it sees. As in
    /// `shaders/lighting.wgsl`.
    pub fn look(&self, place: Vec3, normal: Vec3) -> Vec4 {
        if self.places.is_empty() {
            return Vec4::ZERO;
        }
        let last = (self.count - UVec3::ONE).as_vec3();
        // A little into the open, away from what lies inside of the wall.
        let place = place + normal * self.outwards();
        let at = ((place - self.low) / self.step()).clamp(Vec3::ZERO, last);
        let low = at.floor().min((last - 1.0).max(Vec3::ZERO));
        let share = at - low;
        let square = normal * normal;
        let sides = [
            (normal.x < 0.0) as usize,
            2 + (normal.y < 0.0) as usize,
            4 + (normal.z < 0.0) as usize,
        ];
        let mut all = Vec4::ZERO;
        for corner in 0..8u32 {
            let step = UVec3::new(corner & 1, corner >> 1 & 1, corner >> 2);
            let part = Vec3::select(step.cmpeq(UVec3::ONE), share, 1.0 - share);
            let weight = part.x * part.y * part.z;
            if weight > 0.0 {
                let seen = &self.places[self.at(low.as_uvec3() + step)];
                let light = seen[sides[0]] * square.x
                    + seen[sides[1]] * square.y
                    + seen[sides[2]] * square.z;
                all += light * weight;
            }
        }
        all
    }

    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    pub fn size(&self) -> Vec3 {
        self.size
    }

    /// How far into the open a surface looks for its light, in meters.
    pub(super) fn outwards(&self) -> f32 {
        self.step().max_element() * OUTWARDS
    }

    /// Makes an image of it on the graphics card.
    pub(super) fn send(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
        let dark = [0u16; DIRECTIONS * 4];
        let (count, pixels) = match self.is_empty() {
            true => (UVec3::ONE, dark.to_vec()),
            false => (self.count, self.pixels()),
        };
        let size = wgpu::Extent3d {
            width: count.x,
            height: count.y * DIRECTIONS as u32,
            depth_or_array_layers: count.z,
        };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bounced light"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let rows = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(size.width * 8),
            rows_per_image: Some(size.height),
        };
        queue.write_texture(
            texture.as_image_copy(),
            bytemuck::cast_slice(&pixels),
            rows,
            size,
        );
        texture.create_view(&Default::default())
    }

    /// For a file of the project.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = FILE_START.to_vec();
        for number in self.low.to_array().into_iter().chain(self.size.to_array()) {
            bytes.extend(number.to_le_bytes());
        }
        for number in self.count.to_array() {
            bytes.extend(number.to_le_bytes());
        }
        bytes.extend(self.pixels().iter().flat_map(|half| half.to_le_bytes()));
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        const HEAD: usize = 8 + 9 * 4;
        if bytes.len() < HEAD || &bytes[..8] != FILE_START {
            return Err("this is no file with bounced light".into());
        }
        let four = |at: usize| <[u8; 4]>::try_from(&bytes[8 + at * 4..12 + at * 4]).unwrap();
        let vector =
            |at: usize| Vec3::from_array([0usize, 1, 2].map(|k| f32::from_le_bytes(four(at + k))));
        let (low, size) = (vector(0), vector(3));
        let count = UVec3::from_array([6, 7, 8].map(|k| u32::from_le_bytes(four(k))));
        if count.min_element() < 1 || count.x.max(count.z) > MOST || count.y > MOST_UP {
            return Err("this bounced light is larger than any that the engine makes".into());
        }
        let places = count.element_product() as usize;
        if !low.is_finite() || !size.is_finite() || bytes.len() != HEAD + places * DIRECTIONS * 8 {
            return Err("this file with bounced light is broken".into());
        }
        let halves: Vec<f32> = bytes[HEAD..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|two| from_half(u16::from_le_bytes([two[0], two[1]])))
            .collect();
        let mut grid = Self {
            low,
            size,
            count,
            places: vec![Place::default(); places],
        };
        for (at, light) in halves.as_chunks::<4>().0.iter().enumerate() {
            let (place, side) = grid.pixel(at);
            grid.places[place][side] = Vec4::from_slice(light);
        }
        Ok(grid)
    }

    /// Which place and direction a pixel of the image for the graphics card shows.
    fn pixel(&self, at: usize) -> (usize, usize) {
        let [x, y, _] = self.count.to_array().map(|count| count as usize);
        let (row, slice) = (at / x % (y * DIRECTIONS), at / x / (y * DIRECTIONS));
        ((slice * y + row % y) * x + at % x, row / y)
    }

    /// The image for the graphics card: the directions above each other, as numbers
    /// of 16 bits.
    pub(super) fn pixels(&self) -> Vec<u16> {
        (0..self.places.len() * DIRECTIONS)
            .flat_map(|at| {
                let (place, side) = self.pixel(at);
                self.places[place][side].to_array().map(to_half)
            })
            .collect()
    }
}

/// How far into the open a surface looks for its light, in steps of the grid. Also in
/// `shaders/lighting.wgsl`.
const OUTWARDS: f32 = 0.6;

/// A number of 16 bits, for light, which is never below zero.
fn to_half(value: f32) -> u16 {
    const LARGEST: f32 = 65504.0;
    let value = if value > 0.0 { value.min(LARGEST) } else { 0.0 };
    // Below this, the exponent stays the same.
    if value < 6.1035156e-5 {
        return (value * 16777216.0).round() as u16;
    }
    let bits = value.to_bits() + (1 << 12);
    (((bits >> 23) - 112) << 10 | (bits >> 13 & 0x3ff)) as u16
}

fn from_half(half: u16) -> f32 {
    let (exponent, rest) = (half as u32 >> 10 & 31, half as u32 & 0x3ff);
    match exponent {
        0 => rest as f32 / 16777216.0,
        // No light is endless.
        31 => 0.0,
        _ => f32::from_bits((exponent + 112) << 23 | rest << 13),
    }
}

#[cfg(test)]
mod tests;
