//! Ground as numbers in space: how deep inside of the ground, or how far
//! outside, every point of a grid lies.

use std::sync::Arc;

use real_engine::glam::{IVec3, UVec3, Vec3};
use serde::{Deserialize, Serialize};

/// How many samples a block has along each side.
pub const SIDE: i32 = 32;
const SAMPLES: usize = (SIDE * SIDE * SIDE) as usize;

/// One cell of depth is this many steps of a stored number. Further away than
/// [`REACH`] cells, only the side of the surface is known.
pub(crate) const STEPS: f32 = 48.0;
pub(crate) const REACH: f32 = 127.0 / STEPS;
pub(crate) const DEEP: i8 = 127;
pub(crate) const OPEN: i8 = -127;

/// What the ground is made of at a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Layer {
    /// Grass on flat places, sand on ledges and near the water, rock on walls.
    #[default]
    Auto,
    Grass,
    Sand,
    Rock,
    Earth,
    /// Like `Auto`, but nothing grows there. Digging leaves this behind.
    Bare,
}

impl Layer {
    pub const ALL: [Self; 6] = [
        Self::Auto,
        Self::Grass,
        Self::Sand,
        Self::Rock,
        Self::Earth,
        Self::Bare,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Grass => "grass",
            Self::Sand => "sand",
            Self::Rock => "rock",
            Self::Earth => "earth",
            Self::Bare => "bare",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let name = name.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|layer| layer.name() == name)
    }

    pub(crate) fn from_number(number: u8) -> Self {
        Self::ALL.get(number as usize).copied().unwrap_or_default()
    }
}

#[derive(Clone, PartialEq)]
pub(crate) struct Samples {
    pub depth: Box<[i8]>,
    pub layer: Box<[u8]>,
}

impl Samples {
    pub fn filled(depth: i8) -> Self {
        Self {
            depth: vec![depth; SAMPLES].into(),
            layer: vec![0; SAMPLES].into(),
        }
    }

    /// The same everywhere, so it does not have to be kept.
    fn plain(&self) -> Option<Block> {
        let first = self.depth[0];
        let plain = (first == DEEP || first == OPEN)
            && self.depth.iter().all(|depth| *depth == first)
            && self.layer.iter().all(|layer| *layer == 0);
        plain.then_some(if first == DEEP {
            Block::Solid
        } else {
            Block::Air
        })
    }
}

#[derive(Clone)]
pub(crate) enum Block {
    Air,
    Solid,
    Mixed(Arc<Samples>),
}

impl Block {
    fn plain_depth(&self) -> i8 {
        match self {
            Self::Solid => DEEP,
            _ => OPEN,
        }
    }

    /// Whether nothing was changed between the two, without a close look.
    fn is_shared(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Air, Self::Air) | (Self::Solid, Self::Solid) => true,
            (Self::Mixed(a), Self::Mixed(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl PartialEq for Block {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Mixed(a), Self::Mixed(b)) => Arc::ptr_eq(a, b) || a == b,
            _ => self.is_shared(other),
        }
    }
}

pub(crate) fn index_in_block(at: IVec3) -> usize {
    (at.x + at.z * SIDE + at.y * SIDE * SIDE) as usize
}

/// A box of samples, both corners included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub low: IVec3,
    pub high: IVec3,
}

impl Region {
    pub(crate) fn grown(self, by: i32) -> Self {
        Self {
            low: self.low - by,
            high: self.high + by,
        }
    }

    pub(crate) fn joined(self, other: Self) -> Self {
        Self {
            low: self.low.min(other.low),
            high: self.high.max(other.high),
        }
    }

    pub(crate) fn is_empty(self) -> bool {
        self.low.cmpgt(self.high).any()
    }

    pub(crate) fn iter(self) -> impl Iterator<Item = IVec3> {
        let (low, high) = (self.low, self.high);
        (low.y..=high.y).flat_map(move |y| {
            (low.z..=high.z).flat_map(move |z| (low.x..=high.x).map(move |x| IVec3::new(x, y, z)))
        })
    }
}

