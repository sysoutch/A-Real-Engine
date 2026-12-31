//! Meshes the way the graphics card gets them: smaller, and with the triangles
//! in an order that lets it use the points it just computed again.

use std::borrow::Cow;

use super::filled::{refill, Filled};
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3};

use super::mesh::Vertex;

/// A point of a mesh on the graphics card. `unfold` in `shaders/helpers.wgsl` makes the
/// normal whole again.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(super) struct Packed {
    position: [f32; 3],
    normal: [i16; 2],
    uv: [f32; 2],
    color: [u8; 4],
}

impl From<&Vertex> for Packed {
    fn from(vertex: &Vertex) -> Self {
        Self {
            position: vertex.position,
            normal: fold(vertex.normal.into()),
            uv: vertex.uv,
            color: vertex.color,
        }
    }
}

pub(super) fn pack(vertices: &[Vertex]) -> Vec<Packed> {
    vertices.iter().map(Packed::from).collect()
}

/// A direction as a place on a square: the ball becomes a shape with eight
/// sides, and its lower half is folded out over the corners.
fn fold(normal: Vec3) -> [i16; 2] {
    let sum = normal.abs().element_sum();
    if sum <= 0.0 || !sum.is_finite() {
        return [0; 2];
    }
    let flat = normal / sum;
    let mut place = Vec2::new(flat.x, flat.y);
    if flat.z < 0.0 {
        let side = Vec2::new(1f32.copysign(flat.x), 1f32.copysign(flat.y));
        place = (Vec2::ONE - Vec2::new(flat.y, flat.x).abs()) * side;
    }
    (place * i16::MAX as f32).round().as_i16vec2().to_array()
}

/// WebGL ends a shape at the largest number of 16 bits, so it is no point.
const MOST_SHORT: usize = u16::MAX as usize;

/// The triangles of a mesh on the graphics card, with small numbers if these
/// are enough for all points.
#[derive(Clone)]
pub(super) struct Indices {
    buffer: wgpu::Buffer,
    format: wgpu::IndexFormat,
    /// What is in the buffer, if the mesh changes: mostly its points move, and its triangles stay.
    known: Option<Vec<u32>>,
}

/// As the graphics card gets them. `points` is how many the mesh has.
fn as_bytes(indices: &[u32], points: usize) -> (Cow<'_, [u8]>, wgpu::IndexFormat) {
    if points > MOST_SHORT {
        let bytes = bytemuck::cast_slice(indices);
        return (Cow::Borrowed(bytes), wgpu::IndexFormat::Uint32);
    }
    let short = indices.iter().map(|&index| index as u16);
    let mut bytes: Vec<u8> = short.flat_map(u16::to_ne_bytes).collect();
    // Buffers are written in steps of four bytes.
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    (Cow::Owned(bytes), wgpu::IndexFormat::Uint16)
}

impl Indices {
    /// `points` is how many the mesh has.
    pub fn new(device: &wgpu::Device, indices: &[u32], points: usize) -> Self {
        let (contents, format) = as_bytes(indices, points);
        let buffer = device.create_filled_buffer(&wgpu::util::BufferInitDescriptor {
            label: Some("mesh indices"),
            contents: &contents,
            usage: wgpu::BufferUsages::INDEX,
        });
        Self {
            buffer,
            format,
            known: None,
        }
    }

    /// Those of a mesh that changed, in the place of what it had before.
    pub fn renewed(
        self,
        to: (&wgpu::Device, &wgpu::Queue),
        indices: &[u32],
        points: usize,
    ) -> Self {
        let is_short = self.format == wgpu::IndexFormat::Uint16;
        if is_short == (points <= MOST_SHORT) && self.known.as_deref() == Some(indices) {
            return self;
        }
        let (contents, format) = as_bytes(indices, points);
        Self {
            buffer: refill(to, Some(self.buffer), &contents, wgpu::BufferUsages::INDEX),
            format,
            known: Some(indices.to_vec()),
        }
    }

    pub fn set(&self, pass: &mut wgpu::RenderPass) {
        pass.set_index_buffer(self.buffer.slice(..), self.format);
    }

    pub fn bytes(&self) -> u64 {
        self.buffer.size()
    }
}

/// How many computed points a graphics card surely remembers.
const REMEMBERED: u32 = 16;
/// Fewer triangles are not worth the time.
const WORTH_ORDER: usize = 100;

