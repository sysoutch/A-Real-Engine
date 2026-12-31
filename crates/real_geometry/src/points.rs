//! Places where copies can stand.

use std::ops::{Deref, DerefMut};

use real_engine::prelude::*;

use crate::stored::Stored;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub at: Vec3,
    pub turn: Quat,
    pub size: Vec3,
}

impl Point {
    pub fn new(at: Vec3) -> Self {
        Self {
            at,
            turn: Quat::IDENTITY,
            size: Vec3::ONE,
        }
    }

    pub fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.size, self.turn, self.at)
    }

    pub(crate) fn is_finite(&self) -> bool {
        self.at.is_finite() && self.turn.is_finite() && self.size.is_finite()
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Points {
    list: Vec<Point>,
    /// One value for each point under each name.
    pub(crate) stored: Stored,
}

impl Points {
    pub fn new(list: Vec<Point>) -> Self {
        Self {
            list,
            stored: Stored::default(),
        }
    }

    /// Only some of them, with what they stored.
    pub(crate) fn picked(&self, numbers: &[u32]) -> Self {
        Self {
            list: numbers.iter().map(|i| self.list[*i as usize]).collect(),
            stored: self.stored.picked(numbers),
        }
    }
}

/// They can be changed, but not become more or fewer.
impl Deref for Points {
    type Target = [Point];

    fn deref(&self) -> &[Point] {
        &self.list
    }
}

impl DerefMut for Points {
    fn deref_mut(&mut self) -> &mut [Point] {
        &mut self.list
    }
}
