//! What a mesh is like inside: how deep every place lies below its surface, and
//! what the surface looks like there.

use real_engine::cells::crossing;
use real_engine::glam::{IVec2, IVec3, Vec2, Vec3};
use real_engine::render::{Mesh, Vertex};

/// Empty cells around the mesh, so that lava has room to sag.
const ROOM: i32 = 3;
/// The fewest cells along the longest side that still look like something.
pub const FEWEST_CELLS: u32 = 12;
pub const MOST_CELLS: u32 = 128;
/// How far from a triangle its distance is worked out exactly, in cells.
/// Corners of a cell that the surface goes through are never further away.
const BAND: f32 = 1.8;
pub(crate) const NONE: u32 = u32::MAX;
/// Meshes that enclose less than this share of their grid have no inside.
const LEAST_INSIDE: f32 = 0.002;

/// A box of numbers, one at every corner of its cells.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Grid {
    pub size: IVec3,
    /// Where the first number is, in the space of the mesh.
    pub low: Vec3,
    /// Length of a cell in the space of the mesh.
    pub cell: f32,
}

impl Grid {
    pub fn count(&self) -> usize {
        (self.size.x * self.size.y * self.size.z) as usize
    }

    pub fn index(&self, at: IVec3) -> usize {
        (at.x + (at.y + at.z * self.size.y) * self.size.x) as usize
    }

    /// The steps from a number to its neighbors along each axis.
    pub fn steps(&self) -> [usize; 3] {
        let (x, y) = (self.size.x as usize, self.size.y as usize);
        [1, x, x * y]
    }

    pub fn place(&self, at: Vec3) -> Vec3 {
        self.low + at * self.cell
    }

    pub fn cells_at(&self, place: Vec3) -> Vec3 {
        (place - self.low) / self.cell
    }

    /// Blends between the numbers around a place that is given in cells.
    pub fn sample(&self, values: &[f32], at: Vec3) -> f32 {
        let at = at.clamp(Vec3::ZERO, self.size.as_vec3() - 1.001);
        let first = at.as_ivec3();
        let part = at - first.as_vec3();
        let start = self.index(first);
        let [x, y, z] = self.steps();
        let row = |from: usize| values[from] + (values[from + x] - values[from]) * part.x;
        let face = |from: usize| row(from) + (row(from + y) - row(from)) * part.y;
        face(start) + (face(start + z) - face(start)) * part.z
    }
}

/// How the surface of the mesh looks in one cell.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Skin {
    /// The closest place on the mesh, in cells.
    pub at: Vec3,
    pub normal: Vec3,
    pub color: [u8; 4],
    pub uv: Vec2,
    pub triangle: u32,
}

/// A mesh, ready to be melted. Things with the same mesh share it.
pub struct Body {
    pub(crate) grid: Grid,
    /// How deep a place lies inside, in cells. Negative outside.
    pub(crate) depth: Vec<f32>,
    /// For each cell, the number of its skin or [`NONE`].
    pub(crate) skins: Vec<u32>,
    pub(crate) skin: Vec<Skin>,
    /// How the images lie on each triangle.
    pub(crate) sheets: Vec<Sheet>,
    /// How many places lie inside.
    pub(crate) inside: usize,
}

/// Where the image of a triangle would be if it went on around it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Sheet {
    uv: Vec2,
    along_u: Vec3,
    along_v: Vec3,
    from: Vec3,
}

impl Sheet {
    fn new(corners: [Vec3; 3], uvs: [Vec2; 3]) -> Self {
        let (a, b) = (corners[1] - corners[0], corners[2] - corners[0]);
        let (ua, ub) = (uvs[1] - uvs[0], uvs[2] - uvs[0]);
        let (aa, ab, bb) = (a.dot(a), a.dot(b), b.dot(b));
        let area = aa * bb - ab * ab;
        let (mut along_u, mut along_v) = (Vec3::ZERO, Vec3::ZERO);
        if area > 1e-12 {
            let (to_a, to_b) = ((a * bb - b * ab) / area, (b * aa - a * ab) / area);
            along_u = to_a * ua.x + to_b * ub.x;
            along_v = to_a * ua.y + to_b * ub.y;
        }
        Self {
            uv: uvs[0],
            along_u,
            along_v,
            from: corners[0],
        }
    }

    pub fn at(&self, place: Vec3) -> Vec2 {
        let way = place - self.from;
        self.uv + Vec2::new(self.along_u.dot(way), self.along_v.dot(way))
    }
}

