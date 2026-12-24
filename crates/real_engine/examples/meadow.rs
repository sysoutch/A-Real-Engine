//! A wide meadow of many pieces of grass, as a game made in the editor has it,
//! to look at how grass thins out with the distance and what that saves.
//!
//! `cargo run --release -p real_engine --example meadow` opens a window: WASD,
//! Q/E and the right mouse button to fly, L goes through the quality levels.
//! `-- --time` prints what each quality level costs.
//! `-- --shot <folder>` saves pictures from near and far on every level.
//! `-- --walk <folder>` saves pictures of a few steps, to look for grass that
//! jumps up.

use real_engine::prelude::*;

/// The width of one piece of grass, and how many stand along a side.
const PIECE: f32 = 10.0;
const SIDE: i32 = 16;
/// The size of the picture that is timed.
#[cfg(not(target_arch = "wasm32"))]
const SIZE: (u32, u32) = (1920, 1080);

/// Where to look from: a name, a place, and what is in the middle.
const VIEWS: [(&str, Vec3, Vec3); 4] = [
    ("eyes", Vec3::new(0.0, 1.7, 60.0), Vec3::new(4.0, 0.6, 30.0)),
    (
        "above",
        Vec3::new(-30.0, 9.0, 60.0),
        Vec3::new(0.0, 0.0, 20.0),
    ),
    (
        "high",
        Vec3::new(-40.0, 34.0, 74.0),
        Vec3::new(0.0, 0.0, 0.0),
    ),
    ("down", Vec3::new(5.0, 16.0, 10.0), Vec3::new(5.0, 0.0, 7.0)),
];

fn chance(number: i32) -> f32 {
    let mixed = (number as u32).wrapping_mul(2_654_435_761) ^ 0x5bd1_e995;
    (mixed.wrapping_mul(1_103_515_245) >> 8) as f32 / (1 << 24) as f32
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    mut environment: ResMut<Environment>,
) {
    SkyPreset::Fair.change(&mut environment);
    let (_, eye, target) = VIEWS[0];
    commands.spawn((
        Camera::perspective(),
        Transform::from_translation(eye).looking_at(target, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight::default(),
        Transform::default().looking_at(Vec3::new(-0.55, -0.62, -0.45), Vec3::Y),
    ));
    let width = SIDE as f32 * PIECE;
    commands.spawn(MeshRenderer {
        mesh: meshes.add(Mesh::plane(width + 60.0, 32)),
        material: materials.add(Material::ground()),
    });
    let grass = materials.add(Material::grass());
    let patch = meshes.add(Mesh::grass(PIECE, 9000, 0.45, |_, _| Some(0.0)));
    let leaves = materials.add(Material::bush());
    let bush = meshes.add(Mesh::bushes(0.0, 1, 1.0, |_, _| Some(0.0)));
    for row in 0..SIDE {
        for column in 0..SIDE {
            let number = row * SIDE + column;
            let middle = |index: i32| (index as f32 + 0.5) * PIECE - width * 0.5;
            let turn = (chance(number) * 4.0).floor() * std::f32::consts::FRAC_PI_2;
            commands.spawn((
                MeshRenderer {
                    mesh: patch,
                    material: grass,
                },
                Transform::from_xyz(middle(column), 0.0, middle(row))
                    .with_rotation(Quat::from_rotation_y(turn)),
            ));
            for other in 1..4 {
                let beside = |more: i32| (chance(number * 8 + other * 2 + more) - 0.5) * PIECE;
                commands.spawn((
                    MeshRenderer {
                        mesh: bush,
                        material: leaves,
                    },
                    Transform::from_xyz(middle(column) + beside(0), 0.0, middle(row) + beside(1))
                        .with_rotation(Quat::from_rotation_y(chance(number + other) * 6.3))
                        .with_scale(Vec3::splat(0.8 + chance(number * 3 + other) * 0.7)),
                ));
            }
        }
    }
}

fn fly(
    time: Res<Time>,
    input: Res<Input>,
    mut window: ResMut<WindowState>,
    mut exit: ResMut<AppExit>,
    mut quality: ResMut<Quality>,
    mut camera: Single<&mut Transform, With<Camera>>,
) {
    exit.0 |= input.key_pressed(KeyCode::Escape);
    let digits = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
    ];
    for (key, (_, eye, target)) in digits.into_iter().zip(VIEWS) {
        if input.key_pressed(key) {
            **camera = Transform::from_translation(eye).looking_at(target, Vec3::Y);
        }
    }
    if input.key_pressed(KeyCode::KeyL) {
        let levels = QualityLevel::ALL;
        let index = levels.iter().position(|level| *level == quality.level);
        quality.level = levels[(index.unwrap_or(0) + 1) % levels.len()];
    }
    window.cursor_locked = input.mouse(MouseButton::Right);
    if window.cursor_locked {
        let looked = input.mouse_delta * 0.002;
        let (yaw, pitch, _) = camera.rotation.to_euler(EulerRot::YXZ);
        let pitch = (pitch - looked.y).clamp(-1.5, 1.5);
        camera.rotation = Quat::from_euler(EulerRot::YXZ, yaw - looked.x, pitch, 0.0);
    }
    let movement = camera.forward() * input.key_axis(KeyCode::KeyS, KeyCode::KeyW)
        + camera.right() * input.key_axis(KeyCode::KeyA, KeyCode::KeyD)
        + Vec3::Y * input.key_axis(KeyCode::KeyQ, KeyCode::KeyE);
    let place = camera.translation + movement.normalize_or_zero() * 8.0 * time.delta;
    camera.translation = place.max(Vec3::new(f32::MIN, 0.6, f32::MIN));
}

