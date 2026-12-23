//! Turns blocks of ground into triangles: one point in every cell that the
//! surface goes through, joined to those of the cells around it (surface nets).

use std::collections::HashMap;

use real_engine::glam::{IVec3, Vec2, Vec3};
use real_engine::render::{Mesh, Vertex};

use crate::volume::{index_in_block, Block, Layer, Region, Volume, OPEN, SIDE, STEPS};

/// Cells go from one before the block to its last. Their neighbors use the
/// points of the outermost ones too.
const FIRST: i32 = -1;
const LAST: i32 = SIDE - 1;
/// The samples that these cells and their normals need.
const LOW: i32 = -2;
const HIGH: i32 = SIDE + 1;
const WIDE: i32 = HIGH - LOW + 1;
const CELLS: i32 = LAST - FIRST + 1;
const NONE: u32 = u32::MAX;

/// How far around a change blocks look different, in samples.
pub(crate) const MARGIN: i32 = 2;

/// The surface within one block, in meters from the block's first sample.
#[derive(Default, Clone)]
pub struct Shape {
    /// The texture coordinates are how much of the sky a place sees, and how
    /// bare it is. The color is how much grass, sand, rock and earth was
    /// painted there.
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// The cell of every point.
    cells: Vec<IVec3>,
}

/// The depths around a block, in one piece.
struct Window {
    depths: Vec<i8>,
}

fn window_index(at: IVec3) -> usize {
    let at = at - LOW;
    (at.x + at.z * WIDE + at.y * WIDE * WIDE) as usize
}

impl Window {
    /// `None` when no surface goes through the block.
    fn read(volume: &Volume, block: IVec3) -> Option<Self> {
        let first = block * SIDE;
        let (low, high) = ((first + LOW) >> 5, (first + HIGH) >> 5);
        // Most blocks are deep in the ground or high in the air.
        let mut kinds = [false; 2];
        for near in (Region { low, high }).iter() {
            let near = near.with_y(near.y.max(0));
            match volume.block_index(near).map(|at| &volume.content[at]) {
                Some(Block::Mixed(_)) => kinds = [true; 2],
                Some(Block::Solid) => kinds[0] = true,
                Some(Block::Air) | None => kinds[1] = true,
            }
        }
        if kinds != [true; 2] {
            return None;
        }
        let mut depths = vec![OPEN; (WIDE * WIDE * WIDE) as usize];
        let (mut solid, mut open) = (false, false);
        for y in LOW..=HIGH {
            for z in LOW..=HIGH {
                let mut x = LOW;
                while x <= HIGH {
                    // One row of one block at a time.
                    let at = first + IVec3::new(x, y, z);
                    let at = at.with_y(at.y.max(0));
                    let inner = at & (SIDE - 1);
                    let count = (SIDE - inner.x).min(HIGH - x + 1);
                    let start = window_index(IVec3::new(x, y, z));
                    let row = &mut depths[start..start + count as usize];
                    match volume.block_index(at >> 5).map(|at| &volume.content[at]) {
                        Some(Block::Mixed(samples)) => {
                            let from = index_in_block(inner);
                            row.copy_from_slice(&samples.depth[from..from + count as usize]);
                        }
                        Some(Block::Solid) => row.fill(127),
                        Some(Block::Air) | None => {}
                    }
                    solid |= row.iter().any(|depth| *depth > 0);
                    open |= row.iter().any(|depth| *depth <= 0);
                    x += count;
                }
            }
        }
        (solid && open).then_some(Self { depths })
    }

    fn get(&self, at: IVec3) -> f32 {
        self.depths[window_index(at)] as f32
    }

    /// Points out of the ground, any length.
    fn slope(&self, at: IVec3) -> Vec3 {
        let along = |axis| self.get(at - axis) - self.get(at + axis);
        Vec3::new(along(IVec3::X), along(IVec3::Y), along(IVec3::Z))
    }
}

const CORNERS: [IVec3; 8] = [
    IVec3::new(0, 0, 0),
    IVec3::new(1, 0, 0),
    IVec3::new(0, 0, 1),
    IVec3::new(1, 0, 1),
    IVec3::new(0, 1, 0),
    IVec3::new(1, 1, 0),
    IVec3::new(0, 1, 1),
    IVec3::new(1, 1, 1),
];

const EDGES: [(usize, usize); 12] = [
    (0, 1),
    (2, 3),
    (4, 5),
    (6, 7),
    (0, 2),
    (1, 3),
    (4, 6),
    (5, 7),
    (0, 4),
    (1, 5),
    (2, 6),
    (3, 7),
];

