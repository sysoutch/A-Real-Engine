//! True mirror images in flat things, such as polished floors: the scene is drawn
//! again from behind the largest one. The picture on the screen never holds what
//! a mirror shows of the far sides of things, so looking there is not enough.

use std::collections::HashMap;

use glam::{Mat3, Mat4, Vec2, Vec3, Vec4, Vec4Swizzles};

use super::mesh::Mesh;
use super::scene::Camera;

/// Larger meshes are rarely flat, and take long to look at.
const MOST_TRIANGLES: usize = 20_000;
/// The share of a mesh that one flat side of it needs.
const LEAST_SHARE: f32 = 0.05;
/// How many flat sides of one mesh are looked at.
const MOST_SIDES: usize = 8;
/// The share of the picture that a mirror needs to get its own image.
const LEAST_SEEN: f32 = 0.01;
/// How much better another mirror has to be to replace the one of the last
/// picture, so that two of the same size do not take turns.
const STAYS: f32 = 1.5;
/// How far above a mirror its image begins, in meters.
const ABOVE: f32 = 0.002;

/// All triangles of a mesh that lie in one plane.
#[derive(Debug, Clone, Copy)]
pub(super) struct Flat {
    /// Where it faces, as long as it is large.
    area: Vec3,
    /// Opposite corners of the box around it.
    low: Vec3,
    high: Vec3,
}

/// The largest flat sides of a mesh.
pub(super) fn flat_sides(mesh: &Mesh) -> Vec<Flat> {
    if mesh.indices.len() / 3 > MOST_TRIANGLES || mesh.skin.is_some() {
        return Vec::new();
    }
    let corner = |index: u32| {
        let vertex = mesh.vertices.get(index as usize);
        vertex.map(|vertex| Vec3::from(vertex.position))
    };
    let mut low = Vec3::splat(f32::MAX);
    let mut high = Vec3::splat(f32::MIN);
    for vertex in &mesh.vertices {
        low = low.min(vertex.position.into());
        high = high.max(vertex.position.into());
    }
    let size = (high - low).max_element().max(0.000_01);
    let mut whole = 0.0;
    let mut sides: HashMap<[i32; 4], Flat> = HashMap::new();
    for triangle in mesh.indices.as_chunks::<3>().0 {
        let [Some(a), Some(b), Some(c)] = [0, 1, 2].map(|k| corner(triangle[k])) else {
            return Vec::new();
        };
        let area = (b - a).cross(c - a) * 0.5;
        let normal = area.normalize_or_zero();
        whole += area.length();
        let turned = (normal * 100.0).round().as_ivec3();
        let height = (normal.dot(a - low) / size * 500.0).round() as i32;
        let side = sides
            .entry([turned.x, turned.y, turned.z, height])
            .or_insert(Flat {
                area: Vec3::ZERO,
                low: a,
                high: a,
            });
        side.area += area;
        side.low = side.low.min(a.min(b).min(c));
        side.high = side.high.max(a.max(b).max(c));
    }
    let mut sides: Vec<Flat> = sides.into_values().collect();
    sides.retain(|side| side.area.length() >= whole * LEAST_SHARE && whole > 0.0);
    sides.sort_by(|a, b| b.area.length().total_cmp(&a.area.length()));
    sides.truncate(MOST_SIDES);
    sides
}

/// All of a mesh as one flat side that faces up, for water.
pub(super) fn whole_side(mesh: &Mesh) -> Option<Flat> {
    let mut places = mesh
        .vertices
        .iter()
        .map(|vertex| Vec3::from(vertex.position));
    let first = places.next()?;
    let (low, high) = places.fold((first, first), |(low, high), place| {
        (low.min(place), high.max(place))
    });
    let size = high - low;
    Some(Flat {
        area: Vec3::Y * size.x * size.z,
        low,
        high,
    })
}

/// A flat mirror in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Mirror {
    /// Where it faces, and how far it is from the middle of the world.
    pub plane: Vec4,
    /// The part of the picture it can cover, from -1 to 1.
    pub low: Vec2,
    pub high: Vec2,
    /// How high its waves are, in meters, if it is water.
    pub waves: Option<f32>,
    /// How much it is worth.
    score: f32,
}

