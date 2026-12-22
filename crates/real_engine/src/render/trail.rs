//! Marks that moving things leave in snow.
//!
//! The marks are kept in a picture that lies over the ground like a map. The
//! snow shader reads it, so every snowy surface inside the square shows them.

use std::collections::HashMap;

use bevy_ecs::prelude::*;
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use super::Environment;
use crate::time::Time;
use crate::transform::{GlobalTransform, Transform};

/// Pixels along one side of the picture.
const RESOLUTION: u32 = 2048;
/// Bytes per pixel: how deep the snow is pressed, and how high it is piled up.
const CHANNELS: usize = 2;
/// Jumps longer than this are not a trail, for example after a respawn.
const LONGEST_STEP: f32 = 4.0;
/// Seconds in which every part of the picture fills up a little once.
const REFILL_STEP: f32 = 0.25;
/// Filling up goes through the picture in this many strips, one after the
/// other. All at once would be a hitch four times a second.
const STRIPS: u32 = 16;

/// What kind of mark a [`SnowTrail`] leaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TrailKind {
    /// Single prints, left and right in turn.
    #[default]
    Footprints,
    /// One wide groove with snow piled up along its sides.
    Path,
    /// Two thin lines.
    Skis,
    /// Two bands with cross bars, as wheels and tank tracks leave them.
    Treads,
}

/// Leaves a trail in snow while it moves. Place it where the thing touches the
/// ground. Where trails are kept is set in the [`Environment`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct SnowTrail {
    pub kind: TrailKind,
    /// Width of the whole trail.
    pub width: f32,
    /// How deep it presses, 0 to 1.
    pub depth: f32,
    /// Turn it off while the thing is in the air.
    pub active: bool,
}

impl Default for SnowTrail {
    fn default() -> Self {
        Self {
            kind: TrailKind::Footprints,
            width: 0.5,
            depth: 0.8,
            active: true,
        }
    }
}

/// The picture of all trails. The renderer sends changed parts of it to the
/// graphics card.
#[derive(Resource, Debug, Default)]
pub struct SnowTrails {
    /// Empty until something leaves a trail.
    pixels: Vec<u8>,
    center: Vec2,
    size: f32,
    /// Left, top, right and bottom of what changed since the renderer looked.
    dirty: Option<[u32; 4]>,
    since_refill: f32,
    /// The next one to fill up.
    strip: u32,
}

/// What the renderer needs to send.
pub(super) struct TrailUpdate<'a> {
    pub resolution: u32,
    pub pixels: &'a [u8],
    /// Left, top, right, bottom.
    pub changed: [u32; 4],
}

impl SnowTrails {
    /// Removes all trails.
    pub fn clear(&mut self) {
        if !self.pixels.is_empty() {
            self.pixels.fill(0);
            self.dirty = Some([0, 0, RESOLUTION, RESOLUTION]);
        }
    }

    /// The square that the picture covers: its middle and its width. `None`
    /// while there are no trails.
    pub(super) fn area(&self) -> Option<(Vec2, f32)> {
        (!self.pixels.is_empty()).then_some((self.center, self.size))
    }

    pub(super) fn resolution() -> u32 {
        RESOLUTION
    }

