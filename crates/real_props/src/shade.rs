//! Darkens the corners of meshes where little light gets, such as gaps between
//! boards. It is worked out once, when a thing is built.

use std::collections::HashMap;

use real_engine::prelude::*;

/// Directions around a surface that looks up, so many of them for each corner.
const RAYS: usize = 14;
/// How far things take away light, as a part of the size of the whole.
const REACH: f32 = 0.22;
/// What is left of the light where nothing gets in.
const DARKEST: f32 = 0.34;

/// Which triangles are in each cell of a box.
struct Grid {
    low: Vec3,
    cell: f32,
    count: [i32; 3],
    /// Where the numbers of each cell begin, and one more for the end.
    first: Vec<u32>,
    numbers: Vec<u32>,
    triangles: Vec<[Vec3; 3]>,
}

impl Grid {
    fn new(meshes: &[Mesh], cell: f32, low: Vec3, high: Vec3) -> Self {
        let count = ((high - low) / cell).floor().as_ivec3();
        let count = count.to_array().map(|count| count + 1);
        let all = count.iter().product::<i32>() as usize;
        let mut grid = Self {
            low,
            cell,
            count,
            first: vec![0; all + 1],
            numbers: Vec::new(),
            triangles: Vec::new(),
        };
        for mesh in meshes {
            for three in mesh.indices.as_chunks::<3>().0 {
                let corners = [0, 1, 2].map(|at| mesh.vertices[three[at] as usize].position);
                grid.triangles.push(corners.map(Vec3::from));
            }
        }
        for triangle in &grid.triangles {
            for cell in grid.around(triangle) {
                grid.first[cell + 1] += 1;
            }
        }
        for cell in 0..all {
            grid.first[cell + 1] += grid.first[cell];
        }
        let mut next = grid.first.clone();
        grid.numbers = vec![0; grid.first[all] as usize];
        for (number, triangle) in grid.triangles.iter().enumerate() {
            for cell in grid.around(triangle) {
                grid.numbers[next[cell] as usize] = number as u32;
                next[cell] += 1;
            }
        }
        grid
    }

    fn at(&self, place: Vec3) -> [i32; 3] {
        ((place - self.low) / self.cell)
            .floor()
            .as_ivec3()
            .to_array()
    }

    fn index(&self, [x, y, z]: [i32; 3]) -> Option<usize> {
        let [wide, tall, deep] = self.count;
        let is_in = (0..wide).contains(&x) && (0..tall).contains(&y) && (0..deep).contains(&z);
        is_in.then_some(((z * tall + y) * wide + x) as usize)
    }

    /// All cells that a triangle may be in.
    fn around(&self, [a, b, c]: &[Vec3; 3]) -> Vec<usize> {
        let (from, to) = (self.at(a.min(*b).min(*c)), self.at(a.max(*b).max(*c)));
        let mut all = Vec::new();
        for z in from[2]..=to[2] {
            for y in from[1]..=to[1] {
                all.extend((from[0]..=to[0]).filter_map(|x| self.index([x, y, z])));
            }
        }
        all
    }

    fn cell(&self, place: [i32; 3]) -> &[u32] {
        let Some(index) = self.index(place) else {
            return &[];
        };
        &self.numbers[self.first[index] as usize..self.first[index + 1] as usize]
    }

    /// How far away the first thing is, up to `most`.
    fn hit(&self, from: Vec3, way: Vec3, most: f32) -> Option<f32> {
        let mut nearest: Option<f32> = None;
        let mut before = [i32::MIN; 3];
        let steps = (most / (self.cell * 0.5)).ceil() as usize;
        for step in 0..=steps {
            let far = step as f32 * self.cell * 0.5;
            if nearest.is_some_and(|near| near < far - self.cell) {
                break;
            }
            let cell = self.at(from + way * far.min(most));
            if cell == before {
                continue;
            }
            before = cell;
            for &number in self.cell(cell) {
                if let Some(far) = crossed(self.triangles[number as usize], from, way) {
                    if far < most && nearest.is_none_or(|near| far < near) {
                        nearest = Some(far);
                    }
                }
            }
        }
        nearest
    }
}

fn crossed([a, b, c]: [Vec3; 3], from: Vec3, way: Vec3) -> Option<f32> {
    let (one, two) = (b - a, c - a);
    let side = way.cross(two);
    let whole = one.dot(side);
    if whole.abs() < 1e-12 {
        return None;
    }
    let start = from - a;
    let u = start.dot(side) / whole;
    let other = start.cross(one);
    let v = way.dot(other) / whole;
    let far = two.dot(other) / whole;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far > 1e-4).then_some(far)
}

