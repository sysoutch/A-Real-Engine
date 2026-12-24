//! What shapes made of small cells share: ground that players dig in, and rock
//! that melts. Their surface gets one point in every cell that it goes through,
//! joined to those of the cells around it (surface nets), and their meshes
//! change all the time.

use std::collections::HashMap;
use std::marker::PhantomData;

use bevy_ecs::prelude::*;
use glam::{IVec3, Vec3};

use crate::assets::{Assets, Handle};
use crate::render::Mesh;

pub const CORNERS: [IVec3; 8] = [
    IVec3::new(0, 0, 0),
    IVec3::new(1, 0, 0),
    IVec3::new(0, 1, 0),
    IVec3::new(1, 1, 0),
    IVec3::new(0, 0, 1),
    IVec3::new(1, 0, 1),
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

/// The directions of the edges between places, each with the two directions to
/// the cells around it.
pub const WAYS: [(IVec3, IVec3, IVec3); 3] = [
    (IVec3::X, IVec3::Y, IVec3::Z),
    (IVec3::Y, IVec3::Z, IVec3::X),
    (IVec3::Z, IVec3::X, IVec3::Y),
];

/// Where the surface goes through a cell, from 0 to 1 along each side. `None`
/// if it does not. Depths are above zero inside, in the order of [`CORNERS`].
pub fn crossing(depths: &[f32; 8]) -> Option<Vec3> {
    let solid = depths.iter().filter(|depth| **depth > 0.0).count();
    if solid == 0 || solid == 8 {
        return None;
    }
    let (mut sum, mut count) = (Vec3::ZERO, 0.0);
    for (a, b) in EDGES {
        let (from, to) = (depths[a], depths[b]);
        if (from > 0.0) != (to > 0.0) {
            let part = from / (from - to);
            sum += CORNERS[a].as_vec3().lerp(CORNERS[b].as_vec3(), part);
            count += 1.0;
        }
    }
    Some(sum / count)
}

/// The two triangles of a square. The shorter way across bends less.
pub fn split(corners: [u32; 4], place: impl Fn(u32) -> Vec3) -> [u32; 6] {
    let [a, b, c, d] = corners;
    match place(a).distance_squared(place(c)) <= place(b).distance_squared(place(d)) {
        true => [a, b, c, a, c, d],
        false => [a, b, d, b, c, d],
    }
}

/// Meshes for things that change their shape. [`Assets`] never take one away,
/// so those that show nothing any more are used again. `T` is what the things
/// have in common, usually their component.
#[derive(Resource)]
pub struct MeshPool<T> {
    free: Vec<Handle<Mesh>>,
    used: HashMap<Entity, Vec<Handle<Mesh>>>,
    kind: PhantomData<fn() -> T>,
}

impl<T> Default for MeshPool<T> {
    fn default() -> Self {
        Self {
            free: Vec::new(),
            used: HashMap::new(),
            kind: PhantomData,
        }
    }
}

impl<T: 'static> MeshPool<T> {
    /// Starts to look after a thing.
    pub fn add_owner(&mut self, owner: Entity) {
        self.used.entry(owner).or_default();
    }

    /// Everything that was looked after and not released yet.
    pub fn owners(&self) -> Vec<Entity> {
        self.used.keys().copied().collect()
    }

    /// Puts a mesh into a place that is free or already belongs to it.
    pub fn put(world: &mut World, owner: Entity, place: &mut Option<Handle<Mesh>>, mesh: Mesh) {
        if place.is_none() {
            *place = world.resource_mut::<Self>().free.pop();
            if let Some(mesh) = *place {
                Self::keep(world, owner, mesh);
            }
        }
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        match *place {
            Some(place) => meshes.set(place, mesh),
            None => {
                let made = meshes.add(mesh);
                *place = Some(made);
                Self::keep(world, owner, made);
            }
        }
    }

    fn keep(world: &mut World, owner: Entity, mesh: Handle<Mesh>) {
        let mut pool = world.resource_mut::<Self>();
        pool.used.entry(owner).or_default().push(mesh);
    }

    /// Gives back a mesh that shows something old, or belongs to nothing any
    /// more.
    pub fn give_back(world: &mut World, owner: Entity, place: &mut Option<Handle<Mesh>>) {
        let Some(mesh) = place.take() else {
            return;
        };
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        meshes.set(mesh, Mesh::default());
        let mut pool = world.resource_mut::<Self>();
        if let Some(used) = pool.used.get_mut(&owner) {
            used.retain(|other| *other != mesh);
        }
        pool.free.push(mesh);
    }

    /// Gives back everything that a thing used.
    pub fn release(world: &mut World, owner: Entity) {
        let used = world.resource_mut::<Self>().used.remove(&owner);
        for mesh in used.unwrap_or_default() {
            let mut meshes = world.resource_mut::<Assets<Mesh>>();
            meshes.set(mesh, Mesh::default());
            world.resource_mut::<Self>().free.push(mesh);
        }
    }
}
