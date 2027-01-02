//! Where the surface of water is, for games. The shader moves it on its own.

use bevy_ecs::prelude::*;
use glam::{Vec2, Vec3};

use super::{Material, Mesh, MeshRenderer, Surface};
use crate::assets::Assets;
use crate::time::Time;
use crate::transform::GlobalTransform;

/// Where the triangle `corners` is above or below a place seen from above.
fn height_in(corners: [Vec3; 3], place: Vec2) -> Option<f32> {
    let [a, b, c] = corners;
    let flat = |corner: Vec3| Vec2::new(corner.x, corner.z);
    let (along, across) = (flat(b) - flat(a), flat(c) - flat(a));
    let area = along.perp_dot(across);
    if area.abs() < 1e-9 {
        return None;
    }
    let way = place - flat(a);
    let (u, v) = (way.perp_dot(across) / area, along.perp_dot(way) / area);
    // A little more than the triangle, so that no gap is between two of them.
    let inside = u >= -1e-4 && v >= -1e-4 && u + v <= 1.0 + 2e-4;
    inside.then_some(a.y + (b.y - a.y) * u + (c.y - a.y) * v)
}

/// How high the surface of the water at `place` is right now, with its waves,
/// whether `place` is above or below it. Of several, it is the one nearest to
/// `place`. None where there is no water.
pub fn water_height(world: &mut World, place: Vec3) -> Option<f32> {
    let from_above = Vec2::new(place.x, place.z);
    let mut shown = world.query::<(&MeshRenderer, &GlobalTransform)>();
    let elapsed = world
        .get_resource::<Time>()
        .map_or(0.0, |time| time.elapsed) as f32;
    let materials = world.get_resource::<Assets<Material>>()?;
    let meshes = world.get_resource::<Assets<Mesh>>()?;
    let mut found: Option<f32> = None;
    for (renderer, transform) in shown.iter(world) {
        let water = materials.get(renderer.material);
        let Some(water) = water.filter(|material| material.surface == Surface::Water) else {
            continue;
        };
        let Some(mesh) = meshes.get(renderer.mesh) else {
            continue;
        };
        let corner = |index: u32| {
            let corner = mesh.vertices[index as usize].position;
            transform.0.transform_point3(corner.into())
        };
        let wave = water.wave_height(from_above, elapsed);
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let corners = [triangle[0], triangle[1], triangle[2]].map(corner);
            let Some(height) = height_in(corners, from_above).map(|height| height + wave) else {
                continue;
            };
            if found.is_none_or(|best| (height - place.y).abs() < (best - place.y).abs()) {
                found = Some(height);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_is_where_its_mesh_is_and_moves() {
        let mut world = World::new();
        let mut meshes = Assets::<Mesh>::default();
        let mut materials = Assets::<Material>::default();
        let mesh = meshes.add(Mesh::plane(10.0, 4));
        let material = materials.add(Material::water());
        let ground = materials.add(Material::ground());
        world.insert_resource(meshes);
        world.insert_resource(materials);
        world.insert_resource(Time::default());
        let at = |y| GlobalTransform(glam::Mat4::from_translation(Vec3::Y * y));
        world.spawn((MeshRenderer { mesh, material }, at(2.0)));
        let ground = MeshRenderer {
            mesh,
            material: ground,
        };
        world.spawn((ground, at(0.0)));

        let place = Vec3::new(1.3, 0.0, -2.1);
        let early = water_height(&mut world, place).expect("water");
        let highest = Material::water().params.x;
        assert!((early - 2.0).abs() <= highest);
        world.resource_mut::<Time>().elapsed = 1.0;
        let late = water_height(&mut world, place).expect("water");
        assert!((late - early).abs() > 1e-3, "waves move");
        assert_eq!(water_height(&mut world, Vec3::X * 8.0), None);
    }
}
