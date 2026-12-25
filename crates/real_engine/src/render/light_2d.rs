//! Light and shadows for sprites.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::hash::{DefaultHasher, Hash, Hasher};

use bevy_ecs::prelude::*;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3, Vec4};
use serde::{Deserialize, Serialize};

use super::Sprite;
use crate::transform::Transform;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Light2dKind {
    /// Shines to all sides from where it is.
    #[default]
    Lamp,
    /// Shines everywhere in one direction: down, or wherever down is once the
    /// light is turned.
    Sun,
    /// The same everywhere. What no other light reaches still gets this.
    Surroundings,
}

/// Light on the sprites of a flat game. As long as a scene has none, sprites
/// show their pictures as they are.
///
/// Things with a [`Shadow2d`] hold it up. A camera shows the lamps next to
/// the middle of its picture, 16 lights at most.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct Light2d {
    pub kind: Light2dKind,
    pub color: Vec3,
    /// At 1, white light shows pictures as they are.
    pub intensity: f32,
    /// How far a lamp shines.
    pub range: f32,
    /// How far the light is in front of the sprites. It matters for those that
    /// have a normal map: from close by, light touches only what faces it.
    pub height: f32,
    /// Reaches only sprites whose Z differs by less than this, so that a lamp
    /// does not light the mountains behind it.
    pub layers: f32,
    /// How dark shadows are, from 0 to 1.
    pub shadows: f32,
    /// How wide the light itself is. Shadows of wide lights have soft edges.
    pub softness: f32,
    /// Shadows are gone this far behind what casts them.
    pub shadow_length: f32,
    /// How deep light goes into things that cast shadows, such as the ground.
    pub glow_depth: f32,
}

impl Default for Light2d {
    fn default() -> Self {
        Self {
            kind: Light2dKind::Lamp,
            color: Vec3::ONE,
            intensity: 1.0,
            range: 6.0,
            height: 1.0,
            layers: 20.0,
            shadows: 0.8,
            softness: 0.3,
            shadow_length: 30.0,
            glow_depth: 1.5,
        }
    }
}

/// Casts shadows in the light of a [`Light2d`]. Without a size it is as large
/// as the entity's sprite.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct Shadow2d {
    pub size: Option<Vec2>,
    /// Where its middle is, seen from the entity.
    pub offset: Vec2,
    /// An ellipse instead of a box.
    pub round: bool,
}

/// One part of [`Shades2d`]: a box, or a triangle if it is only `half`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shade2d {
    pub corner: Vec2,
    /// From the corner to the next ones.
    pub right: Vec2,
    pub up: Vec2,
    pub half: bool,
}

/// Many things on one entity that cast shadows like a [`Shadow2d`], such as the
/// ground of a level.
#[derive(Component, Debug, Clone, PartialEq, Default)]
#[require(Transform)]
pub struct Shades2d(pub std::sync::Arc<Vec<Shade2d>>);

/// Directions on the pictures of sprites, for [`Light2d`]: which image belongs
/// to which.
#[derive(Resource, Debug, Clone, Default)]
pub struct NormalImages(std::collections::HashMap<u32, crate::assets::Handle<super::Image>>);

impl NormalImages {
    /// Lights `image` as `normals` says. They are laid out the same, and
    /// green points up.
    pub fn insert(
        &mut self,
        image: crate::assets::Handle<super::Image>,
        normals: crate::assets::Handle<super::Image>,
    ) {
        self.0.insert(image.index, normals);
    }

    pub fn remove(&mut self, image: crate::assets::Handle<super::Image>) {
        self.0.remove(&image.index);
    }

    pub fn get(
        &self,
        image: crate::assets::Handle<super::Image>,
    ) -> Option<crate::assets::Handle<super::Image>> {
        self.0.get(&image.index).copied()
    }

    pub(super) fn of(&self, image: u32) -> Option<u32> {
        self.0.get(&image).map(|normals| normals.index)
    }
}

