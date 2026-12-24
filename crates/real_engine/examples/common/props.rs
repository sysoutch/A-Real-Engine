//! The generated model that examples share: a barrel in a full and a low-poly
//! version. Trees and bushes grow by themselves, see `real_plants`.

use real_engine::model::Model;
use real_engine::prelude::*;

/// The mesh and material of a model, and what it takes to stand it on the
/// ground with a height of one.
#[derive(Clone, Copy)]
pub struct Shape {
    pub mesh: Handle<Mesh>,
    pub material: Handle<Material>,
    /// Lowest point and height of the mesh.
    base: f32,
    height: f32,
}

impl Shape {
    /// Reads a model that is one piece, as generated models are.
    pub fn read(
        bytes: &[u8],
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<Material>,
        images: &mut Assets<Image>,
    ) -> Self {
        let model = Model::from_bytes(bytes).expect("a model of the example is damaged");
        let node = model.nodes.iter().find(|node| node.mesh.is_some());
        let node = node.expect("a model of the example has no mesh");
        let mesh = model.meshes[node.mesh.unwrap_or_default()].1.clone();
        let heights = mesh.vertices.iter().map(|vertex| vertex.position[1]);
        let (base, top) = heights.fold((f32::MAX, f32::MIN), |(low, high), y| {
            (low.min(y), high.max(y))
        });
        let mut material = Material::lit(Vec4::ONE);
        if let Some(found) = node.material.map(|index| &model.materials[index].1) {
            material = found.material.clone();
            let mut picture =
                |index: Option<usize>| index.map(|index| images.add(model.images[index].1.clone()));
            material.texture = picture(found.texture);
            material.normal_texture = picture(found.normal_texture);
        }
        // Painted wood and leaves are not shiny, whatever the file says.
        material.params.x = 0.0;
        material.params.y = material.params.y.max(0.75);
        Self {
            mesh: meshes.add(mesh),
            material: materials.add(material),
            base,
            height: (top - base).max(0.001),
        }
    }

    /// Where it has to be to stand at `place` with the height of its scale.
    pub fn transform(&self, place: Transform) -> Transform {
        let scale = place.scale / self.height;
        Transform {
            translation: place.translation - Vec3::Y * self.base * scale.y,
            scale,
            ..place
        }
    }
}

/// The barrel and its low-poly version. Browsers get a copy whose pictures are
/// JPEG files, at a third of the size.
pub fn barrel_files() -> (&'static [u8], &'static [u8]) {
    #[cfg(not(target_arch = "wasm32"))]
    let full: &[u8] = include_bytes!("../landscape/barrel.glb");
    #[cfg(target_arch = "wasm32")]
    let full: &[u8] = include_bytes!("../landscape/barrel_web.glb");
    (full, include_bytes!("../landscape/barrel_low.glb"))
}
