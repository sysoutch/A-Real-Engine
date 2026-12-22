//! Shows a 3D model: `cargo run -p real_demos --example show_model -- fox.glb`.
//! Drag to look around it, and use the wheel to get closer. The left and right
//! keys change its animation.

use std::path::PathBuf;

use real_animation::AnimationPlayer;
use real_demos::launch;
use real_engine::prelude::*;
use real_runtime::pack_file;
use real_scene::{spawn_one, SceneEntity};

#[derive(Component)]
struct Orbit {
    center: Vec3,
    distance: f32,
    turn: f32,
    tilt: f32,
    last: Vec2,
}

fn main() {
    let pictures = [(0.1, "model-front"), (0.2, "model-side")];
    launch("A Real Engine: model", game, bot, &pictures);
}

/// Turns the model for the second picture.
fn bot(world: &mut World, time: f32) {
    if time > 0.15 {
        let mut orbits = world.query::<&mut Orbit>();
        orbits
            .iter_mut(world)
            .for_each(|mut orbit| orbit.turn = 1.1);
    }
}

fn game(app: &mut App) {
    let path = PathBuf::from(std::env::args().next_back().unwrap_or_default());
    let model = std::fs::read(&path)
        .map_err(|error| error.to_string())
        .and_then(|bytes| pack_file(&path, &bytes));
    let model = match model {
        Ok(model) => model,
        Err(error) => panic!("give the path of a .glb or .gltf file: {error}"),
    };
    app.add_plugin(real_runtime::plugin);
    let world = &mut app.world;
    real_runtime::add_model(world, "model", &model).expect("the model cannot be used");
    let description = SceneEntity {
        prefab: Some("model".into()),
        ..Default::default()
    };
    spawn_one(world, &description).expect("the model cannot be used");
    app.update_transforms();

    let world = &mut app.world;
    let mut parts = world.query::<(&GlobalTransform, &MeshRenderer)>();
    let meshes = world.resource::<Assets<Mesh>>();
    let points = parts.iter(world).flat_map(|(place, part)| {
        let mesh = meshes.get(part.mesh).into_iter();
        let vertices = mesh.flat_map(|mesh| &mesh.vertices);
        vertices.map(|vertex| place.0.transform_point3(vertex.position.into()))
    });
    let (low, high) = points.fold(
        (Vec3::INFINITY, Vec3::NEG_INFINITY),
        |(low, high), point| (low.min(point), high.max(point)),
    );
    let size = (high - low).length().max(1e-3);
    println!("size {}, parts {}", high - low, parts.iter(world).count());
    let mut environment = world.resource_mut::<Environment>();
    environment.fog_density = 0.0;
    environment.shadow_distance = size;
    world.spawn((
        Camera {
            projection: Projection::Perspective {
                fov_y: 0.7,
                near: size * 0.005,
                far: size * 20.0,
            },
            ..Camera::perspective()
        },
        Orbit {
            center: (low + high) * 0.5,
            distance: size * 1.1,
            turn: 0.4,
            tilt: 0.3,
            last: Vec2::ZERO,
        },
    ));
    world.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(1.0, 2.0, 1.5).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    app.add_systems(Stage::Update, (look_around, change_animation));
}

fn change_animation(
    input: Res<Input>,
    clips: Res<Assets<AnimationClip>>,
    mut players: Query<&mut AnimationPlayer>,
) {
    let next = input.key_pressed(KeyCode::ArrowRight);
    let last = input.key_pressed(KeyCode::ArrowLeft);
    let names = clips.names();
    for mut player in &mut players {
        let known = names.iter().position(|name| {
            let part = name.split_once('#').map(|(_, part)| part);
            part == Some(&player.clip) || *name == player.clip
        });
        let index = match known {
            Some(index) if next => (index + 1) % names.len(),
            Some(index) if last => (index + names.len() - 1) % names.len(),
            None => 0,
            Some(_) => continue,
        };
        player.clip = names[index].into();
        println!("{}", names[index]);
    }
}

fn look_around(input: Res<Input>, mut cameras: Query<(&mut Orbit, &mut Transform)>) {
    for (mut orbit, mut transform) in &mut cameras {
        let moved = (input.cursor - orbit.last) * 0.01;
        orbit.last = input.cursor;
        if input.mouse(MouseButton::Left) {
            orbit.turn -= moved.x;
            orbit.tilt = (orbit.tilt + moved.y).clamp(-1.5, 1.5);
        }
        orbit.distance *= 0.9f32.powf(input.scroll.y);
        let turn = Quat::from_euler(EulerRot::YXZ, orbit.turn, -orbit.tilt, 0.0);
        transform.rotation = turn;
        transform.translation = orbit.center + turn * Vec3::Z * orbit.distance;
    }
}
