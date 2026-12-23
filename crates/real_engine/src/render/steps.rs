//! Simpler versions of a mesh for when it is small on the screen, made by
//! itself. Edges are pulled together one after the other, those first that
//! change the shape least, and each version knows how far its surface moved:
//! it is shown when that is less than about a pixel.
//!
//! The points that are left are points of the full mesh. So all versions share
//! them, and pictures and bones stay right.

use std::collections::HashMap;

use glam::{DMat3, DVec3, Vec3};

use super::Mesh;

/// How many of the triangles each step keeps, at most. Every step in use is a
/// draw call of its own, so there are few.
const KEEPS: [f32; 3] = [0.35, 0.11, 0.035];
/// Meshes outside of this many triangles are always drawn as they are: small
/// ones are quick anyway, and huge ones take too long to simplify.
const WORTH_STEPS: std::ops::Range<usize> = 300..200_000;
/// How far a surface may move on the screen, in pixels, with everything on.
const PIXELS: f32 = 0.75;
/// The largest error of a step, as a part of the size of the mesh. Beyond, it
/// would be a lump.
const LARGEST_ERROR: f64 = 0.04;
/// How much a turned light or another color counts, next to a moved surface.
const LIGHT: f64 = 0.02;

/// Points closer than this part of the size of the mesh are at the same place.
/// The two sides of a seam often differ by a rounding.
const SAME_PLACE: f32 = 1e-5;

/// A simpler version: other triangles of the same points.
pub(super) struct Step {
    pub indices: Vec<u32>,
    /// How far the surface moved, in the units of the mesh.
    pub error: f32,
}

/// Which of the steps fits, by their errors: the last one that moves the
/// surface by less than a pixel or so. `pixels` is how large one unit of the
/// mesh is on the screen, and `reach` how much the quality asks for.
pub(super) fn fitting(errors: &[f32], pixels: f32, reach: f32) -> Option<usize> {
    let allowed = PIXELS / reach;
    errors.iter().rposition(|error| error * pixels <= allowed)
}

/// Sums up planes, to tell how far a place is from all of them.
#[derive(Clone, Copy)]
struct Planes {
    square: DMat3,
    along: DVec3,
    rest: f64,
    weight: f64,
}

impl Planes {
    const NONE: Self = Self {
        square: DMat3::ZERO,
        along: DVec3::ZERO,
        rest: 0.0,
        weight: 0.0,
    };

    fn plane(normal: DVec3, place: DVec3, weight: f64) -> Self {
        let away = -normal.dot(place);
        Self {
            square: DMat3::from_cols(normal * normal.x, normal * normal.y, normal * normal.z)
                * weight,
            along: normal * away * weight,
            rest: away * away * weight,
            weight,
        }
    }

    fn add(&mut self, other: &Self) {
        self.square += other.square;
        self.along += other.along;
        self.rest += other.rest;
        self.weight += other.weight;
    }

    /// The mean of the squared distances.
    fn distance(&self, place: DVec3) -> f64 {
        let sum = place.dot(self.square * place) + 2.0 * self.along.dot(place) + self.rest;
        sum.max(0.0) / self.weight.max(1e-30)
    }
}

/// The same for points at the same place.
fn near(position: [f32; 3], size: f32) -> [i32; 3] {
    position.map(|part| (part / (size * SAME_PLACE)).round() as i32)
}

/// The mesh while it gets simpler.
struct Work {
    /// The light of each point: which way it faces, and its color.
    lights: Vec<(DVec3, DVec3)>,
    /// The number of the place of each point. Points at a seam share theirs.
    place_of: Vec<u32>,
    places: Vec<DVec3>,
    planes: Vec<Planes>,
    triangles: Vec<[u32; 3]>,
}

/// One end of an edge moves to the other.
struct Pull {
    cost: f64,
    from: u32,
    to: u32,
}

