//! Everything a game made in the editor needs: all engine features, their
//! components in scene files, built-in assets, and projects.

mod actions;
mod animation;
pub mod bounce;
mod components;
mod day;
mod fake_3d;
pub mod footsteps;
mod geometry;
mod images;
mod interface;
mod limbs;
mod loading;
pub mod made_with;
mod material;
mod melt;
mod model;
mod moves;
mod nav;
mod net;
mod pack;
mod parallax;
mod parts;
mod pictures;
mod plants;
mod program;
mod project;
mod props;
mod script;
mod shader_list;
mod shadows;
mod terrain;
mod theme;
mod tiles;
mod tires;
mod ui_parts;
mod vehicles;

pub use actions::{use_actions, HearsActions, TouchControl};
pub use day::{show_day, DayCycle};
pub use fake_3d::{refresh_fake_3d, Fake3d, FakePicture};
pub use footsteps::{Footsteps, StepGround};
pub use geometry::{refresh_geometry, GeometryModels, GeometryNodes, GeometryPart};
pub use images::use_image_settings;
pub use limbs::{LimbState, Limbs, Reach, Target};
pub use material::MaterialFile;
pub use model::{add_model, full_name, low_poly_name, MeshCollider, MeshShape};
pub use moves::{
    get_off, ride, ClimbState, Climbable, Climbing, Mount, Riding, SwimState, Swimming,
};
pub use nav::{look_at_scene, stand_in_scene};
pub use net::{MovedBy, NetSettings, NetTrouble, Networked, TROUBLE};
pub use pack::{
    open_pack, open_pack_bytes, pack_of_program, read_pack, write_pack, Files, COMPILED_FOLDER,
    PACK_END,
};
pub use parts::{only_in_models, parts_of_models};
pub use pictures::{refresh_pictures, CameraPicture, OnLayers};
pub use program::play_program;
pub use project::{
    add_files, normal_map_of, open, pack_file, read_materials, AssetKind, FastJavaScript, Platform,
    Project, ProjectSettings, CSHARP_END, GEOMETRY_END, INPUT_END, JAVASCRIPT_END, MATERIAL_END,
    NODES_END, PREFAB_END, SCENE_END, SCRIPT_END, SHADER_END, SPRITE_END, TERRAIN_END, TEXTURE_END,
    TILEMAP_END, TILESET_END, TYPESCRIPT_END,
};
pub use shader_list::{follow as follow_shaders, SHADER_LIST};
pub use shadows::{Casts, ObjectShadow};
pub use terrain::BUILTIN_TERRAIN;
pub use theme::{use_theme, ThemeFile};
pub use tiles::BUILTIN_TILEMAP;
pub use tires::TireMarks;
pub use ui_parts::theme_sample;
pub use ui_parts::{find_part, parts, Part};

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
        .add_plugin(actions::plugin)
        .add_plugin(model::plugin)
        .add_plugin(plants::plugin)
        .add_plugin(real_paths::plugin)
        .add_plugin(footsteps::plugin)
        .add_plugin(tires::plugin)
        .add_plugin(vehicles::plugin)
        .add_plugin(props::plugin)
        .add_plugin(geometry::plugin)
        .add_plugin(loading::plugin)
        .add_plugin(script::plugin)
        .add_plugin(terrain::plugin)
        .add_plugin(bounce::plugin)
        .add_plugin(tiles::plugin)
        .add_plugin(melt::plugin)
        .add_plugin(nav::plugin)
        .add_plugin(net::plugin)
        .add_plugin(interface::plugin)
        .add_plugin(ui_parts::plugin)
        .add_plugin(animation::plugin)
        .add_plugin(limbs::plugin)
        .add_plugin(moves::plugin)
        .add_plugin(parallax::plugin)
        .add_plugin(day::plugin)
        .add_plugin(fake_3d::plugin)
        .add_plugin(pictures::plugin)
        .add_plugin(shadows::plugin);
    components::register(&mut app.world.resource_mut());
    add_builtin_assets(&mut app.world);
}

/// How much of the particles a computer has to draw.
pub(crate) fn share(world: &World) -> f32 {
    let quality = world.get_resource::<Quality>();
    quality.map_or(1.0, |quality| share_of(quality.level))
}

fn share_of(level: QualityLevel) -> f32 {
    match level {
        QualityLevel::Lowest => 0.35,
        QualityLevel::Low => 0.5,
        QualityLevel::Medium => 0.75,
        _ => 1.0,
    }
}

