//! Meshes that follow bones. Bones are ordinary entities, found by their names.

use std::collections::{HashMap, VecDeque};

use bevy_ecs::prelude::*;
use bytemuck::{Pod, Zeroable};
use glam::Mat4;

use super::{Mesh, MeshRenderer};
use crate::assets::{Assets, Handle};

/// The bones that hold one vertex, and how strongly.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct BoneWeights {
    /// Positions in [`Skin::bones`].
    pub bones: [u16; 4],
    /// Only their relation to each other matters.
    pub weights: [u16; 4],
}

#[derive(Debug, Clone)]
pub struct Bone {
    pub name: String,
    /// From the mesh's space to the bone's.
    pub bind: Mat4,
}

/// How a mesh follows the bones of a character.
#[derive(Debug, Clone)]
pub struct Skin {
    /// One for each vertex.
    pub weights: Vec<BoneWeights>,
    pub bones: Vec<Bone>,
}

/// The entities that move a mesh with a [`Skin`].
#[derive(Component)]
pub(crate) struct BoneEntities {
    mesh: Handle<Mesh>,
    version: u64,
    pub entities: Vec<Option<Entity>>,
}

impl BoneEntities {
    pub fn belong_to(&self, mesh: Handle<Mesh>, version: u64) -> bool {
        (self.mesh, self.version) == (mesh, version)
    }
}

/// Looks for bones where they are not known yet. They are below the mesh's
/// closest parent that has them.
pub(crate) fn find_bones(
    mut commands: Commands,
    meshes: Res<Assets<Mesh>>,
    renderers: Query<(Entity, &MeshRenderer, Option<&BoneEntities>)>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    names: Query<&Name>,
) {
    for (entity, renderer, known) in &renderers {
        let Some((mesh, version)) = meshes.versioned(renderer.mesh.index) else {
            continue;
        };
        let Some(skin) = &mesh.skin else {
            continue;
        };
        let complete = known.is_some_and(|known| {
            let mut found = known.entities.iter().flatten().peekable();
            known.belong_to(renderer.mesh, version)
                && found.peek().is_some()
                && found.all(|&bone| names.contains(bone))
        });
        let Some(first) = skin.bones.first().filter(|_| !complete) else {
            continue;
        };
        for above in parents.iter_ancestors(entity) {
            let mut below: HashMap<&str, Entity> = HashMap::new();
            let mut open = VecDeque::from([above]);
            while let Some(next) = open.pop_front() {
                for &child in children.get(next).into_iter().flatten() {
                    if let Ok(name) = names.get(child) {
                        below.entry(name.as_str()).or_insert(child);
                    }
                    open.push_back(child);
                }
            }
            if !below.contains_key(first.name.as_str()) {
                continue;
            }
            let bones = skin.bones.iter();
            commands.entity(entity).insert(BoneEntities {
                mesh: renderer.mesh,
                version,
                entities: bones
                    .map(|bone| below.get(bone.name.as_str()).copied())
                    .collect(),
            });
            break;
        }
    }
}