impl Work {
    fn new(mesh: &Mesh, size: f32) -> Self {
        let mut numbers = HashMap::with_capacity(mesh.vertices.len());
        let mut places = Vec::new();
        let place_of: Vec<u32> = mesh
            .vertices
            .iter()
            .map(|vertex| {
                *numbers
                    .entry(near(vertex.position, size))
                    .or_insert_with(|| {
                        places.push(Vec3::from(vertex.position).as_dvec3());
                        places.len() as u32 - 1
                    })
            })
            .collect();
        let mut work = Self {
            lights: mesh
                .vertices
                .iter()
                .map(|vertex| {
                    let [red, green, blue, _] = vertex.color.map(|part| part as f64 / 255.0);
                    let normal = Vec3::from(vertex.normal).as_dvec3();
                    (normal, DVec3::new(red, green, blue))
                })
                .collect(),
            planes: vec![Planes::NONE; places.len()],
            place_of,
            places,
            triangles: mesh
                .indices
                .chunks_exact(3)
                .map(|corners| [corners[0], corners[1], corners[2]])
                .collect(),
        };
        work.drop_flat_triangles();
        work.add_planes();
        work
    }

    fn at(&self, triangle: &[u32; 3]) -> [u32; 3] {
        triangle.map(|point| self.place_of[point as usize])
    }

    fn drop_flat_triangles(&mut self) {
        let mut triangles = std::mem::take(&mut self.triangles);
        triangles.retain(|triangle| {
            let [a, b, c] = self.at(triangle);
            a != b && b != c && c != a
        });
        self.triangles = triangles;
    }

    fn add_planes(&mut self) {
        // How many triangles go along an edge each way.
        let mut sides: HashMap<(u32, u32), u32> = HashMap::new();
        for triangle in &self.triangles {
            let [a, b, c] = self.at(triangle);
            for side in [(a, b), (b, c), (c, a)] {
                *sides.entry(side).or_default() += 1;
            }
        }
        // Where the open rim points at each place, and how long it is there.
        let mut corners: HashMap<u32, (DVec3, f64)> = HashMap::new();
        for triangle in &self.triangles {
            let at = self.at(triangle);
            let [a, b, c] = at.map(|place| self.places[place as usize]);
            let across = (b - a).cross(c - a);
            let normal = across.normalize_or_zero();
            let plane = Planes::plane(normal, a, across.length());
            for place in at {
                self.planes[place as usize].add(&plane);
            }
            // An open rim is held by planes that stand on it.
            for (from, to) in [(0, 1), (1, 2), (2, 0)] {
                let (from, to) = (at[from], at[to]);
                if sides.contains_key(&(to, from)) {
                    continue;
                }
                let start = self.places[from as usize];
                let side = self.places[to as usize] - start;
                let upright = side.cross(normal).normalize_or_zero();
                let plane = Planes::plane(upright, start, side.length_squared() * 4.0);
                self.planes[from as usize].add(&plane);
                self.planes[to as usize].add(&plane);
                let along = side.normalize_or_zero();
                for (place, out) in [(from, -along), (to, along)] {
                    let corner = corners.entry(place).or_default();
                    corner.0 += out;
                    corner.1 += side.length_squared();
                }
            }
        }
        // The tip of a leaf could still slide back between its two rims, until
        // the leaf is gone. A plane across the tip holds it, the more the
        // sharper it is.
        for (place, (out, length)) in corners {
            let plane = Planes::plane(
                out.normalize_or_zero(),
                self.places[place as usize],
                length * out.length() * 8.0,
            );
            self.planes[place as usize].add(&plane);
        }
    }