/// Ground that can have caves, arches and overhangs. A copy shares all blocks
/// with the first one until one of the two is changed, so copies are cheap.
///
/// It stands around the middle of its object: X and Z reach equally far to all
/// sides, and `below` says how far it goes down.
#[derive(Clone, PartialEq)]
pub struct Volume {
    /// Meters between two samples.
    cell: f32,
    /// How many blocks there are along each side.
    blocks: UVec3,
    /// How far below zero the lowest sample is, in meters.
    below: f32,
    pub(crate) content: Vec<Block>,
}

impl Default for Volume {
    /// A small flat piece of ground.
    fn default() -> Self {
        crate::shapes::make(&crate::Start {
            size: UVec3::new(2, 1, 2),
            ..Default::default()
        })
    }
}

impl std::fmt::Debug for Volume {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Volume({} blocks of {} m)", self.blocks, self.cell)
    }
}

/// Larger ones take too much memory for browsers.
pub const MOST_BLOCKS: UVec3 = UVec3::new(32, 8, 32);

impl Volume {
    /// Nothing but air.
    pub fn empty(blocks: UVec3, cell: f32, below: f32) -> Self {
        let blocks = blocks.clamp(UVec3::ONE, MOST_BLOCKS);
        Self {
            cell: if cell.is_finite() {
                cell.clamp(0.1, 4.0)
            } else {
                0.5
            },
            blocks,
            below: if below.is_finite() { below } else { 0.0 },
            content: vec![Block::Air; blocks.element_product() as usize],
        }
    }

    pub fn cell(&self) -> f32 {
        self.cell
    }

    pub fn blocks(&self) -> UVec3 {
        self.blocks
    }

    pub fn below(&self) -> f32 {
        self.below
    }

    /// How many samples there are along each side.
    pub(crate) fn samples(&self) -> IVec3 {
        self.blocks.as_ivec3() * SIDE
    }

    /// Where the first sample is.
    pub fn low(&self) -> Vec3 {
        let size = self.samples().as_vec3() * self.cell;
        Vec3::new(-size.x * 0.5, -self.below, -size.z * 0.5)
    }

    pub fn high(&self) -> Vec3 {
        self.low() + self.samples().as_vec3() * self.cell
    }

    pub(crate) fn place(&self, sample: IVec3) -> Vec3 {
        self.low() + sample.as_vec3() * self.cell
    }

    /// Where a place lies between the samples.
    pub(crate) fn in_samples(&self, place: Vec3) -> Vec3 {
        (place - self.low()) / self.cell
    }

    pub(crate) fn block_index(&self, block: IVec3) -> Option<usize> {
        let size = self.blocks.as_ivec3();
        let inside = block.cmpge(IVec3::ZERO).all() && block.cmplt(size).all();
        inside.then(|| (block.x + block.z * size.x + block.y * size.x * size.z) as usize)
    }

    pub(crate) fn block_at(&self, index: usize) -> IVec3 {
        let size = self.blocks.as_ivec3();
        let index = index as i32;
        IVec3::new(
            index % size.x,
            index / (size.x * size.z),
            index / size.x % size.z,
        )
    }

    /// Everything beside and above is air, everything below is ground.
    pub(crate) fn depth(&self, at: IVec3) -> i8 {
        let at = IVec3::new(at.x, at.y.max(0), at.z);
        let Some(index) = self.block_index(at >> 5) else {
            return OPEN;
        };
        match &self.content[index] {
            Block::Mixed(samples) => samples.depth[index_in_block(at & (SIDE - 1))],
            plain => plain.plain_depth(),
        }
    }

    pub(crate) fn layer(&self, at: IVec3) -> u8 {
        let at = IVec3::new(at.x, at.y.max(0), at.z);
        match self.block_index(at >> 5).map(|index| &self.content[index]) {
            Some(Block::Mixed(samples)) => samples.layer[index_in_block(at & (SIDE - 1))],
            _ => 0,
        }
    }

