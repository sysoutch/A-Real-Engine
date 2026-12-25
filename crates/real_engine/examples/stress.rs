//! Many objects at once, to measure what the renderer can take and what each
//! of its effects costs.
//!
//! `cargo run --release -p real_engine --example stress` prints a table: one
//! row for everything on, one for each thing turned off alone, and one for
//! each quality level.
//! `-- 40 walls` puts walls between the objects, as in a town or a house, to
//! measure what leaving out hidden things saves.
//! `-- 40 save <folder>` saves a picture with and one without the simpler
//! versions of the models that the engine makes, to compare them.
//! `-- 60` sets how many objects stand along each side of the field (the
//! default is 40, which makes 1600).

use real_engine::prelude::*;

#[path = "common/props.rs"]
mod props;
use props::{barrel_files, Shape};
use real_plants::Plant;

/// Meters between two objects.
const SPACING: f32 = 4.0;
/// The size of the picture that is timed.
const SIZE: (u32, u32) = (1920, 1080);
/// Pictures per measurement.
const FRAMES: u32 = 40;

#[derive(Resource)]
struct Side(u32);

#[derive(Resource)]
struct Walls(bool);

fn setup(
    side: Res<Side>,
    walls: Res<Walls>,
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

    if walls.0 {
        // Four objects apart, with a door in every third place.
        let mesh = meshes.add(Mesh::cuboid(Vec3::new(SPACING * 3.9, 6.0, 0.4)));
        let material = materials.add(Material::lit(Vec4::new(0.55, 0.5, 0.42, 1.0)));
        let count = side.0 / 4;
        for row in 1..count {
            for column in 0..count {
                if (row + column) % 3 == 0 {
                    continue;
                }
                let along = (column as f32 + 0.5) * SPACING * 4.0 - width * 0.5;
                let across = row as f32 * SPACING * 4.0 - width * 0.5;
                let show = MeshRenderer { mesh, material };
                commands.spawn((show, Transform::from_xyz(along, 3.0, across)));
                commands.spawn((
                    show,
                    Transform::from_xyz(across, 3.0, along)
                        .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
                ));
            }
        }
    }

    let mut read = |bytes| Shape::read(bytes, &mut meshes, &mut materials, &mut images);
    let (full, low_poly) = barrel_files();
    let (full, low_poly) = (read(full), read(low_poly));
    for row in 0..side.0 {
        for column in 0..side.0 {
            let place = Transform::from_xyz(
                (column as f32 + 0.5) * SPACING - width * 0.5,
                0.0,
                (row as f32 + 0.5) * SPACING - width * 0.5,
            )
            .with_rotation(Quat::from_rotation_y((row * 7 + column * 3) as f32));
            if (row + column) % 2 == 0 {
                let seed = 1 + row % 3;
                commands.spawn((
                    Plant {
                        seed,
                        ..Plant::fir()
                    },
                    place,
                ));
                continue;
            }
            let place = place.with_scale(Vec3::splat(1.1));
            commands.spawn((
                MeshRenderer {
                    mesh: full.mesh,
                    material: full.material,
                },
                LowPoly {
                    mesh: low_poly.mesh,
                    material: low_poly.material,
                    distance: 0.0,
                },
                full.transform(place),
            ));
        }
    }
}