    /// Pulls edges that do not touch each other, the cheapest ones, on the way
    /// to so many triangles. Gives the largest squared error, or nothing if no
    /// edge is left that may be pulled.
    fn round(&mut self, wanted: usize, limit: f64) -> Option<f64> {
        let mut worst = 0.0f64;
        let (starts, around) = self.neighbors();
        let of = |place: u32| {
            &around[starts[place as usize] as usize..starts[place as usize + 1] as usize]
        };
        let mut pulls = self.pulls(limit);
        pulls.sort_unstable_by(|a, b| {
            (a.cost.total_cmp(&b.cost)).then((a.from, a.to).cmp(&(b.from, b.to)))
        });
        // Cheap ones only, or a round would take what the next has
        // cheaper.
        let excess = (self.triangles.len() - wanted) / 2 + 1;
        let last = pulls.get((pulls.len() / 3).max(excess.min(64)));
        let round = last.map_or(limit, |pull| pull.cost.max(1e-18) * 1.5);
        let mut touched = vec![false; self.places.len()];
        let mut becomes: Vec<u32> = (0..self.place_of.len() as u32).collect();
        let mut pulled = 0;
        for pull in pulls {
            if pull.cost > round || pulled >= excess {
                break;
            }
            if touched[pull.from as usize] || touched[pull.to as usize] {
                continue;
            }
            let Some(moves) = self.moves(&pull, of(pull.from), of(pull.to)) else {
                continue;
            };
            for (from, to) in moves {
                becomes[from as usize] = to;
            }
            for &triangle in of(pull.from) {
                for place in self.at(&self.triangles[triangle as usize]) {
                    touched[place as usize] = true;
                }
            }
            let moved = self.planes[pull.from as usize];
            self.planes[pull.to as usize].add(&moved);
            worst = worst.max(pull.cost);
            pulled += 1;
        }
        if pulled == 0 {
            return None;
        }
        for triangle in &mut self.triangles {
            *triangle = triangle.map(|point| becomes[point as usize]);
        }
        self.drop_flat_triangles();
        Some(worst)
    }

    /// The triangles around each place, one list after the other, and where
    /// each list starts.
    fn neighbors(&self) -> (Vec<u32>, Vec<u32>) {
        let mut starts = vec![0u32; self.places.len() + 1];
        for triangle in &self.triangles {
            for place in self.at(triangle) {
                starts[place as usize + 1] += 1;
            }
        }
        for index in 1..starts.len() {
            starts[index] += starts[index - 1];
        }
        let mut next = starts.clone();
        let mut around = vec![0u32; self.triangles.len() * 3];
        for (index, triangle) in self.triangles.iter().enumerate() {
            for place in self.at(triangle) {
                around[next[place as usize] as usize] = index as u32;
                next[place as usize] += 1;
            }
        }
        (starts, around)
    }

    fn pulls(&self, limit: f64) -> Vec<Pull> {
        let mut pulls = Vec::with_capacity(self.triangles.len() * 3);
        for triangle in &self.triangles {
            for (one, other) in [(0, 1), (1, 2), (2, 0)] {
                let (one, other) = (triangle[one], triangle[other]);
                let lights = [one, other].map(|point| self.lights[point as usize]);
                let turned = 1.0 - lights[0].0.dot(lights[1].0).clamp(-1.0, 1.0);
                let changed = turned + lights[0].1.distance_squared(lights[1].1);
                let ends = [one, other].map(|point| self.place_of[point as usize]);
                let [a, b] = ends.map(|place| self.places[place as usize]);
                let light = changed * a.distance_squared(b) * LIGHT;
                for (from, to) in [(0, 1), (1, 0)] {
                    let (from, to) = (ends[from], ends[to]);
                    let mut planes = self.planes[from as usize];
                    planes.add(&self.planes[to as usize]);
                    let cost = planes.distance(self.places[to as usize]) + light;
                    if cost <= limit {
                        pulls.push(Pull { cost, from, to });
                    }
                }
            }
        }
        pulls
    }

    /// Which point takes the place of each point that is pulled, or nothing if
    /// the edge has to stay: at the end of a seam, or when a triangle would
    /// turn over, or nothing would be left of a loose sheet such as a leaf.
    fn moves(&self, pull: &Pull, around: &[u32], beyond: &[u32]) -> Option<Vec<(u32, u32)>> {
        let mut moves: Vec<(u32, u32)> = Vec::new();
        // First the triangles that vanish: they say where each point goes.
        for &triangle in around {
            let triangle = &self.triangles[triangle as usize];
            let at = self.at(triangle);
            let Some(to) = at.iter().position(|&place| place == pull.to) else {
                continue;
            };
            let from = at.iter().position(|&place| place == pull.from)?;
            let (from, to) = (triangle[from], triangle[to]);
            match moves.iter().find(|known| known.0 == from) {
                Some(known) if known.1 != to => return None,
                Some(_) => {}
                None => moves.push((from, to)),
            }
        }
        let vanishes = |triangle: &u32| {
            let at = self.at(&self.triangles[*triangle as usize]);
            at.contains(&pull.from) && at.contains(&pull.to)
        };
        if around.iter().all(vanishes) && beyond.iter().all(vanishes) {
            return None;
        }
        let target = self.places[pull.to as usize];
        for &triangle in around {
            let triangle = &self.triangles[triangle as usize];
            let at = self.at(triangle);
            let corner = at.iter().position(|&place| place == pull.from)?;
            if !moves.iter().any(|known| known.0 == triangle[corner]) {
                return None;
            }
            if at.contains(&pull.to) {
                continue;
            }
            let [a, b, c] = at.map(|place| self.places[place as usize]);
            let mut moved = [a, b, c];
            moved[corner] = target;
            let before = (b - a).cross(c - a).normalize_or_zero();
            let after = (moved[1] - moved[0]).cross(moved[2] - moved[0]);
            if before.dot(after.normalize_or_zero()) < 0.25 {
                return None;
            }
        }
        Some(moves)
    }
}

