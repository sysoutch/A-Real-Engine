//! The ground of the 3D worlds: islands with beaches, hills and ponds. Each comes
//! from a formula and ends up as a file that one can go on shaping in the editor.
//! Places are X and Z of the world, and most of an island is at height zero.

use std::sync::OnceLock;

use real_engine::glam::UVec3;
use real_engine::prelude::*;
use real_terrain::Layer;

use super::games;
use super::options::Game;

/// Where the water around the islands lies.
pub const WATER_LEVEL: f32 = -1.1;
/// How far the ground goes down below the sea.
const BELOW: f32 = 5.0;
const SEA_BED: f32 = -4.4;
/// From here on inland, the ground is level.
const BEACH: f32 = 5.0;
/// How high the beach ends at its lower side, and where that is sand.
const BEACH_DROP: f32 = 1.6;
const SAND_UNTIL: f32 = 3.4;

pub struct Land {
    /// In the project.
    pub file: &'static str,
    /// The middle of the ground, as X and Z.
    pub middle: [f32; 2],
    /// Blocks of 32 cells to the right and away, and the meters of a cell.
    pub blocks: [u32; 2],
    pub cell: f32,
    /// How high the ground is at a place.
    pub height: fn(Vec2) -> f32,
    /// What lies there. The place, and how high the ground is.
    pub paint: fn(Vec2, f32) -> Layer,
}

impl Land {
    pub fn of(game: Game) -> &'static Self {
        match game {
            Game::Empty => &games::empty::LAND,
            Game::Platformer => &games::platformer::LAND,
            Game::Shooter => &games::shooter::LAND,
            Game::Kart => &games::kart::LAND,
            Game::Flying => &games::flying::LAND,
            Game::Blocks => &games::blocks::LAND,
            Game::Adventure => &games::adventure::LAND,
            Game::Puzzle => &games::puzzle::LAND,
            Game::Hybrid => &games::hybrid::LAND,
        }
    }

    pub fn at(&self, x: f32, z: f32) -> f32 {
        (self.height)(Vec2::new(x, z))
    }

    fn make(&self) -> Vec<u8> {
        let middle = Vec2::from_array(self.middle);
        let on_plan = |place: Vec3| Vec2::new(place.x, place.z) + middle;
        let depth = |place: Vec3| {
            let at = on_plan(place);
            // Divided by how steep it is, the height above is a distance.
            let near = |by: Vec2| (self.height)(at + by);
            let slope = Vec2::new(
                near(Vec2::X) - near(-Vec2::X),
                near(Vec2::Y) - near(-Vec2::Y),
            );
            (near(Vec2::ZERO) - place.y) / (1.0 + slope.length_squared() * 0.25).sqrt()
        };
        let paint = |place: Vec3| {
            let at = on_plan(place);
            (self.paint)(at, (self.height)(at))
        };
        let size = UVec3::new(self.blocks[0], 1, self.blocks[1]);
        real_terrain::shaped(size, self.cell, BELOW, depth, Some(&paint)).to_bytes()
    }

    /// The grounds that some files of a project use, by their names in it.
    pub fn used(files: &[(String, String)]) -> Vec<(&'static str, &'static [u8])> {
        /// Made once, however many projects there are.
        static MADE: [OnceLock<Vec<u8>>; Game::ALL.len()] =
            [const { OnceLock::new() }; Game::ALL.len()];
        let used = |file: &str| files.iter().any(|(_, text)| text.contains(file));
        let lands = Game::ALL.into_iter().map(Self::of).zip(&MADE);
        lands
            .filter(|(land, _)| used(land.file))
            .map(|(land, made)| (land.file, made.get_or_init(|| land.make()).as_slice()))
            .collect()
    }
}

/// How far a place is inside of a rectangle with round corners, negative outside, with
/// an uneven edge. `half` is half of its size.
pub fn inside(at: Vec2, middle: [f32; 2], half: [f32; 2], round: f32) -> f32 {
    let from = at - Vec2::from_array(middle);
    let corner = from.abs() - Vec2::from_array(half) + round;
    let outside = corner.max(Vec2::ZERO).length() + corner.max_element().min(0.0) - round;
    let waves = (at.x * 0.31 + 1.3).sin() * (at.y * 0.27 + 0.4).cos() * 1.5
        + (at.x * 0.71 + at.y * 0.63).sin() * 0.7;
    waves - outside
}

/// How high ground is that lies this far inside of the coast: a beach, and the bottom
/// of the sea.
pub fn shore(inside: f32) -> f32 {
    if inside > 0.0 {
        let rest = (1.0 - inside / BEACH).max(0.0);
        return -BEACH_DROP * rest * rest;
    }
    let slope = 2.0 * BEACH_DROP / BEACH;
    let deep = SEA_BED + BEACH_DROP;
    // Gets level at the bottom.
    deep * (1.0 - (inside * slope / -deep).exp()) - BEACH_DROP
}

/// A round hill, or a pond if `high` is negative. Added to other heights.
pub fn hill(at: Vec2, middle: [f32; 2], radius: f32, high: f32) -> f32 {
    let far = (at.distance(Vec2::from_array(middle)) / radius).min(1.0);
    let part = 1.0 - far * far;
    high * part * part
}

/// 1 inside of a circle, and 0 where it is `soft` meters wider.
pub fn spot(at: Vec2, middle: [f32; 2], radius: f32, soft: f32) -> f32 {
    let far = (at.distance(Vec2::from_array(middle)) - radius) / soft;
    let part = (1.0 - far).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// Uneven ground between -1 and 1.
pub fn rough(at: Vec2) -> f32 {
    (at.x * 0.43 + 0.7).sin() * (at.y * 0.37 + 1.9).sin() * 0.6
        + (at.x * 0.97 - at.y * 0.83).sin() * 0.4
}

/// Sand at the beach and in ponds. The rest is grass, and rock where it is steep.
pub fn usual(at: Vec2, high: f32) -> Layer {
    let sand = shore(SAND_UNTIL) - 0.12 + rough(at * 2.0) * 0.08;
    if high < sand {
        Layer::Sand
    } else {
        Layer::Auto
    }
}
