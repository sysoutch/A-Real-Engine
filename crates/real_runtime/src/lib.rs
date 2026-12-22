//! Everything a game made in the editor needs: all engine features, their
//! components in scene files, built-in assets, and projects.

mod animation;
mod components;
mod interface;
mod material;
mod model;
mod project;
mod script;

pub use material::MaterialFile;
pub use model::{add_model, full_name, low_poly_name, MeshCollider, MeshShape};
pub use project::{
    add_files, open, pack_file, read_materials, AssetKind, Platform, Project, ProjectSettings,
    CSHARP_END, MATERIAL_END, PREFAB_END, SCENE_END, SCRIPT_END,
};

use real_audio::{Sound, Synth};
use real_engine::prelude::*;

/// Adds every engine feature.
pub fn plugin(app: &mut App) {
    app.add_plugin(real_physics::plugin)
        .add_plugin(real_particles::plugin)
        .add_plugin(real_audio::plugin)
        .add_plugin(real_animation::plugin)
        .add_plugin(real_scene::plugin)
        .add_plugin(real_script::plugin)
        .add_plugin(real_ui::plugin)
        .add_plugin(model::plugin)
        .add_plugin(script::plugin)
        .add_plugin(interface::plugin)
        .add_plugin(animation::plugin);
    components::register(&mut app.world.resource_mut());
    add_builtin_assets(&mut app.world);
}

/// Names of the materials that come with the engine.
pub const BUILTIN_MATERIALS: [&str; 5] = ["default", "water", "snow and ice", "grass", "bush"];

fn add_builtin_assets(world: &mut World) {
    let mut meshes = world.resource_mut::<Assets<Mesh>>();
    meshes.add_named("cube", Mesh::cuboid(Vec3::ONE));
    meshes.add_named("sphere", Mesh::sphere(0.5));
    meshes.add_named("cylinder", Mesh::cylinder(0.5, 1.0));
    meshes.add_named("capsule", Mesh::capsule(0.5, 2.0));
    meshes.add_named("plane", Mesh::plane(1.0, 1));
    meshes.add_named("water plane", Mesh::plane(20.0, 100));
    meshes.add_named(
        "grass patch",
        Mesh::grass(10.0, 9000, 0.45, |_, _| Some(0.0)),
    );
    meshes.add_named("bush", Mesh::bushes(0.0, 1, 1.0, |_, _| Some(0.0)));

    // What they turn into when the game is shown in the low-poly style.
    let simple = [
        ("sphere", Mesh::icosphere(0.5, 1).faceted()),
        ("capsule", Mesh::simple_capsule(0.5, 2.0)),
        ("water plane", Mesh::plane(20.0, 40)),
        (
            "grass patch",
            Mesh::tufts(10.0, 380, 0.75, |_, _| Some(0.0)),
        ),
        ("bush", Mesh::simple_bushes(0.0, 1, 1.0, |_, _| Some(0.0))),
    ];
    let pairs = simple.map(|(name, mesh)| {
        let full = meshes.find(name).expect("added above");
        (full, meshes.add(mesh))
    });
    let mut known = world.resource_mut::<SimpleMeshes>();
    for (full, simple) in pairs {
        known.insert(full, simple);
    }

    let mut materials = world.resource_mut::<Assets<Material>>();
    for name in BUILTIN_MATERIALS {
        materials.add_named(name, builtin_material(name));
    }

    let mut sounds = world.resource_mut::<Assets<Sound>>();
    for (name, synth) in [
        ("coin", Synth::coin()),
        ("jump", Synth::jump()),
        ("hit", Synth::hit()),
        ("explosion", Synth::explosion()),
        ("click", Synth::click()),
    ] {
        sounds.add_named(name, synth.into());
    }
}

fn builtin_material(name: &str) -> Material {
    match name {
        "water" => Material::water(),
        "snow and ice" => Material::snow_ice(),
        "grass" => Material::grass(),
        "bush" => Material::bush(),
        _ => Material::lit(srgb(0.8, 0.8, 0.8)),
    }
}
