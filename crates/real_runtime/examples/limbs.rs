//! People on steps and slopes, who hold on to things and look at them.
//!
//! `cargo run -p real_runtime --example limbs -- --shot <folder>` saves
//! pictures of it, with and without `Limbs`.

use real_animation::AnimationPlayer;
use real_engine::prelude::*;
use real_physics::Collider;
use real_props::Figure;
use real_runtime::{Limbs, Reach};

#[derive(Component)]
struct Ball;

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
) {
    commands.spawn((
        Camera::perspective(),
        Transform::from_xyz(0.3, 2.3, -6.6).looking_at(Vec3::new(0.0, 0.85, 0.0), Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight::default(),
        Transform::default().looking_at(Vec3::new(-0.5, -0.8, 0.6), Vec3::Y),
    ));
    let cube = meshes.add(Mesh::cuboid(Vec3::ONE));
    let sphere = meshes.add(Mesh::sphere(0.12));
    let stone = materials.add(Material::lit(srgb(0.55, 0.56, 0.6)));
    let red = materials.add(Material::lit(srgb(0.9, 0.25, 0.15)));
    let mut block = |size: Vec3, place: Transform| {
        commands.spawn((
            MeshRenderer {
                mesh: cube,
                material: stone,
            },
            Collider::cuboid(Vec3::ONE),
            place.with_scale(size),
        ));
    };
    block(
        Vec3::new(14.0, 1.0, 8.0),
        Transform::from_xyz(0.0, -0.5, 0.0),
    );
    // A step below one foot, a slope to the side and one ahead.
    block(
        Vec3::new(1.0, 0.44, 1.0),
        Transform::from_xyz(-3.6, 0.0, 0.0),
    );
    let aside = Quat::from_rotation_z(0.35);
    block(
        Vec3::new(1.6, 0.3, 1.4),
        Transform::from_xyz(-1.3, 0.12, 0.0).with_rotation(aside),
    );
    let ahead = Quat::from_rotation_x(-0.4);
    block(
        Vec3::new(1.2, 0.3, 1.8),
        Transform::from_xyz(0.7, 0.2, 0.0).with_rotation(ahead),
    );
    let ball = Transform::from_xyz(2.75, 1.25, -0.42);
    commands.spawn((
        Ball,
        Name::new("Ball"),
        MeshRenderer {
            mesh: sphere,
            material: red,
        },
        ball,
    ));
    let hold = |part: &str, side: f32| Reach {
        part: part.into(),
        to: "Ball".into(),
        at: Vec3::X * 0.12 * side,
        strength: 1.0,
    };
    for (x, y, holds) in [
        (-3.1, 0.22, false),
        (-1.3, 0.28, false),
        (0.7, 0.36, false),
        (2.75, 0.0, true),
    ] {
        let reach = match holds {
            true => vec![hold("Hand right", 1.0), hold("Hand left", -1.0)],
            false => Vec::new(),
        };
        commands.spawn((
            Figure::default(),
            AnimationPlayer {
                model: "Person".into(),
                clip: "Idle".into(),
                ..Default::default()
            },
            Limbs {
                watch: "Ball".into(),
                reach,
                ..Default::default()
            },
            Transform::from_xyz(x, y, 0.0),
        ));
    }
}

fn swing(time: Res<Time>, mut balls: Query<&mut Transform, With<Ball>>) {
    for mut place in &mut balls {
        let turn = time.elapsed as f32 * 1.6;
        place.translation = Vec3::new(2.75 + turn.sin() * 0.25, 1.2 + turn.cos() * 0.25, -0.42);
    }
}

fn main() {
    let mut app = App::new();
    app.insert_resource(Quality {
        level: QualityLevel::High,
        auto_tune: false,
        ..Default::default()
    });
    let arguments: Vec<String> = std::env::args().collect();
    let folder = arguments.get(2).filter(|_| arguments[1] == "--shot");
    if folder.is_some() {
        app.insert_resource(real_audio::Audio::silent());
    }
    app.add_plugin(real_runtime::plugin);
    app.add_systems(Stage::Startup, setup);
    app.add_systems(Stage::Update, swing);
    let Some(folder) = folder else {
        app.run().expect("the window closed with an error");
        return;
    };
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");
    std::fs::create_dir_all(folder).expect("could not make the folder for the pictures");
    for name in ["with", "later", "without"] {
        if name == "without" {
            let mut all = app.world.query_filtered::<Entity, With<Limbs>>();
            let all: Vec<Entity> = all.iter(&app.world).collect();
            for person in all {
                app.world.entity_mut(person).insert(Limbs {
                    feet: false,
                    ..Default::default()
                });
            }
        }
        (0..80).for_each(|_| app.tick(0.02));
        let picture = renderer
            .capture(&mut app.world, 1600, 800)
            .expect("could not read the picture back");
        let path = format!("{folder}/{name}.png");
        let (width, height) = (picture.width, picture.height);
        let kind = image::ColorType::Rgba8;
        image::save_buffer(&path, &picture.rgba, width, height, kind)
            .expect("could not save the picture");
        println!("saved {path}");
    }
}
