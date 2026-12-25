//! A square at night with many lamps, to see them and to measure what they
//! cost.
//!
//! `cargo run --release -p real_engine --example lamps` shows it. `-- --time`
//! prints how long a picture takes with more and more lamps, and
//! `-- --shot <folder>` saves pictures in both styles.

use real_engine::prelude::*;

/// Meters between two pillars, each with a lamp on both sides.
const SPACING: f32 = 6.0;
#[cfg(not(target_arch = "wasm32"))]
const SIZE: (u32, u32) = (1920, 1080);
#[cfg(not(target_arch = "wasm32"))]
const FRAMES: u32 = 60;
#[cfg(not(target_arch = "wasm32"))]
const COUNTS: [usize; 6] = [0, 8, 32, 128, 256, 1000];

/// The place in the row of lamps, the nearest to the camera first.
#[derive(Component)]
struct Number(usize);

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
) {
    let eye = Vec3::new(3.0, 7.0, 16.0);
    commands.spawn((
        Camera::perspective(),
        Transform::from_translation(eye).looking_at(Vec3::new(-6.0, 0.0, -14.0), Vec3::Y),
    ));
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::plane(400.0, 32)),
            material: materials
                .add(Material::lit(srgb(0.5, 0.5, 0.52)).metallic_roughness(0.0, 0.45)),
        },
        Transform::default(),
    ));

    let pillar = meshes.add(Mesh::cuboid(Vec3::new(0.8, 3.0, 0.8)));
    let ball = meshes.add(Mesh::sphere(0.9));
    let stone = materials.add(Material::lit(srgb(0.75, 0.72, 0.66)).metallic_roughness(0.0, 0.8));
    let metal = materials.add(Material::lit(srgb(0.9, 0.75, 0.5)).metallic_roughness(1.0, 0.25));
    let drawn = materials.add(Material::toon(srgb(0.85, 0.85, 0.85)));
    let mut places = Vec::new();
    for row in 0..24 {
        for column in 0..24 {
            let x = (column as f32 - 11.5) * SPACING;
            let z = 8.0 - row as f32 * SPACING;
            commands.spawn((
                MeshRenderer {
                    mesh: pillar,
                    material: stone,
                },
                Transform::from_xyz(x, 1.5, z),
            ));
            let material = if (row + column) % 2 == 0 {
                metal
            } else {
                drawn
            };
            commands.spawn((
                MeshRenderer {
                    mesh: ball,
                    material,
                },
                Transform::from_xyz(x + SPACING * 0.5, 0.9, z),
            ));
            places.push(Vec3::new(x - 1.1, 1.7, z));
            places.push(Vec3::new(x + 1.1, 1.7, z));
        }
    }
    places.sort_by(|a, b| a.distance(eye).total_cmp(&b.distance(eye)));
    for (index, place) in places.into_iter().enumerate() {
        let hue = index as f32 * 2.4;
        let color = [0.0, 2.1, 4.2].map(|shift| 0.55 + 0.45 * (hue + shift).sin());
        let mut lamp = commands.spawn((
            Number(index),
            PointLight {
                color: Vec3::from(color),
                intensity: 0.0,
                range: 6.0,
            },
            Transform::from_translation(place),
        ));
        if index % 3 == 0 {
            // Every third one shines down like a lantern.
            lamp.insert((
                SpotCone::default(),
                Transform::from_translation(place + Vec3::Y).looking_at(place - Vec3::Y, Vec3::X),
            ));
        }
    }
}

fn shine(app: &mut App, count: usize) {
    let mut lamps = app.world.query::<(&Number, &mut PointLight)>();
    for (number, mut lamp) in lamps.iter_mut(&mut app.world) {
        lamp.intensity = if number.0 < count { 14.0 } else { 0.0 };
        // Out of the way, so that dark ones do not take the place of others.
        lamp.range = if number.0 < count { 6.0 } else { 0.01 };
    }
    app.tick(0.0);
}

fn main() {
    let mut app = App::new();
    app.insert_resource(Environment {
        sky: Vec4::new(0.01, 0.012, 0.03, 1.0),
        horizon: Vec4::new(0.02, 0.02, 0.04, 1.0),
        look: Look::preset(LookPreset::Natural),
        ..Default::default()
    });
    app.insert_resource(Quality {
        level: QualityLevel::High,
        auto_tune: false,
        ..Default::default()
    });
    app.add_systems(Stage::Startup, setup);
    app.tick(0.0);
    #[cfg(not(target_arch = "wasm32"))]
    if measure(&mut app) {
        return;
    }
    shine(&mut app, usize::MAX);
    app.run().expect("the window closed with an error");
}

/// Does what the command line asks for. Gives false if it asks for nothing.
#[cfg(not(target_arch = "wasm32"))]
fn measure(app: &mut App) -> bool {
    let arguments: Vec<String> = std::env::args().collect();
    let wanted = arguments.get(1).map(String::as_str);
    if wanted.is_none() {
        return false;
    }
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");

    if wanted == Some("--shot") {
        let folder = arguments.get(2).expect("--shot needs a folder");
        std::fs::create_dir_all(folder).expect("could not make the folder");
        for (name, count, style) in [
            ("few", 8, ArtStyle::Stylized),
            ("many", 1000, ArtStyle::Stylized),
            ("low_poly", 1000, ArtStyle::LowPoly),
        ] {
            app.world.insert_resource(style);
            shine(app, count);
            let picture = renderer
                .capture(&mut app.world, SIZE.0, SIZE.1)
                .expect("could not take the picture");
            let file = std::path::Path::new(folder).join(format!("{name}.png"));
            let (width, height) = (picture.width, picture.height);
            let kind = image::ColorType::Rgba8;
            image::save_buffer(&file, &picture.rgba, width, height, kind)
                .expect("could not save the picture");
        }
        return true;
    }
    println!("{:>6} {:>8} {:>9}", "lamps", "ms", "prepare");
    renderer.time_frames(&mut app.world, SIZE, FRAMES);
    for count in COUNTS {
        shine(app, count);
        renderer.time_frames(&mut app.world, SIZE, 5);
        let time = renderer.time_frames(&mut app.world, SIZE, FRAMES);
        let prepare = app.world.resource::<FrameStats>().prepare_ms;
        println!("{count:>6} {time:>8.2} {prepare:>7.2}ms");
    }
    true
}