/// Sorts triangles so that neighbours follow each other, and points can be used
/// again. It goes around one point after the other ("Tipsify", by Sander,
/// Nehab and Barczak), which takes about as long as reading the mesh.
pub(super) fn order(indices: &mut [u32]) {
    let count = indices.len() / 3;
    if count < WORTH_ORDER {
        return;
    }
    // Pieces of large meshes use few of the points, so these get own numbers.
    let mut points: Vec<u32> = indices.to_vec();
    points.sort_unstable();
    points.dedup();
    let span = (points[points.len() - 1] - points[0]) as usize + 1;
    let first = points[0];
    let mut number = vec![0u32; span];
    for (at, point) in points.iter().enumerate() {
        number[(point - first) as usize] = at as u32;
    }
    let triangles: Vec<[u32; 3]> = indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|corners| corners.map(|point| number[(point - first) as usize]))
        .collect();

    // The triangles around each point, one point after the other.
    let mut left = vec![0u32; points.len()];
    for &point in triangles.as_flattened() {
        left[point as usize] += 1;
    }
    let mut starts = Vec::with_capacity(points.len() + 1);
    let mut end = 0;
    starts.push(0);
    for around in &left {
        end += around;
        starts.push(end);
    }
    let mut filled = starts.clone();
    let mut around = vec![0u32; end as usize];
    for (triangle, corners) in triangles.iter().enumerate() {
        for &point in corners {
            let place = &mut filled[point as usize];
            around[*place as usize] = triangle as u32;
            *place += 1;
        }
    }

    // When each point was computed last.
    let mut computed = vec![0u32; points.len()];
    let mut now = REMEMBERED + 1;
    let mut is_done = vec![false; count];
    let mut recent: Vec<u32> = Vec::with_capacity(indices.len());
    let mut untouched = 0..points.len();
    let mut middle = untouched.next();
    let mut written = 0;
    while let Some(point) = middle {
        let begin = recent.len();
        for &triangle in &around[starts[point] as usize..starts[point + 1] as usize] {
            if std::mem::replace(&mut is_done[triangle as usize], true) {
                continue;
            }
            for corner in triangles[triangle as usize] {
                indices[written] = points[corner as usize];
                written += 1;
                recent.push(corner);
                left[corner as usize] -= 1;
                if now - computed[corner as usize] > REMEMBERED {
                    computed[corner as usize] = now;
                    now += 1;
                }
            }
        }
        // The neighbour that is remembered longest, but long enough for all of
        // its triangles.
        let mut best = None;
        for &corner in &recent[begin..] {
            let missing = left[corner as usize];
            if missing == 0 {
                continue;
            }
            let age = now - computed[corner as usize];
            let worth = if age + 2 * missing <= REMEMBERED {
                age
            } else {
                0
            };
            if best.is_none_or(|(most, _)| worth > most) {
                best = Some((worth, corner as usize));
            }
        }
        middle = best.map(|(_, corner)| corner);
        while middle.is_none() {
            let Some(corner) = recent.pop() else { break };
            middle = Some(corner as usize).filter(|&corner| left[corner] > 0);
        }
        middle = middle.or_else(|| untouched.find(|&point| left[point] > 0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::Mesh;

    /// The same as `unfold` in the shader.
    fn unfold([x, y]: [i16; 2]) -> Vec3 {
        let place = Vec2::new(x as f32, y as f32) / i16::MAX as f32;
        let mut normal = place.extend(1.0 - place.x.abs() - place.y.abs());
        let under = (-normal.z).max(0.0);
        normal.x += if normal.x >= 0.0 { -under } else { under };
        normal.y += if normal.y >= 0.0 { -under } else { under };
        normal.normalize()
    }

    #[test]
    fn normals_survive() {
        for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
            assert_eq!(unfold(fold(axis)), axis);
            assert_eq!(unfold(fold(-axis)), -axis);
        }
        for vertex in &Mesh::sphere(1.0).vertices {
            let normal = Vec3::from(vertex.normal).normalize();
            assert!(unfold(fold(normal)).distance(normal) < 1e-4);
        }
        assert_eq!(fold(Vec3::ZERO), [0; 2]);
        assert_eq!(size_of::<Packed>(), 28);
    }

    /// How many points a card computes for each triangle.
    fn computed(indices: &[u32]) -> f32 {
        let mut known = std::collections::VecDeque::new();
        let mut count = 0;
        for index in indices {
            if !known.contains(index) {
                known.push_back(*index);
                if known.len() > REMEMBERED as usize {
                    known.pop_front();
                }
                count += 1;
            }
        }
        count as f32 * 3.0 / indices.len() as f32
    }

    #[test]
    fn ordered_triangles_are_the_same_ones() {
        // Squares in rows, longer than what a card remembers. Not all points
        // are used, and none has the number 0.
        let side = 60;
        let mut indices = Vec::new();
        for (row, column) in (0..side).flat_map(|row| (0..side).map(move |it| (row, it))) {
            let at = 7 + row * (side + 9) + column;
            let under = at + side + 9;
            indices.extend([at, under, at + 1, at + 1, under, under + 1]);
        }
        let sorted = |indices: &[u32]| {
            let mut all: Vec<_> = indices.as_chunks::<3>().0.to_vec();
            all.sort_unstable();
            all
        };
        let mut ordered = indices.clone();
        order(&mut ordered);
        assert_eq!(sorted(&ordered), sorted(&indices));
        let (before, after) = (computed(&indices), computed(&ordered));
        assert!(before > 0.95 && after < 0.75, "{before} {after}");
    }
}