/// The place in a triangle that is closest to `at`, as the shares of its corners.
fn closest(at: Vec3, [a, b, c]: [Vec3; 3]) -> Vec3 {
    // "Real-Time Collision Detection" by Christer Ericson, chapter 5.1.5.
    let (ab, ac, ap) = (b - a, c - a, at - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return Vec3::X;
    }
    let bp = at - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return Vec3::Y;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let part = d1 / (d1 - d3).max(1e-20);
        return Vec3::new(1.0 - part, part, 0.0);
    }
    let cp = at - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return Vec3::Z;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let part = d2 / (d2 - d6).max(1e-20);
        return Vec3::new(1.0 - part, 0.0, part);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 >= d3 && d5 >= d6 {
        let part = (d4 - d3) / (d4 - d3 + d5 - d6).max(1e-20);
        return Vec3::new(0.0, 1.0 - part, part);
    }
    let sum = 1.0 / (va + vb + vc).max(1e-20);
    Vec3::new(va * sum, vb * sum, vc * sum)
}

fn mix(corners: [Vec3; 3], share: Vec3) -> Vec3 {
    corners[0] * share.x + corners[1] * share.y + corners[2] * share.z
}

impl Body {
    /// Divides a mesh into cells, `cells` of them along its longest side.
    /// `None` when the mesh encloses nothing, such as a flat plane.
    pub fn new(mesh: &Mesh, cells: u32) -> Option<Self> {
        let places = mesh
            .vertices
            .iter()
            .map(|vertex| Vec3::from(vertex.position));
        let (low, high) = places.fold((Vec3::MAX, Vec3::MIN), |(low, high), place| {
            (low.min(place), high.max(place))
        });
        let size = high - low;
        if !size.is_finite() || size.max_element() <= 0.0 {
            return None;
        }
        let cells = cells.clamp(FEWEST_CELLS, MOST_CELLS);
        let cell = size.max_element() / cells as f32;
        let count = (size / cell).ceil().as_ivec3().max(IVec3::ONE) + 1 + 2 * ROOM;
        let grid = Grid {
            size: count,
            low: (low + high) * 0.5 - (count - 1).as_vec3() * 0.5 * cell,
            cell,
        };
        let triangles: Vec<[Vec3; 3]> = mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|three| {
                let place = |index: usize| mesh.vertices[three[index] as usize].position.into();
                [0, 1, 2].map(|index| grid.cells_at(place(index)))
            })
            .collect();