/// Makes the simpler versions of a mesh, a little at a time, so that no
/// picture has to wait for it.
pub(super) struct Simplifier {
    work: Work,
    limit: f64,
    /// Triangles of the full mesh and of the step before.
    count: usize,
    before: usize,
    error: f64,
    steps: Vec<Step>,
}

impl Simplifier {
    /// Nothing if the mesh is not worth it.
    pub fn new(mesh: &Mesh) -> Option<Self> {
        let count = mesh.indices.len() / 3;
        if !WORTH_STEPS.contains(&count) {
            return None;
        }
        let places = || {
            let vertices = mesh.vertices.iter();
            vertices.map(|vertex| Vec3::from(vertex.position))
        };
        let size = (places().reduce(Vec3::max)? - places().reduce(Vec3::min)?).max_element();
        if size <= 0.0 || !size.is_finite() {
            return None;
        }
        Some(Self {
            work: Work::new(mesh, size),
            limit: (size as f64 * LARGEST_ERROR).powi(2),
            count,
            before: count,
            error: 0.0,
            steps: Vec::new(),
        })
    }

    /// Goes on for a moment. Gives the steps, from fine to coarse, when they
    /// are all done.
    pub fn go_on(&mut self) -> Option<Vec<Step>> {
        let Some(keeps) = KEEPS.get(self.steps.len()) else {
            return Some(std::mem::take(&mut self.steps));
        };
        let wanted = (self.count as f32 * keeps) as usize;
        if self.work.triangles.len() > wanted {
            if let Some(error) = self.work.round(wanted, self.limit) {
                self.error = self.error.max(error);
                return None;
            }
        }
        // The wanted size is reached, or no edge can be pulled any more. A step
        // has to save something.
        let left = self.work.triangles.len();
        let last = left > wanted;
        if left * 4 <= self.before * 3 {
            self.before = left;
            self.steps.push(Step {
                indices: self.work.triangles.iter().flatten().copied().collect(),
                error: self.error.sqrt() as f32,
            });
        }
        last.then(|| std::mem::take(&mut self.steps))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(mesh: &Mesh) -> Vec<Step> {
        let Some(mut simplifier) = Simplifier::new(mesh) else {
            return Vec::new();
        };
        loop {
            if let Some(steps) = simplifier.go_on() {
                return steps;
            }
        }
    }

    /// How many sides of triangles have no neighbor, by place.
    fn open_sides(mesh: &Mesh, indices: &[u32]) -> usize {
        let place = |index: u32| near(mesh.vertices[index as usize].position, 2.0);
        let mut sides = HashMap::new();
        for triangle in indices.chunks_exact(3) {
            for (from, to) in [(0, 1), (1, 2), (2, 0)] {
                let (from, to) = (place(triangle[from]), place(triangle[to]));
                *sides.entry((from, to)).or_insert(0i32) += 1;
                *sides.entry((to, from)).or_insert(0) -= 1;
            }
        }
        sides.values().filter(|&&open| open > 0).count()
    }

    #[test]
    fn a_ball_gets_simpler_and_stays_closed_and_round() {
        let ball = Mesh::icosphere(1.0, 5);
        let steps = steps(&ball);
        assert_eq!(steps.len(), KEEPS.len());
        let mut before = 0.0;
        for step in &steps {
            assert_eq!(open_sides(&ball, &step.indices), 0);
            assert!(step.error > before, "coarser is less exact");
            before = step.error;
            // The error it names is about how far the surface really moved.
            let place = |index: u32| Vec3::from(ball.vertices[index as usize].position);
            let deepest = step.indices.chunks_exact(3).map(|corners| {
                let middle = place(corners[0]) + place(corners[1]) + place(corners[2]);
                1.0 - (middle / 3.0).length()
            });
            let deepest = deepest.fold(0.0, f32::max);
            assert!(deepest < step.error * 4.0, "{deepest} {}", step.error);
        }
        assert!(steps[2].indices.len() * 20 < ball.indices.len());
    }

    #[test]
    fn seams_and_rims_stay_closed() {
        // This one has a seam where its picture starts and ends.
        let ball = Mesh::sphere(1.0);
        for step in steps(&ball) {
            assert_eq!(open_sides(&ball, &step.indices), 0);
        }
        // A flat plate can lose nearly everything, but not its corners.
        let plate = Mesh::plane(2.0, 32);
        let last = steps(&plate).pop().expect("a plate is easy");
        assert!(last.error < 1e-3);
        let place = |index: &u32| Vec3::from(plate.vertices[*index as usize].position);
        for corner in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let corner = Vec3::new(corner.0, 0.0, corner.1);
            assert!(last.indices.iter().any(|index| place(index) == corner));
        }
    }

