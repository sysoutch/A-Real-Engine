//! What stands in the way, as triangles.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use real_engine::glam::{Mat4, Vec3};

/// Triangles that several solids can share. They face outwards, counted
/// against the clock.
#[derive(Debug, Default)]
pub struct Shape {
    points: Vec<Vec3>,
    triangles: Vec<[u32; 3]>,
    low: Vec3,
    high: Vec3,
}

impl Shape {
    pub fn new(points: Vec<Vec3>, mut triangles: Vec<[u32; 3]>) -> Self {
        let usable = |index: &u32| points.get(*index as usize).is_some_and(|p| p.is_finite());
        triangles.retain(|triangle| triangle.iter().all(usable));
        let used = triangles.iter().flatten().map(|&i| points[i as usize]);
        let (low, high) = used.fold((Vec3::MAX, Vec3::MIN), |(low, high), point| {
            (low.min(point), high.max(point))
        });
        Self {
            points,
            triangles,
            low,
            high,
        }
    }

    /// A box around its own middle.
    pub fn cuboid(size: Vec3) -> Self {
        let half = size * 0.5;
        let corner = |index: usize| {
            let side = |bit: usize| if index >> bit & 1 == 0 { -1.0 } else { 1.0 };
            half * Vec3::new(side(0), side(1), side(2))
        };
        let triangles = vec![
            [0, 2, 3],
            [0, 3, 1],
            [4, 5, 7],
            [4, 7, 6],
            [0, 1, 5],
            [0, 5, 4],
            [2, 6, 7],
            [2, 7, 3],
            [0, 4, 6],
            [0, 6, 2],
            [1, 3, 7],
            [1, 7, 5],
        ];
        Self::new((0..8).map(corner).collect(), triangles)
    }

    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    /// How many triangles it has.
    pub fn len(&self) -> usize {
        self.triangles.len()
    }

    /// The two corners of the box around it, if there is anything.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        (!self.is_empty()).then_some((self.low, self.high))
    }

    /// The box around all triangles that only one of the two has.
    pub fn difference(&self, other: &Self) -> Option<(Vec3, Vec3)> {
        type Key = [[u32; 3]; 3];
        let key = |shape: &Self, triangle: &[u32; 3]| -> Key {
            let bits = |index| shape.points[index as usize].to_array().map(f32::to_bits);
            let mut key = triangle.map(bits);
            // The same triangle can begin with another corner.
            let first = (0..3).min_by_key(|index| key[*index]).unwrap_or(0);
            key.rotate_left(first);
            key
        };
        let mut counts: HashMap<Key, i32> = HashMap::with_capacity(self.len());
        for (shape, step) in [(self, 1), (other, -1)] {
            for triangle in &shape.triangles {
                *counts.entry(key(shape, triangle)).or_default() += step;
            }
        }
        let changed = counts.into_iter().filter(|(_, count)| *count != 0);
        let points = changed.flat_map(|(key, _)| key.map(|bits| bits.map(f32::from_bits).into()));
        points.fold(None, |around, point: Vec3| {
            let (low, high) = around.unwrap_or((point, point));
            Some((low.min(point), high.max(point)))
        })
    }
}

/// A shape somewhere in the world.
#[derive(Debug, Clone)]
pub struct Solid {
    pub shape: Arc<Shape>,
    pub place: Mat4,
}

/// A triangle as the builder of tiles needs it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Triangle {
    pub corners: [Vec3; 3],
    /// How much it faces up: 1 is a floor, 0 a wall and -1 a ceiling.
    pub up: f32,
    /// Belongs to something that is closed all around, so that there is an
    /// inside where nobody can be.
    pub closed: bool,
}

/// A solid with its place in the world worked in. That takes a while for large
/// ones, so whoever needs it first does it, which is not the game's thread.
#[derive(Debug)]
pub(crate) struct Placed {
    solid: Solid,
    flat: bool,
    pub low: Vec3,
    pub high: Vec3,
    ready: OnceLock<Ready>,
}

#[derive(Debug)]
struct Ready {
    triangles: Vec<Triangle>,
    /// Which triangles reach into each square of the ground, for large solids.
    squares: Option<HashMap<(i32, i32), Vec<u32>>>,
}

/// From this many triangles on, a solid gets an index.
const LARGE: usize = 256;
/// The size of a square of that index.
const SQUARE: f32 = 8.0;

fn square(value: f32) -> i32 {
    (value / SQUARE).floor() as i32
}