#[cfg(not(target_arch = "wasm32"))]
fn look_from(app: &mut App, eye: Vec3, target: Vec3) {
    let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
    for mut transform in cameras.iter_mut(&mut app.world) {
        *transform = Transform::from_translation(eye).looking_at(target, Vec3::Y);
    }
    app.tick(0.0);
}

#[cfg(not(target_arch = "wasm32"))]
fn save(app: &mut App, renderer: &mut real_engine::render::Renderer, path: &str) {
    let picture = renderer
        .capture(&mut app.world, 1600, 900)
        .expect("could not read the picture back");
    image::save_buffer(
        path,
        &picture.rgba,
        picture.width,
        picture.height,
        image::ColorType::Rgba8,
    )
    .expect("could not save a picture");
}

/// Does what the words after the name of the program ask for. Gives whether
/// there was anything to do.
#[cfg(not(target_arch = "wasm32"))]
fn measure(app: &mut App) -> bool {
    let arguments: Vec<String> = std::env::args().collect();
    let Some(task) = arguments.get(1).map(String::as_str) else {
        return false;
    };
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");
    app.tick(0.0);
    let folder = arguments.get(2).cloned().unwrap_or_default();
    if task != "--time" {
        std::fs::create_dir_all(&folder).expect("could not make the folder");
    }
    if task == "--walk" {
        app.world.resource_mut::<Quality>().level = QualityLevel::High;
        for step in 0..12 {
            let forward = Vec3::NEG_Z * step as f32 * 0.25;
            let (_, eye, target) = VIEWS[0];
            look_from(app, eye + forward, target + forward);
            save(app, &mut renderer, &format!("{folder}/step_{step:02}.png"));
        }
        return true;
    }
    println!(
        "{:<8} {:<7} {:>8} {:>12} {:>7}",
        "", "", "ms", "triangles", "draws"
    );
    for level in QualityLevel::ALL {
        app.world.resource_mut::<Quality>().level = level;
        for (name, eye, target) in VIEWS {
            look_from(app, eye, target);
            if task == "--shot" {
                let path = format!("{folder}/{name}_{}.png", level.name());
                save(app, &mut renderer, &path);
                continue;
            }
            // The best of a few rounds, because other programs run too.
            let times = (0..4).map(|_| renderer.time_frames(&mut app.world, SIZE, 20));
            let time = times.fold(f32::MAX, f32::min);
            let stats = *app.world.resource::<FrameStats>();
            println!(
                "{:<8} {name:<7} {time:>8.2} {:>12} {:>7}",
                level.name(),
                stats.triangles,
                stats.draws
            );
        }
    }
    true
}

fn main() {
    let mut app = App::new();
    app.add_systems(Stage::Startup, setup);
    #[cfg(not(target_arch = "wasm32"))]
    if measure(&mut app) {
        return;
    }
    app.insert_resource(WindowConfig {
        title: "A Real Engine: a meadow".into(),
        ..Default::default()
    });
    app.add_systems(Stage::Update, fly);
    app.run().expect("the window closed with an error");
}
