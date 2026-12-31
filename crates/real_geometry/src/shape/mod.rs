//! Surfaces made of faces with any number of corners.
//!
//! Neighbors share their places. So a closed shape stays closed whatever moves
//! its places, and there are real edges between faces, which triangles with
//! corners of their own do not have.

mod parts;
mod triangles;

use std::collections::HashMap;

use real_engine::prelude::*;

use crate::stored::Stored;
pub use parts::Part;
pub(crate) use triangles::triangles;

/// Edges that turn more than this many degrees look sharp, unless a node says
/// otherwise.
pub const SMOOTH: f32 = 40.0;
pub(crate) const WHITE: [u8; 4] = [255; 4];

/// A corner of a face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    /// The number of its place in [`Shape::places`](Shape::places).
    pub place: u32,
    /// Where it lies on a picture.
    pub uv: Vec2,
    /// Linear, as in a vertex.
    pub color: [u8; 4],
}

impl Corner {
    pub fn new(place: u32, uv: Vec2) -> Self {
        Self {
            place,
            uv,
            color: WHITE,
        }
    }

    /// Between corners of the same face, each with its share. The place has to
    /// be set afterwards.
    pub(crate) fn blend(corners: &[(Self, f32)]) -> Self {
        let uv = corners.iter().map(|(corner, part)| corner.uv * *part).sum();
        let color = [0, 1, 2, 3].map(|i| {
            let all = corners.iter();
            let sum: f32 = all.map(|(one, part)| one.color[i] as f32 * part).sum();
            sum.round() as u8
        });
        Self {
            place: u32::MAX,
            uv,
            color,
        }
    }
}

/// How a face looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// The number of its material in [`Shape::materials`].
    pub material: u32,
    /// Light flows over edges to neighbors that turn less than this many
    /// degrees. Zero makes a flat facet.
    pub smooth: f32,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            material: 0,
            smooth: SMOOTH,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    first: u32,
    count: u32,
    pub look: Look,
}

/// Counter-clockwise when seen from the front.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub(crate) places: Vec<Vec3>,
    /// One value for each place under each name.
    pub(crate) stored: Stored,
    /// Of all faces, one after the other.
    corners: Vec<Corner>,
    pub(crate) faces: Vec<Face>,
    /// Names of materials. The first is empty: whatever the object has.
    pub materials: Vec<String>,
}

impl Default for Shape {
    fn default() -> Self {
        Self {
            places: Vec::new(),
            stored: Stored::default(),
            corners: Vec::new(),
            faces: Vec::new(),
            materials: vec![String::new()],
        }
    }
}

