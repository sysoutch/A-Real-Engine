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
    /// How much the picture is squeezed or stretched to the size that the object has from
    /// where it is seen, from 0 to 1. With 1, two pictures are equally wide when one goes
    /// over into the next. Only without `smooth`, which moves everything already.
    pub squeeze: f32,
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
            squeeze: 0.0,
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

/// Its height never needs more room than this beside the pictures.
const MOST_ROOM: f32 = 1.5;
/// How exactly the shader knows `squeeze`. It gets it in one number with `blend`.
const SQUEEZE_STEPS: f32 = 100.0;

/// Instead of how far away the eye is: a flat picture that stays as its object is turned.
const FIXED: f32 = -1.0;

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
    /// meters of the object with 0 for endlessly far and [`FIXED`] if it does not turn,
    /// and how much more than a picture it shows.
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
                2.0 * (self.squeeze.clamp(0.0, 1.0) * SQUEEZE_STEPS).round()
                    + match softly {
                        true => self.blend.clamp(0.0, 1.0),
                        false => 0.0,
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

    /// About how wide the object is from a side, between a box and something round. The
    /// same as in `views.wgsl`.
    fn width(&self, around: f32) -> f32 {
        let (sin, cos) = around.sin_cos();
        let parts = (self.reach * Vec2::new(cos, sin)).abs();
        (parts.element_sum() + parts.length()).max(1e-4)
    }

    /// Where its lower and its upper edge are from its place, from so far above. The roof
    /// of most things is not as deep as they are. The same as in `views.wgsl`.
    fn edges(&self, size: Vec2, around: f32, above: f32) -> Vec2 {
        let (sin, cos) = around.sin_cos();
        let deep = (self.reach * Vec2::new(sin, cos)).abs().element_sum() * above.sin();
        let high = (size.y * 0.5 - self.origin.y) / self.lowest.to_radians().cos().max(0.1);
        let low = -deep - self.below.abs() * above.cos();
        Vec2::new(low, (high * above.cos() + 0.5 * deep).max(deep))
    }

    /// How much larger than a picture it can get by `squeeze`.
    fn stretched(&self, size: Vec2, around: f32, above: f32) -> f32 {
        let squeeze = self.squeeze.clamp(0.0, 1.0);
        if squeeze == 0.0 || self.moves() > 0.0 {
            return 1.0;
        }
        let step = std::f32::consts::TAU / self.sides.max(1) as f32;
        let side = (around / step).floor();
        let narrowest = self.width(side * step).min(self.width((side + 1.0) * step));
        let wide = self.width(around) / narrowest;
        let (lowest, highest) = (self.lowest.to_radians(), self.highest.to_radians());
        let high = match self.heights > 1 {
            true => {
                let edges = self.edges(size, around, above.clamp(lowest, highest.max(lowest)));
                let room = Vec2::new(size.y * 0.5 + self.origin.y, size.y * 0.5 - self.origin.y);
                let room = room.max(Vec2::splat(1e-4));
                (-edges.x / room.x).max(edges.y / room.y)
            }
            false => 1.0,
        };
        (1.0 + (wide.max(high.min(MOST_ROOM)) - 1.0) * squeeze).clamp(1.0, MOST_GROWN)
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

    /// If it does not turn to the camera: like a sign, with the picture of its front, and
    /// from behind that of its back.
    pub(super) fn fixed(&self, model: Mat4, from: From) -> Seen {
        let (scale, turned, place) = model.to_scale_rotation_translation();
        let toward = match from {
            From::Place(eye) => eye - place,
            From::Way(way) => way,
        };
        let around = match toward.dot(turned * Vec3::Z) < 0.0 {
            true => std::f32::consts::PI,
            false => 0.0,
        };
        let turn = turned * Quat::from_rotation_y(around);
        let size = scale.abs();
        let middle = place - turn * (self.origin.extend(0.0) * size);
        let above = self.lowest.to_radians();
        Seen {
            matrix: Mat4::from_scale_rotation_translation(size, turn, middle),
            picked: Vec4::new(self.pick(around, above), above, FIXED, 1.0),
        }
    }

    /// `up` is what is up on the screen, and `picture` how large a picture is.
    pub(super) fn seen(&self, model: Mat4, picture: Vec2, from: From, up: Vec3) -> Seen {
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
        let mut grown = self.stretched(picture, around, above);
        size *= grown;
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
            unpacked(
                views
                    .seen(model, Vec2::ONE, From::Place(place), Vec3::Y)
                    .picked,
            )
        };
        assert_eq!(from(Vec3::Z * 5.0, 0.0), (0, 0.0, 0.0));
        // Turned by an eighth, it is the next picture, and so it is from the other side.
        assert_eq!(from(Vec3::Z * 5.0, 45.0).0, 1);
        assert_eq!(from(Vec3::NEG_X * 5.0, 0.0).0, 2);
        let above = views.seen(
            Mat4::IDENTITY,
            Vec2::ONE,
            From::Place(Vec3::Y * 5.0),
            Vec3::NEG_Z,
        );
        assert_eq!(unpacked(above.picked).0, 16);
        let (first, side, height) = from(Vec3::new(0.0, 5.0, 5.0), 22.5);
        assert_eq!(first, 8);
        assert!(
            (side - 0.5).abs() < 0.02 && height < 0.02,
            "{side} {height}"
        );
    }

    #[test]
    fn pictures_are_equally_wide_where_they_change() {
        let views = SpriteViews {
            reach: Vec2::new(1.0, 2.5),
            squeeze: 1.0,
            smooth: false,
            ..views()
        };
        let size = Vec2::new(5.0, 2.0);
        let from = |degrees: f32| views.stretched(size, degrees.to_radians(), 0.0);
        // As it is where a picture was taken, and the narrow one is stretched between.
        assert!((views.width(0.0) / 4.0 - 0.5).abs() < 0.01);
        assert!(from(22.5) > 1.2, "{}", from(22.5));
        let still = SpriteViews {
            squeeze: 0.0,
            ..views
        };
        assert_eq!(still.stretched(size, 0.4, 0.0), 1.0);
        // It does not disturb how softly they blend.
        let told = views.sheet(size, true)[1].w;
        assert!((told - 200.6).abs() < 1e-3, "{told}");
    }

    #[test]
    fn it_can_stay_as_its_object_is_turned() {
        let views = SpriteViews {
            origin: Vec2::new(0.0, -1.0),
            ..views()
        };
        let place = Vec3::new(3.0, 0.0, -2.0);
        let model = Mat4::from_rotation_translation(Quat::from_rotation_y(0.7), place);
        let ahead = model.transform_vector3(Vec3::Z);
        let side = model.transform_vector3(Vec3::X);
        let from = |way: Vec3| views.fixed(model, From::Place(place + way * 5.0));
        let front = from(ahead);
        assert_eq!(unpacked(front.picked).0, 0);
        // The same from the side and from above, and it stands on its place.
        for way in [ahead + side * 2.0, ahead * 0.1 + Vec3::Y] {
            let seen = from(way);
            assert_eq!(seen.picked, front.picked);
            assert!(seen.matrix.abs_diff_eq(front.matrix, 1e-5));
        }
        let own = front.matrix.transform_point3(views.origin.extend(0.0));
        assert!(own.distance(place) < 1e-5, "{own}");
        // Its back, in the same plane.
        let back = from(-ahead);
        assert_eq!(unpacked(back.picked).0, 4);
        assert!(back.matrix.z_axis.truncate().dot(ahead) < -0.99);
    }

    #[test]
    fn every_pose_has_pictures_of_its_own() {
        let views = SpriteViews { pose: 2, ..views() };
        let seen = views.seen(Mat4::IDENTITY, Vec2::ONE, From::Way(Vec3::Z), Vec3::Y);
        assert_eq!(unpacked(seen.picked).0, 48);
        // Numbers that are too large are no other pictures.
        let views = SpriteViews {
            pose: u32::MAX,
            ..views
        };
        let seen = views.seen(Mat4::IDENTITY, Vec2::ONE, From::Way(Vec3::Z), Vec3::Y);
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
            let seen = views.seen(model, Vec2::ONE, From::Place(eye), Vec3::Y);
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
