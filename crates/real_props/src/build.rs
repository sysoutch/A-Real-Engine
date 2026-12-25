//! What a thing is made of: pieces that stay together, some of which move.

use real_engine::prelude::*;

use crate::shape::SKINS;
use crate::{metal, stone, wood, Prop, PropKind};

/// How a piece moves when its thing opens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Motion {
    Still,
    /// Around where it is, so far when it is all open.
    Turn {
        axis: Vec3,
        most: f32,
    },
    /// This way when it is all open.
    Slide(Vec3),
}

impl Motion {
    /// How a piece lies that is `place` when closed.
    pub fn at(&self, place: Vec3, open: f32) -> Transform {
        match *self {
            Self::Still => Transform::from_translation(place),
            Self::Turn { axis, most } => Transform::from_translation(place)
                .with_rotation(Quat::from_axis_angle(axis, most * open)),
            Self::Slide(way) => Transform::from_translation(place + way * open),
        }
    }
}

/// A shape that stops what runs into it, as seen from its piece.
#[derive(Debug, Clone, PartialEq)]
pub enum Solid {
    /// Its size, and where its middle is.
    Box(Vec3, Vec3),
    /// The smallest shape without dents around these points.
    Hull(Vec<Vec3>),
}

pub struct Piece {
    pub name: &'static str,
    pub motion: Motion,
    /// Where it is when closed, and what it turns around.
    pub place: Vec3,
    pub meshes: [Mesh; SKINS],
    pub plain: [Mesh; SKINS],
    pub solid: Vec<Solid>,
}

impl Piece {
    pub fn still(name: &'static str, meshes: [Mesh; SKINS], plain: [Mesh; SKINS]) -> Self {
        Self {
            name,
            motion: Motion::Still,
            place: Vec3::ZERO,
            meshes,
            plain,
            solid: Vec::new(),
        }
    }

    pub fn solid(mut self, solid: Vec<Solid>) -> Self {
        self.solid = solid;
        self
    }
}

/// Everything of a thing, closed.
pub fn pieces(prop: &Prop) -> Vec<Piece> {
    match prop.kind {
        PropKind::Crate => wood::crate_box(prop),
        PropKind::Chest => wood::chest(prop),
        PropKind::Barrel => wood::barrel(prop),
        PropKind::Drum => metal::drum(prop),
        PropKind::Domino => metal::domino(prop),
        PropKind::Coin => metal::coin(prop),
        PropKind::Torch => metal::torch(prop),
        PropKind::Spikes => metal::spikes(prop),
        PropKind::Raft => wood::raft(prop),
        PropKind::Jetty => wood::jetty(prop),
        PropKind::Trunk => wood::trunk(prop),
        PropKind::Brazier => stone::brazier(prop),
        PropKind::Ruin => stone::ruin(prop),
        PropKind::Door => stone::door(prop),
        PropKind::Window => stone::window(prop),
        PropKind::Rock => stone::rock(prop),
        PropKind::Block => stone::block(prop),
        PropKind::IceBlock => stone::ice_block(prop),
    }
}
