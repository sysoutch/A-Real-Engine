//! The toon surface: every way to draw the shade, outlines, trees, and one of
//! the games' models: `cargo run -p real_demos --example toon`.

use real_demos::launch;
use real_engine::prelude::*;
use real_plants::Plant;
use real_runtime::add_model;
use real_scene::{spawn_one, SceneEntity};

#[derive(Component)]
struct Spins;

/// Where the pictures are taken from, and what they look at.
const VIEWS: [(&str, Vec3, Vec3); 7] = [
    ("all", Vec3::new(-1.0, 4.4, 17.0), Vec3::new(-1.0, 1.7, 0.0)),
    ("looks", Vec3::new(0.0, 2.1, 8.2), Vec3::new(0.0, 1.15, 0.0)),
    (
        "hero",
        Vec3::new(-6.3, 1.5, 8.4),
        Vec3::new(-6.7, 0.75, 4.0),
    ),
    (
        "street",
        Vec3::new(6.5, 2.2, 6.5),
        Vec3::new(0.0, 1.4, -4.0),
    ),
    ("far", Vec3::new(0.0, 16.0, 46.0), Vec3::new(0.0, 1.0, 0.0)),
    // A polished floor with toon things, and shiny ones that have an outline.
    (
        "mirror",
        Vec3::new(19.0, 1.7, 7.4),
        Vec3::new(19.0, 0.6, 0.0),
    ),
    // At night, with lamps.
    (
        "night",
        Vec3::new(3.0, 2.6, 9.0),
        Vec3::new(-0.6, 1.2, -1.0),
    ),
];

fn main() {
    let pictures: Vec<_> = (VIEWS.iter().enumerate())
        .map(|(index, view)| (index as f32 * 0.2 + 0.15, view.0))
        .collect();
    launch("A Real Engine: toon", game, bot, &pictures);
}

fn bot(world: &mut World, time: f32) {
    let (_, from, to) = VIEWS[((time / 0.2) as usize).min(VIEWS.len() - 1)];
    let is_night = to.x == -0.6;
    let sky = if is_night {
        SkyPreset::Night
    } else {
        SkyPreset::Fair
    };
    let mut environment = world.resource_mut::<Environment>();
    if !sky.is_in(&environment) {
        sky.change(&mut environment);
    }
    let mut suns = world.query::<&mut DirectionalLight>();
    for mut sun in suns.iter_mut(world) {
        *sun = sky.light(*sun);
    }
    let mut lamps = world.query::<&mut PointLight>();
    for mut lamp in lamps.iter_mut(world) {
        lamp.intensity = if is_night { 14.0 } else { 0.0 };
    }
    let mut cameras = world.query_filtered::<&mut Transform, With<Camera>>();
    for mut camera in cameras.iter_mut(world) {
        *camera = Transform::from_translation(from).looking_at(to, Vec3::Y);
    }
}

