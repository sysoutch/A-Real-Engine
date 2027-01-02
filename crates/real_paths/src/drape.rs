//! The ground below a path, and cutting pieces out of it. A path that is cut
//! out of the ground's own triangles lies on it everywhere, also on large
//! facets, where a ribbon would go through every ridge.

use std::collections::{HashMap, HashSet};

use real_engine::prelude::*;

/// Triangles are sorted into squares of this many meters.
const SQUARE: f32 = 2.0;
/// The ground has to be this close above or below the line of a path.
const REACH: f32 = 8.0;
/// Of two grounds this close to each other, only the upper one is seen.
const COVERS: f32 = 0.6;
/// Steeper sides carry no path.
const STEEPEST: f32 = 0.35;

type Square = (i32, i32);

/// The squares that a path goes through. Nothing else of the ground matters.
#[derive(Default)]
pub struct Reach {
    squares: HashSet<Square>,
    low: Vec2,
    high: Vec2,
}

fn square(at: Vec2) -> Square {
    let at = (at / SQUARE).floor();
    (at.x as i32, at.y as i32)
}

impl Reach {
    pub fn new(line: &[Vec2], beside: f32) -> Self {
        let mut reach = Self {
            low: Vec2::INFINITY,
            high: Vec2::NEG_INFINITY,
            ..Self::default()
        };
        for &place in line {
            let (low, high) = (place - beside, place + beside);
            reach.low = reach.low.min(low);
            reach.high = reach.high.max(high);
            let (from, to) = (square(low), square(high));
            for x in from.0..=to.0 {
                reach.squares.extend((from.1..=to.1).map(|z| (x, z)));
            }
        }
        reach
    }

    /// Whether a box in the world is over or under any of it.
    pub fn touches(&self, low: Vec3, high: Vec3) -> bool {
        low.x <= self.high.x && high.x >= self.low.x && low.z <= self.high.y && high.z >= self.low.y
    }
}

#[derive(Clone, Copy)]
struct Corner {
    at: Vec3,
    normal: Vec3,
}

#[derive(Default)]
pub struct Ground {
    triangles: Vec<[Corner; 3]>,
    squares: HashMap<Square, Vec<u32>>,
}

fn flat(at: Vec3) -> Vec2 {
    Vec2::new(at.x, at.z)
}

/// Twice the area of a triangle seen from above. The sign tells which way
/// around it goes.
fn turn(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b - a).perp_dot(c - a)
}

impl Ground {
    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    pub fn add(&mut self, mesh: &Mesh, matrix: Mat4, reach: &Reach) {
        let turned = matrix.inverse().transpose();
        for three in mesh.indices.as_chunks::<3>().0 {
            let vertices = [0, 1, 2].map(|index| mesh.vertices[three[index] as usize]);
            let places = vertices.map(|it| matrix.transform_point3(Vec3::from(it.position)));
            let low = places[0].min(places[1]).min(places[2]);
            let high = places[0].max(places[1]).max(places[2]);
            if !reach.touches(low, high) {
                continue;
            }
            let normals = vertices.map(|it| {
                let normal = turned.transform_vector3(Vec3::from(it.normal));
                normal.normalize_or(Vec3::Y)
            });
            let face = (places[1] - places[0]).cross(places[2] - places[0]);
            let up = normals[0] + normals[1] + normals[2];
            if up.y <= 0.0 || face.y.abs() < face.length() * STEEPEST {
                continue;
            }
            let index = self.triangles.len() as u32;
            let (from, to) = (
                square(flat(low).max(reach.low)),
                square(flat(high).min(reach.high)),
            );
            let mut used = false;
            for x in from.0..=to.0 {
                for z in from.1..=to.1 {
                    if reach.squares.contains(&(x, z)) {
                        self.squares.entry((x, z)).or_default().push(index);
                        used = true;
                    }
                }
            }
            if used {
                self.triangles.push([0, 1, 2].map(|corner| Corner {
                    at: places[corner],
                    normal: normals[corner],
                }));
            }
        }
    }

    /// The height of the ground at a place, of several the one next to `near`.
    pub fn height(&self, at: Vec2, near: f32) -> Option<f32> {
        let mut heights: Vec<f32> = Vec::new();
        for &index in self.squares.get(&square(at))? {
            let [a, b, c] = self.triangles[index as usize].map(|corner| corner.at);
            let whole = turn(flat(a), flat(b), flat(c));
            if whole.abs() < 1e-9 {
                continue;
            }
            let u = turn(flat(a), at, flat(c)) / whole;
            let v = turn(flat(a), flat(b), at) / whole;
            if u >= -1e-4 && v >= -1e-4 && u + v <= 1.0002 {
                heights.push(a.y + (b.y - a.y) * u + (c.y - a.y) * v);
            }
        }
        let away = |height: &f32| (height - near).abs();
        let next = heights
            .iter()
            .copied()
            .filter(|height| away(height) < REACH)
            .min_by(|a, b| away(a).total_cmp(&away(b)))?;
        heights
            .into_iter()
            .filter(|height| (0.0..COVERS).contains(&(height - next)))
            .max_by(f32::total_cmp)
    }

