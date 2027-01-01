//! What a scene does not use is left out of the programs of pages. A browser with
//! WebGL translates every program anew, and most of that time went into clouds,
//! water, mirror images and bounced light, also where there are none.
//!
//! The same goes for the ground: its program knows every road, edge and path, and
//! each material shows one of them.

use serde::{Deserialize, Serialize};

use super::scene::Material;
use super::Surface;

/// What the material of a [`Surface::Ground`] shows. Its program leaves out all else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub(super) struct GroundParts {
    pub image: bool,
    /// The numbers of [`PathShape`](super::PathShape), [`PathEdge`](super::PathEdge)
    /// and [`Road`](super::Road), or 0 for none.
    pub path: u8,
    pub edge: u8,
    pub road: u8,
    /// Has puddles.
    pub wet: bool,
}

/// Less than this is no puddle. Also in `shaders/surfaces/ground.wgsl`.
const SOME_WATER: f32 = 0.0001;
const ICE_EDGE: u8 = 6;
const ICE_ROAD: u8 = 7;

impl GroundParts {
    /// None if it has numbers between those that are known.
    pub fn of(material: &Material) -> Option<Self> {
        let whole = |number: f32, most: u8| {
            let known = number.fract() == 0.0 && (0.0..=f32::from(most)).contains(&number);
            known.then_some(number as u8)
        };
        if material.surface != Surface::Ground {
            return None;
        }
        Some(Self {
            image: material.texture.is_some(),
            path: whole(material.emissive.x, 3)?,
            edge: whole(material.extra.y, ICE_EDGE)?,
            road: whole(material.extra.w, ICE_ROAD)?,
            wet: material.extra.x >= SOME_WATER,
        })
    }

    /// Never smooth enough to mirror anything.
    fn is_matt(self) -> bool {
        !self.wet && self.edge != ICE_EDGE && self.road != ICE_ROAD
    }

    /// Its share of `PARTS`.
    fn bits(self) -> u32 {
        let numbers = (self.path as u32) << 7 | (self.edge as u32) << 9 | (self.road as u32) << 12;
        1 << 5 | (self.image as u32) << 6 | numbers | (self.is_matt() as u32) << 15
    }
}

/// Parts of the light that a program can do without.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Features {
    pub clouds: bool,
    /// The pattern of light under it, and what a camera sees in it.
    pub water: bool,
    pub bounce: bool,
    /// Mirror images of other things.
    pub mirrors: bool,
}

impl Features {
    pub const ALL: Self = Self {
        clouds: true,
        water: true,
        bounce: true,
        mirrors: true,
    };
    pub const NONE: Self = Self {
        clouds: false,
        water: false,
        bounce: false,
        mirrors: false,
    };

    pub fn and(self, other: Self) -> Self {
        Self {
            clouds: self.clouds || other.clouds,
            water: self.water || other.water,
            bounce: self.bounce || other.bounce,
            mirrors: self.mirrors || other.mirrors,
        }
    }

    /// The constant `PARTS` in `shaders/frame.wgsl`. It has to be a single one: wgpu
    /// takes several in any order when it looks for a program that it has, and then
    /// a browser translates the same one again and again.
    ///
    /// `picture` is whether it can mirror the surroundings that a page for three.js brings.
    /// Besides the time it takes, FXC, the older compiler of Direct3D, drew ground a little
    /// differently from program to program with it.
    pub fn constant(
        self,
        relief: bool,
        ground: Option<GroundParts>,
        picture: bool,
    ) -> (&'static str, f64) {
        let parts = [self.clouds, self.water, self.bounce, self.mirrors, relief];
        let bits = parts.iter().enumerate();
        let sum: u32 = bits.map(|(bit, there)| (*there as u32) << bit).sum();
        let ground = ground.map_or(0, GroundParts::bits);
        ("PARTS", (sum | ground | (picture as u32) << 16) as f64)
    }
}