    /// The part that changed, once.
    pub(super) fn take_update(&mut self) -> Option<TrailUpdate<'_>> {
        let changed = self.dirty.take()?;
        Some(TrailUpdate {
            resolution: RESOLUTION,
            pixels: &self.pixels,
            changed,
        })
    }

    /// Makes the picture fit the settings. Moving the square removes all trails.
    fn fit(&mut self, center: Vec2, size: f32) {
        let size = size.max(1.0);
        let moved = self.center != center || self.size != size;
        if self.pixels.is_empty() {
            self.pixels = vec![0; (RESOLUTION * RESOLUTION) as usize * CHANNELS];
            self.dirty = Some([0, 0, RESOLUTION, RESOLUTION]);
        } else if moved {
            self.clear();
        }
        (self.center, self.size) = (center, size);
    }

    fn to_pixels(&self, place: Vec2) -> Vec2 {
        ((place - self.center) / self.size + 0.5) * RESOLUTION as f32
    }

    /// Presses a line with round ends into the snow. `rim` piles snow up
    /// around it.
    fn press(&mut self, from: Vec2, to: Vec2, half_width: f32, depth: f32, rim: f32) {
        let scale = RESOLUTION as f32 / self.size;
        let (a, b) = (self.to_pixels(from), self.to_pixels(to));
        // At least this many pixels wide, or thin lines would have steps.
        let radius = (half_width * scale).max(1.5);
        let reach = radius * if rim > 0.0 { 1.9 } else { 1.0 } + 1.5;
        let low = (a.min(b) - reach).floor().max(Vec2::ZERO);
        let high = (a.max(b) + reach)
            .ceil()
            .min(Vec2::splat(RESOLUTION as f32));
        if low.x >= high.x || low.y >= high.y {
            return;
        }
        let (left, top, right, bottom) = (low.x as u32, low.y as u32, high.x as u32, high.y as u32);
        let along = b - a;
        let length2 = along.length_squared();
        for y in top..bottom {
            for x in left..right {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let t = if length2 > 0.0 {
                    ((p - a).dot(along) / length2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let distance = p.distance(a + along * t) / radius;
                let pressed = depth * (1.0 - smooth(0.55, 1.0, distance));
                let at = (y * RESOLUTION + x) as usize * CHANNELS;
                let pixel = &mut self.pixels[at..at + CHANNELS];
                // A trail is many short lines. The snow around the round end
                // of each must not land in the groove of the one before.
                let open = 1.0 - (pixel[0] as f32 / (depth * 255.0).max(1.0)).min(1.0);
                pixel[0] = pixel[0].max((pressed * 255.0) as u8);
                // Pressed snow is flat, so a pile that was there is gone.
                let kept = pixel[1] as f32 * (1.0 - pressed / depth.max(0.001));
                let piled = open
                    * rim
                    * depth
                    * smooth(0.8, 1.15, distance)
                    * (1.0 - smooth(1.2, 1.9, distance));
                pixel[1] = kept.max(piled * 255.0) as u8;
            }
        }
        self.mark([left, top, right, bottom]);
    }

    fn mark(&mut self, [left, top, right, bottom]: [u32; 4]) {
        self.dirty = Some(match self.dirty {
            Some([l, t, r, b]) => [l.min(left), t.min(top), r.max(right), b.max(bottom)],
            None => [left, top, right, bottom],
        });
    }

    /// Lets fresh snow cover the trails in one strip a little.
    fn refill(&mut self, strip: u32, amount: f32) {
        let step = (amount * 255.0).ceil().clamp(1.0, 255.0) as u8;
        let mut changed = false;
        let rows = RESOLUTION / STRIPS;
        let length = (rows * RESOLUTION) as usize * CHANNELS;
        let start = strip as usize * length;
        for value in &mut self.pixels[start..start + length] {
            changed |= *value > 0;
            *value = value.saturating_sub(step);
        }
        if changed {
            self.mark([0, strip * rows, RESOLUTION, (strip + 1) * rows]);
        }
    }
}

fn smooth(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Where a trail maker was, and what it has not drawn yet.
#[derive(Default)]
pub(crate) struct Step {
    last: Vec3,
    /// Distance since the last print or bar.
    travelled: f32,
    left_foot: bool,
    seen: bool,
}

/// Draws what every [`SnowTrail`] did since the last frame.
pub(crate) fn leave_trails(
    time: Res<Time>,
    environment: Res<Environment>,
    mut trails: ResMut<SnowTrails>,
    makers: Query<(Entity, &SnowTrail, &GlobalTransform)>,
    mut steps: Local<HashMap<Entity, Step>>,
) {
    if makers.is_empty() {
        steps.clear();
    } else {
        trails.fit(environment.trail_center, environment.trail_size);
    }
    if environment.trail_refill > 0.0 && !trails.pixels.is_empty() {
        trails.since_refill += time.delta;
        let pause = REFILL_STEP / STRIPS as f32;
        while trails.since_refill >= pause {
            trails.since_refill -= pause;
            let strip = trails.strip;
            trails.strip = (strip + 1) % STRIPS;
            trails.refill(strip, REFILL_STEP / environment.trail_refill);
        }
    }

    for step in steps.values_mut() {
        step.seen = false;
    }
    for (entity, trail, transform) in &makers {
        let now = transform.translation();
        let step = steps.entry(entity).or_insert_with(|| Step {
            last: now,
            ..Default::default()
        });
        step.seen = true;
        let from = std::mem::replace(&mut step.last, now);
        let moved = Vec2::new(now.x - from.x, now.z - from.z);
        let distance = moved.length();
        if !trail.active || !(0.0001..=LONGEST_STEP).contains(&distance) {
            continue;
        }
        draw(&mut trails, trail, step, Vec2::new(from.x, from.z), moved);
    }
    steps.retain(|_, step| step.seen);
}

fn draw(trails: &mut SnowTrails, trail: &SnowTrail, step: &mut Step, from: Vec2, moved: Vec2) {
    let distance = moved.length();
    let forward = moved / distance;
    let side = Vec2::new(-forward.y, forward.x);
    let to = from + moved;
    let width = trail.width.max(0.02);
    let depth = trail.depth.clamp(0.0, 1.0);
    match trail.kind {
        TrailKind::Path => trails.press(from, to, width * 0.5, depth, 1.0),
        TrailKind::Skis => {
            for sign in [-1.0, 1.0] {
                let offset = side * sign * width * 0.5;
                trails.press(from + offset, to + offset, width * 0.11, depth, 0.35);
            }
        }
        TrailKind::Footprints => {
            let stride = width * 1.5;
            step.travelled += distance;
            while step.travelled >= stride {
                step.travelled -= stride;
                step.left_foot = !step.left_foot;
                let sign = if step.left_foot { 1.0 } else { -1.0 };
                let heel = to - forward * step.travelled + side * sign * width * 0.3;
                trails.press(heel, heel + forward * width * 0.45, width * 0.2, depth, 0.3);
            }
        }
        TrailKind::Treads => {
            let band = width * 0.2;
            let gap = band * 1.7;
            // A shallow band below the bars keeps them together.
            for sign in [-1.0, 1.0] {
                let offset = side * sign * (width * 0.5 - band);
                trails.press(from + offset, to + offset, band, depth * 0.45, 0.25);
            }
            step.travelled += distance;
            while step.travelled >= gap {
                step.travelled -= gap;
                let middle = to - forward * step.travelled;
                for sign in [-1.0, 1.0] {
                    let center = middle + side * sign * (width * 0.5 - band);
                    let reach = side * band * 0.8;
                    trails.press(center - reach, center + reach, gap * 0.27, depth, 0.0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pressed(trails: &SnowTrails, place: Vec2) -> u8 {
        let p = trails.to_pixels(place);
        trails.pixels[(p.y as u32 * RESOLUTION + p.x as u32) as usize * CHANNELS]
    }

    #[test]
    fn every_kind_leaves_its_own_marks() {
        for (kind, middle, beside) in [
            (TrailKind::Path, true, true),
            (TrailKind::Skis, false, true),
            (TrailKind::Treads, false, true),
        ] {
            let mut trails = SnowTrails::default();
            trails.fit(Vec2::ZERO, 32.0);
            let trail = SnowTrail {
                kind,
                width: 1.0,
                ..Default::default()
            };
            draw(
                &mut trails,
                &trail,
                &mut Step::default(),
                Vec2::ZERO,
                Vec2::X * 3.0,
            );
            let offset = if kind == TrailKind::Path { 0.3 } else { 0.45 };
            assert_eq!(
                pressed(&trails, Vec2::new(1.5, 0.0)) > 0,
                middle,
                "{kind:?}"
            );
            let side =
                (0..20).any(|i| pressed(&trails, Vec2::new(1.0 + i as f32 * 0.05, offset)) > 0);
            assert_eq!(side, beside, "{kind:?}");
            assert!(trails.take_update().is_some());
            assert!(trails.take_update().is_none());
        }
    }

    #[test]
    fn a_groove_of_many_short_lines_stays_clear() {
        let mut trails = SnowTrails::default();
        trails.fit(Vec2::ZERO, 32.0);
        for step in 0..60 {
            let place = |step: i32| Vec2::new(step as f32 * 0.05, step as f32 * 0.02);
            trails.press(place(step), place(step + 1), 0.05, 0.8, 0.35);
        }
        for step in 5..55 {
            let p = trails.to_pixels(Vec2::new(step as f32 * 0.05, step as f32 * 0.02));
            let at = (p.y as u32 * RESOLUTION + p.x as u32) as usize * CHANNELS;
            assert!(trails.pixels[at] > 180, "pressed at step {step}");
            assert_eq!(trails.pixels[at + 1], 0, "no pile at step {step}");
        }
    }

    #[test]
    fn footprints_are_apart_and_snow_fills_them() {
        let mut trails = SnowTrails::default();
        trails.fit(Vec2::ZERO, 32.0);
        let trail = SnowTrail::default();
        let mut step = Step::default();
        draw(&mut trails, &trail, &mut step, Vec2::ZERO, Vec2::X * 6.0);
        let row = |z: f32| -> Vec<bool> {
            (0..120)
                .map(|i| pressed(&trails, Vec2::new(i as f32 * 0.05, z)) > 0)
                .collect()
        };
        let prints = |row: Vec<bool>| row.windows(2).filter(|pair| !pair[0] && pair[1]).count();
        // Stride 0.75 over 6 units, half of them on each side.
        assert_eq!(prints(row(0.15)), 4);
        assert_eq!(prints(row(-0.15)), 4);

        (0..STRIPS).for_each(|strip| trails.refill(strip, 1.0));
        assert!(trails.pixels.iter().all(|value| *value == 0));
    }
}
