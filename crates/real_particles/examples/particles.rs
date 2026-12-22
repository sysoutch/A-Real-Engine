//! Shows the particle presets in 3D and 2D.
//!
//! `cargo run -p real_particles --example particles` opens a window: Tab
//! switches between 3D and 2D, Space repeats the explosion and the dust, and
//! WASD, Q/E and the right mouse button fly. `-- --shot <folder>` saves
//! pictures instead.

use real_engine::prelude::*;
use real_particles::{presets, EmitterSettings, ParticleEmitter};

/// The 2D effects are far away from the 3D ones, so the cameras never see both.
const FLAT: Vec3 = Vec3::new(1000.0, 0.0, 0.0);
const SPACING: f32 = 2.35;
/// What stands on a pedestal, left to right. Snow and rain fall behind them.
const SHOWN: [&str; 8] = [
    "fire",
    "smoke",
    "sparks",
    "explosion",
    "magic",
    "glitter",
    "confetti",
    "dust",
];

fn place(index: usize) -> f32 {
    (index as f32 - (SHOWN.len() - 1) as f32 / 2.0) * SPACING
}

/// Where a pedestal stands. The row bends away from the camera.
fn spot(index: usize) -> Vec3 {
    let x = place(index);
    Vec3::new(x, 0.0, x * x * -0.03)
}

fn settings_of(name: &str) -> EmitterSettings {
    let (_, make) = presets::ALL
        .iter()
        .find(|(known, _)| *known == name)
        .expect("a preset with this name");
    EmitterSettings {
        seed: Some(7),
        // Kept alive so that Space can restart them.
        despawn_when_finished: false,
        ..make()
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    mut environment: ResMut<Environment>,
) {
    environment.sky = srgb(0.04, 0.06, 0.15);
    environment.horizon = srgb(0.23, 0.24, 0.38);
    environment.ambient = 1.2;
    environment.look.bloom = 0.55;
    environment.look.bloom_threshold = 0.6;
    environment.look.contrast = 1.08;
    environment.look.vignette = 0.2;
    commands.spawn((
        DirectionalLight {
            color: Vec3::new(0.6, 0.7, 1.0),
            intensity: 2.8,
            shadows: true,
        },
        Transform::default().looking_at(Vec3::new(-0.5, -0.7, -0.5), Vec3::Y),
    ));
    commands.spawn(MeshRenderer {
        mesh: meshes.add(Mesh::plane(120.0, 1)),
        material: materials.add(Material {
            // Bare, trodden earth that is a little wet.
            color2: srgb(0.27, 0.27, 0.31),
            color: srgb(0.21, 0.23, 0.27),
            params: Vec4::new(1.0, 0.5, 1.0, 0.6),
            ..Material::ground()
        }),
    });
    let base = meshes.add(Mesh::cylinder(0.95, 0.18));
    let top = meshes.add(Mesh::cylinder(0.78, 0.22));
    let stone = materials.add(Material::lit(srgb(0.42, 0.43, 0.50)).metallic_roughness(0.0, 0.8));
    let dark = materials.add(Material::lit(srgb(0.28, 0.29, 0.36)).metallic_roughness(0.0, 0.8));

    for (index, name) in SHOWN.into_iter().enumerate() {
        let spot = spot(index);
        let height = match name {
            "explosion" | "glitter" => 1.7,
            _ => 0.45,
        };
        for (mesh, material, y) in [(base, dark, 0.09), (top, stone, 0.29)] {
            commands.spawn((
                MeshRenderer { mesh, material },
                Transform::from_translation(spot + Vec3::Y * y),
            ));
        }
        let lamp = match name {
            "fire" => Some((Vec3::new(1.0, 0.5, 0.16), 9.0)),
            "sparks" => Some((Vec3::new(1.0, 0.7, 0.35), 3.5)),
            "magic" => Some((Vec3::new(0.35, 0.5, 1.0), 5.0)),
            _ => None,
        };
        if let Some((color, intensity)) = lamp {
            commands.spawn((
                PointLight {
                    color,
                    intensity,
                    range: 6.0,
                },
                Transform::from_translation(spot + Vec3::new(0.0, 1.1, 0.5)),
            ));
        }
        // A fire is flames and what they carry up.
        let embers = (name == "fire").then_some("embers");
        for name in [name].into_iter().chain(embers) {
            commands.spawn((
                ParticleEmitter::new(settings_of(name)),
                Transform::from_translation(spot + Vec3::Y * height),
            ));
            commands.spawn((
                ParticleEmitter::new(settings_of(name).in_2d()),
                Transform::from_translation(FLAT + Vec3::new(spot.x, height - 2.4, 1.0)),
            ));
        }
        commands.spawn((
            Sprite {
                size: Vec2::new(1.6, 0.3),
                color: srgb(0.36, 0.37, 0.42),
                ..Default::default()
            },
            Transform::from_translation(FLAT + Vec3::new(spot.x, -2.15, 0.0)),
        ));
    }
    for (name, x, height) in [("snow", -9.0, 7.5), ("rain", 9.0, 9.0)] {
        commands.spawn((
            ParticleEmitter::new(settings_of(name)),
            Transform::from_xyz(x, height, -9.0),
        ));
        commands.spawn((
            ParticleEmitter::new(settings_of(name).in_2d()),
            Transform::from_translation(FLAT + Vec3::new(x * 0.7, 6.5, -1.0)),
        ));
    }
    commands.spawn(view(false));
}

fn view(flat: bool) -> (Camera, Transform) {
    if flat {
        (
            Camera::orthographic(13.5),
            Transform::from_translation(FLAT),
        )
    } else {
        look(Vec3::new(0.0, 2.3, 8.8), Vec3::new(0.0, 2.25, 0.0))
    }
}

fn look(eye: Vec3, target: Vec3) -> (Camera, Transform) {
    (
        Camera::perspective(),
        Transform::from_translation(eye).looking_at(target, Vec3::Y),
    )
}

fn control(
    time: Res<Time>,
    input: Res<Input>,
    mut window: ResMut<WindowState>,
    mut exit: ResMut<AppExit>,
    camera: Single<(&mut Camera, &mut Transform)>,
    mut emitters: Query<&mut ParticleEmitter>,
    mut flat: Local<bool>,
) {
    let (mut camera, mut transform) = camera.into_inner();
    exit.0 |= input.key_pressed(KeyCode::Escape);
    if input.key_pressed(KeyCode::Tab) {
        *flat = !*flat;
        (*camera, *transform) = view(*flat);
    }
    if input.key_pressed(KeyCode::Space) {
        for mut emitter in &mut emitters {
            if !emitter.settings.looping {
                emitter.restart();
            }
        }
    }
    window.cursor_locked = !*flat && input.mouse(MouseButton::Right);
    if window.cursor_locked {
        let (yaw, pitch, _) = transform.rotation.to_euler(EulerRot::YXZ);
        let pitch = (pitch - input.mouse_delta.y * 0.002).clamp(-1.5, 1.5);
        transform.rotation =
            Quat::from_euler(EulerRot::YXZ, yaw - input.mouse_delta.x * 0.002, pitch, 0.0);
    }
    if !*flat {
        let movement = transform.forward() * input.key_axis(KeyCode::KeyS, KeyCode::KeyW)
            + transform.right() * input.key_axis(KeyCode::KeyA, KeyCode::KeyD)
            + Vec3::Y * input.key_axis(KeyCode::KeyQ, KeyCode::KeyE);
        transform.translation += movement.normalize_or_zero() * 6.0 * time.delta;
    }
}

fn main() {
    let mut app = App::new();
    app.add_plugin(real_particles::plugin);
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
        title: "A Real Engine: particles".into(),
        ..Default::default()
    });
    app.add_systems(Stage::Update, control);
    app.run().expect("the window closed with an error");
}