/// Everything that lets a [`real_vehicles::Car`] or an airplane drive among solid
/// trees and leave marks, for games in Rust without scenes and scripts. It is
/// part of [`plugin`], so add only one of both.
pub fn driving(app: &mut App) {
    app.add_plugin(real_physics::plugin)
        .add_plugin(real_particles::plugin)
        .add_plugin(plants::plugin)
        .add_plugin(tires::plugin)
        .add_plugin(vehicles::plugin);
}

/// People who move and hold on to things, for games in Rust without scenes and
/// scripts. It is part of [`plugin`] too, and needs the physics of [`driving`].
pub fn people(app: &mut App) {
    app.add_plugin(real_animation::plugin)
        .add_plugin(real_props::plugin)
        .add_plugin(limbs::systems);
}

/// Names of the materials that come with the engine.
pub const BUILTIN_MATERIALS: [&str; 22] = [
    "default",
    "water",
    "snow and ice",
    "grass",
    "bush",
    "stone and dirt",
    "snow",
    "ice",
    "path",
    "path bend",
    "path crossing",
    "railway",
    "toon",
    "toon smooth",
    "toon bands",
    "toon dots",
    "toon hatching",
    "terrain",
    "terrain with beach",
    "rock",
    "fur",
    "fur curly",
];

/// Boulders that come with the engine: their size and which one it is. They
/// stand on the ground.
/// The rocks that come with the engine: name, size and seed for `Mesh::rock`.
pub const ROCKS: [(&str, Vec3, u32); 3] = [
    ("rock", Vec3::new(1.0, 1.0, 1.0), 3),
    ("tall rock", Vec3::new(1.0, 2.0, 1.0), 8),
    ("flat rock", Vec3::new(2.0, 0.8, 1.6), 5),
];

/// The size of a piece of ground with a path on it.
const PATH_TILE: f32 = 8.0;

