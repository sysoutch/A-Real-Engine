//! Shapes as meshes that can be drawn.

use std::collections::HashMap;

use real_engine::prelude::*;
use real_engine::render::Vertex;

use super::{across, triangles, Shape};

/// Everything that has the same material: one call to the graphics card.
#[derive(Debug, Clone)]
pub struct Part {
    /// Empty for whatever the object has.
    pub material: String,
    pub mesh: Mesh,
}

/// Finer differences of light cannot be seen.
const NORMAL_STEPS: f32 = 1000.0;

type Key = (u32, [i16; 3], [u32; 2], [u8; 4]);

impl Shape {
    /// One mesh for each material that is used.
    pub fn parts(&self) -> Vec<Part> {
        let normals = self.corner_normals();
        let mut all: Vec<(Mesh, HashMap<Key, u32>)> = Vec::new();
        all.resize_with(self.materials.len(), Default::default);
        let mut outline = Vec::new();
        let mut numbers = Vec::new();
        let mut first = 0;
        for (face, corners) in self.faces() {
            let (mesh, known) = &mut all[face.look.material as usize];
            outline.clear();
            outline.extend(corners.iter().map(|corner| self.at(corner)));
            numbers.clear();
            numbers.extend(
                corners
                    .iter()
                    .zip(&normals[first..])
                    .map(|(corner, normal)| {
                        let rough = normal
                            .to_array()
                            .map(|part| (part * NORMAL_STEPS).round() as i16);
                        let uv = corner.uv.to_array().map(f32::to_bits);
                        let key = (corner.place, rough, uv, corner.color);
                        *known.entry(key).or_insert_with(|| {
                            let mut vertex = Vertex::new(self.at(corner), *normal, corner.uv);
                            vertex.color = corner.color;
                            mesh.vertices.push(vertex);
                            mesh.vertices.len() as u32 - 1
                        })
                    }),
            );
            first += corners.len();
            let three = triangles(&outline);
            mesh.indices
                .extend(three.iter().flatten().map(|i| numbers[*i]));
        }
        let parts = all.into_iter().zip(&self.materials);
        parts
            .filter(|((mesh, _), _)| !mesh.indices.is_empty())
            .map(|((mesh, _), material)| Part {
                material: material.clone(),
                mesh,
            })
            .collect()
    }

    /// Where each corner looks to: together with the neighbors around its place
    /// that turn away less than both allow.
    fn corner_normals(&self) -> Vec<Vec3> {
        struct Around {
            normal: Vec3,
            weight: f32,
            smooth: f32,
        }
        let mut arounds = Vec::with_capacity(self.corner_count());
        for (face, corners) in self.faces() {
            let across = across(corners.iter().map(|corner| self.at(corner)));
            let normal = across.normalize_or_zero();
            // Large faces count more. So a wall stays even right up to the
            // small faces that round its edge.
            let area = across.length();
            arounds.extend((0..corners.len()).map(|i| Around {
                normal,
                weight: self.angle(corners, i) * area,
                smooth: face.look.smooth,
            }));
        }
        // The corners at each place, sorted by place: `starts` says where those
        // of a place begin.
        let mut starts = vec![0u32; self.places.len() + 1];
        for corner in &self.corners {
            starts[corner.place as usize + 1] += 1;
        }
        for i in 1..starts.len() {
            starts[i] += starts[i - 1];
        }
        let mut free = starts.clone();
        let mut sorted = vec![0u32; self.corner_count()];
        for (i, corner) in self.corners.iter().enumerate() {
            let slot = &mut free[corner.place as usize];
            sorted[*slot as usize] = i as u32;
            *slot += 1;
        }
        let corners = self.corners.iter().zip(&arounds);
        corners
            .map(|(corner, own)| {
                let place = corner.place as usize;
                let same = &sorted[starts[place] as usize..starts[place + 1] as usize];
                let sum: Vec3 = same
                    .iter()
                    .map(|i| &arounds[*i as usize])
                    .filter(|other| {
                        let most = own.smooth.min(other.smooth);
                        most > 0.0 && own.normal.dot(other.normal) >= most.to_radians().cos()
                    })
                    .map(|other| other.normal * other.weight)
                    .sum();
                sum.normalize_or(own.normal.normalize_or(Vec3::Y))
            })
            .collect()
    }
}