#[cfg(not(target_arch = "wasm32"))]
fn save_pictures(mut app: App, folder: &str) {
    std::fs::create_dir_all(folder).expect("could not make the folder for the pictures");
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");
    let close = |index: usize| {
        let spot = spot(index);
        look(
            spot + Vec3::new(0.0, 1.9, 4.2),
            spot + Vec3::new(0.0, 1.4, 0.0),
        )
    };
    app.tick(0.0);
    let mut now = 0;
    // The number is the time of the picture in hundredths of a second.
    for (name, time, (camera, transform)) in [
        ("explosion_1", 8, close(3)),
        ("glitter", 20, close(5)),
        ("overview", 30, view(false)),
        ("overview_2d", 30, view(true)),
        ("explosion_2", 32, close(3)),
        ("dust", 36, close(7)),
        ("explosion_3", 60, close(3)),
        ("confetti", 60, close(6)),
        ("fire", 80, close(0)),
        ("smoke", 80, close(1)),
        ("sparks", 80, close(2)),
        ("magic", 80, close(4)),
        (
            "snow",
            80,
            look(Vec3::new(-9.0, 2.5, -3.0), Vec3::new(-9.0, 3.0, -9.0)),
        ),
        (
            "rain",
            80,
            look(Vec3::new(9.0, 2.5, -3.0), Vec3::new(9.0, 3.0, -9.0)),
        ),
    ] {
        while now < time {
            app.tick(0.02);
            now += 2;
        }
        let mut cameras = app.world.query::<(&mut Camera, &mut Transform)>();
        for mut view in cameras.iter_mut(&mut app.world) {
            (*view.0, *view.1) = (camera, transform);
        }
        app.tick(0.0);
        let picture = renderer
            .capture(&mut app.world, 1920, 1080)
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
