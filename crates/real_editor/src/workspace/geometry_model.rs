//! What geometry nodes build, as a model that can be written into a file.

use std::collections::HashMap;

use real_engine::model::{Model, ModelMaterial, ModelNode};
use real_engine::prelude::*;
use real_runtime::{refresh_geometry, GeometryPart};

use super::Workspace;
use crate::document::Id;

/// Takes the images of materials along, each one once.
#[derive(Default)]
struct Saved {
    model: Model,
    images: HashMap<Handle<Image>, usize>,
    materials: HashMap<Handle<Material>, usize>,
}

impl Saved {
    fn image(&mut self, world: &World, image: Option<Handle<Image>>) -> Option<usize> {
        let image = image?;
        if let Some(known) = self.images.get(&image) {
            return Some(*known);
        }
        let images = world.resource::<Assets<Image>>();
        let number = self.model.images.len();
        let name = images.name(image).map(crate::workspace::file_label);
        let name = name.unwrap_or_else(|| format!("image {number}"));
        let pixels = images.get(image)?.clone();
        self.model.images.push((name, pixels));
        self.images.insert(image, number);
        Some(number)
    }

    fn material(&mut self, world: &World, handle: Handle<Material>) -> Option<usize> {
        if let Some(known) = self.materials.get(&handle) {
            return Some(*known);
        }
        let materials = world.resource::<Assets<Material>>();
        let material = materials.get(handle)?;
        let name = materials.name(handle).map(crate::workspace::file_label);
        let saved = ModelMaterial {
            texture: self.image(world, material.texture),
            normal_texture: self.image(world, material.normal_texture),
            height_texture: self.image(world, material.height_texture),
            surface_texture: self.image(world, material.surface_texture),
            emissive_texture: self.image(world, material.emissive_texture),
            material: Material {
                texture: None,
                normal_texture: None,
                height_texture: None,
                surface_texture: None,
                emissive_texture: None,
                ..material.clone()
            },
        };
        let number = self.model.materials.len();
        let name = name.unwrap_or_else(|| format!("material {number}"));
        self.model.materials.push((name, saved));
        self.materials.insert(handle, number);
        Some(number)
    }

    fn part(&mut self, world: &World, name: &str, mesh: Handle<Mesh>, material: Handle<Material>) {
        let Some(mesh) = world.resource::<Assets<Mesh>>().get(mesh) else {
            return;
        };
        let material = self.material(world, material);
        let number = self.model.meshes.len();
        // Movements and scripts find parts by their names, so each is there once.
        let name = match number {
            0 => name.to_string(),
            _ => format!("{name} {}", number + 1),
        };
        self.model.meshes.push((name.clone(), mesh.clone()));
        self.model.nodes.push(ModelNode {
            name,
            parent: None,
            transform: Transform::default(),
            mesh: Some(number),
            material,
        });
    }
}

impl Workspace {
    /// What the geometry nodes of an object build with its own values, as it is and
    /// for the low-poly look.
    pub(super) fn geometry_models(&mut self, id: Id) -> Result<[Model; 2], String> {
        // What was just changed may still be on its way.
        refresh_geometry(&mut self.live.app.world, true);
        let entity = self.live.entity(id).ok_or("the object is not shown")?;
        let world = &self.live.app.world;
        let [mut full, mut simple] = [Saved::default(), Saved::default()];
        for part in world.get::<Children>(entity).into_iter().flatten() {
            let Some(shown) = world.get::<MeshRenderer>(*part) else {
                continue;
            };
            if world.get::<GeometryPart>(*part).is_none() {
                continue;
            }
            let name = world.get::<Name>(*part);
            let name = name.map_or("part".into(), |name| {
                crate::workspace::file_label(name.as_str())
            });
            full.part(world, &name, shown.mesh, shown.material);
            let low = world.get::<LowPoly>(*part);
            simple.part(
                world,
                &name,
                low.map_or(shown.mesh, |low| low.mesh),
                shown.material,
            );
        }
        match full.model.meshes.is_empty() {
            true => Err("its geometry nodes build nothing yet".into()),
            false => Ok([full.model, simple.model]),
        }
    }
}
