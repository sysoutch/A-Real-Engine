//! Lets many lamps shine at once. The space around a camera is cut into slices
//! along each of the three axes of the world, and every slice knows which lamps
//! reach into it. A place looks up its three slices, and only the lamps that
//! are in all of them can shine on it.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, UVec4, Vec3, Vec4};

use super::culling::Frustum;
use super::gpu::Lamp;

/// So many lamps can shine in one picture. Also in `shaders/lamps.wgsl`.
///
/// Together with the slices this fills the 16 KB that every browser allows.
pub(super) const MAX_LAMPS: usize = 256;
/// Slices along each axis. Also in `shaders/lamps.wgsl`.
const SLICES: usize = 40;
/// Half of the slices lie within this many meters of the camera, the others
/// get wider and reach as far as one likes. Also in `shaders/lamps.wgsl`.
const NEAR: f32 = 30.0;
/// Bits for all lamps, in groups of 128.
const GROUPS: usize = MAX_LAMPS / 128;
const SMALLEST_RANGE: f32 = 0.01;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct LampUniform {
    position_range: Vec4,
    color: Vec4,
    aim: Vec4,
}

/// What the shaders read about lamps.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct LampsUniform {
    lamps: [LampUniform; MAX_LAMPS],
    slices: [[[UVec4; GROUPS]; SLICES]; 3],
}

impl LampsUniform {
    /// The lamps that reach into the picture, and how many there are. If they
    /// are too many, the nearest. Gives nothing if no lamp does.
    pub fn new(lamps: &[Lamp], camera: Vec3, clip: Mat4) -> Option<(Box<Self>, usize)> {
        let frustum = Frustum::new(clip);
        let mut shown: Vec<&Lamp> = lamps
            .iter()
            .filter(|(light, position, _)| {
                light.intensity != 0.0 && frustum.touches(*position, light.range)
            })
            .collect();
        if shown.is_empty() {
            return None;
        }
        // By how far away the edge of their light is.
        let away = |lamp: &Lamp| lamp.1.distance(camera) - lamp.0.range;
        if shown.len() > MAX_LAMPS {
            shown.select_nth_unstable_by(MAX_LAMPS, |a, b| away(a).total_cmp(&away(b)));
            shown.truncate(MAX_LAMPS);
        }

        let mut all: Box<Self> = Box::new(Self::zeroed());
        for (index, (light, position, cone)) in shown.iter().enumerate() {
            let range = light.range.max(SMALLEST_RANGE);
            let color = light.color * light.intensity;
            // Without a cone, every way is inside.
            let (color, aim) = match cone {
                Some((ahead, cone)) => {
                    let (inner, outer) = cone.cosines();
                    (color.extend(inner), ahead.extend(outer))
                }
                None => (color.extend(-1.5), Vec4::new(0.0, 0.0, 0.0, -2.0)),
            };
            all.lamps[index] = LampUniform {
                position_range: position.extend(range),
                color,
                aim,
            };
            let (group, word, bit) = (index / 128, index / 32 % 4, index % 32);
            for axis in 0..3 {
                let middle = position[axis] - camera[axis];
                let (first, last) = (slice_of(middle - range), slice_of(middle + range));
                for slice in all.slices[axis].iter_mut().take(last + 1).skip(first) {
                    slice[group][word] |= 1 << bit;
                }
            }
        }
        Some((all, shown.len()))
    }

    /// The lamps that a place looks at, as the shaders find them.
    #[cfg(test)]
    fn at(&self, offset: Vec3) -> Vec<usize> {
        let slices: [_; 3] = std::array::from_fn(|axis| self.slices[axis][slice_of(offset[axis])]);
        (0..MAX_LAMPS)
            .filter(|index| {
                let has = |slice: &[UVec4; GROUPS]| {
                    slice[index / 128][index / 32 % 4] >> (index % 32) & 1 == 1
                };
                slices.iter().all(has)
            })
            .collect()
    }
}

/// Which slice something is in that lies this far from the camera along one
/// axis. Also in `shaders/lamps.wgsl`.
fn slice_of(offset: f32) -> usize {
    let share = offset / (offset.abs() + NEAR) * 0.5 + 0.5;
    ((share * SLICES as f32) as usize).min(SLICES - 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prelude::*;

    fn lamp(position: Vec3, range: f32) -> Lamp {
        let light = PointLight {
            range,
            ..PointLight::default()
        };
        (light, position, None)
    }

    fn view(camera: Vec3) -> Mat4 {
        let (near, far) = (0.1, 1000.0);
        let transform = Transform::from_translation(camera);
        let camera = Camera {
            projection: Projection::Perspective {
                fov_y: 1.2,
                near,
                far,
            },
            ..Camera::perspective()
        };
        camera.matrix(1.5) * transform.matrix().inverse()
    }

    #[test]
    fn browsers_have_room_for_the_lamps() {
        assert!(size_of::<LampsUniform>() <= 16 * 1024);
    }

    #[test]
    fn a_place_finds_all_lamps_that_reach_it_and_few_others() {
        let camera = Vec3::new(120.0, 3.0, -40.0);
        let mut lamps = Vec::new();
        for x in 0..15 {
            for z in 0..15 {
                let offset = Vec3::new(x as f32 * 9.0 - 63.0, 2.0, -5.0 - z as f32 * 9.0);
                lamps.push(lamp(camera + offset, 7.0));
            }
        }
        let (all, count) = LampsUniform::new(&lamps, camera, view(camera)).unwrap();
        assert!(count > 100, "{count}");
        let (mut looked, mut places) = (0, 0);
        for x in -30..30 {
            for z in 1..60 {
                let offset = Vec3::new(x as f32 * 1.7, -3.0, z as f32 * -1.9);
                let found = all.at(offset);
                for (index, lamp) in all.lamps[..count].iter().enumerate() {
                    let near = lamp.position_range.truncate().distance(camera + offset);
                    assert!(near > lamp.position_range.w || found.contains(&index));
                }
                looked += found.len();
                places += 1;
            }
        }
        let each = looked as f32 / places as f32;
        assert!(each < 12.0, "{each} of {count} lamps for a place");
    }

    #[test]
    fn lamps_out_of_sight_leave_their_room_to_others() {
        let camera = Vec3::ZERO;
        let mut lamps = vec![lamp(Vec3::new(0.0, 0.0, 50.0), 10.0); MAX_LAMPS];
        assert!(LampsUniform::new(&lamps, camera, view(camera)).is_none());
        lamps.push(lamp(Vec3::new(0.0, 0.0, -80.0), 10.0));
        let (all, count) = LampsUniform::new(&lamps, camera, view(camera)).unwrap();
        assert_eq!((count, all.lamps[0].position_range.z), (1, -80.0));
        // More than fit: the nearest stay.
        lamps.extend((0..MAX_LAMPS).map(|_| lamp(Vec3::new(0.0, 0.0, -20.0), 5.0)));
        let (all, count) = LampsUniform::new(&lamps, camera, view(camera)).unwrap();
        assert_eq!(count, MAX_LAMPS);
        assert!(all.lamps.iter().all(|lamp| lamp.position_range.z == -20.0));
    }
}
