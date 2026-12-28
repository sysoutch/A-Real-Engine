//! Fake 3D: a sprite with pictures of an object from all around, also called
//! directional sprites or an impostor. It shows the one that fits to where the camera is
//! and how the object is turned.

use bevy_ecs::prelude::*;
use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4};
use serde::{Deserialize, Serialize};

use super::{Sprite, Standing};

/// Pictures of the same object from all around, in the image of the [`Sprite`].
///
/// They lie row by row. First come those of the lowest height, all around, then those
/// of the next one. After the highest, the next pose begins.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Sprite, Standing)]
#[serde(default)]
pub struct SpriteViews {
    /// How many pictures are beside each other in the image.
    pub columns: u32,
    pub rows: u32,
    /// From how many sides there are pictures in a full turn. The first one is from
    /// the front, and for each of the next the object is turned further, against the
    /// clock if seen from above.
    pub sides: u32,
    /// From how many heights there are pictures.
    pub heights: u32,
    /// From how far above the lowest and the highest ones are, in degrees. 0 is from
    /// the side and 90 straight from above.
    pub lowest: f32,
    pub highest: f32,
    /// Only half of the sides are in the image, from the front to the back. The others
    /// are mirrored.
    pub mirrored: bool,
    /// How softly one picture goes over into the next: 0 changes at once, as in old
    /// games, and 1 blends all the way between them. Pixel art always changes at once.
    pub blend: f32,
    /// In how many steps it gets twice as large when the camera comes closer, as in
    /// old games. 0 is smooth.
    pub size_steps: u32,
    /// Which of several poses it shows, such as the steps of a walk. A sprite animation
    /// changes it.
    pub pose: u32,
    /// Where the object itself is from the middle of a picture, in meters.
    pub origin: Vec2,
    /// How far the object reaches to the sides and to the front, from its own place, in
    /// meters.
    pub reach: Vec2,
    /// How far it reaches below its own place, in meters.
    pub below: f32,
    /// How many meters there are between the nearest and the furthest that the alpha of
    /// its normal map can say. With it things can stand on the object and stick into it.
    /// 0 if there is no depth in it.
    pub depth: f32,
    /// Moves everything in the pictures to where it belongs from the camera, so the
    /// object turns without jumps. That needs their depth. Without it the pictures are
    /// shown as they are, as in old games and in pixel art.
    pub smooth: bool,
}

impl Default for SpriteViews {
    fn default() -> Self {
        Self {
            columns: 8,
            rows: 1,
            sides: 8,
            heights: 1,
            lowest: 0.0,
            highest: 0.0,
            mirrored: false,
            blend: 0.6,
            size_steps: 0,
            pose: 0,
            origin: Vec2::ZERO,
            reach: Vec2::splat(0.5),
            below: 0.0,
            depth: 0.0,
            smooth: true,
        }
    }
}

/// Whether objects show their fake 3D version if they have one, instead of their model.
/// Changing it while the game runs changes all of them at once.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fake3dShown(pub bool);

impl Default for Fake3dShown {
    fn default() -> Self {
        Self(true)
    }
}

/// The shader gets which picture to show as one whole number. It has this many steps
/// from one side to the next, and from one height to the next.
const STEPS: u32 = 128;
/// More pictures than this do not fit beside those steps, as a number with a fraction is
/// exact up to 2^24. Mirrored ones count too.
const MOST: u32 = (1 << 24) / (STEPS * STEPS);
/// Closer to straight above than this, up on the screen decides how it is turned.
const ABOVE: f32 = 1e-3;
/// It never comes closer to the camera than this part of the way to get in front of the
/// ground.
const MOST_FORWARD: f32 = 0.5;
/// What is close to the camera looks larger than in the pictures, but never by more
/// than this.
const MOST_GROWN: f32 = 4.0;

/// From where something is looked at.
#[derive(Debug, Clone, Copy)]
pub(super) enum From {
    /// A camera that is here.
    Place(Vec3),
    /// So far away that everything is seen in this direction, such as from the sun.
    Way(Vec3),
}

/// What is shown of it from somewhere.
#[derive(Debug, Clone, Copy)]
pub(super) struct Seen {
    pub matrix: Mat4,
    /// For `views.wgsl`: which pictures, from how far above, how far away the eye is in
    /// meters of the object with 0 for endlessly far, and how much more than a picture
    /// it shows.
    pub picked: Vec4,
}

