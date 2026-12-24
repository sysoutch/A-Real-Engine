//! Someone walks over every kind of ground and leaves prints and dust there.
//!
//! `cargo run -p real_runtime --example footsteps -- --shot <folder>` saves
//! pictures of it in both styles.

use real_engine::prelude::*;
use real_paths::{PathSide, Pathway};
use real_runtime::Footsteps;

const WIDE: f32 = 2.6;

#[derive(Component)]
struct Walks;

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
) {
    commands.spawn((
        Camera::perspective(),
        Transform::from_xyz(0.0, 8.0, 6.4).looking_at(Vec3::new(0.0, 0.0, 0.9), Vec3::Y),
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
        meadow.clone(),
        ice,
        rough(0.55, 0.55, 0.57),
        meadow,
    ];
    let strip = meshes.add(Mesh::plane(1.0, 40));
    let body = meshes.add(Mesh::sphere(0.3));
    let red = materials.add(Material::lit(srgb(0.85, 0.2, 0.15)));
    let water = materials.add(Material::water());
    for (index, ground) in grounds.into_iter().enumerate() {
        let x = (index as f32 - 3.0) * WIDE;
        let place = |x: f32, y: f32, z: f32, wide: f32, long: f32| {
            Transform::from_xyz(x, y, z).with_scale(Vec3::new(wide, 1.0, long))
        };
        let material = materials.add(ground);
        commands.spawn((
            MeshRenderer {
                mesh: strip,
                material,
            },
            place(x, 0.0, 0.0, WIDE - 0.08, 16.0),
        ));
        if index == 5 {
            // Wet feet leave prints on stone.
            commands.spawn((
                MeshRenderer {
                    mesh: strip,
                    material: water,
                },
                place(x, 0.12, 5.5, WIDE - 0.08, 5.0),
            ));
        }
        if index == 6 {
            commands.spawn(Pathway {
                surface: Road::Snow,
                sides: PathSide::Snow,
                width: 1.4,
                ..Pathway::new([Vec3::new(x, 0.0, 7.0), Vec3::new(x, 0.0, -7.0)])
            });
        }
        commands
            .spawn((
                Walks,
                Footsteps::default(),
                Transform::from_xyz(x, 0.0, 6.5),
            ))
            .with_children(|walker| {
                walker.spawn((
                    MeshRenderer {
                        mesh: body,
                        material: red,
                    },
                    Transform::from_xyz(0.0, 0.8, 0.0),
                ));
            });
    }
}

fn go(time: Res<Time>, mut walkers: Query<&mut Transform, With<Walks>>) {
    for mut place in &mut walkers {
        place.translation.z -= time.delta * 4.0;
        // Jumps on the way.
        let since = (-1.0 - place.translation.z) / 4.0;
        place.translation.y = (since * 5.0 - since * since * 9.0).max(0.0);
        if place.translation.z < -7.5 {
            place.translation.z = 6.5;
        }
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
    app.add_systems(Stage::Update, go);
    let Some(folder) = folder else {
        app.run().expect("the window closed with an error");
        return;
    };
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");
    std::fs::create_dir_all(folder).expect("could not make the folder for the pictures");
    for (frame, name) in [(70, "walking"), (125, "landing"), (140, "after")] {
        while app.world.resource::<Time>().elapsed < frame as f64 / 50.0 {
            app.tick(0.02);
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
