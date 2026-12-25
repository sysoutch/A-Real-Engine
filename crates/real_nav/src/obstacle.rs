//! What is in the way without being a wall.

use bevy_ecs::prelude::*;
use real_engine::glam::Vec3;
use serde::{Deserialize, Serialize};

/// How something solid is in the way of agents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum NavBlocks {
    /// Ways lead around it when it stands still, like a door or a crate.
    #[default]
    Wall,
    /// Ways lead through it, and agents step aside when they come close. For
    /// what moves all the time.
    Avoid,
    /// Agents walk as if it was not there, for things that give way.
    Nothing,
}

/// Says how an object and all below it are in the way of agents. Without it,
/// everything solid is a wall when it stands still, and characters are avoided.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct NavObstacle {
    pub blocks: NavBlocks,
    /// A box around its middle. Without a size, its colliders count.
    pub size: Vec3,
}

/// Something that moves and that agents walk around: a box or a ball seen
/// from above.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Obstacle {
    pub object: Entity,
    pub middle: Vec3,
    /// From the middle to its sides, at right angles.
    pub sides: [Vec3; 2],
    /// Its corners are this round.
    pub radius: f32,
    /// How high it reaches above and below its middle.
    pub height: f32,
    pub velocity: Vec3,
    pub flat: bool,
}

/// Everything that moves and is not an agent.
#[derive(Resource, Debug, Default)]
pub struct Obstacles(pub Vec<Obstacle>);
