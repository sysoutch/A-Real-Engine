//! Changing ground: whole pieces at once, as games and tools do it, and with a
//! soft brush, as people shape it by hand.

use real_engine::glam::{IVec3, Vec3};
use serde::{Deserialize, Serialize};

use crate::noise::{hash, noise};
use crate::volume::{Layer, Region, Volume, DEEP, OPEN, REACH, STEPS};

/// A piece to take away or to add. All sizes are in meters.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Form {
    Ball {
        at: Vec3,
        radius: f32,
    },
    /// Round, from one place to another.
    Tunnel {
        from: Vec3,
        to: Vec3,
        radius: f32,
    },
    /// Along the axes, with the full size.
    Box {
        at: Vec3,
        size: Vec3,
    },
}

impl Form {
    pub fn is_usable(&self) -> bool {
        match *self {
            Self::Ball { at, radius } => at.is_finite() && radius.is_finite() && radius > 0.0,
            Self::Tunnel { from, to, radius } => {
                (from + to).is_finite() && radius.is_finite() && radius > 0.0
            }
            Self::Box { at, size } => (at + size).is_finite() && size.min_element() > 0.0,
        }
    }

    /// How far inside a place is.
    fn depth(&self, place: Vec3) -> f32 {
        match *self {
            Self::Ball { at, radius } => radius - place.distance(at),
            Self::Tunnel { from, to, radius } => {
                let way = to - from;
                let along = (place - from).dot(way) / way.length_squared().max(1e-9);
                radius - place.distance(from + way * along.clamp(0.0, 1.0))
            }
            Self::Box { at, size } => {
                let out = (place - at).abs() - size * 0.5;
                -(out.max(Vec3::ZERO).length() + out.max_element().min(0.0))
            }
        }
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        match *self {
            Self::Ball { at, radius } => (at - radius, at + radius),
            Self::Tunnel { from, to, radius } => (from.min(to) - radius, from.max(to) + radius),
            Self::Box { at, size } => (at - size * 0.5, at + size * 0.5),
        }
    }

    /// How large bumps on its surface can be.
    fn bump(&self) -> f32 {
        match *self {
            Self::Ball { radius, .. } | Self::Tunnel { radius, .. } => radius * 0.22,
            Self::Box { size, .. } => size.min_element() * 0.08,
        }
        .min(0.8)
    }
}

/// What a change did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Change {
    pub region: Region,
    /// How much ground went away or was added, in cubic meters.
    pub amount: f32,
}

fn stored(cells: f32) -> i8 {
    (cells * STEPS).round().clamp(OPEN as f32, DEEP as f32) as i8
}

/// How much of a cell is ground, by the depth of its middle.
fn filled(depth: i8) -> f32 {
    (0.5 + depth as f32 / STEPS).clamp(0.0, 1.0)
}

impl Volume {
    /// Takes a piece away. `rough`, from 0 to 1, makes the walls uneven like
    /// broken rock. `None` when nothing was there.
    pub fn dig(&mut self, form: &Form, rough: f32) -> Option<Change> {
        self.stamp(form, rough, None)
    }

    /// Adds a piece made of `layer`.
    pub fn fill(&mut self, form: &Form, rough: f32, layer: Layer) -> Option<Change> {
        self.stamp(form, rough, Some(layer))
    }

    fn stamp(&mut self, form: &Form, rough: f32, fill: Option<Layer>) -> Option<Change> {
        if !form.is_usable() {
            return None;
        }
        let cell = self.cell();
        let bump = form.bump() * rough.clamp(0.0, 1.0);
        let (low, high) = form.bounds();
        let margin = bump + cell * (REACH + 1.0);
        let region = self.region_around(low - margin, high + margin);
        let (first, size) = (self.low(), cell);
        let mut amount = 0.0;
        let region = self.change(region, |at, depth, layer| {
            let place = first + at.as_vec3() * size;
            let mut inside = form.depth(place);
            if bump > 0.0 && inside > -margin {
                inside +=
                    bump * (noise(place * 0.9, 5) * 0.65 + noise(place * 2.1 + 9.0, 6) * 0.35);
            }
            let inside = inside / cell;
            match fill {
                None => {
                    let new = depth.min(stored(-inside));
                    amount += filled(depth) - filled(new);
                    // Grass on the rim stays, but what was hidden has none.
                    let was_hidden = depth as f32 > STEPS * 0.8;
                    let shows = inside > -2.0 && was_hidden;
                    let plain = matches!(Layer::from_number(layer), Layer::Auto | Layer::Grass);
                    let layer = if shows && plain {
                        Layer::Bare as u8
                    } else {
                        layer
                    };
                    (new, layer)
                }
                Some(wanted) => {
                    let new = depth.max(stored(inside));
                    amount += filled(new) - filled(depth);
                    // The first samples outside also color the surface.
                    let is_new = new > depth && inside > -1.0;
                    (new, if is_new { wanted as u8 } else { layer })
                }
            }
        })?;
        Some(Change {
            region,
            amount: amount * cell * cell * cell,
        })
    }