/// As many as `Globals` in shader.wgsl has.
pub(super) const MAX_LIGHTS: usize = 16;
/// Looks to all sides of a lamp, or across the picture for a sun.
pub(super) const RAYS: usize = 1024;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct LightUniform {
    /// For a sun, the middle of what it lights, and half of its width.
    place: Vec4,
    /// And how many layers it reaches.
    color: Vec4,
    /// Where a sun shines, height, and whether it is one.
    way: Vec4,
    shade: Vec4,
}

/// What can hold light up, as a unit box or circle in its own space.
pub(super) struct Blocker {
    inverse: Mat4,
    corners: [Vec2; 4],
    round: bool,
    /// Only the triangle at its left lower corner.
    half: bool,
}

/// [`Shades2d`] with the circle around all of them.
struct Shades {
    matrix: Mat4,
    middle: Vec2,
    reach: f32,
    all: std::sync::Arc<Vec<Shade2d>>,
}

impl Shades {
    fn new(shades: &Shades2d, matrix: Mat4) -> Option<Self> {
        let corners = shades.0.iter().flat_map(|shade| {
            let Shade2d {
                corner, right, up, ..
            } = *shade;
            [corner, corner + right, corner + up, corner + right + up]
        });
        let low = corners.clone().reduce(Vec2::min)?;
        let high = corners.reduce(Vec2::max)?;
        let half = (high - low) * 0.5;
        let long = |axis: Vec4| axis.truncate().length();
        let middle = matrix.transform_point3((low + half).extend(0.0));
        Some(Self {
            matrix,
            middle: middle.truncate(),
            reach: half.length() * long(matrix.x_axis).max(long(matrix.y_axis)),
            all: shades.0.clone(),
        })
    }

    fn near(&self, place: Vec2, reach: f32) -> impl Iterator<Item = Blocker> + '_ {
        let is_near = self.middle.distance(place) < reach + self.reach;
        let all = if is_near { &self.all[..] } else { &[] };
        all.iter()
            .filter_map(|shade| {
                let half = (shade.right.extend(0.0) * 0.5, shade.up.extend(0.0) * 0.5);
                let middle = shade.corner.extend(0.0) + half.0 + half.1;
                let own = Mat4::from_cols(
                    half.0.extend(0.0),
                    half.1.extend(0.0),
                    Vec4::Z,
                    middle.extend(1.0),
                );
                Blocker::new(self.matrix * own, false, shade.half)
            })
            .filter(move |blocker| blocker.is_near(place, reach))
    }
}

/// The rays of lights from the last pictures. Most lamps and walls stay where
/// they are, and then there is nothing to follow again.
#[derive(Default)]
pub(super) struct KeptRays(HashMap<u64, (Vec<Vec4>, bool)>);

impl KeptRays {
    /// Forgets what the last picture did not need.
    pub fn next_picture(&mut self) {
        self.0.retain(|_, (_, used)| std::mem::replace(used, false));
    }
}

/// Everything that lights the sprites of a scene.
#[derive(Default)]
pub(super) struct Lights2d {
    lights: Vec<(Light2d, Mat4)>,
    blockers: Vec<Blocker>,
    shades: Vec<Shades>,
}

/// For one camera.
pub(super) struct Shown {
    /// The surroundings, and whether there is any light at all.
    pub ambient: Vec4,
    pub count: usize,
    pub lights: [LightUniform; MAX_LIGHTS],
    /// One row of [`RAYS`] for every light: where light enters the first thing
    /// on its way and where it would leave it, and the same for the next ray.
    pub rays: Vec<Vec4>,
}

impl Lights2d {
    pub fn collect(world: &mut World) -> Self {
        let lights: Vec<_> = world
            .query::<(&Light2d, &crate::transform::GlobalTransform)>()
            .iter(world)
            .map(|(light, transform)| (*light, transform.0))
            .collect();
        if lights.is_empty() {
            return Self::default();
        }
        let blockers = world
            .query::<(
                &Shadow2d,
                &crate::transform::GlobalTransform,
                Option<&Sprite>,
            )>()
            .iter(world)
            .filter_map(|(shadow, transform, sprite)| {
                let size = shadow
                    .size
                    .or(sprite.map(|sprite| sprite.size))
                    .unwrap_or(Vec2::ONE);
                let matrix = transform.0
                    * Mat4::from_translation(shadow.offset.extend(0.0))
                    * Mat4::from_scale((size * 0.5).extend(1.0));
                Blocker::new(matrix, shadow.round, false)
            })
            .collect();
        let shades = world
            .query::<(&Shades2d, &crate::transform::GlobalTransform)>()
            .iter(world)
            .filter_map(|(shades, transform)| Shades::new(shades, transform.0))
            .collect();
        Self {
            lights,
            blockers,
            shades,
        }
    }

