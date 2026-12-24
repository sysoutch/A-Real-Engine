//! All kinds of cars and a pirate ship.
//!
//! `cargo run -p real_vehicles --example vehicles -- --shot <folder>` saves
//! pictures in both looks.

use real_engine::prelude::*;
use real_vehicles::{Car, CarKind, Ship};

/// Name of the picture, where the camera is and what it looks at.
const VIEWS: [(&str, Vec3, Vec3); 12] = [
    (
        "all",
        Vec3::new(-10.9, 1.9, -4.3),
        Vec3::new(-4.6, 1.75, 1.9),
    ),
    (
        "cars",
        Vec3::new(-7.6, 2.9, -6.3),
        Vec3::new(-0.8, 0.0, -0.4),
    ),
    ("backs", Vec3::new(8.8, 3.2, 6.8), Vec3::new(1.4, 0.0, 0.6)),
    (
        "kart",
        Vec3::new(-9.8, 1.7, -2.9),
        Vec3::new(-7.7, 0.45, 0.0),
    ),
    (
        "sports",
        Vec3::new(-4.3, 1.6, -4.4),
        Vec3::new(-1.6, 0.5, 0.0),
    ),
    (
        "off_road",
        Vec3::new(4.4, 2.0, 4.6),
        Vec3::new(1.6, 0.8, 0.0),
    ),
    ("pickup", Vec3::new(7.6, 3.4, 4.8), Vec3::new(4.8, 0.7, 0.2)),
    ("van", Vec3::new(10.6, 1.6, -4.4), Vec3::new(8.0, 0.9, 0.0)),
    (
        "ship",
        Vec3::new(-13.5, 5.5, 24.0),
        Vec3::new(0.0, 6.2, 39.5),
    ),
    (
        "stern",
        Vec3::new(8.5, 6.0, 57.0),
        Vec3::new(0.0, 3.0, 44.0),
    ),
    (
        "deck",
        Vec3::new(1.2, 5.6, 48.0),
        Vec3::new(-0.2, 2.6, 40.0),
    ),
    (
        "side",
        Vec3::new(-8.0, 3.2, 38.0),
        Vec3::new(0.0, 1.8, 40.0),
    ),
];

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
) {
    commands.spawn((Camera::perspective(), Transform::default()));
    commands.spawn((
        DirectionalLight::default(),
        Transform::default().looking_at(Vec3::new(0.55, -0.75, 0.5), Vec3::Y),
    ));
    let gray = Material::lit(srgb(0.55, 0.56, 0.58)).metallic_roughness(0.0, 0.7);
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::plane(1.0, 1)),
            material: materials.add(gray),
        },
        Transform::default().with_scale(Vec3::new(40.0, 1.0, 24.0)),
    ));
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::plane(90.0, 160)),
            material: materials.add(Material::water()),
        },
        Transform::from_xyz(0.0, -0.3, 57.0),
    ));
    for (index, kind) in CarKind::ALL.into_iter().enumerate() {
        let x = [-7.7, -4.7, -1.6, 1.6, 4.8, 8.0][index];
        commands.spawn((Car::of(kind), Transform::from_xyz(x, 0.0, 0.0)));
    }
    commands.spawn((Ship::default(), Transform::from_xyz(0.0, -0.3, 40.0)));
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
    app.add_plugin(real_vehicles::plugin);
    app.add_systems(Stage::Startup, setup);

    let arguments: Vec<String> = std::env::args().collect();
    if arguments.get(1).map(String::as_str) != Some("--shot") {
        app.run().expect("the window closed with an error");
        return;
    }
    let folder = arguments.get(2).expect("--shot needs a folder");
    let wanted = arguments.get(3);
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");
    std::fs::create_dir_all(folder).expect("could not make the folder for the pictures");
    app.tick(0.02);
    for (name, eye, target) in VIEWS {
        if wanted.is_some_and(|wanted| !wanted.split(',').any(|part| part == name)) {
            continue;
        }
        let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
        for mut transform in cameras.iter_mut(&mut app.world) {
            *transform = Transform::from_translation(eye).looking_at(target, Vec3::Y);
        }
        for (style, end) in [(ArtStyle::Stylized, ""), (ArtStyle::LowPoly, "_low_poly")] {
            *app.world.resource_mut::<ArtStyle>() = style;
            app.tick(0.02);
            let picture = renderer
                .capture(&mut app.world, 1600, 900)
                .expect("could not read the picture back");
            let path = format!("{folder}/{name}{end}.png");
            let (width, height) = (picture.width, picture.height);
            let kind = image::ColorType::Rgba8;
            image::save_buffer(&path, &picture.rgba, width, height, kind)
                .expect("could not save the picture");
            println!("saved {path}");
        }
    }
}
