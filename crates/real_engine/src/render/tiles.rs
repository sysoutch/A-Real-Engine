//! Blocks of tiles, each drawn at once. The graphics card finds out itself
//! which tile is where, so there are no edges that lines could show between.

use bevy_ecs::prelude::*;
use glam::{IVec2, Mat4, Vec2, Vec3, Vec4};

use super::Image;
use crate::assets::Handle;
use crate::transform::Transform;

/// A square piece of a level that is painted with tiles. The crate `real_tiles`
/// makes these from whole maps.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(Transform)]
pub struct TileBlock {
    /// All pictures in cells of the same size.
    pub pictures: Handle<Image>,
    /// How many columns and rows of cells that image has.
    pub grid: (u32, u32),
    /// Which cell is where: [`Self::SIDE`] by [`Self::SIDE`] pixels made by
    /// [`Self::code`], the lowest row first.
    pub cells: Handle<Image>,
    /// The part to draw, in tiles: the first one, and the one after the last.
    /// It lies between two multiples of [`Self::SIDE`].
    pub low: IVec2,
    pub high: IVec2,
    /// How large a tile is in the world.
    pub size: Vec2,
    pub color: Vec4,
    /// Of blocks at the same depth, those with a higher one are in front.
    pub layer: u32,
}

impl TileBlock {
    pub const SIDE: i32 = 64;

    /// One pixel of [`Self::cells`]. `turn` is 1 for mirrored, 2 for upside
    /// down and 4 for turned to the right, `frames` is 1 to 16, and `speed` is
    /// in pictures per second. Zeros are nothing.
    pub fn code(cell: u16, turn: u8, glows: bool, frames: u32, speed: f32) -> [u8; 4] {
        let [low, high] = cell.to_le_bytes();
        let frames = frames.clamp(1, 16) as u8 - 1;
        let more = turn & 7 | (glows as u8) << 3 | frames << 4;
        [
            low,
            high,
            more,
            (speed * 8.0).round().clamp(0.0, 255.0) as u8,
        ]
    }

    /// Turns tiles into places of the world. It is the same for all blocks of a
    /// layer, so that their corners meet exactly.
    pub(super) fn matrix(&self, place: Mat4) -> Mat4 {
        place * Mat4::from_scale(self.size.extend(1.0))
    }

    /// The middle of what it covers, and how far that reaches.
    pub(super) fn ball(&self, matrix: Mat4) -> (Vec3, f32) {
        let half = (self.high - self.low).as_vec2() * 0.5;
        let middle = self.low.as_vec2() + half;
        let reach = |half: Vec2| matrix.transform_vector3(half.extend(0.0)).length();
        (
            matrix.transform_point3(middle.extend(0.0)),
            reach(half).max(reach(half * Vec2::new(1.0, -1.0))),
        )
    }

    pub(super) fn region(&self) -> Vec4 {
        let (low, high) = (self.low.as_vec2(), self.high.as_vec2());
        Vec4::new(low.x, low.y, high.x, high.y)
    }
}