impl Placed {
    /// `None` if there is nothing of it, or if its place is broken.
    pub fn new(solid: Solid, flat: bool) -> Option<Self> {
        if solid.shape.is_empty() || !solid.place.is_finite() {
            return None;
        }
        let (min, max) = (solid.shape.low, solid.shape.high);
        let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
        for index in 0..8 {
            let pick = |bit: usize| if index >> bit & 1 == 0 { min } else { max };
            let corner = Vec3::new(pick(0).x, pick(1).y, pick(2).z);
            let corner = lay(solid.place.transform_point3(corner), flat);
            low = low.min(corner);
            high = high.max(corner);
        }
        Some(Self {
            solid,
            flat,
            low,
            high,
            ready: OnceLock::new(),
        })
    }

    pub fn solid(&self) -> &Solid {
        &self.solid
    }

    fn ready(&self) -> &Ready {
        self.ready.get_or_init(|| self.prepare())
    }

    fn prepare(&self) -> Ready {
        let shape = &self.solid.shape;
        let place = self.solid.place;
        let points = shape.points.iter();
        let points: Vec<Vec3> = points
            .map(|&point| lay(place.transform_point3(point), self.flat))
            .collect();
        // A mirrored thing has its triangles the wrong way round.
        let mirrored = place.determinant() < 0.0;
        let closed = match self.flat {
            true => vec![false; shape.triangles.len()],
            false => closed(shape),
        };
        let triangles: Vec<Triangle> = shape
            .triangles
            .iter()
            .zip(closed)
            .map(|(&[a, b, c], closed)| {
                let corners = [a, b, c].map(|index| points[index as usize]);
                let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
                let up = normal.normalize_or_zero().y;
                Triangle {
                    corners,
                    up: if mirrored { -up } else { up },
                    closed,
                }
            })
            .collect();
        let squares = (triangles.len() >= LARGE).then(|| {
            let mut squares: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
            for (index, triangle) in triangles.iter().enumerate() {
                let [a, b, c] = triangle.corners;
                let (low, high) = (a.min(b).min(c), a.max(b).max(c));
                for x in square(low.x)..=square(high.x) {
                    for z in square(low.z)..=square(high.z) {
                        squares.entry((x, z)).or_default().push(index as u32);
                    }
                }
            }
            squares
        });
        Ready { triangles, squares }
    }

    /// Calls `visit` once for every triangle that may reach into an area.
    pub fn triangles(&self, low: Vec3, high: Vec3, mut visit: impl FnMut(&Triangle)) {
        let ready = self.ready();
        let Some(squares) = &ready.squares else {
            ready.triangles.iter().for_each(visit);
            return;
        };
        let mut found: Vec<u32> = Vec::new();
        for x in square(low.x)..=square(high.x) {
            for z in square(low.z)..=square(high.z) {
                found.extend(squares.get(&(x, z)).into_iter().flatten());
            }
        }
        found.sort_unstable();
        found.dedup();
        for index in found {
            visit(&ready.triangles[index as usize]);
        }
    }
}

fn lay(place: Vec3, flat: bool) -> Vec3 {
    match flat {
        true => Vec3::new(place.x, 0.0, -place.y),
        false => place,
    }
}

/// Which triangles belong to a part that is closed all around: every edge is
/// used once in each direction.
fn closed(shape: &Shape) -> Vec<bool> {
    // Meshes for drawing have several points at one place.
    let mut known: HashMap<[u32; 3], u32> = HashMap::new();
    let same: Vec<u32> = shape
        .points
        .iter()
        .map(|point| {
            // Adding zero makes -0 and 0 the same.
            let bits = (*point + Vec3::ZERO).to_array().map(f32::to_bits);
            let next = known.len() as u32;
            *known.entry(bits).or_insert(next)
        })
        .collect();
    let mut parts: Vec<u32> = (0..known.len() as u32).collect();
    fn first(parts: &mut [u32], mut point: u32) -> u32 {
        while parts[point as usize] != point {
            let above = parts[parts[point as usize] as usize];
            parts[point as usize] = above;
            point = above;
        }
        point
    }
    let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
    for triangle in &shape.triangles {
        let [a, b, c] = triangle.map(|index| same[index as usize]);
        for (from, to) in [(a, b), (b, c), (c, a)] {
            if from != to {
                let (key, way) = match from < to {
                    true => ((from, to), 1),
                    false => ((to, from), -1),
                };
                *edges.entry(key).or_default() += way;
                let (from, to) = (first(&mut parts, from), first(&mut parts, to));
                parts[from as usize] = to;
            }
        }
    }
    let mut open = vec![false; parts.len()];
    for ((point, _), count) in edges {
        if count != 0 {
            open[first(&mut parts, point) as usize] = true;
        }
    }
    let triangles = shape.triangles.iter();
    triangles
        .map(|triangle| !open[first(&mut parts, same[triangle[0] as usize]) as usize])
        .collect()
}