    /// How far inside of the ground a place is, in meters. Negative outside.
    /// Only exact close to the surface.
    pub fn depth_at(&self, place: Vec3) -> f32 {
        let at = self.in_samples(place);
        if !at.is_finite() {
            return -REACH * self.cell;
        }
        let first = at.floor();
        let part = at - first;
        let first = first.as_ivec3();
        let mut sum = 0.0;
        for corner in 0..8 {
            let step = IVec3::new(corner & 1, corner >> 1 & 1, corner >> 2);
            let weight = (Vec3::ONE - part) + step.as_vec3() * (2.0 * part - 1.0);
            sum += self.depth(first + step) as f32 * weight.element_product();
        }
        sum / STEPS * self.cell
    }

    pub fn is_solid(&self, place: Vec3) -> bool {
        self.depth_at(place) > 0.0
    }

    /// What was painted or left behind there.
    pub fn layer_at(&self, place: Vec3) -> Layer {
        let at = self.in_samples(place).round();
        Layer::from_number(if at.is_finite() {
            self.layer(at.as_ivec3())
        } else {
            0
        })
    }

    /// The first surface below a place, looking straight down. When the place
    /// is inside of the ground, that is the next floor below.
    pub fn floor_below(&self, place: Vec3) -> Option<f32> {
        let step = self.cell * 0.5;
        let lowest = self.low().y;
        let mut y = place.y.min(self.high().y);
        let mut above = self.depth_at(Vec3::new(place.x, y, place.z));
        while y > lowest {
            let next = y - step;
            let here = self.depth_at(Vec3::new(place.x, next, place.z));
            if above <= 0.0 && here > 0.0 {
                return Some(next + step * here / (here - above));
            }
            (y, above) = (next, here);
        }
        None
    }

    /// The first surface along a line. `way` has a length of one.
    pub fn ray(&self, from: Vec3, way: Vec3, far: f32) -> Option<f32> {
        // Only the part inside of the box matters.
        let (low, high) = (self.low(), self.high());
        let inverse = way.recip();
        let (a, b) = ((low - from) * inverse, (high - from) * inverse);
        let start = a.min(b).max_element().max(0.0);
        let end = a.max(b).min_element().min(far);
        let mut before: Option<(f32, f32)> = None;
        let mut along = start;
        while along <= end {
            let depth = self.depth_at(from + way * along);
            if depth > 0.0 {
                return Some(match before {
                    Some((place, open)) => {
                        // The surface is between the last two places.
                        let (mut near, mut deep) = (place, along);
                        for _ in 0..5 {
                            let middle = (near + deep) * 0.5;
                            match self.depth_at(from + way * middle) > 0.0 {
                                true => deep = middle,
                                false => near = middle,
                            }
                        }
                        let _ = open;
                        (near + deep) * 0.5
                    }
                    None => along,
                });
            }
            before = Some((along, depth));
            along += (-depth * 0.8).max(self.cell * 0.35);
        }
        None
    }

    /// Which way the surface faces there.
    pub fn normal_at(&self, place: Vec3) -> Vec3 {
        let step = self.cell;
        let along =
            |axis: Vec3| self.depth_at(place - axis * step) - self.depth_at(place + axis * step);
        Vec3::new(along(Vec3::X), along(Vec3::Y), along(Vec3::Z)).normalize_or(Vec3::Y)
    }

    /// The part of a region that can be changed. The outermost samples always
    /// stay air, and the lowest ones ground, so nobody digs out of the world.
    pub(crate) fn changeable(&self, region: Region) -> Region {
        Region {
            low: region.low.max(IVec3::ONE),
            high: region.high.min(self.samples() - 2),
        }
    }

