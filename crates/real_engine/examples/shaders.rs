//! Shows the water, snow and ice, and stylized grass shaders.
//!
//! `cargo run --example shaders` opens a window: WASD, Q/E and right mouse
//! button to fly. `-- --shot <folder>` saves pictures instead.

use real_engine::prelude::*;

const LAKE: Vec2 = Vec2::new(0.0, 6.0);

/// A lake in the middle, meadow on the left, snowy hills on the right and behind.
fn ground(x: f32, z: f32) -> f32 {
    let bumps = (x * 0.31).sin() * (z * 0.27).cos() * 0.35;
    let hills = ((x - 6.0) * 0.12).clamp(0.0, 1.0) + ((-z - 6.0) * 0.08).clamp(0.0, 1.0);
    let ridges = (x * 0.42 + z * 0.2).sin() * 1.1 + (z * 0.55 - x * 0.13).cos() * 0.9;
    let shore = ((Vec2::new(x, z).distance(LAKE) - 6.0) * 0.28).clamp(-1.0, 0.45);
    shore * 2.0 + bumps + hills * (2.6 + ridges)
}

fn snowy(x: f32, z: f32) -> f32 {
    let edge = (x * 0.9).sin() * 0.8 + (z * 0.7).cos() * 0.8;
    ((x - 5.0 + edge) * 0.5).max((-z - 6.0 + edge) * 0.5)
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
) {
    commands.spawn((
        Camera::perspective(),
        Transform::from_xyz(-7.0, 4.2, 17.0).looking_at(Vec3::new(1.5, 0.6, 0.0), Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight::default(),
        Transform::default().looking_at(Vec3::new(-0.55, -0.62, -0.45), Vec3::Y),
    ));

    let soil = materials.add(Material::lit(srgb(0.24, 0.36, 0.10)).metallic_roughness(0.0, 0.95));
    let snow = materials.add(Material::snow_ice());
    let water = materials.add(Material::water());
    let grass = materials.add(Material::grass());

    // The snow lies slightly above the soil, and sinks below it at its edge.
    commands.spawn(MeshRenderer {
        mesh: meshes.add(Mesh::terrain(60.0, 200, ground)),
        material: soil,
    });
    commands.spawn(MeshRenderer {
        mesh: meshes.add(Mesh::terrain(60.0, 240, |x, z| {
            ground(x, z) + snowy(x, z).clamp(-0.3, 0.18)
        })),
        material: snow,
    });
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::plane(24.0, 160)),
            material: water,
        },
        Transform::from_xyz(LAKE.x, 0.0, LAKE.y),
    ));
    commands.spawn(MeshRenderer {
        mesh: meshes.add(Mesh::grass(44.0, 90_000, 0.55, |x, z| {
            let y = ground(x, z);
            (y > 0.35 && snowy(x, z) < -0.1).then_some(y)
        })),
        material: grass,
    });

    // Ice boulders.
    let boulder = meshes.add(Mesh::sphere(1.0));
    let block = meshes.add(Mesh::cuboid(Vec3::ONE));
    for (mesh, x, z, scale, turn) in [
        (boulder, 7.5, 3.0, Vec3::new(1.3, 1.1, 1.2), 0.0),
        (boulder, 10.5, 0.5, Vec3::new(1.0, 1.6, 0.9), 0.6),
        (block, 8.6, -1.6, Vec3::new(1.1, 3.4, 1.0), 0.5),
        (block, 7.2, -2.6, Vec3::new(0.8, 2.2, 0.9), 1.1),
    ] {
        commands.spawn((
            MeshRenderer {
                mesh,
                material: snow,
            },
            Transform::from_xyz(x, ground(x, z) + scale.y * 0.4, z)
                .with_scale(scale)
                .with_rotation(Quat::from_euler(EulerRot::YXZ, turn, 0.12, 0.1)),
        ));
    }
}

fn fly(
    time: Res<Time>,
    input: Res<Input>,
    mut window: ResMut<WindowState>,
    mut exit: ResMut<AppExit>,
    mut camera: Single<&mut Transform, With<Camera>>,
) {
    exit.0 |= input.key_pressed(KeyCode::Escape);
    window.cursor_locked = input.mouse(MouseButton::Right);
    if window.cursor_locked {
        let (yaw, pitch, _) = camera.rotation.to_euler(EulerRot::YXZ);
        let pitch = (pitch - input.mouse_delta.y * 0.002).clamp(-1.5, 1.5);
        camera.rotation =
            Quat::from_euler(EulerRot::YXZ, yaw - input.mouse_delta.x * 0.002, pitch, 0.0);
    }
    let movement = camera.forward() * input.key_axis(KeyCode::KeyS, KeyCode::KeyW)
        + camera.right() * input.key_axis(KeyCode::KeyA, KeyCode::KeyD)
        + Vec3::Y * input.key_axis(KeyCode::KeyQ, KeyCode::KeyE);
    camera.translation += movement.normalize_or_zero() * 8.0 * time.delta;
}

fn main() {
    let mut app = App::new();
    app.add_systems(Stage::Startup, setup);

    #[cfg(not(target_arch = "wasm32"))]
    {
        let arguments: Vec<String> = std::env::args().collect();
        if arguments.get(1).map(String::as_str) == Some("--shot") {
            let folder = arguments.get(2).expect("--shot needs a folder");
            save_pictures(app, folder);
            return;
        }
    }
    app.insert_resource(WindowConfig {
        title: "A Real Engine: water, snow and ice, grass".into(),
        ..Default::default()
    });
    app.add_systems(Stage::Update, fly);
    app.run().expect("the window closed with an error");
}

#[cfg(not(target_arch = "wasm32"))]
fn save_pictures(mut app: App, folder: &str) {
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");
    for (name, eye, target) in [
        (
            "overview",
            Vec3::new(-7.0, 4.2, 17.0),
            Vec3::new(1.5, 0.6, 0.0),
        ),
        (
            "water",
            Vec3::new(-2.5, 1.5, 12.5),
            Vec3::new(1.0, 0.0, 4.0),
        ),
        (
            "snow_ice",
            Vec3::new(5.0, 3.6, 4.6),
            Vec3::new(8.6, 1.9, -1.0),
        ),
        (
            "grass",
            Vec3::new(-8.0, 2.3, 9.5),
            Vec3::new(-13.0, 0.8, 3.0),
        ),
    ] {
        for _ in 0..20 {
            app.tick(0.05);
        }
        let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
        for mut transform in cameras.iter_mut(&mut app.world) {
            *transform = Transform::from_translation(eye).looking_at(target, Vec3::Y);
        }
        app.tick(0.0);
        let picture = renderer
            .capture(&mut app.world, 1280, 720)
            .expect("could not read the picture back");
        let path = format!("{folder}/{name}.png");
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