    /// Changes what the surface is made of, within a ball.
    pub fn paint(&mut self, at: Vec3, radius: f32, layer: Layer) -> Option<Region> {
        if !at.is_finite() || !radius.is_finite() {
            return None;
        }
        let region = self.region_around(at - radius, at + radius);
        let (first, cell) = (self.low(), self.cell());
        self.change(region, |sample, depth, old| {
            let place = first + sample.as_vec3() * cell;
            // Uneven, so that the edge does not look like drawn with a compass.
            let edge = radius * (0.92 + 0.08 * noise(place * 1.7, 31));
            let is_near = depth > OPEN && depth < DEEP;
            match is_near && place.distance(at) < edge {
                true => (depth, layer as u8),
                false => (depth, old),
            }
        })
    }

    /// One moment with a soft brush, `seconds` long.
    pub fn brush(&mut self, brush: &Brush, seconds: f32) -> Option<Region> {
        if !brush.at.is_finite() || !brush.radius.is_finite() {
            return None;
        }
        let strength = brush.strength.clamp(0.0, 1.0);
        let seconds = seconds.clamp(0.0, 0.25);
        let cell = self.cell();
        match brush.tool {
            Tool::Paint => self.paint(brush.at, brush.radius, brush.layer),
            Tool::Add | Tool::Dig => {
                let speed = (0.6 + brush.radius * 0.8) * strength;
                let mut left = speed * seconds / cell;
                let mut region: Option<Region> = None;
                // Never further than a part of a cell at once, which keeps the
                // numbers around the surface true distances.
                while left > 0.001 {
                    let step = left.min(0.6);
                    left -= step;
                    let way = if brush.tool == Tool::Add { step } else { -step };
                    let changed = self.reshape(brush, |field, at, soft| field.get(at) + way * soft);
                    region = match (region, changed) {
                        (Some(a), Some(b)) => Some(a.joined(b)),
                        (a, b) => a.or(b),
                    };
                }
                region
            }
            Tool::Smooth => {
                let share = 1.0 - (-strength * 14.0 * seconds).exp();
                self.reshape(brush, |field, at, soft| {
                    let here = field.get(at);
                    here + (field.around(at) - here) * share * soft
                })
            }
            Tool::Flatten => {
                let share = 1.0 - (-strength * 9.0 * seconds).exp();
                let level = (brush.level - self.low().y) / cell;
                self.reshape(brush, |field, at, soft| {
                    let here = field.get(at);
                    let wanted = (level - at.y as f32).clamp(-REACH, REACH);
                    here + (wanted - here) * share * soft
                })
            }
        }
    }