/// Gives triangles on one flat side the same light, by how large each is.
fn even_out(mesh: &Mesh, lights: &mut [f32]) {
    type Side = ([i32; 3], i32, [u8; 4]);
    let mut sides: HashMap<Side, (f32, f32)> = HashMap::new();
    let triangles: Vec<(Side, f32)> = mesh
        .vertices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|three| {
            let [a, b, c] = [0, 1, 2].map(|at| Vec3::from(three[at].position));
            let normal = Vec3::from(three[0].normal);
            let side = (
                (normal * 50.0).round().as_ivec3().to_array(),
                (normal.dot(a) * 500.0).round() as i32,
                three[0].color,
            );
            (side, (b - a).cross(c - a).length())
        })
        .collect();
    for ((side, area), light) in triangles.iter().zip(lights.as_chunks::<3>().0) {
        let sum = sides.entry(*side).or_default();
        *sum = (sum.0 + light[0] * area, sum.1 + area);
    }
    for ((side, _), light) in triangles.iter().zip(lights.as_chunks_mut::<3>().0) {
        let (sum, area) = sides[side];
        if area > 0.0 {
            light.fill(sum / area);
        }
    }
}

/// `even` gives each flat side of the simple shapes one light.
pub fn shade(meshes: &mut [Mesh], floor: Option<f32>, fine: bool, even: bool) {
    let points = || meshes.iter().flat_map(|mesh| &mesh.vertices);
    let points = || points().map(|vertex| Vec3::from(vertex.position));
    let low = points().fold(Vec3::INFINITY, Vec3::min);
    let high = points().fold(Vec3::NEG_INFINITY, Vec3::max);
    if !low.is_finite() {
        return;
    }
    let size = (high - low).max_element().max(1e-3);
    let reach = size * REACH;
    let triangles = meshes
        .iter()
        .map(|mesh| mesh.indices.len() / 3)
        .sum::<usize>();
    // So many cells along the longest side that few triangles share one.
    let cells = ((triangles as f32).sqrt() * 0.36).clamp(16.0, 72.0);
    let grid = Grid::new(meshes, size / cells, low, high);
    // The same light for all rays, spread evenly and more of them upright.
    let rays: Vec<Vec3> = (0..RAYS)
        .map(|ray| {
            let up = (1.0 - (ray as f32 + 0.5) / RAYS as f32).sqrt();
            let out = (1.0 - up * up).sqrt();
            let turn = ray as f32 * 2.399_963;
            Vec3::new(out * turn.cos(), up, out * turn.sin())
        })
        .collect();
    let open = |at: Vec3, normal: Vec3| {
        let turn = Quat::from_rotation_arc(Vec3::Y, normal);
        let from = at + normal * size * 0.004;
        let light = |ray: &Vec3| {
            let way = turn * *ray;
            let mut far = grid.hit(from, way, reach).unwrap_or(reach);
            if let Some(floor) = floor.filter(|_| way.y < 0.0) {
                // The ground is light itself, so it takes away less.
                far = far.min(((floor - from.y) / way.y).max(0.0) + reach * 0.45);
            }
            (far / reach).min(1.0).sqrt()
        };
        rays.iter().map(light).sum::<f32>() / RAYS as f32
    };
    let mut known: HashMap<([i32; 3], [i32; 3]), f32> = HashMap::new();
    let mut all: Vec<Vec<f32>> = Vec::new();
    for mesh in meshes.iter() {
        let vertices = &mesh.vertices;
        let mut own = Vec::with_capacity(vertices.len());
        match fine {
            true => {
                for vertex in vertices {
                    let (at, normal) = (Vec3::from(vertex.position), Vec3::from(vertex.normal));
                    let key = (
                        (at * 2000.0).round().as_ivec3().to_array(),
                        (normal * 20.0).round().as_ivec3().to_array(),
                    );
                    own.push(*known.entry(key).or_insert_with(|| open(at, normal)));
                }
            }
            // One light for each flat triangle.
            false => {
                for three in vertices.as_chunks::<3>().0 {
                    let sum: Vec3 = three.iter().map(|one| Vec3::from(one.position)).sum();
                    own.extend([open(sum / 3.0, three[0].normal.into()); 3]);
                }
            }
        }
        all.push(own);
    }
    if even && !fine {
        for (mesh, lights) in meshes.iter().zip(&mut all) {
            even_out(mesh, lights);
        }
    }
    for (mesh, lights) in meshes.iter_mut().zip(all) {
        for (vertex, light) in mesh.vertices.iter_mut().zip(lights) {
            let light = DARKEST + (1.0 - DARKEST) * (light * 1.12).min(1.0);
            for part in &mut vertex.color[..3] {
                *part = (*part as f32 * light + 0.5) as u8;
            }
        }
    }
}