/// A name, the quality level, and what else it changes.
type Change = (&'static str, QualityLevel, fn(&mut Environment, &mut bool));

/// The first row shows every model in full, which is what a scene without
/// low-poly versions costs. The last four are the quality levels as players
/// get them.
const CHANGES: [Change; 16] = [
    ("no low-poly", QualityLevel::High, |_, _| {}),
    ("no corner shade", QualityLevel::High, |environment, _| {
        environment.ambient_occlusion = 0.0
    }),
    ("no soft edges", QualityLevel::High, |environment, _| {
        environment.edge_blend = 0.0
    }),
    ("no mirror images", QualityLevel::High, |environment, _| {
        environment.reflections = false
    }),
    ("plain look", QualityLevel::High, |environment, _| {
        environment.look = Look::default()
    }),
    ("shadows 1024", QualityLevel::High, |environment, _| {
        environment.shadow_resolution = 1024
    }),
    ("no shadows", QualityLevel::High, |_, shadows| {
        *shadows = false
    }),
    (SHADOWS_ANEW, QualityLevel::High, |_, _| {}),
    (NOTHING_HIDDEN, QualityLevel::High, |_, _| {}),
    (WHOLE_MESHES, QualityLevel::High, |_, _| {}),
    (ALL_TRIANGLES, QualityLevel::High, |_, _| {}),
    ("Ultra", QualityLevel::Ultra, |_, _| {}),
    ("High", QualityLevel::High, |_, _| {}),
    ("Medium", QualityLevel::Medium, |_, _| {}),
    ("Low", QualityLevel::Low, |_, _| {}),
    ("Lowest", QualityLevel::Lowest, |_, _| {}),
];

/// Rows before this one keep every model in full, to measure one thing at a
/// time.
const FIRST_LEVEL: usize = 11;

const SHADOWS_ANEW: &str = "no kept shadows";
const NOTHING_HIDDEN: &str = "nothing hidden";
const WHOLE_MESHES: &str = "whole meshes";
const ALL_TRIANGLES: &str = "all triangles";

fn main() {
    let side = std::env::args()
        .nth(1)
        .and_then(|text| text.parse().ok())
        .unwrap_or(40);
    let mut app = App::new();
    app.insert_resource(Side(side));
    app.insert_resource(Walls(std::env::args().any(|text| text == "walls")));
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
        "{:<18} {:>8} {:>7} {:>7} {:>12} {:>7} {:>7} {:>9}",
        "", "ms", "fps", "draws", "triangles", "passes", "hidden", "prepare"
    );
    let everything = Environment {
        look: Look::preset(LookPreset::Natural),
        ..Default::default()
    };
    for (row, (name, level, change)) in CHANGES.into_iter().enumerate() {
        let mut environment = everything.clone();
        let mut shadows = true;
        change(&mut environment, &mut shadows);
        app.world.insert_resource(environment);
        app.world.insert_resource(Quality {
            level,
            auto_tune: false,
            ..Default::default()
        });
        app.world.insert_resource(Culling {
            hidden: name != NOTHING_HIDDEN,
            pieces: name != WHOLE_MESHES,
            steps: name != ALL_TRIANGLES,
            shadows: name != SHADOWS_ANEW,
        });
        let mut suns = app.world.query::<&mut DirectionalLight>();
        for mut sun in suns.iter_mut(&mut app.world) {
            sun.shadows = shadows;
        }
        // A distance nothing reaches keeps the full models in the first rows.
        let mut versions = app.world.query::<&mut LowPoly>();
        for mut version in versions.iter_mut(&mut app.world) {
            version.distance = if row < FIRST_LEVEL { f32::MAX } else { 0.0 };
        }
        app.tick(0.0);
        if row == 0 || row == FIRST_LEVEL {
            // Until the simpler versions of the models are made.
            renderer.time_frames(&mut app.world, SIZE, 100);
        }
        let time = renderer.time_frames(&mut app.world, SIZE, FRAMES);
        let stats = *app.world.resource::<FrameStats>();
        println!(
            "{name:<18} {time:>8.2} {:>7.0} {:>7} {:>12} {:>7} {:>7} {:>7.2}ms",
            1000.0 / time,
            stats.draws,
            stats.triangles,
            stats.passes,
            stats.hidden,
            stats.prepare_ms
        );
    }

    let memory = app.world.resource::<FrameStats>().mesh_memory;
    println!("the meshes take {:.1} MB", memory as f32 / 1e6);

    // Leaving things out must not change a single pixel.
    let mut turned = 0.0f32;
    let mut wrong = 0;
    for _ in 0..24 {
        turned += std::f32::consts::TAU / 24.0;
        let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
        for mut camera in cameras.iter_mut(&mut app.world) {
            camera.rotation = Quat::from_rotation_y(turned);
            camera.translation += Vec3::new(turned.cos(), 0.0, turned.sin()) * 2.5;
        }
        app.tick(0.0);
        let mut picture = |on: bool| {
            app.world.insert_resource(Culling {
                hidden: on,
                pieces: on,
                steps: false,
                shadows: on,
            });
            renderer
                .capture(&mut app.world, SIZE.0, SIZE.1)
                .expect("no picture")
                .rgba
        };
        wrong += (picture(true) != picture(false)) as u32;
    }
    println!("{wrong} of 24 pictures change when hidden things are left out");

    // Simpler versions may change it a little. How much, with full models?
    app.world.insert_resource(Quality {
        level: QualityLevel::High,
        auto_tune: false,
        ..Default::default()
    });
    let mut versions = app.world.query::<&mut LowPoly>();
    for mut version in versions.iter_mut(&mut app.world) {
        version.distance = f32::MAX;
    }
    // Until the images have their full size again.
    renderer.time_frames(&mut app.world, SIZE, 100);
    let [full, simple] = [false, true].map(|steps| {
        app.world.insert_resource(Culling {
            steps,
            ..Default::default()
        });
        let picture = renderer.capture(&mut app.world, SIZE.0, SIZE.1);
        picture.expect("no picture")
    });
    let apart = |(a, b): (&[u8], &[u8])| (0..3).map(|at| a[at].abs_diff(b[at])).max();
    let pairs = full.rgba.chunks_exact(4).zip(simple.rgba.chunks_exact(4));
    let apart: Vec<u8> = pairs.filter_map(apart).collect();
    let part = |limit: u8| {
        let over = apart.iter().filter(|&&apart| apart > limit).count();
        over as f32 * 100.0 / apart.len() as f32
    };
    println!(
        "simpler versions change {:.1}% of the pixels by more than 10 of 255, {:.2}% by more than 40",
        part(10),
        part(40)
    );
    let mut words = std::env::args().skip_while(|word| word != "save");
    if let Some(folder) = words.nth(1) {
        for (name, picture) in [("full", full), ("simple", simple)] {
            let path = format!("{folder}/{name}.png");
            image::save_buffer(
                path,
                &picture.rgba,
                picture.width,
                picture.height,
                image::ColorType::Rgba8,
            )
            .expect("could not save the picture");
        }
    }
}
