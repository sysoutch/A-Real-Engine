//! Character movement in 2D.
//!
//! Rapier's own controller measures slopes with a signed angle in 2D (0.36), so
//! it only recognizes walls and steep slopes when walking to the right.

use rapier2d::control::{CharacterCollision, CharacterLength, KinematicCharacterController};
use rapier2d::math::{Pose, Vector};
use rapier2d::parry::query::{ShapeCastHit, ShapeCastOptions};
use rapier2d::prelude::{ColliderHandle, QueryPipeline, Shape};

use crate::dim2::Grids;
use crate::grid2d;

const MAX_SLIDES: usize = 8;
/// Pushed away from surfaces by this much, so the next cast does not start in one.
const NUDGE: f32 = 1.0e-4;

pub struct Walker<'a> {
    pub settings: &'a KinematicCharacterController,
    pub queries: &'a QueryPipeline<'a>,
    pub grids: &'a Grids,
    pub shape: &'a dyn Shape,
}

fn meters(length: CharacterLength) -> f32 {
    match length {
        CharacterLength::Absolute(length) | CharacterLength::Relative(length) => length,
    }
}

impl Walker<'_> {
    /// Slides along obstacles and returns the distance covered. `grounded` is
    /// whether it stood on something before.
    pub fn walk(
        &self,
        start: &Pose,
        wanted: Vector,
        grounded: bool,
        hits: &mut Vec<CharacterCollision>,
    ) -> Vector {
        let up = self.settings.up;
        let mut done = Vector::ZERO;
        let mut left = wanted;
        for _ in 0..MAX_SLIDES {
            let distance = left.length();
            if distance < 1.0e-5 {
                break;
            }
            let direction = left / distance;
            let place = Pose::from_translation(done) * *start;
            let Some((handle, hit)) = self.cast(&place, direction, distance) else {
                done += left;
                break;
            };
            let covered = direction * hit.time_of_impact;
            done += covered;
            left -= covered;
            hits.push(CharacterCollision {
                handle,
                character_pos: Pose::from_translation(done) * *start,
                translation_applied: done,
                translation_remaining: left,
                hit,
            });

            let normal = hit.normal1;
            let sideways = left - up * left.dot(up);
            if self.walkable(normal) {
                // Follow the slope, but do not slide down it when standing.
                let along = -normal.perp();
                left = along * sideways.dot(along);
            } else if normal.dot(up) > -0.01 && sideways.dot(normal) < 0.0 {
                let place = Pose::from_translation(done) * *start;
                if let Some(step) = self.step_up(&place, sideways) {
                    done += step;
                    break;
                }
                left -= sideways;
                left -= normal * left.dot(normal).min(0.0);
            } else {
                left -= normal * left.dot(normal).min(0.0);
            }
            left += normal * NUDGE;
        }

        // Stay on the ground when walking downhill.
        if let (true, Some(reach)) = (grounded, self.settings.snap_to_ground) {
            if wanted.dot(up) <= 0.0 {
                let place = Pose::from_translation(done) * *start;
                if let Some((_, hit)) = self.cast(&place, -up, meters(reach)) {
                    if self.walkable(hit.normal1) {
                        done -= up * hit.time_of_impact;
                    }
                }
            }
        }
        done
    }

    fn walkable(&self, normal: Vector) -> bool {
        normal.dot(self.settings.up) >= self.settings.max_slope_climb_angle.cos()
    }

    fn cast(
        &self,
        place: &Pose,
        direction: Vector,
        distance: f32,
    ) -> Option<(ColliderHandle, ShapeCastHit)> {
        grid2d::cast(
            self.queries,
            self.grids,
            place,
            direction,
            self.shape,
            ShapeCastOptions {
                target_distance: meters(self.settings.offset),
                stop_at_penetration: false,
                max_time_of_impact: distance,
                compute_impact_geometry_on_penetration: true,
            },
        )
    }

    /// The way onto a step in the direction of `sideways`, if there is one with
    /// enough room.
    fn step_up(&self, place: &Pose, sideways: Vector) -> Option<Vector> {
        let step = self.settings.autostep?;
        let up = self.settings.up;
        let skin = meters(self.settings.offset);
        let height = meters(step.max_height) + skin;
        let width = meters(step.min_width) + skin;
        let distance = sideways.length();
        let direction = sideways.try_normalize()?;

        if self.cast(place, up, height).is_some() {
            return None;
        }
        let raised = Pose::from_translation(up * height) * *place;
        if self.cast(&raised, direction, width).is_some() {
            return None;
        }
        let above = Pose::from_translation(direction * width) * raised;
        let (handle, hit) = self.cast(&above, -up, height)?;
        let loose = self
            .queries
            .colliders
            .get(handle)
            .and_then(|collider| collider.parent())
            .and_then(|body| self.queries.bodies.get(body))
            .is_some_and(|body| body.is_dynamic());
        if !self.walkable(hit.normal1) || (loose && !step.include_dynamic_bodies) {
            return None;
        }
        Some(up * (height - hit.time_of_impact) + direction * distance.min(width))
    }
}
