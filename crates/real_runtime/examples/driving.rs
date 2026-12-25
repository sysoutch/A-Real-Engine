//! Cars drive and drift on every kind of ground and leave tracks and dust there.
//! In the window, the arrow keys drive all of them, and Space is the handbrake.
//!
//! `cargo run -p real_runtime --example driving -- --shot <folder>` saves
//! pictures of it in both styles.

use real_engine::prelude::*;
use real_physics::{CarControls, CarPhysics, Collider};
use real_runtime::TireMarks;
use real_vehicles::{Car, CarKind};

const WIDE: f32 = 12.0;
const LONG: f32 = 90.0;

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
) {
    commands.spawn((
        Camera::perspective(),
        Transform::from_xyz(0.0, 26.0, 14.0).looking_at(Vec3::new(0.0, 0.0, -8.0), Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight::default(),
        Transform::default().looking_at(Vec3::new(-0.65, -0.5, -0.45), Vec3::Y),
    ));
    let mut meadow = Material::ground();
    meadow.params.w = 0.0;
    let mut earth = Material::ground();
    earth.params.w = 1.0;
    let rough = |r, g, b| Material::lit(srgb(r, g, b)).metallic_roughness(0.0, 0.95);
    let mut ice = Material::snow_ice();
    ice.params.x = 0.1;
    let grounds = [
        Material::snow_ice(),
        rough(0.80, 0.72, 0.52),
        earth,
        meadow,
        ice,
        rough(0.30, 0.30, 0.33),
    ];
    commands.spawn((
        Collider::cuboid(Vec3::new(WIDE * 6.0, 1.0, LONG)),
        Transform::from_xyz(0.0, -0.5, 0.0),
    ));
    let strip = meshes.add(Mesh::plane(1.0, 40));
    for (index, (ground, kind)) in grounds.into_iter().zip(CarKind::ALL).enumerate() {
        let x = (index as f32 - 2.5) * WIDE;
        let material = materials.add(ground);
        commands.spawn((
            MeshRenderer {
                mesh: strip,
                material,
            },
            Transform::from_xyz(x, 0.0, 0.0).with_scale(Vec3::new(WIDE, 1.0, LONG)),
        ));
        commands.spawn((
            Car::of(kind),
            CarPhysics::default(),
            TireMarks::default(),
            Transform::from_xyz(x - 2.0, 0.0, 20.0),
        ));
    }
}

/// Ahead, around with the handbrake, and on.
fn show(time: Res<Time>, mut cars: Query<&mut CarControls>) {
    let since = time.elapsed as f32;
    for mut controls in &mut cars {
        *controls = CarControls {
            throttle: 1.0,
            steer: if (2.2..2.9).contains(&since) {
                1.0
            } else {
                0.0
            },
            handbrake: (2.2..2.7).contains(&since),
        };
    }
}

fn play(input: Res<Input>, mut cars: Query<&mut CarControls>) {
    let axis = |more, less| input.key(more) as i8 as f32 - input.key(less) as i8 as f32;
    for mut controls in &mut cars {
        *controls = CarControls {
            throttle: axis(KeyCode::ArrowUp, KeyCode::ArrowDown),
            steer: axis(KeyCode::ArrowRight, KeyCode::ArrowLeft),
            handbrake: input.key(KeyCode::Space),
        };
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
    let Some(folder) = folder else {
        app.add_systems(Stage::Update, play);
        app.run().expect("the window closed with an error");
        return;
    };
    app.add_systems(Stage::Update, show);
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");
    std::fs::create_dir_all(folder).expect("could not make the folder for the pictures");
    for (moment, name) in [(2.0, "ahead"), (2.8, "drifting"), (3.4, "after")] {
        while app.world.resource::<Time>().elapsed < moment {
            app.tick(1.0 / 60.0);
        }
        for (style, end) in [(ArtStyle::Stylized, ""), (ArtStyle::LowPoly, "_low_poly")] {
            *app.world.resource_mut::<ArtStyle>() = style;
            app.tick(0.0);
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
