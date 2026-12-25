use real_engine::glam::Vec3;

/// Who walks: what fits through a door, and what is too steep.
///
/// Figures of the same size share one [`crate::Mesh`], so games should get by
/// with a few sizes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Figure {
    pub radius: f32,
    pub height: f32,
    /// The highest step it walks up.
    pub step: f32,
    /// The steepest slope, in radians.
    pub slope: f32,
    /// In a 2D world seen from above: the ground is everywhere, and
    /// everything solid is a wall.
    pub flat: bool,
}

impl Default for Figure {
    fn default() -> Self {
        Self {
            radius: 0.4,
            height: 1.8,
            step: 0.3,
            slope: 45_f32.to_radians(),
            flat: false,
        }
    }
}

/// Differences smaller than this do not count, so that nearly the same figures
/// share their mesh.
const SAME: f32 = 0.02;
/// Steeper than this is a wall for everyone.
const STEEPEST: f32 = 80.0;
/// How many cells fit into the radius. More are more exact and slower.
const CELLS: f32 = 3.0;
const SMALLEST_CELL: f32 = 0.06;
const LARGEST_CELL: f32 = 0.5;

impl Figure {
    /// With values that can be worked with.
    pub(crate) fn usable(self) -> Self {
        let within = |value: f32, low: f32, high: f32| match value.is_finite() {
            true => value.clamp(low, high),
            false => low,
        };
        Self {
            radius: within(self.radius, 0.05, 20.0),
            height: within(self.height, 0.1, 50.0),
            step: within(self.step, 0.0, 10.0),
            slope: within(self.slope, 0.0, STEEPEST.to_radians()),
            flat: self.flat,
        }
    }

    pub(crate) fn is_like(&self, other: &Self) -> bool {
        let same = |a: f32, b: f32| (a - b).abs() < SAME;
        let upright = same(self.height, other.height)
            && same(self.step, other.step)
            && same(self.slope, other.slope);
        self.flat == other.flat && same(self.radius, other.radius) && (self.flat || upright)
    }

    /// How wide the cells are that the world is cut into for it.
    pub(crate) fn cell(&self) -> f32 {
        (self.radius / CELLS).clamp(SMALLEST_CELL, LARGEST_CELL)
    }

    /// How much two cells next to each other may differ in height.
    pub(crate) fn climb(&self) -> f32 {
        self.step.max(self.cell() * self.slope.tan() * 1.05 + 0.01)
    }

    /// Ways are always worked out on the plane of X and Z. A flat world lies
    /// down for that: its Y points away.
    pub(crate) fn lay_down(&self, place: Vec3) -> Vec3 {
        match self.flat {
            true => Vec3::new(place.x, 0.0, -place.y),
            false => place,
        }
    }

    /// The other way round. `layer` is the Z of the flat world.
    pub(crate) fn stand_up(&self, place: Vec3, layer: f32) -> Vec3 {
        match self.flat {
            true => Vec3::new(place.x, -place.z, layer),
            false => place,
        }
    }
}