    /// `reach` is half of what the camera sees.
    pub fn seen_from(&self, camera: Vec2, reach: f32, kept: &mut KeptRays) -> Shown {
        let mut shown = Shown {
            ambient: Vec4::ZERO,
            count: 0,
            lights: [LightUniform::zeroed(); MAX_LIGHTS],
            rays: Vec::new(),
        };
        if self.lights.is_empty() {
            return shown;
        }
        shown.ambient.w = 1.0;
        let mut near: Vec<(f32, &Light2d, &Mat4)> = Vec::new();
        for (light, matrix) in &self.lights {
            let away = match light.kind {
                Light2dKind::Surroundings => {
                    shown.ambient += (light.color * light.intensity).extend(0.0);
                    continue;
                }
                Light2dKind::Sun => -1.0,
                Light2dKind::Lamp => matrix.w_axis.truncate().truncate().distance(camera),
            };
            if light.intensity > 0.0 && away < reach + light.range {
                near.push((away, light, matrix));
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(MAX_LIGHTS);
        shown.count = near.len();
        for (uniform, (_, light, matrix)) in shown.lights.iter_mut().zip(near) {
            let sun = light.kind == Light2dKind::Sun;
            let way = matrix.y_axis.truncate().truncate();
            let way = -way.normalize_or(Vec2::Y);
            let mut place = matrix.w_axis.truncate();
            let mut range = light.range.max(0.01);
            if sun {
                // Things a little outside of the picture throw shadows into it.
                range = reach + 6.0;
                // Moving in whole rays keeps the edges of shadows from crawling.
                let step = 2.0 * range / RAYS as f32;
                let across = way.perp();
                let slot = (camera.dot(across) / step).round() * step;
                place = (across * slot + way * camera.dot(way)).extend(place.z);
            }
            *uniform = LightUniform {
                place: place.extend(range),
                color: (light.color * light.intensity).extend(light.layers.max(0.0)),
                way: way.extend(light.height.max(0.0)).extend(sun as u32 as f32),
                shade: Vec4::new(
                    light.shadows.clamp(0.0, 1.0),
                    light.softness.max(0.0),
                    light.shadow_length.max(0.01),
                    light.glow_depth.max(0.01),
                ),
            };
            let (place, reach) = (place.truncate(), range * 1.5);
            let parts = self.shades.iter().flat_map(|all| all.near(place, reach));
            let parts: Vec<Blocker> = parts.collect();
            let near: Vec<&Blocker> = self
                .blockers
                .iter()
                .filter(|blocker| blocker.is_near(place, reach))
                .chain(&parts)
                .collect();
            let mut same = DefaultHasher::new();
            sun.hash(&mut same);
            for number in [place.x, place.y, range, way.x, way.y] {
                number.to_bits().hash(&mut same);
            }
            for blocker in &near {
                (blocker.round, blocker.half).hash(&mut same);
                bytemuck::bytes_of(&blocker.corners).hash(&mut same);
            }
            let (rays, used) = kept
                .0
                .entry(same.finish())
                .or_insert_with(|| (cast(&near, sun, place, range, way), false));
            *used = true;
            shown.rays.extend_from_slice(rays);
        }
        shown
    }
}

/// Follows the rays of one light to the first thing in their way.
fn cast(blockers: &[&Blocker], sun: bool, place: Vec2, range: f32, way: Vec2) -> Vec<Vec4> {
    let far = range * 4.0;
    // Everything a ray goes through, not in order yet.
    let mut hits: Vec<(u16, f32, f32)> = Vec::new();
    for blocker in blockers {
        let slots = blocker.corners.map(|corner| {
            let offset = corner - place;
            match sun {
                true => (offset.dot(way.perp()) / range * 0.5 + 0.5) * RAYS as f32,
                false => (offset.y.atan2(offset.x) / TAU + 0.5) * RAYS as f32,
            }
        });
        let low = slots.into_iter().fold(f32::MAX, f32::min);
        let high = slots.into_iter().fold(f32::MIN, f32::max);
        let whole = RAYS as i32;
        // A circle reaches over the corners of nothing, but its box's
        // corners are always outside of it, so they are enough for both.
        let span = if sun {
            (low.floor() as i32).max(0)..(high.ceil() as i32 + 1).min(whole)
        } else if high - low > RAYS as f32 * 0.5 {
            // Around the lamp, or across the place where counting starts.
            0..whole
        } else {
            low.floor() as i32..high.ceil() as i32 + 1
        };
        for slot in span {
            let slot = slot.rem_euclid(whole);
            let (from, along) = ray(sun, place, range, way, slot as f32);
            if let Some((enter, leave)) = blocker.crossed(from, along) {
                if leave > 0.0 && enter < far {
                    hits.push((slot as u16, enter.max(0.0), leave));
                }
            }
        }
    }
    hits.sort_unstable_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut found = [Vec2::splat(far); RAYS];
    for (slot, enter, leave) in hits {
        let kept = &mut found[slot as usize];
        if kept.x == far {
            *kept = Vec2::new(enter, leave);
        } else if enter <= kept.y + 0.02 {
            // Tiles that touch are one thing.
            kept.y = kept.y.max(leave);
        }
    }
    (0..RAYS)
        .map(|slot| {
            let next = match sun {
                true => (slot + 1).min(RAYS - 1),
                false => (slot + 1) % RAYS,
            };
            Vec4::new(found[slot].x, found[slot].y, found[next].x, found[next].y)
        })
        .collect()
}

/// Leaves the depth alone, which a flat thing may have squeezed to nothing.
fn flat_inverse(mut matrix: Mat4) -> Mat4 {
    matrix.z_axis = Vec4::Z;
    matrix.x_axis.z = 0.0;
    matrix.y_axis.z = 0.0;
    matrix.w_axis.z = 0.0;
    matrix.inverse()
}

fn ray(sun: bool, place: Vec2, range: f32, way: Vec2, slot: f32) -> (Vec2, Vec2) {
    if sun {
        let across = (slot / RAYS as f32 * 2.0 - 1.0) * range;
        return (place + way.perp() * across - way * range, way);
    }
    let angle = slot / RAYS as f32 * TAU - PI;
    (place, Vec2::from_angle(angle))
}

impl Blocker {
    fn new(matrix: Mat4, round: bool, half: bool) -> Option<Self> {
        let flat = matrix.x_axis.x * matrix.y_axis.y - matrix.x_axis.y * matrix.y_axis.x;
        (flat.abs() > 1e-6 && matrix.is_finite()).then(|| Self {
            inverse: flat_inverse(matrix),
            corners: [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .map(|(x, y)| matrix.transform_point3(Vec3::new(x, y, 0.0)).truncate()),
            round,
            half,
        })
    }

    /// Whether it can hold up light that goes this far.
    fn is_near(&self, place: Vec2, reach: f32) -> bool {
        let nearest = self.corners.map(|corner| corner.distance(place));
        let size = self.corners[0].distance(self.corners[2]);
        nearest.into_iter().fold(f32::MAX, f32::min) <= reach + size
    }

    /// Where a ray enters and leaves it.
    fn crossed(&self, from: Vec2, along: Vec2) -> Option<(f32, f32)> {
        let from = self.inverse.transform_point3(from.extend(0.0)).truncate();
        let along = self.inverse.transform_vector3(along.extend(0.0)).truncate();
        if self.round {
            let (a, b) = (along.length_squared(), from.dot(along));
            let root = b * b - a * (from.length_squared() - 1.0);
            let root = (root >= 0.0).then(|| root.sqrt())?;
            return Some(((-b - root) / a, (-b + root) / a));
        }
        let (mut enter, mut leave) = (f32::MIN, f32::MAX);
        for (from, along) in [(from.x, along.x), (from.y, along.y)] {
            if along.abs() < 1e-9 {
                if from.abs() > 1.0 {
                    return None;
                }
                continue;
            }
            let (a, b) = ((-1.0 - from) / along, (1.0 - from) / along);
            enter = enter.max(a.min(b));
            leave = leave.min(a.max(b));
        }
        if self.half {
            // The side from one corner to the other: x + y is 0 there.
            let (from, along) = (from.x + from.y, along.x + along.y);
            match along.abs() < 1e-9 {
                true if from > 0.0 => return None,
                true => {}
                false if along > 0.0 => leave = leave.min(-from / along),
                false => enter = enter.max(-from / along),
            }
        }
        (enter <= leave).then_some((enter, leave))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transform::GlobalTransform;

    fn scene(light: Light2d, turn: f32) -> Shown {
        let mut world = World::new();
        let turned = Mat4::from_rotation_z(turn);
        world.spawn((light, GlobalTransform(turned)));
        // Two boxes that touch and a ball behind them, to the right.
        for (x, round) in [(3.0, false), (4.0, false), (7.0, true)] {
            world.spawn((
                Shadow2d {
                    size: Some(Vec2::ONE),
                    round,
                    ..Default::default()
                },
                GlobalTransform(Mat4::from_translation(Vec3::new(x, 0.0, 0.0))),
            ));
        }
        Lights2d::collect(&mut world).seen_from(Vec2::ZERO, 10.0, &mut KeptRays::default())
    }

    #[test]
    fn rays_of_a_lamp_stop_at_the_first_thing() {
        let shown = scene(Light2d::default(), 0.0);
        assert_eq!((shown.count, shown.rays.len()), (1, RAYS));
        let right = shown.rays[RAYS / 2];
        assert!((right.x - 2.5).abs() < 0.01, "{right}");
        assert!((right.y - 4.5).abs() < 0.01, "{right}");
        // Nothing is on the other side.
        assert!(shown.rays[0].x > 6.0);
        assert!(shown.rays[RAYS / 4].x > 6.0);
    }

    #[test]
    fn a_sun_shines_the_way_it_is_turned() {
        let sun = Light2d {
            kind: Light2dKind::Sun,
            ..Default::default()
        };
        // Down is to the right after a quarter turn against the clock.
        let shown = scene(sun, PI / 2.0);
        let middle = shown.rays[RAYS / 2];
        assert!((middle.x - 16.0 - 2.5).abs() < 0.01, "{middle}");
        assert!((middle.y - 16.0 - 4.5).abs() < 0.01, "{middle}");
    }

    #[test]
    fn lights_are_followed_again_only_when_something_moved() {
        let mut world = World::new();
        world.spawn((Light2d::default(), GlobalTransform(Mat4::IDENTITY)));
        let place = |x| GlobalTransform(Mat4::from_translation(Vec3::new(x, 0.0, 0.0)));
        let wall = world.spawn((Shadow2d::default(), place(3.0))).id();
        let mut kept = KeptRays::default();
        let mut look = |world: &mut World| {
            kept.next_picture();
            let shown = Lights2d::collect(world).seen_from(Vec2::ZERO, 10.0, &mut kept);
            (
                shown.rays[RAYS / 2].x,
                kept.0.keys().copied().collect::<Vec<_>>(),
            )
        };
        let first = look(&mut world);
        assert_eq!(look(&mut world), first);
        world.entity_mut(wall).insert(place(4.0));
        let moved = look(&mut world);
        assert!((first.0 - 2.5).abs() < 0.01 && (moved.0 - 3.5).abs() < 0.01);
        // What is not needed any more goes with the picture after.
        assert_eq!((moved.1.len(), look(&mut world).1.len()), (2, 1));
    }

    #[test]
    fn scenes_without_lights_stay_as_they_are() {
        let shown = Lights2d::collect(&mut World::new()).seen_from(
            Vec2::ZERO,
            10.0,
            &mut KeptRays::default(),
        );
        assert_eq!(shown.ambient, Vec4::ZERO);
        assert_eq!(shown.count, 0);
    }
}