    pub(crate) fn region_around(&self, low: Vec3, high: Vec3) -> Region {
        let most = 1.0e6;
        let limit = |place: Vec3| place.clamp(Vec3::splat(-most), Vec3::splat(most));
        self.changeable(Region {
            low: limit(self.in_samples(low).floor()).as_ivec3(),
            high: limit(self.in_samples(high).ceil()).as_ivec3(),
        })
    }

    /// Changes samples one by one. `change` gets the place of a sample, what is
    /// there and what it is made of. Gives the samples that did change.
    pub(crate) fn change(
        &mut self,
        region: Region,
        mut change: impl FnMut(IVec3, i8, u8) -> (i8, u8),
    ) -> Option<Region> {
        let region = self.changeable(region);
        if region.is_empty() {
            return None;
        }
        let mut changed: Option<Region> = None;
        let blocks = Region {
            low: region.low >> 5,
            high: region.high >> 5,
        };
        for block in blocks.iter() {
            let Some(index) = self.block_index(block) else {
                continue;
            };
            let first = block * SIDE;
            let inner = Region {
                low: region.low.max(first),
                high: region.high.min(first + SIDE - 1),
            };
            let mut touched: Option<Region> = None;
            for at in inner.iter() {
                let place = index_in_block(at - first);
                let (depth, layer) = match &self.content[index] {
                    Block::Mixed(samples) => (samples.depth[place], samples.layer[place]),
                    plain => (plain.plain_depth(), 0),
                };
                let (new_depth, new_layer) = change(at, depth, layer);
                if (new_depth, new_layer) == (depth, layer) {
                    continue;
                }
                let samples = self.samples_mut(index);
                samples.depth[place] = new_depth;
                samples.layer[place] = new_layer;
                let here = Region { low: at, high: at };
                touched = Some(touched.map_or(here, |all| all.joined(here)));
            }
            if let Some(touched) = touched {
                self.tidy(index);
                changed = Some(changed.map_or(touched, |all| all.joined(touched)));
            }
        }
        changed
    }

    pub(crate) fn samples_mut(&mut self, index: usize) -> &mut Samples {
        let block = &mut self.content[index];
        if !matches!(block, Block::Mixed(_)) {
            *block = Block::Mixed(Arc::new(Samples::filled(block.plain_depth())));
        }
        match block {
            Block::Mixed(samples) => Arc::make_mut(samples),
            _ => unreachable!("was just made"),
        }
    }

    /// Forgets the samples of a block that is all the same.
    pub(crate) fn tidy(&mut self, index: usize) {
        if let Block::Mixed(samples) = &self.content[index] {
            if let Some(plain) = samples.plain() {
                self.content[index] = plain;
            }
        }
    }

    /// Whether both have the same size, so that blocks can be compared.
    pub(crate) fn is_alike(&self, other: &Self) -> bool {
        (self.cell, self.blocks, self.below) == (other.cell, other.blocks, other.below)
    }

    /// The samples of each block that are not the same in both, for two that
    /// are alike.
    pub(crate) fn differences(&self, other: &Self) -> Vec<Region> {
        let pairs = self.content.iter().zip(&other.content).enumerate();
        let changed = pairs.filter(|(_, (a, b))| !a.is_shared(b));
        changed
            .filter_map(|(index, (a, b))| {
                let first = self.block_at(index) * SIDE;
                let all = Region {
                    low: first,
                    high: first + SIDE - 1,
                };
                let (Block::Mixed(a), Block::Mixed(b)) = (a, b) else {
                    return Some(all);
                };
                let mut found: Option<Region> = None;
                for (at, place) in all.iter().zip(0..) {
                    if (a.depth[place], a.layer[place]) != (b.depth[place], b.layer[place]) {
                        let here = Region { low: at, high: at };
                        found = Some(found.map_or(here, |all| all.joined(here)));
                    }
                }
                found
            })
            .collect()
    }

    /// Roughly how much memory it takes, in bytes.
    pub fn memory(&self) -> usize {
        let mixed = self.content.iter().filter(|b| matches!(b, Block::Mixed(_)));
        mixed.count() * SAMPLES * 2
    }
}