/// An edge from one place to another, the smaller number first.
pub(crate) fn edge(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

/// Across a face, as long as twice its area. It also works for faces that are
/// not quite flat.
pub(crate) fn across(places: impl Iterator<Item = Vec3> + Clone) -> Vec3 {
    let Some(first) = places.clone().next() else {
        return Vec3::ZERO;
    };
    // Around the first corner, because small numbers lose less.
    let next = places.clone().skip(1);
    let pairs = places.skip(1).zip(next.skip(1));
    pairs.map(|(a, b)| (a - first).cross(b - first)).sum()
}

impl Shape {
    pub fn places(&self) -> &[Vec3] {
        &self.places
    }

    /// The same materials, without any faces or stored values.
    pub(crate) fn empty_like(&self) -> Self {
        Self {
            materials: self.materials.clone(),
            ..Self::default()
        }
    }

    pub fn add_place(&mut self, place: Vec3) -> u32 {
        self.places.push(place);
        self.places.len() as u32 - 1
    }

    /// Adds a face. Corners that follow each other at the same place become
    /// one, and what has fewer than three left is no face.
    pub fn add_face(&mut self, corners: &[Corner], look: Look) {
        let first = self.corners.len();
        for corner in corners {
            let before = self.corners[first..].last();
            if before.is_none_or(|before| before.place != corner.place) {
                self.corners.push(*corner);
            }
        }
        while self.corners.len() > first + 1
            && self.corners[first].place == self.corners[self.corners.len() - 1].place
        {
            self.corners.pop();
        }
        let count = self.corners.len() - first;
        if count < 3 {
            self.corners.truncate(first);
            return;
        }
        self.faces.push(Face {
            first: first as u32,
            count: count as u32,
            look,
        });
    }

    pub fn corners_of(&self, face: &Face) -> &[Corner] {
        &self.corners[face.first as usize..(face.first + face.count) as usize]
    }

    pub fn faces(&self) -> impl ExactSizeIterator<Item = (&Face, &[Corner])> + Clone {
        self.faces.iter().map(|face| (face, self.corners_of(face)))
    }

    /// Every corner with the look of its face, to change it.
    pub(crate) fn corners_mut(&mut self) -> &mut [Corner] {
        &mut self.corners
    }

    /// How many corners all faces have together: a measure of how much work it
    /// is.
    pub fn corner_count(&self) -> usize {
        self.corners.len()
    }

    pub fn triangle_count(&self) -> usize {
        self.corners.len() - 2 * self.faces.len()
    }

    pub(crate) fn at(&self, corner: &Corner) -> Vec3 {
        self.places[corner.place as usize]
    }

    /// The direction a face looks to. Zero if it has no size.
    pub(crate) fn normal(&self, corners: &[Corner]) -> Vec3 {
        across(corners.iter().map(|corner| self.at(corner))).normalize_or_zero()
    }

    pub(crate) fn middle(&self, corners: &[Corner]) -> Vec3 {
        let sum: Vec3 = corners.iter().map(|corner| self.at(corner)).sum();
        sum / corners.len() as f32
    }

    /// The direction away from the surface at each place.
    pub(crate) fn place_normals(&self) -> Vec<Vec3> {
        let mut normals = vec![Vec3::ZERO; self.places.len()];
        for (_, corners) in self.faces() {
            let normal = self.normal(corners);
            for (i, corner) in corners.iter().enumerate() {
                normals[corner.place as usize] += normal * self.angle(corners, i);
            }
        }
        for normal in &mut normals {
            *normal = normal.normalize_or_zero();
        }
        normals
    }

    /// How wide the corner of a face is, in radians. Weighing with it makes
    /// normals independent of how a surface is divided.
    pub(crate) fn angle(&self, corners: &[Corner], i: usize) -> f32 {
        let count = corners.len();
        let [before, here, after] = [i + count - 1, i, i + 1].map(|i| self.at(&corners[i % count]));
        let (a, b) = (before - here, after - here);
        a.cross(b).length().atan2(a.dot(b))
    }

    /// The number of a material, which is added if it is new.
    pub fn material(&mut self, name: &str) -> u32 {
        let known = self.materials.iter().position(|one| one == name);
        known.unwrap_or_else(|| {
            self.materials.push(name.into());
            self.materials.len() - 1
        }) as u32
    }

    /// Adds another shape, moved by a matrix.
    pub fn add(&mut self, other: &Self, matrix: Mat4) {
        let materials: Vec<u32> = other
            .materials
            .iter()
            .map(|name| self.material(name))
            .collect();
        let by = self.places.len() as u32;
        let more = other.places.len();
        self.stored.append(self.places.len(), &other.stored, more);
        let first = self.corners.len() as u32;
        self.places.extend(other.places.iter().map(|place| {
            // Not even the last digit may change without a reason.
            match matrix == Mat4::IDENTITY {
                true => *place,
                false => matrix.transform_point3(*place),
            }
        }));
        self.corners
            .extend(other.corners.iter().map(|corner| Corner {
                place: corner.place + by,
                ..*corner
            }));
        self.faces.extend(other.faces.iter().map(|face| Face {
            first: face.first + first,
            look: Look {
                material: materials[face.look.material as usize],
                ..face.look
            },
            ..*face
        }));
        // What is mirrored would show its inside.
        if matrix.determinant() < 0.0 {
            for face in &other.faces {
                let start = (face.first + first) as usize;
                self.corners[start..start + face.count as usize].reverse();
            }
        }
    }

    pub fn moved(&self, matrix: Mat4) -> Self {
        let mut moved = self.empty_like();
        moved.add(self, matrix);
        moved
    }

    /// The box around it. Both are zero if there is nothing.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let used = self.corners.iter().map(|corner| self.at(corner));
        let bounds = used.fold(None, |bounds: Option<(Vec3, Vec3)>, at| {
            let (low, high) = bounds.unwrap_or((at, at));
            Some((low.min(at), high.max(at)))
        });
        bounds.unwrap_or_default()
    }

    /// Edges where the surface ends, or where faces do not look to the same
    /// side. A closed shape has none.
    pub fn open_edges(&self) -> usize {
        let mut edges: HashMap<(u32, u32), i32> = HashMap::new();
        for (_, corners) in self.faces() {
            for (a, b) in sides(corners) {
                *edges.entry(edge(a, b)).or_default() += if a < b { 1 } else { -1 };
            }
        }
        edges.values().filter(|sum| **sum != 0).count()
    }

    /// Negative for a closed shape that shows its inside.
    pub fn volume(&self) -> f32 {
        let mut sum = 0.0;
        for (_, corners) in self.faces() {
            let at = |i: usize| self.at(&corners[i]).as_dvec3();
            for i in 2..corners.len() {
                sum += at(0).dot(at(i - 1).cross(at(i)));
            }
        }
        (sum / 6.0) as f32
    }

    /// How many pieces it has that do not hang together.
    pub fn pieces(&self) -> usize {
        fn top(above: &mut [u32], mut at: u32) -> u32 {
            while above[at as usize] != at {
                above[at as usize] = above[above[at as usize] as usize];
                at = above[at as usize];
            }
            at
        }
        let mut above: Vec<u32> = (0..self.places.len() as u32).collect();
        for (_, corners) in self.faces() {
            for corner in &corners[1..] {
                let a = top(&mut above, corners[0].place);
                let b = top(&mut above, corner.place);
                above[a.max(b) as usize] = a.min(b);
            }
        }
        let firsts = self.faces().map(|(_, corners)| corners[0].place);
        let mut tops: Vec<u32> = firsts.map(|at| top(&mut above, at)).collect();
        tops.sort_unstable();
        tops.dedup();
        tops.len()
    }

    pub(crate) fn bytes(&self) -> usize {
        std::mem::size_of_val(self.places.as_slice())
            + std::mem::size_of_val(self.corners.as_slice())
            + std::mem::size_of_val(self.faces.as_slice())
            + self.stored.bytes()
    }
}

/// The sides of a face, from place to place.
pub(crate) fn sides(corners: &[Corner]) -> impl Iterator<Item = (u32, u32)> + '_ {
    let next = corners.iter().cycle().skip(1);
    let pairs = corners.iter().zip(next);
    pairs.map(|(a, b)| (a.place, b.place))
}

impl Shape {
    /// Forgets places that no face uses, and what they stored.
    pub(crate) fn without_unused(mut self) -> Self {
        const UNUSED: u32 = u32::MAX;
        let mut now = vec![UNUSED; self.places.len()];
        for corner in &self.corners {
            now[corner.place as usize] = 0;
        }
        let mut used = Vec::with_capacity(self.places.len());
        for (i, now) in now.iter_mut().enumerate() {
            if *now != UNUSED {
                *now = used.len() as u32;
                used.push(i as u32);
            }
        }
        for corner in &mut self.corners {
            corner.place = now[corner.place as usize];
        }
        self.places = used.iter().map(|i| self.places[*i as usize]).collect();
        self.stored = self.stored.picked(&used);
        self
    }
}