impl Mirror {
    /// What a side of a thing is in the picture, by what it is worth and how high
    /// its waves are. Nothing if it faces away or is hardly seen.
    pub fn new(
        flat: &Flat,
        model: Mat4,
        sight: Mat4,
        eye: Vec3,
        (worth, waves): (f32, Option<f32>),
    ) -> Option<Self> {
        let turn = Mat3::from_mat4(model);
        let normal = (turn.inverse().transpose() * flat.area).normalize_or_zero();
        let middle = model.transform_point3((flat.low + flat.high) * 0.5);
        let plane = normal.extend(-normal.dot(middle));
        if !plane.is_finite() || normal == Vec3::ZERO || plane.dot(eye.extend(1.0)) <= 0.01 {
            return None;
        }
        let mut low = Vec2::splat(f32::MAX);
        let mut high = Vec2::splat(f32::MIN);
        for k in 0..8 {
            let pick = |bit: usize, a: f32, b: f32| if k >> bit & 1 == 0 { a } else { b };
            let corner = Vec3::new(
                pick(0, flat.low.x, flat.high.x),
                pick(1, flat.low.y, flat.high.y),
                pick(2, flat.low.z, flat.high.z),
            );
            let seen = sight * model * corner.extend(1.0);
            // Goes past the camera, so it can be anywhere.
            if seen.w <= 0.01 {
                (low, high) = (Vec2::NEG_ONE, Vec2::ONE);
                break;
            }
            low = low.min(seen.xy() / seen.w);
            high = high.max(seen.xy() / seen.w);
        }
        let (low, high) = (low.max(Vec2::NEG_ONE), high.min(Vec2::ONE));
        let mirror = Self {
            plane,
            low,
            high,
            waves,
            score: 0.0,
        };
        let share = mirror.share();
        (share >= LEAST_SEEN).then_some(Self {
            score: share * worth,
            ..mirror
        })
    }

    fn share(&self) -> f32 {
        let size = (self.high - self.low).max(Vec2::ZERO);
        size.x * size.y * 0.25
    }

    pub fn is_same(&self, other: &Self) -> bool {
        self.plane.xyz().dot(other.plane.xyz()) > 0.9999
            && (self.plane.w - other.plane.w).abs() < 0.01
    }

    /// The best one. Tiles of one floor count together.
    pub fn best(all: impl Iterator<Item = Self>, last: Option<&Self>) -> Option<Self> {
        let mut mirrors: Vec<Self> = Vec::new();
        for one in all {
            match mirrors.iter_mut().find(|other| other.is_same(&one)) {
                Some(other) => {
                    other.low = other.low.min(one.low);
                    other.high = other.high.max(one.high);
                    other.score += one.score;
                }
                None => mirrors.push(one),
            }
        }
        for mirror in &mut mirrors {
            if last.is_some_and(|last| last.is_same(mirror)) {
                mirror.score *= STAYS;
            }
        }
        mirrors
            .into_iter()
            .max_by(|a, b| a.score.total_cmp(&b.score))
    }

    /// The camera behind the mirror. Its picture is not turned around like in a
    /// mirror: left and right have to be exchanged when it is shown.
    pub fn eye(&self, camera: Camera, place: Mat4) -> (Camera, Mat4) {
        let normal = self.plane.xyz();
        let turned = |way: Vec4| (way.xyz() - normal * 2.0 * normal.dot(way.xyz())).extend(0.0);
        let from = place.w_axis.xyz();
        let behind = from - normal * 2.0 * (normal.dot(from) + self.plane.w);
        let place = Mat4::from_cols(
            -turned(place.x_axis),
            turned(place.y_axis),
            turned(place.z_axis),
            behind.extend(1.0),
        );
        let near_plane = Some(normal.extend(self.plane.w - ABOVE + self.waves.unwrap_or(0.0)));
        let camera = Camera {
            near_plane,
            ..camera
        };
        (camera, place)
    }

