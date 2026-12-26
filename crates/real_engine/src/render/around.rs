//! A small picture of everything around the camera, for mirror images of what is
//! not on the screen. It has six sides like the inside of a box, and only one of
//! them is drawn anew every few pictures.

use glam::{Mat4, Vec3, Vec4};

use super::scene::{Camera, Projection};

pub(super) const SIDES: usize = 6;
/// Every how many pictures one side may be drawn.
const EVERY: u64 = 3;
/// A side this old, in pictures, is drawn anew although the camera stands still.
const OLD: f32 = 24.0;
/// The same for one meter that the camera went since then.
const METER: f32 = 60.0;

/// Where each side looks, and what is up there. Also in `shader.wgsl`.
const WAYS: [(Vec3, Vec3); SIDES] = [
    (Vec3::X, Vec3::Y),
    (Vec3::NEG_X, Vec3::Y),
    (Vec3::Z, Vec3::Y),
    (Vec3::NEG_Z, Vec3::Y),
    (Vec3::Y, Vec3::Z),
    (Vec3::NEG_Y, Vec3::Z),
];

/// How wide and high a side is in pixels.
pub(super) fn pixels(finest: bool) -> u32 {
    if finest {
        384
    } else {
        256
    }
}

/// The camera that sees one side from a place, with a rim of one pixel that
/// belongs to its neighbors, so that smooth reading leaves no seams.
pub(super) fn eye(camera: Camera, place: Vec3, side: usize, pixels: u32) -> (Camera, Mat4) {
    let (ahead, up) = WAYS[side];
    let right = ahead.cross(up);
    let transform = Mat4::from_cols(
        right.extend(0.0),
        up.extend(0.0),
        (-ahead).extend(0.0),
        place.extend(1.0),
    );
    let size = pixels as f32;
    let mut camera = camera;
    if let Projection::Perspective { fov_y, .. } = &mut camera.projection {
        *fov_y = (size / (size - 2.0)).atan() * 2.0;
    }
    (camera, transform)
}

/// When each side was drawn, and from where.
#[derive(Default)]
pub(super) struct Sides {
    drawn: [Option<(Vec3, u64)>; SIDES],
    picture: u64,
}

impl Sides {
    /// The side that has to be drawn for this picture, if any.
    pub fn next(&mut self, place: Vec3) -> Option<usize> {
        self.picture += 1;
        if let Some(side) = self.missing() {
            return Some(side);
        }
        if !self.picture.is_multiple_of(EVERY) {
            return None;
        }
        let due = |side: usize| {
            let (from, when) = self.drawn[side].expect("none is missing");
            let age = (self.picture - when) as f32;
            // Hardly anything mirrors what is below.
            let wanted = if side + 1 == SIDES { 0.25 } else { 1.0 };
            (age + from.distance(place) * METER) * wanted
        };
        let oldest = (0..SIDES).max_by(|a, b| due(*a).total_cmp(&due(*b)))?;
        (due(oldest) >= OLD).then_some(oldest)
    }

    /// The first side that was never drawn.
    pub fn missing(&self) -> Option<usize> {
        self.drawn.iter().position(Option::is_none)
    }

    pub fn set(&mut self, side: usize, place: Vec3) {
        self.drawn[side] = Some((place, self.picture));
    }

    /// For the shaders: where each side was drawn from, and 1 if it was.
    pub fn uniforms(&self) -> [Vec4; SIDES] {
        self.drawn
            .map(|side| side.map_or(Vec4::ZERO, |(place, _)| place.extend(1.0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_sides_come_first_and_then_only_some_pictures_have_work() {
        let mut sides = Sides::default();
        for wanted in 0..SIDES {
            assert_eq!(sides.next(Vec3::ZERO), Some(wanted));
            sides.set(wanted, Vec3::ZERO);
        }
        let mut count = |speed: f32| {
            let drawn = (0..300).filter(|picture| {
                let place = Vec3::X * speed * *picture as f32;
                let side = sides.next(place);
                if let Some(side) = side {
                    sides.set(side, place);
                }
                side.is_some()
            });
            drawn.count()
        };
        // Standing still, about every fifth picture draws one, and walking
        // every third at most.
        let still = count(0.0);
        assert!((40..70).contains(&still), "{still}");
        let walking = count(0.1);
        assert!(walking > still && walking <= 100, "{walking}");
    }

    #[test]
    fn the_sides_see_everything_once() {
        for direction in [
            Vec3::new(0.3, 0.2, 0.9),
            Vec3::new(-0.9, 0.5, 0.1),
            Vec3::new(0.1, -0.8, -0.3),
        ] {
            let seen = (0..SIDES).filter(|side| {
                let (camera, transform) = eye(Camera::perspective(), Vec3::ONE, *side, 160);
                let clip = camera.matrix(1.0) * transform.inverse();
                let at = clip * (Vec3::ONE + direction * 5.0).extend(1.0);
                at.w > 0.0 && (at.x / at.w).abs() < 1.0 && (at.y / at.w).abs() < 1.0
            });
            assert_eq!(seen.count(), 1, "{direction}");
        }
    }
}
