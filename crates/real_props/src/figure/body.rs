//! Collects the meshes of a figure and says which bones move each corner.

use real_engine::prelude::*;
use real_engine::render::{BoneWeights, Vertex};

use super::dress::{Dress, Lay, Stuff};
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
/// shines, such as eyes. What they are made of is in their picture: see [`Dress`].
pub struct Body {
    pub fine: bool,
    dress: Dress,
    /// What is painted wears it too, and not only what is soft.
    all: bool,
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
            dress: Dress::plain(Stuff::Smooth),
            all: false,
            parts: Vec::new(),
        }
    }

    /// What everything after this is made of. Hard things that are painted stay
    /// smooth.
    pub fn dress(&mut self, stuff: Stuff, lay: impl Fn(Vec3) -> Lay + 'static) {
        self.dress = Dress::new(stuff, lay);
        self.all = false;
    }

    /// The same where it does not matter which way it lies.
    pub fn made_of(&mut self, stuff: Stuff) {
        self.dress = Dress::plain(stuff);
        self.all = false;
    }

    /// The same, also for hard things that are painted.
    pub fn all_of(&mut self, stuff: Stuff) {
        self.made_of(stuff);
        self.all = true;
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
        self.put(part.skin, mesh, weights, true);
    }

    /// Adds a mesh that hangs on one bone.
    pub fn mesh(&mut self, skin: Skin, mesh: Mesh, bone: usize) {
        let weights = vec![weight(only(bone)); mesh.vertices.len()];
        self.put(skin, mesh, weights, true);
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
            let wears = self.all || skin == Skin::Soft;
            self.put(skin, mesh, weights, wears);
        }
    }

    fn put(&mut self, skin: Skin, mesh: Mesh, weights: Vec<BoneWeights>, wears: bool) {
        let has_picture = matches!(skin, Skin::Soft | Skin::Paint);
        let (mesh, weights) = match self.fine {
            true if !has_picture => (mesh, weights),
            true if wears => self.dress.put_on(mesh, weights),
            true => Dress::plain(Stuff::Smooth).put_on(mesh, weights),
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