impl SpriteViews {
    /// How many of the sides are in the image.
    fn stored(&self) -> u32 {
        let sides = self.sides.max(1);
        match self.mirrored {
            true => sides / 2 + 1,
            false => sides,
        }
    }

    /// For the shader, see `views.wgsl`. The same for all that share an image.
    pub(super) fn sheet(&self, size: Vec2, softly: bool) -> [Vec4; 4] {
        let size = size.max(Vec2::splat(1e-4));
        let place = Vec2::new(0.5 + self.origin.x / size.x, 0.5 - self.origin.y / size.y);
        [
            Vec4::new(
                self.columns.max(1) as f32,
                self.rows.max(1) as f32,
                self.sides.max(1) as f32,
                self.heights.max(1) as f32,
            ),
            Vec4::new(
                self.stored() as f32,
                self.lowest.to_radians(),
                self.highest.to_radians(),
                if softly {
                    self.blend.clamp(0.0, 1.0)
                } else {
                    0.0
                },
            ),
            Vec4::new(place.x, place.y, self.reach.x, self.reach.y),
            Vec4::new(
                size.x,
                size.y,
                match softly && self.smooth {
                    true => self.depth.max(0.0),
                    false => -self.depth.max(0.0),
                },
                self.below.abs(),
            ),
        ]
    }

    /// The meters of its depth, or 0 if nothing in the pictures is moved.
    fn moves(&self) -> f32 {
        match self.smooth {
            true => self.depth.max(0.0),
            false => 0.0,
        }
    }

    /// Between which pictures one is. `around` is where one looks from, in radians from
    /// the front of the object, and `above` how far from above.
    fn pick(&self, around: f32, above: f32) -> f32 {
        let (sides, heights) = (self.sides.max(1), self.heights.max(1));
        let turned = (-around / std::f32::consts::TAU).rem_euclid(1.0) * sides as f32;
        let steps = sides * STEPS;
        let turned = (turned * STEPS as f32).round() as u32 % steps;
        let span = self.highest - self.lowest;
        let part = match span.abs() > 1e-3 {
            true => ((above.to_degrees() - self.lowest) / span).clamp(0.0, 1.0),
            false => 0.0,
        };
        let raised = (part * (heights - 1) as f32 * STEPS as f32).round() as u32;
        let first = self.pose.saturating_mul(heights).saturating_mul(sides);
        let first = first + raised / STEPS * sides + turned / STEPS;
        let picture = first.min(MOST - 1);
        ((picture * STEPS + turned % STEPS) * STEPS + raised % STEPS) as f32
    }