        let (mut depth, near) = distances(&grid, &triangles);
        let is_inside = insides(&grid, &triangles);
        let inside = is_inside.iter().filter(|inside| **inside).count();
        if (inside as f32) < LEAST_INSIDE * grid.count() as f32 || inside < 8 {
            return None;
        }
        spread(&grid, &mut depth);
        for (depth, inside) in depth.iter_mut().zip(is_inside) {
            // Never zero, which would be neither inside nor outside.
            *depth = if inside {
                depth.max(1e-3)
            } else {
                -depth.max(1e-3)
            };
        }
        let sheets = mesh.indices.as_chunks::<3>().0.iter().zip(&triangles);
        let sheets = sheets.map(|(three, corners)| {
            let uv = |index: usize| Vec2::from(mesh.vertices[three[index] as usize].uv);
            Sheet::new(*corners, [0, 1, 2].map(uv))
        });
        let mut body = Self {
            sheets: sheets.collect(),
            skins: vec![NONE; grid.count()],
            skin: Vec::new(),
            grid,
            depth,
            inside,
        };
        body.find_skin(mesh, &triangles, &near);
        Some(body)
    }

    /// The first solid place on a line, in cells, and which way it faces.
    /// Goes through holes.
    pub fn ray(&self, density: &[f32], from: Vec3, way: Vec3, far: f32) -> Option<(f32, Vec3)> {
        let grid = &self.grid;
        let (low, high) = (Vec3::ZERO, (grid.size - 1).as_vec3());
        // Into the grid.
        let to = 1.0 / way;
        let (a, b) = ((low - from) * to, (high - from) * to);
        let enters = a.min(b).max_element().max(0.0);
        let leaves = a.max(b).min_element().min(far);
        let mut along = enters;
        let mut before = enters;
        while along <= leaves {
            let depth = grid.sample(density, from + way * along);
            if depth > 0.0 {
                let (mut low, mut high) = (before, along);
                for _ in 0..6 {
                    let middle = (low + high) * 0.5;
                    match grid.sample(density, from + way * middle) > 0.0 {
                        true => high = middle,
                        false => low = middle,
                    }
                }
                let at = from + way * high;
                return Some((high, self.slope(density, at).normalize_or(-way)));
            }
            before = along;
            // Distances are a little too long far away from the surface.
            along += (-depth * 0.85).max(0.35);
        }
        None
    }

    /// Points out of the rock, any length.
    pub fn slope(&self, density: &[f32], at: Vec3) -> Vec3 {
        let grid = &self.grid;
        let along = |axis: Vec3| grid.sample(density, at - axis) - grid.sample(density, at + axis);
        Vec3::new(along(Vec3::X), along(Vec3::Y), along(Vec3::Z))
    }

    /// Whether some of a line, given in the space of the body, comes closer to
    /// the rock than `radius`.
    pub fn is_near(&self, density: &[f32], from: Vec3, to: Vec3, radius: f32) -> bool {
        let grid = &self.grid;
        let (from, to, radius) = (grid.cells_at(from), grid.cells_at(to), radius / grid.cell);
        let high = (grid.size - 1).as_vec3();
        let is_away = from.max(to) + radius;
        if is_away.cmplt(Vec3::ZERO).any() || (from.min(to) - radius).cmpgt(high).any() {
            return false;
        }
        let steps = from.distance(to).ceil().max(1.0);
        (0..=steps as usize).any(|step| {
            let at = from.lerp(to, step as f32 / steps);
            let inside = at.clamp(Vec3::ZERO, high);
            // Depths reach a few cells into the air.
            at.distance(inside) < radius && grid.sample(density, inside) > -radius.min(2.0)
        })
    }

    pub(crate) fn corners(&self, values: &[f32], cell: usize) -> [f32; 8] {
        let [x, y, z] = self.grid.steps();
        [0, x, y, x + y, z, x + z, y + z, x + y + z].map(|step| values[cell + step])
    }

    fn find_skin(&mut self, mesh: &Mesh, triangles: &[[Vec3; 3]], near: &[u32]) {
        let [x, y, z] = self.grid.steps();
        let last = self.grid.size - 1;
        for k in 0..last.z {
            for j in 0..last.y {
                for i in 0..last.x {
                    let cell = IVec3::new(i, j, k);
                    let index = self.grid.index(cell);
                    let Some(inside) = crossing(&self.corners(&self.depth, index)) else {
                        continue;
                    };
                    let at = cell.as_vec3() + inside;
                    let known = [0, x, y, x + y, z, x + z, y + z, x + y + z]
                        .map(|step| near[index + step])
                        .into_iter()
                        .filter(|triangle| *triangle != NONE);
                    let found = known
                        .map(|triangle| {
                            let share = closest(at, triangles[triangle as usize]);
                            let place = mix(triangles[triangle as usize], share);
                            (place.distance_squared(at), triangle, share, place)
                        })
                        .min_by(|a, b| a.0.total_cmp(&b.0));
                    let Some((far, triangle, share, place)) = found else {
                        continue;
                    };
                    // Two surfaces very close to each other.
                    if far > 1.0 {
                        continue;
                    }
                    let corners: [Vertex; 3] = std::array::from_fn(|corner| {
                        let vertex = mesh.indices[triangle as usize * 3 + corner];
                        mesh.vertices[vertex as usize]
                    });
                    let normal = mix(corners.map(|corner| corner.normal.into()), share);
                    let color = std::array::from_fn(|part| {
                        let all = corners.map(|corner| corner.color[part] as f32);
                        (Vec3::from(all).dot(share) + 0.5) as u8
                    });
                    self.skins[index] = self.skin.len() as u32;
                    self.skin.push(Skin {
                        at: place,
                        normal: normal.normalize_or(Vec3::Y),
                        color,
                        uv: self.sheets[triangle as usize].at(place),
                        triangle,
                    });
                }
            }
        }
    }
}

/// How far each place is from the surface, as far as triangles are close, and
/// which one is the closest.
fn distances(grid: &Grid, triangles: &[[Vec3; 3]]) -> (Vec<f32>, Vec<u32>) {
    let mut squared = vec![f32::MAX; grid.count()];
    let mut near = vec![NONE; grid.count()];
    for (number, corners) in triangles.iter().enumerate() {
        let low = corners[0].min(corners[1]).min(corners[2]) - BAND;
        let high = corners[0].max(corners[1]).max(corners[2]) + BAND;
        let low = low.ceil().as_ivec3().max(IVec3::ZERO);
        let high = high.floor().as_ivec3().min(grid.size - 1);
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        let normal = normal.normalize_or_zero();
        for k in low.z..=high.z {
            for j in low.y..=high.y {
                let row = grid.index(IVec3::new(0, j, k));
                for i in low.x..=high.x {
                    let at = Vec3::new(i as f32, j as f32, k as f32);
                    // Large slanted triangles have large boxes, most of which is
                    // far away.
                    let flat = normal.dot(at - corners[0]);
                    let index = row + i as usize;
                    if flat * flat > squared[index].min(BAND * BAND) {
                        continue;
                    }
                    let far = mix(*corners, closest(at, *corners)).distance_squared(at);
                    if far < squared[index] && far <= BAND * BAND {
                        squared[index] = far;
                        near[index] = number as u32;
                    }
                }
            }
        }
    }
    let far = grid.size.max_element() as f32 * 2.0;
    let depth = squared.into_iter().map(|squared| match squared {
        f32::MAX => far,
        squared => squared.sqrt(),
    });
    (depth.collect(), near)
}