/// The rails for those pieces.
fn railway_lines() -> [(&'static str, Vec<Vec2>); 2] {
    let half = PATH_TILE * 0.5;
    let bend = (0..=24).map(|step| {
        let angle = step as f32 / 24.0 * std::f32::consts::FRAC_PI_2;
        Vec2::new(-half, half) + Vec2::new(angle.sin(), -angle.cos()) * half
    });
    [
        ("railway", vec![Vec2::new(-half, 0.0), Vec2::new(half, 0.0)]),
        ("railway bend", bend.collect()),
    ]
}

/// The edges of paths that come with the engine: the name of the mesh, its
/// kind, and the material it is made for. Each lies along X, with the path at
/// its positive Z.
pub const PATH_EDGES: [(&str, PathEdge, &str); 6] = [
    ("path stones", PathEdge::Stones, "stone and dirt"),
    (
        "path cobblestones",
        PathEdge::Cobblestones,
        "stone and dirt",
    ),
    ("path grass", PathEdge::Grass, "grass"),
    ("path dirt", PathEdge::Dirt, "stone and dirt"),
    ("path snow", PathEdge::Snow, "snow"),
    ("path ice", PathEdge::Ice, "ice"),
];
/// How long a piece is when several stand in a row.
const PATH_PIECE: f32 = 4.0;

/// The line that a piece of path edge follows. Banks run out at both ends, so
/// theirs reach over into the next piece.
fn path_line(kind: PathEdge) -> [Vec2; 2] {
    let more = match kind {
        PathEdge::Dirt | PathEdge::Snow => 0.4,
        _ => 0.0,
    };
    let half = PATH_PIECE * 0.5 + more;
    [Vec2::new(-half, 0.0), Vec2::new(half, 0.0)]
}

/// How thick the ring is, by its half.
const RING: f32 = 0.03;

fn add_builtin_assets(world: &mut World) {
    let mut meshes = world.resource_mut::<Assets<Mesh>>();
    meshes.add_named("cube", Mesh::cuboid(Vec3::ONE));
    meshes.add_named("sphere", Mesh::sphere(0.5));
    meshes.add_named("cylinder", Mesh::cylinder(0.5, 1.0));
    meshes.add_named("capsule", Mesh::capsule(0.5, 2.0));
    meshes.add_named("plane", Mesh::plane(1.0, 1));
    meshes.add_named("ring", Mesh::ring(0.5, RING, [96, 16]));
    meshes.add_named("water plane", Mesh::plane(20.0, 100));
    meshes.add_named(
        "grass patch",
        Mesh::grass(10.0, 9000, 0.45, |_, _| Some(0.0)),
    );
    let spots = Mesh::grass_spots(6.0, 13, 0.22);
    meshes.add_named("grass tufts", Mesh::grass(6.0, 6500, 0.45, &spots));
    meshes.add_named("bush", Mesh::bushes(0.0, 1, 1.0, |_, _| Some(0.0)));

    meshes.add_named("ground tile", Mesh::plane(PATH_TILE, 16));
    for (name, line) in railway_lines() {
        meshes.add_named(name, Mesh::railway(&line, |_, _| Some(0.0)));
    }
    for (name, kind, _) in PATH_EDGES {
        let mesh = Mesh::path_edge(kind, &path_line(kind), |_, _| Some(0.0));
        meshes.add_named(name, mesh);
    }

    for (name, size, seed) in ROCKS {
        meshes.add_named(name, Mesh::rock(size, seed, 4));
    }

    // What they turn into when the game is shown in the low-poly style.
    let simple = [
        ("sphere", Mesh::icosphere(0.5, 1).faceted()),
        ("capsule", Mesh::simple_capsule(0.5, 2.0)),
        ("ring", Mesh::ring(0.5, RING, [16, 5]).faceted()),
        ("water plane", Mesh::plane(20.0, 40)),
        (
            "grass patch",
            Mesh::tufts(10.0, 380, 0.75, |_, _| Some(0.0)),
        ),
        ("grass tufts", Mesh::tufts(6.0, 320, 0.75, &spots)),
        ("bush", Mesh::simple_bushes(0.0, 1, 1.0, |_, _| Some(0.0))),
    ];
    let edges = PATH_EDGES.map(|(name, kind, _)| {
        let mesh = Mesh::simple_path_edge(kind, &path_line(kind), |_, _| Some(0.0));
        (name, mesh.faceted())
    });
    let rails = railway_lines().map(|(name, line)| {
        let mesh = Mesh::simple_railway(&line, |_, _| Some(0.0));
        (name, mesh.faceted())
    });
    let rocks = ROCKS.map(|(name, size, seed)| (name, Mesh::rock(size, seed, 2).faceted()));
    let pairs: Vec<_> = simple
        .into_iter()
        .chain(rocks)
        .chain(edges)
        .chain(rails)
        .map(|(name, mesh)| {
            let full = meshes.find(name).expect("added above");
            (full, meshes.add(mesh))
        })
        .collect();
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
    sounds.add_named("propeller", Sound::propeller());
    sounds.add_named("jet engine", Sound::jet_engine());
}

fn builtin_material(name: &str) -> Material {
    let toon = Material::toon(srgb(0.95, 0.52, 0.30));
    let path = |shape| {
        Material::ground()
            .with_path(shape, 0.32)
            .with_path_edge(PathEdge::Dirt, 0.5)
    };
    match name {
        "toon" => toon,
        "toon smooth" => toon.with_steps(2, 0.75),
        "toon bands" => toon.with_steps(4, 0.0),
        "toon dots" => toon.with_shade_pattern(ShadePattern::Dots, 1.0),
        "toon hatching" => toon.with_shade_pattern(ShadePattern::Hatching, 1.0),
        "water" => Material::water(),
        "snow and ice" => Material::snow_ice(),
        "grass" => Material::grass(),
        "bush" => Material::bush(),
        "stone and dirt" => PathEdge::Stones.material(),
        "snow" => PathEdge::Snow.material(),
        "ice" => PathEdge::Ice.material(),
        "railway" => Material::railway(),
        "terrain" => Material::terrain(),
        "rock" => Material::rock(),
        "fur" => Material::lit(srgb(0.72, 0.44, 0.22)).with_fur(Fur {
            tufts: 0.5,
            ..Fur::new(0.05)
        }),
        "fur curly" => Material::lit(srgb(0.93, 0.90, 0.83)).with_fur(Fur {
            curl: 1.0,
            density: 5.0,
            thickness: 0.9,
            tufts: 0.7,
            shine: 0.05,
            lay: Vec3::ZERO,
            ..Fur::new(0.05)
        }),
        "terrain with beach" => real_terrain::StartShape::Arch.material(),
        "path" => path(PathShape::Straight),
        "path bend" => path(PathShape::Bend),
        "path crossing" => path(PathShape::Crossing),
        _ => Material::lit(srgb(0.8, 0.8, 0.8)),
    }
}
