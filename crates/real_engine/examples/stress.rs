//! Many objects at once, to measure what the renderer can take and what each
//! of its effects costs.
//!
//! `cargo run --release -p real_engine --example stress` prints a table: one
//! row for everything on, then one row for each thing turned off alone.
//! `-- 60` sets how many objects stand along each side of the field (the
//! default is 40, which makes 1600).

use real_engine::prelude::*;

#[path = "common/props.rs"]
mod props;
use props::{model_files, Shape};

/// Meters between two objects.
const SPACING: f32 = 4.0;
/// The size of the picture that is timed.
const SIZE: (u32, u32) = (1920, 1080);
/// Pictures per measurement.
const FRAMES: u32 = 40;

/// Both versions of what stands at a place, so a measurement can swap them.
#[derive(Component)]
struct Versions {
    full: Shape,
    low_poly: Shape,
    place: Transform,
}

#[derive(Resource)]
struct Side(u32);

fn setup(
    side: Res<Side>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    mut images: ResMut<Assets<Image>>,
) {
    let width = side.0 as f32 * SPACING;
    commands.spawn((
        Camera::perspective(),
        // In the middle of the field, as a player would stand, so that part
        // of it lies behind the camera.
        Transform::from_xyz(0.0, 3.0, 0.0)
            .looking_at(Vec3::new(width * 0.5, 1.0, width * 0.2), Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight::default(),
        Transform::default().looking_at(Vec3::new(-0.55, -0.62, -0.45), Vec3::Y),
    ));

    let mut soil = Material::ground();
    soil.extra.x = 0.5;
    commands.spawn(MeshRenderer {
        mesh: meshes.add(Mesh::plane(width + 40.0, 64)),
        material: materials.add(soil),
    });
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::plane(30.0, 64)),
            material: materials.add(Material::water()),
        },
        Transform::from_xyz(width * 0.5 + 16.0, 0.05, width * 0.2),
    ));

    let shapes = model_files().map(|(full, low_poly)| {
        let mut read = |bytes| Shape::read(bytes, &mut meshes, &mut materials, &mut images);
        (read(full), read(low_poly))
    });
    for row in 0..side.0 {
        for column in 0..side.0 {
            let (full, low_poly) = shapes[((row + column) % 2) as usize];
            let height = if (row + column) % 2 == 0 { 4.5 } else { 1.1 };
            let place = Transform::from_xyz(
                (column as f32 + 0.5) * SPACING - width * 0.5,
                0.0,
                (row as f32 + 0.5) * SPACING - width * 0.5,
            )
            .with_rotation(Quat::from_rotation_y((row * 7 + column * 3) as f32))
            .with_scale(Vec3::splat(height));
            commands.spawn((
                MeshRenderer {
                    mesh: full.mesh,
                    material: full.material,
                },
                full.transform(place),
                Versions {
                    full,
                    low_poly,
                    place,
                },
            ));
        }
    }
}

fn show(world: &mut World, low_poly: bool) {
    let mut objects = world.query::<(&Versions, &mut MeshRenderer, &mut Transform)>();
    for (versions, mut renderer, mut transform) in objects.iter_mut(world) {
        let shape = if low_poly {
            versions.low_poly
        } else {
            versions.full
        };
        renderer.mesh = shape.mesh;
        renderer.material = shape.material;
        *transform = shape.transform(versions.place);
    }
}

/// A name, and what it changes compared to everything on.
type Change = (&'static str, fn(&mut Environment, &mut bool, &mut bool));

const CHANGES: [Change; 8] = [
    ("everything on", |_, _, _| {}),
    ("no corner shade", |environment, _, _| {
        environment.ambient_occlusion = 0.0
    }),
    ("no mirror images", |environment, _, _| {
        environment.reflections = false
    }),
    ("plain look", |environment, _, _| {
        environment.look = Look::default()
    }),
    ("shadows 1024", |environment, _, _| {
        environment.shadow_resolution = 1024
    }),
    ("no shadows", |_, shadows, _| *shadows = false),
    ("low-poly models", |_, _, low_poly| *low_poly = true),
    ("all of the above", |environment, shadows, low_poly| {
        environment.ambient_occlusion = 0.0;
        environment.reflections = false;
        environment.look = Look::default();
        *shadows = false;
        *low_poly = true;
    }),
];

fn main() {
    let side = std::env::args()
        .nth(1)
        .and_then(|text| text.parse().ok())
        .unwrap_or(40);
    let mut app = App::new();
    app.insert_resource(Side(side));
    app.add_systems(Stage::Startup, setup);
    app.tick(0.0);
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");

    println!(
        "{} objects, {} by {} pixels, {FRAMES} pictures each",
        side * side,
        SIZE.0,
        SIZE.1
    );
    println!(
        "{:<18} {:>8} {:>7} {:>7} {:>12} {:>7} {:>9}",
        "", "ms", "fps", "draws", "triangles", "passes", "prepare"
    );
    let everything = Environment {
        look: Look::preset(LookPreset::Natural),
        ..Default::default()
    };
    for (name, change) in CHANGES {
        let mut environment = everything.clone();
        let (mut shadows, mut low_poly) = (true, false);
        change(&mut environment, &mut shadows, &mut low_poly);
        app.world.insert_resource(environment);
        let mut suns = app.world.query::<&mut DirectionalLight>();
        for mut sun in suns.iter_mut(&mut app.world) {
            sun.shadows = shadows;
        }
        show(&mut app.world, low_poly);
        app.tick(0.0);
        let time = renderer.time_frames(&mut app.world, SIZE, FRAMES);
        let stats = *app.world.resource::<FrameStats>();
        println!(
            "{name:<18} {time:>8.2} {:>7.0} {:>7} {:>12} {:>7} {:>7.2}ms",
            1000.0 / time,
            stats.draws,
            stats.triangles,
            stats.passes,
            stats.prepare_ms
        );
    }
}