    /// Long thin sheets that stand around a middle, like the needles of a tree.
    fn needles() -> Mesh {
        let mut mesh = Mesh::plane(1.0, 1);
        (mesh.vertices, mesh.indices) = (Vec::new(), Vec::new());
        let point = |place: Vec3| super::super::Vertex {
            position: place.into(),
            normal: [0.0, 1.0, 0.0],
            ..Mesh::plane(1.0, 1).vertices[0]
        };
        for index in 0..60 {
            let (sin, cos) = (index as f32 * 2.4).sin_cos();
            let out = Vec3::new(cos, 0.0, sin);
            let side = Vec3::new(-sin, 0.0, cos) * 0.05;
            let first = mesh.vertices.len() as u32;
            for step in 0..5 {
                let along = step as f32 / 4.0;
                let place = out * (0.05 + along) + Vec3::Y * index as f32 * 0.05;
                let wide = side * (1.0 - along * 0.95);
                mesh.vertices
                    .extend([point(place - wide), point(place + wide)]);
            }
            for step in 0..4 {
                let row = first + step * 2;
                mesh.indices
                    .extend([row, row + 1, row + 3, row, row + 3, row + 2]);
            }
        }
        mesh
    }

    #[test]
    fn leaves_do_not_shrink_more_than_a_step_says() {
        let mesh = needles();
        let reach = |indices: &[u32], needle: u32| {
            let own = indices.iter().filter(|index| **index / 10 == needle);
            let place = own.map(|index| Vec3::from(mesh.vertices[*index as usize].position));
            place.map(|at| at.with_y(0.0).length()).fold(0.0, f32::max)
        };
        let steps = steps(&mesh);
        assert!(!steps.is_empty(), "flat needles need fewer triangles");
        for step in &steps {
            for needle in 0..60 {
                let lost = 1.05 - reach(&step.indices, needle);
                assert!(lost <= step.error * 2.0 + 1e-3, "{lost} {}", step.error);
            }
        }
    }

    #[test]
    fn small_meshes_stay_as_they_are() {
        assert!(steps(&Mesh::cuboid(Vec3::ONE)).is_empty());
    }

    #[test]
    fn a_step_fits_when_its_error_is_small_on_the_screen() {
        let errors = [0.001, 0.01, 0.1];
        let high = 1.0;
        assert_eq!(fitting(&errors, 1000.0, high), None);
        assert_eq!(fitting(&errors, 500.0, high), Some(0));
        assert_eq!(fitting(&errors, 50.0, high), Some(1));
        assert_eq!(fitting(&errors, 5.0, high), Some(2));
        // Ultra waits longer, low takes them sooner.
        assert_eq!(fitting(&errors, 500.0, 2.0), None);
        assert_eq!(fitting(&errors, 100.0, 0.3), Some(1));
    }
}