    /// Cuts the area inside of `outline`, which bulges everywhere, out of the
    /// ground. `piece` gets the corners of each part with their normals.
    pub fn cut(&self, outline: &[Vec2], near: f32, mut piece: impl FnMut(&[(Vec3, Vec3)])) {
        let low = outline.iter().copied().fold(Vec2::INFINITY, Vec2::min);
        let high = outline.iter().copied().fold(Vec2::NEG_INFINITY, Vec2::max);
        if !low.is_finite() || !high.is_finite() {
            return;
        }
        let (from, to) = (square(low), square(high));
        let mut found: Vec<u32> = Vec::new();
        for x in from.0..=to.0 {
            for z in from.1..=to.1 {
                found.extend(self.squares.get(&(x, z)).into_iter().flatten());
            }
        }
        found.sort_unstable();
        found.dedup();
        let area: f32 = (1..outline.len().saturating_sub(1))
            .map(|at| turn(outline[0], outline[at], outline[at + 1]))
            .sum();
        let mut left: Vec<Corner> = Vec::new();
        let mut next: Vec<Corner> = Vec::new();
        for index in found {
            left.clear();
            left.extend(self.triangles[index as usize]);
            for (side, &a) in outline.iter().enumerate() {
                let b = outline[(side + 1) % outline.len()];
                let inside = |corner: &Corner| turn(a, b, flat(corner.at)) * area.signum();
                next.clear();
                for (at, corner) in left.iter().enumerate() {
                    let other = &left[(at + 1) % left.len()];
                    let (here, there) = (inside(corner), inside(other));
                    if here >= 0.0 {
                        next.push(*corner);
                    }
                    if (here > 0.0 && there < 0.0) || (here < 0.0 && there > 0.0) {
                        let part = here / (here - there);
                        next.push(Corner {
                            at: corner.at.lerp(other.at, part),
                            normal: corner.normal.lerp(other.normal, part),
                        });
                    }
                }
                std::mem::swap(&mut left, &mut next);
                if left.len() < 3 {
                    break;
                }
            }
            if left.len() < 3 {
                continue;
            }
            let size: f32 = (1..left.len() - 1)
                .map(|at| turn(flat(left[0].at), flat(left[at].at), flat(left[at + 1].at)))
                .sum();
            if size.abs() < 1e-5 {
                continue;
            }
            // What lies below something else is not the ground of this path.
            let middle = left.iter().map(|corner| corner.at).sum::<Vec3>() / left.len() as f32;
            let top = self.height(flat(middle), near);
            if top.is_none_or(|top| (top - middle.y).abs() > 0.02) {
                continue;
            }
            // Seen from above they all go the same way around.
            if size > 0.0 {
                left.reverse();
            }
            let corners: Vec<(Vec3, Vec3)> = left
                .iter()
                .map(|corner| (corner.at, corner.normal.normalize_or(Vec3::Y)))
                .collect();
            piece(&corners);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_is_as_large_as_its_outline_and_lies_on_the_ground() {
        let hill = |x: f32, z: f32| (x * 0.7).sin() * 0.8 + z * 0.1;
        let mesh = Mesh::terrain(20.0, 9, hill);
        let outline = [
            Vec2::new(-3.3, -1.0),
            Vec2::new(2.9, -1.4),
            Vec2::new(3.4, 1.2),
            Vec2::new(-3.0, 0.9),
        ];
        let line: Vec<Vec2> = (-8..=8).map(|x| Vec2::new(x as f32 * 0.5, 0.0)).collect();
        let reach = Reach::new(&line, 2.0);
        let mut ground = Ground::default();
        ground.add(&mesh, Mat4::IDENTITY, &reach);
        // Another floor far below does not matter.
        ground.add(&mesh, Mat4::from_translation(Vec3::Y * -5.0), &reach);
        let mut area = 0.0;
        ground.cut(&outline, 0.0, |corners| {
            for at in 1..corners.len() - 1 {
                let [a, b, c] = [0, at, at + 1].map(|index| corners[index].0);
                assert!((b - a).cross(c - a).y >= 0.0, "it shows its back");
                area += turn(flat(a), flat(b), flat(c)).abs() * 0.5;
            }
            for (at, _) in corners {
                let height = ground.height(flat(*at), 0.0).unwrap();
                assert!((height - at.y).abs() < 0.01);
            }
        });
        let wanted = (turn(outline[0], outline[1], outline[2])
            + turn(outline[0], outline[2], outline[3]))
        .abs()
            * 0.5;
        assert!((area - wanted).abs() < 0.05, "{area} instead of {wanted}");
    }
}