    /// The part of an image of this size that can be seen: left, top, width and
    /// height, with some room for bumps.
    pub fn area(&self, size: (u32, u32)) -> (u32, u32, u32, u32) {
        let size = Vec2::new(size.0 as f32, size.1 as f32);
        let room = Vec2::splat(0.06);
        // Exchanged left and right, and Y goes down.
        let low = Vec2::new(-self.high.x, -self.high.y) - room;
        let high = Vec2::new(-self.low.x, -self.low.y) + room;
        let low = ((low * 0.5 + 0.5) * size).floor().clamp(Vec2::ZERO, size);
        let high = ((high * 0.5 + 0.5) * size).ceil().clamp(Vec2::ZERO, size);
        let wide = (high - low).max(Vec2::ZERO);
        (low.x as u32, low.y as u32, wide.x as u32, wide.y as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(flat: &Flat, from: Vec3) -> Option<Mirror> {
        let place = glam::camera::rh::view::look_at_mat4(from, Vec3::ZERO, Vec3::Y).inverse();
        let sight = Camera::perspective().sight(1.5, place);
        Mirror::new(flat, Mat4::IDENTITY, sight, from, (1.0, None))
    }

    #[test]
    fn only_flat_things_have_flat_sides() {
        let slab = Mesh::cuboid(Vec3::new(4.0, 0.2, 4.0));
        let sides = flat_sides(&slab);
        // The rims are too small.
        assert_eq!(sides.len(), 2);
        assert!(flat_sides(&Mesh::sphere(1.0)).is_empty());
        let from = Vec3::new(1.0, 3.0, 5.0);
        let mirrors: Vec<_> = sides.iter().filter_map(|side| seen(side, from)).collect();
        assert_eq!(mirrors.len(), 1);
        let plane = mirrors[0].plane;
        assert!(plane.distance(Vec4::new(0.0, 1.0, 0.0, -0.1)) < 0.0001);
    }

    #[test]
    fn the_camera_behind_the_mirror_sees_the_same_places_the_other_way_around() {
        let from = Vec3::new(1.0, 3.0, 5.0);
        let sides = flat_sides(&Mesh::plane(4.0, 1));
        let mirror = seen(&sides[0], from).unwrap();
        let place = glam::camera::rh::view::look_at_mat4(from, Vec3::ZERO, Vec3::Y).inverse();
        let (camera, behind) = mirror.eye(Camera::perspective(), place);
        assert!(behind.determinant() > 0.0 && behind.w_axis.y < 0.0);
        let at = Vec4::new(0.7, 0.0, -0.4, 1.0);
        let on = |sight: Mat4, at: Vec4| {
            let seen = sight * at;
            seen.xyz() / seen.w
        };
        let there = on(Camera::perspective().sight(1.5, place), at);
        let mirrored = on(camera.sight(1.5, behind), at);
        assert!((there.x + mirrored.x).abs() < 0.0001 && (there.y - mirrored.y).abs() < 0.0001);
        // What is below it is cut off.
        assert!(on(camera.sight(1.5, behind), at - Vec4::Y * 0.1).z < 0.0);
        assert!(on(camera.sight(1.5, behind), at + Vec4::Y * 0.1).z > 0.0);
    }

    #[test]
    fn tiles_count_together_and_the_last_one_stays() {
        let tile = |height: f32, score: f32| Mirror {
            plane: Vec4::new(0.0, 1.0, 0.0, -height),
            low: Vec2::ZERO,
            high: Vec2::ONE,
            waves: None,
            score,
        };
        let tiles = [tile(0.0, 0.2), tile(1.0, 0.3), tile(0.0, 0.2)];
        let best = Mirror::best(tiles.into_iter(), None).unwrap();
        assert_eq!(best.plane.w, 0.0);
        let best = Mirror::best(tiles.into_iter(), Some(&tile(1.0, 0.0))).unwrap();
        assert_eq!(best.plane.w, -1.0);
    }
}
