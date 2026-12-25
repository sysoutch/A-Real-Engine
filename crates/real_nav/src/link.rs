use bevy_ecs::prelude::*;
use real_engine::glam::Vec3;
use real_engine::transform::Transform;
use serde::{Deserialize, Serialize};

/// How a figure gets over a [`NavLink`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LinkKind {
    /// In an arc through the air.
    #[default]
    Jump,
    /// Straight up or down, and then across: a ladder.
    Climb,
    /// Straight ahead: a plank, or a gap that nobody notices.
    Walk,
}

/// Leads figures with a [`NavAgent`] from one place to another where there is
/// no ground between: over a gap, down from a ledge, up a ladder. It starts at
/// the object, on the ground.
///
/// [`NavAgent`]: crate::NavAgent
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct NavLink {
    pub kind: LinkKind,
    /// Where it leads, seen from the object.
    pub to: Vec3,
    /// Whether figures also come back this way.
    pub both_ways: bool,
    /// How high a jump goes above its higher end.
    pub height: f32,
    /// How many meters longer it counts than it is. A large number makes
    /// figures take it only if everything else is a long way round.
    pub cost: f32,
}

impl Default for NavLink {
    fn default() -> Self {
        Self {
            kind: LinkKind::Jump,
            to: Vec3::new(0.0, 0.0, -3.0),
            both_ways: true,
            height: 0.8,
            cost: 1.0,
        }
    }
}

impl NavLink {
    /// The way of a figure from the beginning at `from` to the end at `to`, for
    /// showing it. In a flat world jumps are straight.
    pub fn course(&self, from: Vec3, to: Vec3, flat: bool) -> Vec<Vec3> {
        let kind = if flat { LinkKind::Walk } else { self.kind };
        let points = if kind == LinkKind::Walk { 1 } else { 40 };
        let part = |point: i32| point as f32 / points as f32;
        (0..=points)
            .map(|point| kind.at(from, to, self.height, part(point)))
            .collect()
    }
}

impl LinkKind {
    /// Where a figure is after a `part` of the way, from 0 to 1.
    pub(crate) fn at(self, from: Vec3, to: Vec3, height: f32, part: f32) -> Vec3 {
        let part = part.clamp(0.0, 1.0);
        let straight = from.lerp(to, part);
        match self {
            Self::Walk => straight,
            Self::Jump => {
                // A parabola through both ends, whose top is that much above
                // the higher one.
                let rise = to.y - from.y;
                let top = rise.max(0.0) + height.max(0.0);
                let up = 2.0 * (top + (top * (top - rise)).max(0.0).sqrt());
                let y = from.y + up * part - (up - rise) * part * part;
                Vec3::new(straight.x, y, straight.z)
            }
            Self::Climb => {
                let (up, across) = self.legs(from, to);
                let done = part * (up + across);
                let rises = to.y >= from.y;
                // Up first and then onto the top, or over the edge and then
                // down.
                let (climbed, crossed) = match rises {
                    true => (done.min(up), (done - up).max(0.0)),
                    false => ((done - across).max(0.0), done.min(across)),
                };
                let share = |done: f32, whole: f32| if whole > 1e-4 { done / whole } else { 1.0 };
                let side = from.lerp(to, share(crossed, across));
                let y = from.y + (to.y - from.y) * share(climbed, up);
                Vec3::new(side.x, y, side.z)
            }
        }
    }

    fn legs(self, from: Vec3, to: Vec3) -> (f32, f32) {
        let up = (to.y - from.y).abs();
        let across = Vec3::new(to.x - from.x, 0.0, to.z - from.z).length();
        (up, across)
    }

    /// How many seconds it takes at a speed.
    pub(crate) fn seconds(self, from: Vec3, to: Vec3, height: f32, speed: f32) -> f32 {
        let speed = speed.max(0.1);
        match self {
            Self::Walk => from.distance(to) / speed,
            // As long as falling takes.
            Self::Jump => {
                let rise = to.y - from.y;
                let top = rise.max(0.0) + height.max(0.05);
                let fall = |height: f32| (2.0 * height.max(0.0) / 9.81).sqrt();
                fall(top) + fall(top - rise)
            }
            Self::Climb => {
                let (up, across) = self.legs(from, to);
                (up * 1.6 + across) / speed
            }
        }
    }
}