/// The surface of one block. Empty when none goes through it.
pub(crate) fn shape(volume: &Volume, block: IVec3) -> Shape {
    let Some(window) = Window::read(volume, block) else {
        return Shape::default();
    };
    let first = block * SIDE;
    let cell = volume.cell();
    let mut shape = Shape::default();
    let mut points = vec![NONE; (CELLS * CELLS * CELLS) as usize];
    let point_index = |at: IVec3| {
        let at = at - FIRST;
        (at.x + at.z * CELLS + at.y * CELLS * CELLS) as usize
    };
    let cells = Region {
        low: IVec3::splat(FIRST),
        high: IVec3::splat(LAST),
    };
    for at in cells.iter() {
        let depths = CORNERS.map(|corner| window.depths[window_index(at + corner)]);
        let solid = depths.iter().filter(|depth| **depth > 0).count();
        if solid == 0 || solid == 8 {
            continue;
        }
        let (mut sum, mut count) = (Vec3::ZERO, 0.0);
        for (a, b) in EDGES {
            let (from, to) = (depths[a] as f32, depths[b] as f32);
            if (from > 0.0) != (to > 0.0) {
                let part = from / (from - to);
                sum += CORNERS[a].as_vec3().lerp(CORNERS[b].as_vec3(), part);
                count += 1.0;
            }
        }
        let inside = sum / count;
        let mut normal = Vec3::ZERO;
        // Of the solid corners: grass, sand, rock, earth, and bare.
        let mut layers = [0.0f32; 5];
        for (corner, depth) in CORNERS.iter().zip(depths) {
            let weight = (Vec3::ONE - inside) + corner.as_vec3() * (2.0 * inside - 1.0);
            normal += window.slope(at + *corner) * weight.element_product();
            if depth > 0 {
                let layer = match Layer::from_number(volume.layer(first + at + *corner)) {
                    Layer::Auto => continue,
                    Layer::Grass => 0,
                    Layer::Sand => 1,
                    Layer::Rock => 2,
                    Layer::Earth => 3,
                    Layer::Bare => 4,
                };
                layers[layer] += 1.0 / solid as f32;
            }
        }
        let normal = normal.normalize_or(Vec3::Y);
        let mut vertex = Vertex::new((at.as_vec3() + inside) * cell, normal, Vec2::ZERO);
        vertex.color = [0, 1, 2, 3].map(|layer| (layers[layer] * 255.0 + 0.5) as u8);
        let sky = sky_seen(volume, first.as_vec3() + at.as_vec3() + inside, normal);
        vertex.uv = [sky, layers[4]];
        points[point_index(at)] = shape.vertices.len() as u32;
        shape.vertices.push(vertex);
        shape.cells.push(at);
    }

    let samples = Region {
        low: IVec3::ZERO,
        high: IVec3::splat(SIDE - 1),
    };
    // (along the edge, and the two directions to the cells around it)
    let ways = [
        (IVec3::X, IVec3::Y, IVec3::Z),
        (IVec3::Y, IVec3::Z, IVec3::X),
        (IVec3::Z, IVec3::X, IVec3::Y),
    ];
    for at in samples.iter() {
        let here = window.depths[window_index(at)] > 0;
        for (way, u, v) in ways {
            if (window.depths[window_index(at + way)] > 0) == here {
                continue;
            }
            let around = [at - u - v, at - v, at, at - u].map(|cell| points[point_index(cell)]);
            debug_assert!(!around.contains(&NONE));
            let [a, b, c, d] = match here {
                true => around,
                false => [around[3], around[2], around[1], around[0]],
            };
            // The shorter way across bends less.
            let place = |index: u32| Vec3::from(shape.vertices[index as usize].position);
            let split = place(a).distance_squared(place(c)) <= place(b).distance_squared(place(d));
            shape.indices.extend(match split {
                true => [a, b, c, a, c, d],
                false => [a, b, d, b, c, d],
            });
        }
    }
    shape
}

/// How far away something still hides the sky, in cells.
pub(crate) const SKY_REACH: i32 = 36;

/// How much of the sky one sees from a place on the surface, from 0 to 1. Caves
/// are dark because of this.
fn sky_seen(volume: &Volume, at: Vec3, normal: Vec3) -> f32 {
    // Straight up, then around at two heights.
    const FLAT: f32 = std::f32::consts::FRAC_1_SQRT_2;
    const WAYS: [Vec3; 9] = [
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(0.6, 0.8, 0.0),
        Vec3::new(-0.6, 0.8, 0.0),
        Vec3::new(0.0, 0.8, 0.6),
        Vec3::new(0.0, 0.8, -0.6),
        Vec3::new(0.94 * FLAT, 0.34, 0.94 * FLAT),
        Vec3::new(-0.94 * FLAT, 0.34, 0.94 * FLAT),
        Vec3::new(0.94 * FLAT, 0.34, -0.94 * FLAT),
        Vec3::new(-0.94 * FLAT, 0.34, -0.94 * FLAT),
    ];
    const FAR: [f32; 8] = [1.6, 3.0, 5.0, 8.0, 12.0, 17.0, 24.0, 34.0];
    let start = at + normal * 1.2;
    let (mut seen, mut all) = (0.0, 0.0);
    for way in WAYS {
        let weight = (normal.dot(way) + 0.35).max(0.12);
        let mut open: f32 = 1.0;
        for far in FAR {
            let place = (start + way * far + 0.5).floor().as_ivec3();
            let depth = volume.depth(place) as f32 / STEPS;
            // Wider the further away, so that edges are soft. Depths are only
            // known a few cells far.
            open = open.min((0.5 - depth / (far * 0.35).min(2.4)).clamp(0.0, 1.0));
            if open <= 0.0 {
                break;
            }
        }
        seen += open * weight;
        all += weight;
    }
    seen / all
}