    /// Gives every sample below the brush a new depth, in cells. The last
    /// number is how much of the brush gets there.
    fn reshape(
        &mut self,
        brush: &Brush,
        new: impl Fn(&Field, IVec3, f32) -> f32,
    ) -> Option<Region> {
        let radius = brush.radius.max(self.cell());
        let region = self.region_around(brush.at - radius, brush.at + radius);
        if region.is_empty() {
            return None;
        }
        let field = Field::read(self, region.grown(1));
        let mut next = field.clone();
        let middle = self.in_samples(brush.at);
        let wide = radius / self.cell();
        for at in region.iter() {
            let away = at.as_vec3().distance(middle) / wide;
            if away < 1.0 {
                let soft = (1.0 - away * away).powi(2);
                next.set(at, new(&field, at, soft));
            }
        }
        next.even_out(region);
        let before = brush.tool;
        // Small steps would be lost when they are rounded, so now and then one
        // is rounded up instead.
        let seed = (brush.at.dot(Vec3::new(61.7, 31.3, 17.9)) * 100.0) as i32 as u32;
        self.change(region, |at, depth, layer| {
            let wanted = next.get(at) * STEPS;
            if (wanted - field.get(at) * STEPS).abs() < 0.01 {
                return (depth, layer);
            }
            let rounded = (wanted + hash(at, seed)).floor();
            let new = rounded.clamp(OPEN as f32, DEEP as f32) as i8;
            // What comes to light by digging has no grass.
            let is_bare = before == Tool::Dig
                && layer == Layer::Auto as u8
                && depth as f32 > STEPS * 1.6
                && new < depth;
            (new, if is_bare { Layer::Bare as u8 } else { layer })
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Tool {
    /// Lets ground grow out of the surface.
    #[default]
    Add,
    /// Carves into it.
    Dig,
    /// Takes bumps and edges away.
    Smooth,
    /// Brings the ground to one height.
    Flatten,
    Paint,
}

impl Tool {
    pub const ALL: [Self; 5] = [
        Self::Add,
        Self::Dig,
        Self::Smooth,
        Self::Flatten,
        Self::Paint,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Add => "Add",
            Self::Dig => "Dig",
            Self::Smooth => "Smooth",
            Self::Flatten => "Flatten",
            Self::Paint => "Paint",
        }
    }
}

/// A round brush that is soft at its edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Brush {
    pub tool: Tool,
    pub at: Vec3,
    pub radius: f32,
    /// From 0 to 1.
    pub strength: f32,
    /// What [`Tool::Paint`] leaves.
    pub layer: Layer,
    /// The height that [`Tool::Flatten`] brings everything to.
    pub level: f32,
}

/// Depths in cells, taken out of a volume to work on them.
#[derive(Clone)]
struct Field {
    low: IVec3,
    size: IVec3,
    depths: Vec<f32>,
}

impl Field {
    fn read(volume: &Volume, region: Region) -> Self {
        let depths = region.iter().map(|at| volume.depth(at) as f32 / STEPS);
        Self {
            low: region.low,
            size: region.high - region.low + 1,
            depths: depths.collect(),
        }
    }

    fn index(&self, at: IVec3) -> usize {
        let at = at - self.low;
        (at.x + at.z * self.size.x + at.y * self.size.x * self.size.z) as usize
    }

    fn get(&self, at: IVec3) -> f32 {
        self.depths[self.index(at)]
    }

    fn set(&mut self, at: IVec3, depth: f32) {
        let index = self.index(at);
        self.depths[index] = depth;
    }

    /// The mean of a sample and those around it.
    fn around(&self, at: IVec3) -> f32 {
        let mut sum = 0.0;
        for y in -1..=1 {
            for z in -1..=1 {
                let index = self.index(at + IVec3::new(-1, y, z));
                sum += self.depths[index..index + 3].iter().sum::<f32>();
            }
        }
        sum / 27.0
    }

    /// Makes depths true distances again: from one sample to the next, they
    /// change by no more than how far the two are apart. Without this the
    /// surface would turn into steps after a while.
    fn even_out(&mut self, region: Region) {
        const NEIGHBORS: [(IVec3, f32); 9] = [
            (IVec3::new(1, 0, 0), 1.0),
            (IVec3::new(0, 1, 0), 1.0),
            (IVec3::new(0, 0, 1), 1.0),
            (IVec3::new(1, 1, 0), 1.41),
            (IVec3::new(1, -1, 0), 1.41),
            (IVec3::new(1, 0, 1), 1.41),
            (IVec3::new(1, 0, -1), 1.41),
            (IVec3::new(0, 1, 1), 1.41),
            (IVec3::new(0, 1, -1), 1.41),
        ];
        for _ in 0..2 {
            let before = self.clone();
            for at in region.iter() {
                let here = before.get(at);
                let mut new = here;
                for (step, far) in NEIGHBORS {
                    for other in [before.get(at + step), before.get(at - step)] {
                        // Samples keep their side, or the surface would move.
                        new = match here > 0.0 {
                            true => new.min((other + far).max(0.01)),
                            false => new.max((other - far).min(-0.01)),
                        };
                    }
                }
                self.set(at, new);
            }
        }
    }
}