fn game(app: &mut App) {
    app.add_plugin(real_runtime::plugin);
    let world = &mut app.world;
    let color = |r, g, b| Material::toon(srgb(r, g, b));
    let looks = [
        color(0.96, 0.45, 0.30),
        color(0.98, 0.72, 0.22).with_steps(2, 0.75),
        color(0.45, 0.78, 0.35).with_steps(4, 0.0),
        color(0.30, 0.68, 0.95).with_shade_pattern(ShadePattern::Dots, 1.0),
        color(0.62, 0.50, 0.95).with_shade_pattern(ShadePattern::Lines, 1.0),
        color(0.96, 0.92, 0.86)
            .with_shade(Vec3::new(0.10, 0.09, 0.14))
            .with_shade_pattern(ShadePattern::Hatching, 1.0),
    ];
    let mut place = |mesh: &str, material: Material, transform: Transform, spins: bool| {
        let material = world.resource_mut::<Assets<Material>>().add(material);
        let mesh = world.resource::<Assets<Mesh>>().find(mesh);
        let mesh = mesh.expect("built in");
        let thing = world
            .spawn((MeshRenderer { mesh, material }, transform))
            .id();
        if spins {
            world.entity_mut(thing).insert(Spins);
        }
    };
    for (index, look) in looks.into_iter().enumerate() {
        let x = index as f32 * 1.7 - 4.25;
        // Shape, size, how high its middle is, and how far in front it stands.
        let shapes = [("sphere", 1.3, 0.65, 0.0), ("cube", 0.9, 1.75, -1.2)];
        // The boxes stand on something, one higher than the balls.
        let stand = Transform::from_xyz(x, 0.65, -1.2).with_scale(Vec3::new(1.2, 1.3, 1.2));
        place("cube", color(0.93, 0.88, 0.80), stand, false);
        for (mesh, size, y, z) in shapes {
            let transform = Transform::from_xyz(x, y, z)
                .with_scale(Vec3::splat(size))
                .with_rotation(Quat::from_rotation_y(0.6));
            place(mesh, look.clone(), transform, mesh == "cube");
        }
    }
    let floor = Material::lit(srgb(0.30, 0.34, 0.42)).metallic_roughness(0.0, 0.05);
    let at = Transform::from_xyz(19.0, 0.02, 0.0).with_scale(Vec3::new(9.0, 0.04, 7.0));
    place("cube", floor, at, false);
    let shiny = Material::lit(srgb(0.95, 0.75, 0.35)).metallic_roughness(1.0, 0.1);
    for (x, mesh, material) in [
        (16.6, "sphere", Material::toon(srgb(0.96, 0.45, 0.30))),
        (18.2, "cube", Material::toon(srgb(0.30, 0.68, 0.95))),
        (19.8, "sphere", shiny.clone().with_outline(Vec3::ZERO, 4.0)),
        (21.4, "sphere", shiny),
    ] {
        place(mesh, material, Transform::from_xyz(x, 0.6, 0.0), false);
    }
    // A street of plain houses.
    let walls = [
        srgb(0.98, 0.80, 0.52),
        srgb(0.95, 0.58, 0.48),
        srgb(0.62, 0.84, 0.86),
        srgb(0.98, 0.93, 0.80),
        srgb(0.80, 0.70, 0.92),
    ];
    for (index, wall) in walls.into_iter().enumerate() {
        let at = Vec3::new(index as f32 * 3.6 - 7.2, 0.0, -6.5);
        let high = 2.4 + (index % 3) as f32 * 0.5;
        let boxes = [
            (
                Vec3::new(0.0, high * 0.5, 0.0),
                Vec3::new(2.6, high, 2.4),
                wall,
            ),
            (
                Vec3::new(0.0, high, 0.0),
                Vec3::new(3.0, 0.22, 2.8),
                srgb(0.86, 0.36, 0.26),
            ),
            (
                Vec3::new(-0.6, 0.6, 1.22),
                Vec3::new(0.62, 1.2, 0.1),
                srgb(0.46, 0.30, 0.22),
            ),
            (
                Vec3::new(0.55, high * 0.62, 1.22),
                Vec3::new(0.7, 0.7, 0.1),
                srgb(0.45, 0.78, 0.92),
            ),
        ];
        for (middle, size, color) in boxes {
            let transform = Transform::from_translation(at + middle).with_scale(size);
            place("cube", Material::toon(color), transform, false);
        }
    }
    let ground = Material::toon(srgb(0.62, 0.82, 0.38)).with_outline(Vec3::ZERO, 0.0);
    let transform = Transform::default().with_scale(Vec3::splat(120.0));
    place("plane", ground, transform, false);

    let toon = |plant: Plant| Plant {
        toon: true,
        ..plant
    };
    for (plant, x, z) in [
        (Plant::leafy(), -7.6, -2.6),
        (Plant::fir(), 7.6, -2.4),
        (
            Plant {
                seed: 2,
                ..Plant::fir()
            },
            9.4,
            -4.0,
        ),
        (
            Plant {
                seed: 3,
                ..Plant::leafy()
            },
            -10.0,
            -4.4,
        ),
        (Plant::bush(), 5.4, 2.2),
        (
            Plant {
                seed: 2,
                ..Plant::bush()
            },
            -6.0,
            1.6,
        ),
    ] {
        world.spawn((toon(plant), Transform::from_xyz(x, 0.0, z)));
    }

    for (x, color) in [
        (-3.0, Vec3::new(1.0, 0.7, 0.35)),
        (3.2, Vec3::new(0.5, 0.7, 1.0)),
    ] {
        let light = PointLight {
            color,
            intensity: 0.0,
            range: 9.0,
        };
        world.spawn((light, Transform::from_xyz(x, 2.4, 2.6)));
    }

    // Models keep their pictures, and get the look of a cartoon.
    for (name, x) in [("chest", -7.9), ("hero", -6.7), ("crate", -5.5)] {
        let file = format!(
            "{}/../../games/coin_rush/models/{name}.glb",
            env!("CARGO_MANIFEST_DIR")
        );
        let Ok(bytes) = std::fs::read(&file) else {
            continue;
        };
        show_model(
            world,
            name,
            &bytes,
            Vec3::new(x, if name == "hero" { 0.0 } else { 0.32 }, 4.2),
        );
    }

    let mut environment = world.resource_mut::<Environment>();
    SkyPreset::Fair.change(&mut environment);
    environment.fog_density = 0.0;
    environment.shadow_distance = 40.0;
    world.spawn((
        Camera {
            projection: Projection::Perspective {
                fov_y: 0.7,
                near: 0.1,
                far: 500.0,
            },
            ..Camera::perspective()
        },
        Transform::from_translation(VIEWS[0].1).looking_at(VIEWS[0].2, Vec3::Y),
    ));
    world.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(-1.2, 1.5, 1.3).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    app.add_systems(Stage::Update, spin);
}

fn spin(time: Res<Time>, mut things: Query<&mut Transform, With<Spins>>) {
    for mut transform in &mut things {
        let more = Quat::from_rotation_y(time.delta * 0.6);
        transform.rotation = more * transform.rotation;
    }
}

fn show_model(world: &mut World, name: &str, bytes: &[u8], at: Vec3) {
    add_model(world, name, bytes).expect("the model cannot be used");
    let mut materials = world.resource_mut::<Assets<Material>>();
    let start = format!("{name}#");
    let parts: Vec<_> = (materials.names().into_iter())
        .filter(|part| part.starts_with(&start))
        .filter_map(|part| materials.find(part))
        .collect();
    for part in parts {
        if let Some(material) = materials.get_mut(part) {
            *material = Material {
                texture: material.texture,
                normal_texture: material.normal_texture,
                emissive_texture: material.emissive_texture,
                emissive: material.emissive,
                ..Material::toon(material.color)
            };
        }
    }
    let description = SceneEntity {
        prefab: Some(name.into()),
        ..Default::default()
    };
    let object = spawn_one(world, &description).expect("the model cannot be used");
    if let Some(mut transform) = world.get_mut::<Transform>(object) {
        transform.translation = at;
        if name == "hero" {
            transform.rotation = Quat::from_rotation_y(0.5 + std::f32::consts::PI);
        }
    }
}
