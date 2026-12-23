//! The first window of the guide `docs/rust.md`.

use real_engine::prelude::*;

fn main() {
    let mut app = App::new();
    app.add_systems(Stage::Startup, setup);
    app.add_systems(Stage::Update, turn);
    app.run().expect("the window closed with an error");
}

#[derive(Component)]
struct Turning {
    speed: f32, // radians per second
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
) {
    commands.spawn((
        Camera::perspective(),
        Transform::from_xyz(0.0, 1.5, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(3.0, 5.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::cuboid(Vec3::ONE)),
            material: materials.add(Material::lit(srgb(0.95, 0.55, 0.15))),
        },
        Turning { speed: 1.0 },
    ));
}

fn turn(time: Res<Time>, mut turning: Query<(&Turning, &mut Transform)>) {
    for (turning, mut transform) in &mut turning {
        transform.rotation *= Quat::from_rotation_y(turning.speed * time.delta);
    }
}
