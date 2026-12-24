//! Every kind of path on hills, with what can lie along its sides.
//!
//! `cargo run -p real_paths --example paths -- --shot <folder>` saves pictures
//! of them in both styles. A size such as 1920x1080 may follow.

use real_engine::prelude::*;
use real_paths::{PathSide, Pathway, RoadLines};

/// From the middle of one path to that of the next.
const APART: f32 = 7.0;

const PATHS: [(Road, PathSide, RoadLines, f32); 8] = [
    (Road::Earth, PathSide::Grass, RoadLines::None, 1.8),
    (Road::Cobblestones, PathSide::Stones, RoadLines::None, 2.4),
    (Road::Concrete, PathSide::None, RoadLines::None, 3.0),
    (
        Road::Asphalt,
        PathSide::Dirt,
        RoadLines::MiddleAndSides,
        4.4,
    ),
    (Road::Gravel, PathSide::Cobblestones, RoadLines::None, 2.4),
    (Road::Sand, PathSide::Stones, RoadLines::None, 2.0),
    (Road::Snow, PathSide::Snow, RoadLines::None, 2.0),
    (Road::Ice, PathSide::Ice, RoadLines::None, 2.0),
];

/// Places worth looking from: a name, where the camera is and what it looks at.
const VIEWS: [(&str, Vec3, Vec3); 6] = [
    ("all", Vec3::new(0.0, 22.0, 30.0), Vec3::new(0.0, 0.0, 1.0)),
    (
        "earth",
        Vec3::new(-24.0, 3.2, 12.0),
        Vec3::new(-22.5, 0.0, 2.0),
    ),
    (
        "concrete",
        Vec3::new(-7.0, 3.4, 12.0),
        Vec3::new(-7.5, 0.0, 2.0),
    ),
    ("sand", Vec3::new(8.0, 3.4, 12.0), Vec3::new(8.0, 0.0, 2.0)),
    ("ice", Vec3::new(21.0, 3.4, 12.0), Vec3::new(21.5, 0.0, 2.0)),
    (
        "crossing",
        Vec3::new(-16.0, 4.0, -5.0),
        Vec3::new(-14.0, 0.0, -13.0),
    ),
];

fn hills(x: f32, z: f32) -> f32 {
    (x * 0.31).sin() * (z * 0.27).cos() * 0.8 + (x * 0.13 + z * 0.21).sin() * 0.7
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    mut simple: ResMut<SimpleMeshes>,
) {
    commands.spawn((
        Camera::perspective(),
        Transform::from_translation(VIEWS[0].1).looking_at(VIEWS[0].2, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight::default(),
        Transform::default().looking_at(Vec3::new(-0.55, -0.62, -0.45), Vec3::Y),
    ));
    let ground = meshes.add(Mesh::terrain(80.0, 160, hills));
    // Large facets, as the low-poly look has them.
    simple.insert(ground, meshes.add(Mesh::terrain(80.0, 44, hills)));
    let mut meadow = Material::ground();
    meadow.params.w = 0.0;
    commands.spawn(MeshRenderer {
        mesh: ground,
        material: materials.add(meadow),
    });
    for (index, (surface, sides, lines, width)) in PATHS.into_iter().enumerate() {
        let x = (index as f32 - 3.5) * APART;
        let points = [
            (0.0, 12.0),
            (1.0, 6.0),
            (-1.2, 0.0),
            (0.6, -6.0),
            (0.0, -20.0),
        ];
        let path = Pathway {
            width,
            surface,
            sides,
            lines,
            seed: index as u32,
            ..Pathway::new(points.map(|(x, z)| Vec3::new(x, 0.0, z)))
        };
        commands.spawn((path, Transform::from_xyz(x, 0.0, 0.0)));
    }
    // One that crosses all others.
    let across = Pathway {
        width: 2.2,
        layer: 1,
        sides: PathSide::Stones,
        ..Pathway::new([-30.0, -10.0, 10.0, 30.0].map(|x| Vec3::new(x, 0.0, x * 0.03)))
    };
    commands.spawn((across, Transform::from_xyz(0.0, 0.0, -13.0)));
}

fn main() {
    let mut app = App::new();
    app.insert_resource(Environment {
        look: Look::preset(LookPreset::Natural),
        ..Default::default()
    });
    app.insert_resource(Quality {
        level: QualityLevel::High,
        auto_tune: false,
        ..Default::default()
    });
    app.add_plugin(real_paths::plugin);
    app.add_systems(Stage::Startup, setup);

    let arguments: Vec<String> = std::env::args().collect();
    if arguments.get(1).map(String::as_str) != Some("--shot") {
        app.run().expect("the window closed with an error");
        return;
    }
    let folder = arguments.get(2).expect("--shot needs a folder");
    let size = arguments.get(3).and_then(|text| {
        let (width, height) = text.split_once('x')?;
        Some((width.parse().ok()?, height.parse().ok()?))
    });
    let (width, height) = size.unwrap_or((1280, 720));
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");
    std::fs::create_dir_all(folder).expect("could not make the folder for the pictures");
    app.tick(0.0);
    for (name, eye, target) in VIEWS {
        let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
        for mut transform in cameras.iter_mut(&mut app.world) {
            *transform = Transform::from_translation(eye).looking_at(target, Vec3::Y);
        }
        for (style, end) in [(ArtStyle::Stylized, ""), (ArtStyle::LowPoly, "_low_poly")] {
            *app.world.resource_mut::<ArtStyle>() = style;
            app.tick(0.0);
            let picture = renderer
                .capture(&mut app.world, width, height)
                .expect("could not read the picture back");
            let path = format!("{folder}/{name}{end}.png");
            image::save_buffer(
                &path,
                &picture.rgba,
                picture.width,
                picture.height,
                image::ColorType::Rgba8,
            )
            .expect("could not save the picture");
            println!("saved {path}");
        }
    }
}