/// Which places lie inside. Follows straight lines through the mesh along all
/// three axes and counts how often they go in and out, so parts may overlap. Two
/// of the three have to agree, which forgives small gaps.
fn insides(grid: &Grid, triangles: &[[Vec3; 3]]) -> Vec<bool> {
    // Lines never go exactly through a corner or an edge.
    const ASIDE: [f32; 2] = [0.000_317, 0.000_731];
    let mut votes = vec![0u8; grid.count()];
    let steps = grid.steps();
    let size = grid.size.to_array();
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let mut hits: Vec<(u32, f32, i32)> = Vec::new();
        for corners in triangles {
            let flat = corners.map(|corner| Vec2::new(corner[u], corner[v]));
            let area = (flat[1] - flat[0]).perp_dot(flat[2] - flat[0]);
            if area == 0.0 {
                continue;
            }
            let low = flat[0].min(flat[1]).min(flat[2]);
            let high = flat[0].max(flat[1]).max(flat[2]);
            let from = (low.ceil().as_ivec2() - 1).max(IVec2::ZERO);
            for b in from.y..=(high.y.floor() as i32).min(size[v] - 1) {
                for a in from.x..=(high.x.floor() as i32).min(size[u] - 1) {
                    let at = Vec2::new(a as f32 + ASIDE[0], b as f32 + ASIDE[1]);
                    let share = |from: Vec2, to: Vec2| (to - from).perp_dot(at - from) / area;
                    let (c, a_share) = (share(flat[0], flat[1]), share(flat[1], flat[2]));
                    let b_share = 1.0 - c - a_share;
                    if c < 0.0 || a_share < 0.0 || b_share < 0.0 {
                        continue;
                    }
                    let height = corners[0][axis] * a_share
                        + corners[1][axis] * b_share
                        + corners[2][axis] * c;
                    // The normal looks along the axis where the line leaves.
                    let way = if area > 0.0 { -1 } else { 1 };
                    hits.push(((a + b * size[u]) as u32, height, way));
                }
            }
        }
        hits.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        for line in hits.chunk_by(|a, b| a.0 == b.0) {
            let (a, b) = (line[0].0 as i32 % size[u], line[0].0 as i32 / size[u]);
            let start = a as usize * steps[u] + b as usize * steps[v];
            let mut depth = 0;
            for pair in line.windows(2) {
                depth += pair[0].2;
                if depth == 0 {
                    continue;
                }
                let from = (pair[0].1.ceil() as i32).max(0);
                let to = (pair[1].1.floor() as i32).min(size[axis] - 1);
                for along in from..=to {
                    votes[start + along as usize * steps[axis]] += 1;
                }
            }
        }
    }
    votes.into_iter().map(|votes| votes >= 2).collect()
}

/// Goes on from the places close to the surface to all others.
fn spread(grid: &Grid, depth: &mut [f32]) {
    const FAR: [f32; 3] = [1.0, 1.414, 1.732];
    // The neighbors that were visited before, when going forward.
    let mut before = Vec::new();
    for z in -1..=1i32 {
        for y in -1..=1i32 {
            for x in -1..=1i32 {
                if (z, y, x) < (0, 0, 0) {
                    let count = (x.abs() + y.abs() + z.abs()) as usize;
                    before.push((IVec3::new(x, y, z), FAR[count - 1]));
                }
            }
        }
    }
    let steps = grid.steps().map(|step| step as isize);
    let offset = |way: IVec3| {
        way.x as isize * steps[0] + way.y as isize * steps[1] + way.z as isize * steps[2]
    };
    let inner = |at: IVec3| at.cmpgt(IVec3::ZERO).all() && at.cmplt(grid.size - 1).all();
    for sign in [1, -1] {
        let near: Vec<_> = before
            .iter()
            .map(|(way, far)| (*way * sign, offset(*way * sign), *far))
            .collect();
        for number in 0..grid.count() {
            let index = match sign {
                1 => number,
                _ => grid.count() - 1 - number,
            };
            if depth[index] < BAND {
                continue;
            }
            let rest = index as i32 / grid.size.x;
            let at = IVec3::new(
                index as i32 % grid.size.x,
                rest % grid.size.y,
                rest / grid.size.y,
            );
            let is_inner = inner(at);
            for (way, offset, far) in &near {
                let next = at + *way;
                if is_inner || (next.cmpge(IVec3::ZERO).all() && next.cmplt(grid.size).all()) {
                    let other = depth[(index as isize + offset) as usize] + far;
                    if other < depth[index] {
                        depth[index] = other;
                    }
                }
            }
        }
    }
}
