//! Shows the particle presets in 3D and 2D.
//!
//! `cargo run -p real_particles --example particles` opens a window: Tab
//! switches between 3D and 2D, Space repeats the explosion and the dust, and
//! WASD, Q/E and the right mouse button fly. `-- --shot <folder>` saves
//! pictures instead.

use real_engine::prelude::*;
use real_particles::{presets, ParticleEmitter};

/// The 2D effects are far away from the 3D ones, so the cameras never see both.
const FLAT: Vec3 = Vec3::new(1000.0, 0.0, 0.0);
const SPACING: f32 = 3.2;

fn place(index: usize) -> f32 {
    (index as f32 - 2.5) * SPACING
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    mut environment: ResMut<Environment>,
) {
    environment.sky = srgb(0.05, 0.07, 0.16);
    environment.horizon = srgb(0.20, 0.22, 0.34);
    environment.ambient = 1.5;
    commands.spawn((
        DirectionalLight {
            color: Vec3::new(0.6, 0.7, 1.0),
            intensity: 2.5,
            shadows: true,
        },
        Transform::default().looking_at(Vec3::new(-0.4, -0.8, -0.5), Vec3::Y),
    ));
    commands.spawn(MeshRenderer {
        mesh: meshes.add(Mesh::plane(80.0, 1)),
        material: materials.add(Material::lit(srgb(0.24, 0.25, 0.29))),
    });
    let pedestal = meshes.add(Mesh::cuboid(Vec3::new(1.6, 0.3, 1.6)));
    let stone = materials.add(Material::lit(srgb(0.36, 0.37, 0.42)));

    let mut index = 0;
    for (name, preset) in presets::ALL {
        let mut settings = preset();
        settings.seed = Some(7);
        // Kept alive so that Space can restart them.
        settings.despawn_when_finished = false;

        if name == "snow" {
            commands.spawn((
                ParticleEmitter::new(settings.clone()),
                Transform::from_xyz(0.0, 7.5, -9.0).with_scale(Vec3::new(1.5, 1.0, 1.0)),
            ));
            commands.spawn((
                ParticleEmitter::new(settings.in_2d()),
                Transform::from_translation(FLAT + Vec3::new(0.0, 5.5, -1.0))
                    .with_scale(Vec3::new(1.8, 1.0, 1.0)),
            ));
            continue;
        }

        let x = place(index);
        index += 1;
        let height = if name == "explosion" { 1.6 } else { 0.5 };
        commands.spawn((
            MeshRenderer {
                mesh: pedestal,
                material: stone,
            },
            Transform::from_xyz(x, 0.15, 0.0),
        ));
        commands.spawn((
            ParticleEmitter::new(settings.clone()),
            Transform::from_xyz(x, height, 0.0),
        ));
        commands.spawn((
            Sprite {
                size: Vec2::new(1.6, 0.3),
                color: srgb(0.36, 0.37, 0.42),
                ..Default::default()
            },
            Transform::from_translation(FLAT + Vec3::new(x, -1.85, 0.0)),
        ));
        commands.spawn((
            ParticleEmitter::new(settings.in_2d()),
            Transform::from_translation(FLAT + Vec3::new(x, height - 2.0, 1.0)),
        ));
    }
    commands.spawn(view(false));
}

fn view(flat: bool) -> (Camera, Transform) {
    if flat {
        (
            Camera::orthographic(11.5),
            Transform::from_translation(FLAT),
        )
    } else {
        look(Vec3::new(0.0, 2.6, 10.5), Vec3::new(0.0, 1.9, 0.0))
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
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");
    let close = |index: usize| {
        let x = place(index);
        look(Vec3::new(x, 1.9, 4.2), Vec3::new(x, 1.4, 0.0))
    };
    app.tick(0.0);
    let mut now = 0;
    // The number is the time of the picture in hundredths of a second.
    for (name, time, (camera, transform)) in [
        ("explosion_1", 8, close(3)),
        ("overview", 20, view(false)),
        ("overview_2d", 20, view(true)),
        ("explosion_2", 24, close(3)),
        ("dust", 26, close(5)),
        ("explosion_3", 60, close(3)),
        ("fire", 80, close(0)),
        ("smoke", 80, close(1)),
        ("sparks", 80, close(2)),
        ("magic", 80, close(4)),
        (
            "snow",
            80,
            look(Vec3::new(0.0, 2.5, -3.0), Vec3::new(0.0, 3.0, -9.0)),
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
