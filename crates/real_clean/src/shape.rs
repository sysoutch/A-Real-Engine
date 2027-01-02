//! All parts as triangles between shared places.

use std::collections::{HashMap, HashSet};

use glam::{DMat4, DVec3, Mat3, Vec2, Vec3};

use super::{bounds, Cleaned, Part};
use real_engine::render::{Mesh, Vertex};

/// What covers triangles.
#[derive(Debug, Clone, Copy)]
pub struct Cover {
    pub material: u32,
    pub both_sides: bool,
    pub see_through: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Face {
    /// Numbers of places.
    pub at: [u32; 3],
    /// How it looks in each corner. The place in it does not count.
    pub corners: [Vertex; 3],
    pub cover: u32,
}

impl Face {
    /// How it looks somewhere on it, given as the share of each corner.
    pub fn blend(&self, share: DVec3) -> Vertex {
        for (corner, part) in self.corners.iter().zip(share.to_array()) {
            if part > 1.0 - 1e-9 {
                return *corner;
            }
        }
        let share = share.as_vec3().to_array();
        let mix = |value: &dyn Fn(&Vertex) -> f32| -> f32 {
            let all = self.corners.iter().zip(share);
            all.map(|(corner, part)| value(corner) * part).sum()
        };
        let normal = Vec3::from([0, 1, 2].map(|i| mix(&|corner| corner.normal[i])));
        let uv = Vec2::from([0, 1].map(|i| mix(&|corner| corner.uv[i])));
        let mut vertex = Vertex::new(
            Vec3::ZERO,
            normal.normalize_or(self.corners[0].normal.into()),
            uv,
        );
        vertex.color = [0, 1, 2, 3].map(|i| mix(&|corner| corner.color[i] as f32).round() as u8);
        vertex
    }
}

#[derive(Debug, Clone, Default)]
pub struct Shape {
    pub places: Vec<DVec3>,
    pub faces: Vec<Face>,
    pub covers: Vec<Cover>,
}

/// An edge from one place to another, the smaller number first.
pub fn edge(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

impl Shape {
    pub fn new(parts: &[Part], join: bool, plain: bool) -> Self {
        let mut shape = Self::default();
        for part in parts {
            // The same material can hide what is behind it in one part only.
            let same = |cover: &Cover| {
                (cover.material, cover.both_sides, cover.see_through)
                    == (part.material, part.both_sides, part.see_through)
            };
            let known = shape.covers.iter().position(same).filter(|_| join);
            let cover = known.unwrap_or_else(|| {
                shape.covers.push(Cover {
                    material: part.material,
                    both_sides: part.both_sides,
                    see_through: part.see_through,
                });
                shape.covers.len() - 1
            });
            let matrix = part.place;
            let whole: DMat4 = matrix.as_dmat4();
            let turn = Mat3::from_mat4(matrix);
            let mirrored = turn.determinant() < 0.0;
            let still = matrix == glam::Mat4::IDENTITY;
            let normals = turn.inverse().transpose();
            let first = shape.places.len() as u32;
            shape.places.extend(part.mesh.vertices.iter().map(|vertex| {
                let at = Vec3::from(vertex.position).as_dvec3();
                if still {
                    at
                } else {
                    whole.transform_point3(at)
                }
            }));
            for three in part.mesh.indices.as_chunks::<3>().0 {
                let mut three = [three[0], three[1], three[2]];
                if mirrored {
                    three.swap(1, 2);
                }
                let good = |index: &u32| {
                    let vertex = part.mesh.vertices.get(*index as usize);
                    vertex.is_some_and(|vertex| Vec3::from(vertex.position).is_finite())
                };
                if !three.iter().all(good) {
                    continue;
                }
                let corners = three.map(|index| {
                    let mut vertex = part.mesh.vertices[index as usize];
                    if plain && !part.pictured {
                        vertex.uv = [0.0; 2];
                    }
                    if !still {
                        let normal = normals * Vec3::from(vertex.normal);
                        vertex.normal = normal.normalize_or(Vec3::Y).into();
                    }
                    vertex
                });
                shape.faces.push(Face {
                    at: three.map(|index| first + index),
                    corners,
                    cover: cover as u32,
                });
            }
        }
        shape
    }

    pub fn corners(&self, face: &Face) -> [DVec3; 3] {
        face.at.map(|at| self.places[at as usize])
    }

    /// Its direction, as long as twice its area.
    pub fn cross(&self, face: &Face) -> DVec3 {
        let [a, b, c] = self.corners(face);
        (b - a).cross(c - a)
    }

    /// The longest side of the box around everything.
    pub fn size(&self) -> f64 {
        let all = self.faces.iter().flat_map(|face| self.corners(face));
        let (low, high) = bounds(all);
        (high - low).max_element().max(0.0)
    }

    /// Takes out triangles without a size, and those that lie on another one
    /// and look to the same side. Gives how many.
    pub fn remove_useless(&mut self, flat: f64) -> usize {
        let before = self.faces.len();
        let mut known = HashSet::new();
        let mut faces = std::mem::take(&mut self.faces);
        faces.retain(|face| {
            let [a, b, c] = face.at;
            if a == b || b == c || c == a {
                return false;
            }
            let [x, y, z] = self.corners(face);
            let longest = (y - x)
                .length_squared()
                .max((z - y).length_squared())
                .max((x - z).length_squared());
            if self.cross(face).length_squared() <= flat * flat * longest {
                return false;
            }
            // Begins at the smallest number, so that the way around stays.
            let turned = match a.min(b).min(c) {
                least if least == a => [a, b, c],
                least if least == b => [b, c, a],
                _ => [c, a, b],
            };
            let see_through = self.covers[face.cover as usize].see_through;
            see_through || known.insert(turned)
        });
        self.faces = faces;
        before - self.faces.len()
    }

    /// How often each edge is used, in its two directions.
    pub fn edges(&self) -> HashMap<(u32, u32), [u32; 2]> {
        let mut edges: HashMap<(u32, u32), [u32; 2]> = HashMap::new();
        for face in &self.faces {
            for i in 0..3 {
                let (a, b) = (face.at[i], face.at[(i + 1) % 3]);
                edges.entry(edge(a, b)).or_default()[(a > b) as usize] += 1;
            }
        }
        edges
    }

    /// Edges that have more triangles on one side than on the other.
    pub fn open_edges(&self) -> HashSet<(u32, u32)> {
        let edges = self.edges().into_iter();
        edges
            .filter(|(_, [there, back])| there != back)
            .map(|(edge, _)| edge)
            .collect()
    }

    /// The number of the piece that each triangle belongs to. Pieces hang
    /// together at places.
    fn pieces(&self) -> (Vec<usize>, usize) {
        let mut above: Vec<u32> = (0..self.places.len() as u32).collect();
        fn top(above: &mut [u32], mut at: u32) -> u32 {
            while above[at as usize] != at {
                above[at as usize] = above[above[at as usize] as usize];
                at = above[at as usize];
            }
            at
        }
        for face in &self.faces {
            for other in [face.at[1], face.at[2]] {
                let (a, b) = (top(&mut above, face.at[0]), top(&mut above, other));
                above[a.max(b) as usize] = a.min(b);
            }
        }
        let mut numbers = HashMap::new();
        let pieces = self.faces.iter().map(|face| {
            let next = numbers.len();
            *numbers.entry(top(&mut above, face.at[0])).or_insert(next)
        });
        let pieces: Vec<usize> = pieces.collect();
        (pieces, numbers.len())
    }

    /// The piece of each triangle, and the volume of each piece. It is `None`
    /// for those that are not closed.
    pub fn volumes(&self) -> (Vec<usize>, Vec<Option<f64>>) {
        let (pieces, count) = self.pieces();
        let mut volume = vec![0.0; count];
        let mut open = vec![false; count];
        let open_edges = self.open_edges();
        // Numbers around zero lose less.
        let middle = self.places.first().copied().unwrap_or_default();
        for (face, piece) in self.faces.iter().zip(&pieces) {
            let [a, b, c] = self.corners(face).map(|at| at - middle);
            volume[*piece] += a.dot(b.cross(c));
            for i in 0..3 {
                open[*piece] |= open_edges.contains(&edge(face.at[i], face.at[(i + 1) % 3]));
            }
        }
        let volumes = volume.into_iter().zip(open);
        let volumes = volumes.map(|(volume, open)| (!open).then_some(volume));
        (pieces, volumes.collect())
    }

    /// Turns closed pieces around whose triangles all look inside.
    pub fn turn_closed(&mut self) -> usize {
        let (pieces, volumes) = self.volumes();
        let turned: Vec<bool> = volumes
            .iter()
            .map(|volume| volume.is_some_and(|volume| volume < 0.0))
            .collect();
        for index in 0..self.faces.len() {
            if !turned[pieces[index]] {
                continue;
            }
            let face = &mut self.faces[index];
            face.at.swap(1, 2);
            face.corners.swap(1, 2);
            let out = self.cross(&self.faces[index]).as_vec3();
            for corner in &mut self.faces[index].corners {
                let normal = Vec3::from(corner.normal);
                if normal.dot(out) < 0.0 {
                    corner.normal = (-normal).into();
                }
            }
        }
        turned.iter().filter(|turned| **turned).count()
    }

    /// Takes out pieces that are not larger than `size`.
    pub fn remove_crumbs(&mut self, size: f64) -> usize {
        let (pieces, count) = self.pieces();
        let mut boxes = vec![(DVec3::INFINITY, DVec3::NEG_INFINITY); count];
        for (face, piece) in self.faces.iter().zip(&pieces) {
            let (low, high) = bounds(self.corners(face));
            let around = &mut boxes[*piece];
            *around = (around.0.min(low), around.1.max(high));
        }
        let before = self.faces.len();
        let mut piece = pieces.iter();
        self.faces.retain(|_| {
            let around = piece.next().map(|piece| boxes[*piece]);
            around.is_none_or(|(low, high)| (high - low).max_element() > size)
        });
        before - self.faces.len()
    }

    /// One mesh for each cover, whose corners are shared where they look the same.
    pub fn meshes(&self) -> Vec<Cleaned> {
        type Key = (u32, [i16; 3], [u32; 2], [u8; 4]);
        let mut all: Vec<(Mesh, HashMap<Key, u32>)> = Vec::new();
        all.resize_with(self.covers.len(), Default::default);
        for face in &self.faces {
            let (mesh, known) = &mut all[face.cover as usize];
            for (at, corner) in face.at.iter().zip(&face.corners) {
                // Finer differences of light cannot be seen.
                let normal = corner.normal.map(|part| (part * 1000.0).round() as i16);
                let key = (*at, normal, corner.uv.map(f32::to_bits), corner.color);
                let index = *known.entry(key).or_insert_with(|| {
                    let position = self.places[*at as usize].as_vec3().into();
                    mesh.vertices.push(Vertex {
                        position,
                        ..*corner
                    });
                    mesh.vertices.len() as u32 - 1
                });
                mesh.indices.push(index);
            }
        }
        let cleaned = all.into_iter().zip(&self.covers);
        cleaned
            .filter(|((mesh, _), _)| !mesh.indices.is_empty())
            .map(|((mesh, _), cover)| Cleaned {
                material: cover.material,
                mesh,
            })
            .collect()
    }
}