impl Shape {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Finds anew how much of the sky each point sees. Says whether that
    /// changed enough to be noticed.
    pub(crate) fn light(&mut self, volume: &Volume, block: IVec3) -> bool {
        let first = (block * SIDE).as_vec3();
        let mut changed = false;
        for vertex in &mut self.vertices {
            let at = first + Vec3::from(vertex.position) / volume.cell();
            let sky = sky_seen(volume, at, vertex.normal.into());
            changed |= (sky - vertex.uv[0]).abs() > 0.02;
            vertex.uv[0] = sky;
        }
        changed
    }

    /// Where the surface of a ball goes through the ground, as short lines on
    /// the sides that can be seen from `eye`. Shows what a brush reaches.
    pub fn ring(&self, middle: Vec3, radius: f32, eye: Vec3) -> Vec<[Vec3; 2]> {
        let at = |index: &u32| Vec3::from(self.vertices[*index as usize].position);
        let mut lines = Vec::new();
        for triangle in self.indices.chunks_exact(3) {
            let corners = [at(&triangle[0]), at(&triangle[1]), at(&triangle[2])];
            let away = corners.map(|corner| corner.distance(middle) - radius);
            if away.iter().all(|away| *away > 0.0) || away.iter().all(|away| *away <= 0.0) {
                continue;
            }
            let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
            if normal.dot(eye - corners[0]) <= 0.0 {
                continue;
            }
            let mut ends = [(0, 1), (1, 2), (2, 0)].into_iter().filter_map(|(a, b)| {
                let crosses = (away[a] > 0.0) != (away[b] > 0.0);
                crosses.then(|| corners[a].lerp(corners[b], away[a] / (away[a] - away[b])))
            });
            if let (Some(from), Some(to)) = (ends.next(), ends.next()) {
                lines.push([from, to]);
            }
        }
        lines
    }

    pub(crate) fn mesh(&self) -> Mesh {
        Mesh {
            vertices: self.vertices.clone(),
            indices: self.indices.clone(),
            skin: None,
        }
    }

    /// The same surface with fewer triangles, for far away: all points within
    /// `step` cells become one. Those that a neighbor also uses stay where they
    /// are, so no gap ever opens between blocks, however simple each one is.
    pub(crate) fn simpler(&self, step: i32) -> Mesh {
        let is_shared =
            |cell: IVec3| (cell.cmpeq(IVec3::splat(FIRST)) | cell.cmpeq(IVec3::splat(LAST))).any();
        let mut mesh = Mesh::default();
        let mut groups: HashMap<IVec3, (u32, f32)> = HashMap::new();
        // Weights of the painted layers do not fit into bytes while adding.
        let mut colors: Vec<[f32; 4]> = Vec::new();
        let mut became = Vec::with_capacity(self.vertices.len());
        for (vertex, cell) in self.vertices.iter().zip(&self.cells) {
            let new = mesh.vertices.len() as u32;
            let color = vertex.color.map(|part| part as f32);
            if is_shared(*cell) {
                mesh.vertices.push(*vertex);
                colors.push(color);
                became.push(new);
                continue;
            }
            let (index, count) = groups.entry(*cell / step).or_insert((new, 0.0));
            if *index == new {
                mesh.vertices.push(*vertex);
                colors.push(color);
            } else {
                let sum = &mut mesh.vertices[*index as usize];
                let add = |sum: &mut [f32], new: &[f32]| {
                    sum.iter_mut().zip(new).for_each(|(sum, new)| *sum += new);
                };
                add(&mut sum.position, &vertex.position);
                add(&mut sum.normal, &vertex.normal);
                add(&mut sum.uv, &vertex.uv);
                add(&mut colors[*index as usize], &color);
            }
            *count += 1.0;
            became.push(*index);
        }
        for (index, count) in groups.values() {
            let vertex = &mut mesh.vertices[*index as usize];
            vertex.position = vertex.position.map(|part| part / count);
            vertex.uv = vertex.uv.map(|part| part / count);
            vertex.color = colors[*index as usize].map(|part| (part / count + 0.5) as u8);
            let normal = Vec3::from(vertex.normal).normalize_or(Vec3::Y);
            vertex.normal = normal.into();
        }
        for corners in self.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|corner| became[corners[corner] as usize]);
            if a != b && b != c && c != a {
                mesh.indices.extend([a, b, c]);
            }
        }
        mesh
    }
}
