//! Collects the meshes of a figure and says which bones move each corner.

use real_engine::prelude::*;
use real_engine::render::{BoneWeights, Vertex};

use super::field::wrap;
use crate::shape::{Shape, Skin};

/// How much each bone moves a place. Their sum does not matter.
pub type Shares = [(usize, f32); 4];

pub fn only(bone: usize) -> Shares {
    [(bone, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)]
}

/// From one bone to another one.
pub fn between(from: usize, to: usize, part: f32) -> Shares {
    [(from, 1.0 - part), (to, part), (0, 0.0), (0, 0.0)]
}

/// Rises from 0 to 1 between two values.
pub fn rise(value: f32, from: f32, to: f32) -> f32 {
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// Only two of the skins are used: soft for skin and cloth, and paint for what
/// shines, such as eyes.
pub struct Body {
    pub fine: bool,
    parts: Vec<(Skin, Mesh, Vec<BoneWeights>)>,
}

/// A soft part of a body.
pub struct Part<D, C, W> {
    pub skin: Skin,
    pub low: Vec3,
    pub high: Vec3,
    /// How long the edges of its triangles are.
    pub cell: f32,
    pub distance: D,
    /// By place and direction.
    pub color: C,
    pub weigh: W,
}

impl Body {
    pub fn new(fine: bool) -> Self {
        Self {
            fine,
            parts: Vec::new(),
        }
    }

    /// How long the edges of a part's triangles are in this version.
    pub fn cell(&self, fine: f32, plain: f32) -> f32 {
        if self.fine {
            fine
        } else {
            plain
        }
    }

    /// What is thinner than this gets lost in the low-poly version, for cells
    /// of a size.
    pub fn thin(&self, thick: f32, plain: f32) -> f32 {
        if self.fine {
            thick
        } else {
            thick.max(plain * 0.40)
        }
    }

    pub fn soft<D, C, W>(&mut self, part: Part<D, C, W>)
    where
        D: Fn(Vec3) -> f32,
        C: Fn(Vec3, Vec3) -> Vec3,
        W: Fn(Vec3) -> Shares,
    {
        let cell = part.cell;
        let around = wrap(
            part.low - Vec3::splat(cell),
            part.high + Vec3::splat(cell),
            cell,
            &part.distance,
        );
        let mut mesh = Mesh::default();
        let mut weights = Vec::new();
        for (place, normal) in around.places.iter().zip(&around.normals) {
            let mut vertex = Vertex::new(*place, *normal, Vec2::ZERO);
            vertex.color = bytes((part.color)(*place, *normal));
            mesh.vertices.push(vertex);
            weights.push(weight((part.weigh)(*place)));
        }
        mesh.indices = around.triangles.into_iter().flatten().collect();
        self.put(part.skin, mesh, weights);
    }

    /// Adds turned and built things that hang on one bone.
    pub fn hard(&mut self, shape: Shape, bone: usize) {
        self.hard_by(shape, |_| only(bone));
    }

    pub fn hard_by(&mut self, shape: Shape, weigh: impl Fn(Vec3) -> Shares) {
        for (skin, mesh) in crate::shape::ALL.into_iter().zip(shape.meshes) {
            if mesh.indices.is_empty() {
                continue;
            }
            let places = mesh
                .vertices
                .iter()
                .map(|vertex| Vec3::from(vertex.position));
            let weights = places.map(|at| weight(weigh(at))).collect();
            self.put(skin, mesh, weights);
        }
    }

    fn put(&mut self, skin: Skin, mesh: Mesh, weights: Vec<BoneWeights>) {
        let (mesh, weights) = match self.fine {
            true => (mesh, weights),
            false => {
                // Every flat triangle has corners of its own.
                let own = mesh.indices.iter().map(|index| weights[*index as usize]);
                let own = own.collect();
                (mesh.faceted(), own)
            }
        };
        let known = self.parts.iter_mut().find(|(known, ..)| *known == skin);
        let Some((_, all, all_weights)) = known else {
            self.parts.push((skin, mesh, weights));
            return;
        };
        let first = all.vertices.len() as u32;
        all.vertices.extend(mesh.vertices);
        all.indices
            .extend(mesh.indices.iter().map(|index| index + first));
        all_weights.extend(weights);
    }

    /// The meshes, shaded, as many times as large, in the order of their skins.
    pub fn done(mut self, scale: f32) -> Vec<(Skin, Mesh, Vec<BoneWeights>)> {
        self.parts.sort_by_key(|(skin, ..)| *skin as usize);
        let mut meshes: Vec<Mesh> = Vec::new();
        for (_, mesh, _) in &mut self.parts {
            meshes.push(std::mem::take(mesh));
        }
        crate::shade::shade(&mut meshes, Some(0.0), self.fine, false);
        for (part, mut mesh) in self.parts.iter_mut().zip(meshes) {
            for vertex in &mut mesh.vertices {
                vertex.position = (Vec3::from(vertex.position) * scale).to_array();
            }
            part.1 = mesh;
        }
        self.parts
    }
}

pub fn bytes(color: Vec3) -> [u8; 4] {
    let color = color.clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
    let [r, g, b] = color.to_array().map(|part| (part + 0.5) as u8);
    [r, g, b, 255]
}

fn weight(shares: Shares) -> BoneWeights {
    let sum: f32 = shares.iter().map(|(_, share)| share).sum();
    BoneWeights {
        bones: shares.map(|(bone, _)| bone as u16),
        weights: shares.map(|(_, share)| (share / sum.max(1e-6) * 65535.0) as u16),
    }
}