    /// `up` is what is up on the screen.
    pub(super) fn seen(&self, model: Mat4, from: From, up: Vec3) -> Seen {
        let (scale, turned, place) = model.to_scale_rotation_translation();
        let scale = scale.abs();
        let (toward, away) = match from {
            From::Place(eye) => (eye - place, (eye - place).length()),
            From::Way(way) => (way, f32::INFINITY),
        };
        let back = turned.inverse();
        let toward = back * toward.normalize_or(Vec3::Z);
        let level = Vec2::new(toward.x, toward.z);
        let around = match level.length() > ABOVE {
            true => level.x.atan2(level.y),
            false => {
                let up = back * up;
                (-up.x).atan2(-up.z)
            }
        };
        let above = toward.y.clamp(-1.0, 1.0).asin();
        let (sin, cos) = around.sin_cos();
        let wide = Vec2::new(scale.x * cos, scale.z * sin).length();
        let mut size = Vec3::new(wide, scale.y, wide);

        // Without depth its lower edge would sink into the ground, so it moves toward the eye
        // until all of it is in front. What is closer is made smaller, so it looks the same.
        let reach = self.reach * Vec2::new(scale.x, scale.z);
        let rim = ((reach.x * sin).abs() + (reach.y * cos).abs()) * above.cos();
        let deep = -self.below * scale.y * above.sin();
        let mut forward = match self.depth > 0.0 {
            true => 0.0,
            false => (rim + deep).max(0.0) + 0.01 * reach.length(),
        };
        if away.is_finite() {
            if self.size_steps > 0 && away > 0.0 {
                let steps = self.size_steps as f32;
                let shown = ((1.0 / away).log2() * steps).round() / steps;
                size *= shown.exp2() * away;
            }
            forward = forward.min(away * MOST_FORWARD);
            size *= (away - forward) / away.max(1e-6);
        }
        let mut distance = 0.0;
        let mut grown = 1.0;
        if away.is_finite() {
            distance = away / scale.y.max(1e-6);
            if self.moves() > 0.0 {
                let near = (distance - self.reach.length()).max(distance / MOST_GROWN);
                grown = distance / near.max(1e-6);
                size *= grown;
            }
        }
        let turn = turned * Quat::from_rotation_y(around) * Quat::from_rotation_x(-above);
        let turn = Mat3::from_quat(turn);
        let middle = place + turn.z_axis * forward
            - turn.x_axis * self.origin.x * size.x
            - turn.y_axis * self.origin.y * size.y;
        Seen {
            matrix: Mat4::from_translation(middle) * Mat4::from_mat3(turn) * Mat4::from_scale(size),
            picked: Vec4::new(self.pick(around, above), above, distance, grown),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The picture, the way to the next side and the way to the next height.
    fn unpacked(picked: Vec4) -> (u32, f32, f32) {
        let whole = picked.x as u32;
        let part = |value: u32| (value % STEPS) as f32 / STEPS as f32;
        (whole / STEPS / STEPS, part(whole / STEPS), part(whole))
    }

    fn views() -> SpriteViews {
        SpriteViews {
            sides: 8,
            heights: 3,
            highest: 90.0,
            ..Default::default()
        }
    }

    #[test]
    fn it_shows_the_side_that_one_looks_at() {
        let views = views();
        let from = |place: Vec3, turn: f32| {
            let model = Mat4::from_rotation_y(turn.to_radians());
            unpacked(views.seen(model, From::Place(place), Vec3::Y).picked)
        };
        assert_eq!(from(Vec3::Z * 5.0, 0.0), (0, 0.0, 0.0));
        // Turned by an eighth, it is the next picture, and so it is from the other side.
        assert_eq!(from(Vec3::Z * 5.0, 45.0).0, 1);
        assert_eq!(from(Vec3::NEG_X * 5.0, 0.0).0, 2);
        let above = views.seen(Mat4::IDENTITY, From::Place(Vec3::Y * 5.0), Vec3::NEG_Z);
        assert_eq!(unpacked(above.picked).0, 16);
        let (first, side, height) = from(Vec3::new(0.0, 5.0, 5.0), 22.5);
        assert_eq!(first, 8);
        assert!(
            (side - 0.5).abs() < 0.02 && height < 0.02,
            "{side} {height}"
        );
    }

    #[test]
    fn every_pose_has_pictures_of_its_own() {
        let views = SpriteViews { pose: 2, ..views() };
        let seen = views.seen(Mat4::IDENTITY, From::Way(Vec3::Z), Vec3::Y);
        assert_eq!(unpacked(seen.picked).0, 48);
        // Numbers that are too large are no other pictures.
        let views = SpriteViews {
            pose: u32::MAX,
            ..views
        };
        let seen = views.seen(Mat4::IDENTITY, From::Way(Vec3::Z), Vec3::Y);
        assert_eq!(unpacked(seen.picked).0, MOST - 1);
    }

    #[test]
    fn it_faces_the_eye_and_stays_where_the_object_is() {
        let views = SpriteViews {
            origin: Vec2::new(0.0, -1.0),
            ..views()
        };
        let place = Vec3::new(3.0, 0.0, -2.0);
        let model = Mat4::from_rotation_translation(Quat::from_rotation_y(0.7), place);
        for eye in [Vec3::new(9.0, 1.0, 4.0), Vec3::new(3.0, 12.0, 0.0)] {
            let seen = views.seen(model, From::Place(eye), Vec3::Y);
            let own = seen.matrix.transform_point3(views.origin.extend(0.0));
            // On the line from the eye to the object, so it is seen at the same place.
            let (to_own, to_place) = ((own - eye).normalize(), (place - eye).normalize());
            assert!(to_own.dot(to_place) > 0.99999, "{own}");
            assert!(eye.distance(own) < eye.distance(place));
            let ahead = seen.matrix.z_axis.truncate().normalize();
            assert!(ahead.dot(-to_place) > 0.9999, "{ahead}");
        }
    }
}
