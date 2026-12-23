//! Roads and their edges, painted into the ground. Every road goes with every
//! edge, and a railway lies on gravel.
//!
//! `cargo run --release -p real_engine --example roads -- --shot <folder>`
//! saves a picture of a few of them in each style. A size such as 2400x1200
//! may follow.

use real_engine::prelude::*;

/// How wide one piece of ground is, in meters.
const TILE: f32 = 6.0;

/// The road, its edge, and how wide that is.
const ROADS: [(Road, Option<PathEdge>, f32); 8] = [
    (Road::Concrete, Some(PathEdge::Dirt), 0.75),
    (Road::Earth, Some(PathEdge::Snow), 0.8),
    (Road::Asphalt, Some(PathEdge::Cobblestones), 0.42),
    (Road::Gravel, Some(PathEdge::Dirt), 0.6),
    (Road::Cobblestones, Some(PathEdge::Grass), 0.45),
    (Road::Sand, Some(PathEdge::Stones), 0.38),
    (Road::Snow, Some(PathEdge::Ice), 0.5),
    (Road::Ice, Some(PathEdge::Snow), 0.7),
];
/// Places worth looking from: a name, where the camera is and what it looks at.
const VIEWS: [(&str, Vec3, Vec3); 7] = [
    // A hill whose sides get steeper towards the right.
    (
        "slopes",
        Vec3::new(-40.0, 4.5, 11.0),
        Vec3::new(-40.0, 1.2, 0.0),
    ),
    (
        "slopes_near",
        Vec3::new(-36.2, 2.4, 5.6),
        Vec3::new(-37.2, 1.3, 1.6),
    ),
    ("roads", Vec3::new(0.0, 9.6, 11.6), Vec3::new(0.0, 0.0, 0.4)),
    (
        "stones",
        Vec3::new(-4.7, 1.0, 5.2),
        Vec3::new(-3.4, 0.0, 2.6),
    ),
    (
        "cobblestones",
        Vec3::new(-10.6, 1.0, 5.4),
        Vec3::new(-8.6, 0.0, 2.4),
    ),
    (
        "snow",
        Vec3::new(-3.4, 1.1, -0.2),
        Vec3::new(-2.3, 0.0, -2.8),
    ),
    ("wall", Vec3::new(38.4, 1.5, 3.0), Vec3::new(40.0, 0.9, 0.0)),
];

/// Bricks as a height map, where white is high.
fn bricks() -> Image {
    const SIZE: u32 = 256;
    let mut rgba = Vec::new();
    for y in 0..SIZE {
        for x in 0..SIZE {
            let at = Vec2::new(x as f32, y as f32) / SIZE as f32 * Vec2::new(4.0, 8.0);
            let shift = (at.y as u32 % 2) as f32 * 0.5;
            let brick = Vec2::new((at.x + shift).fract(), at.y.fract());
            // How far from the border, in bricks that are twice as wide as high.
            let inside = ((0.5 - (brick.x - 0.5).abs()) * 2.0).min(0.5 - (brick.y - 0.5).abs());
            let height = ((inside - 0.05) / 0.08).clamp(0.0, 1.0);
            let byte = (height * height * (3.0 - 2.0 * height) * 255.0) as u8;
            rgba.extend([byte, byte, byte, 255]);
        }
    }
    Image {
        width: SIZE,
        height: SIZE,
        rgba,
        nearest: false,
    }
}

/// Which of them has rails.
const RAILWAY: usize = 3;

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    mut images: ResMut<Assets<Image>>,
    mut simple: ResMut<SimpleMeshes>,
) {
    commands.spawn((
        Camera::perspective(),
        Transform::from_translation(VIEWS[2].1).looking_at(VIEWS[2].2, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight::default(),
        Transform::default().looking_at(Vec3::new(-0.55, -0.62, -0.45), Vec3::Y),
    ));
    // A wall that is flat but for its height map.
    let mut wall = Material::lit(srgb(0.74, 0.42, 0.33)).metallic_roughness(0.0, 0.85);
    wall.height_texture = Some(images.add(bricks()));
    wall.extra.y = 0.06;
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::cuboid(Vec3::splat(2.0))),
            material: materials.add(wall),
        },
        Transform::from_xyz(40.0, 1.0, 0.0),
    ));
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::plane(12.0, 1)),
            material: materials.add(Material::ground()),
        },
        Transform::from_xyz(40.0, 0.0, 0.0),
    ));
    let hill = |x: f32, z: f32| {
        let width = 3.4 - 0.32 * x.clamp(-6.0, 6.0);
        let slope = (3.0 - z.hypot(x * 0.45)) / width;
        let t = (slope + 0.5).clamp(0.0, 1.0);
        3.0 * t * t * (3.0 - 2.0 * t)
    };
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::terrain(20.0, 160, hill)),
            material: materials.add(Material::ground()),
        },
        Transform::from_xyz(-40.0, 0.0, 0.0),
    ));
    let tile = meshes.add(Mesh::plane(TILE, 1));
    for (index, (road, edge, width)) in ROADS.into_iter().enumerate() {
        let mut ground = Material::ground()
            .with_path(PathShape::Straight, 0.5)
            .with_road(road);
        if let Some(edge) = edge {
            ground = ground.with_path_edge(edge, width);
        }
        let (column, row) = (index % 4, index / 4);
        // The roads go away from the camera.
        let place =
            Transform::from_xyz((column as f32 - 1.5) * TILE, 0.0, (row as f32 - 0.5) * TILE)
                .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
        commands.spawn((
            MeshRenderer {
                mesh: tile,
                material: materials.add(ground),
            },
            place,
        ));
        if index == RAILWAY {
            let line = [Vec2::new(-TILE * 0.5, 0.0), Vec2::new(TILE * 0.5, 0.0)];
            let rails = meshes.add(Mesh::railway(&line, |_, _| Some(0.0)));
            let low = Mesh::simple_railway(&line, |_, _| Some(0.0)).faceted();
            simple.insert(rails, meshes.add(low));
            commands.spawn((
                MeshRenderer {
                    mesh: rails,
                    material: materials.add(Material::railway()),
                },
                place,
            ));
        }
    }
}

fn main() {
    let mut app = App::new();
    app.insert_resource(Environment {
        look: Look::preset(LookPreset::Natural),
        shadow_resolution: 8192,
        ..Default::default()
    });
    app.insert_resource(Quality {
        level: QualityLevel::Ultra,
        auto_tune: false,
        ..Default::default()
    });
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
