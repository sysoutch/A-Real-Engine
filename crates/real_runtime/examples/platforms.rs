//! Platforms of every body and topping side by side, from afar and from close.
//!
//! `cargo run -p real_runtime --example platforms -- --shot <folder>` saves pictures of them
//! in both looks.

use real_engine::prelude::*;
use real_props::{Body, Litter, Prop, PropKind, Topping};

const BODIES: [(Body, Topping); 8] = [
    (Body::Bricks, Topping::Grass),
    (Body::Bricks, Topping::Bare),
    (Body::Bricks, Topping::Slabs),
    (Body::Stone, Topping::Grass),
    (Body::Stone, Topping::Bare),
    (Body::Wood, Topping::Planks),
    (Body::Earth, Topping::Planks),
    (Body::Stone, Topping::Slabs),
];

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
) {
    commands.spawn((Camera::perspective(), Transform::default()));
    commands.spawn((
        DirectionalLight::default(),
        Transform::default().looking_at(Vec3::new(-0.6, -0.8, -0.7), Vec3::Y),
    ));
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::cuboid(Vec3::new(80.0, 1.0, 80.0))),
            material: materials.add(Material::lit(srgb(0.34, 0.50, 0.24))),
        },
        Transform::from_xyz(0.0, -0.5, 0.0),
    ));
    for (index, (body, top)) in BODIES.into_iter().enumerate() {
        let (column, row) = ((index % 4) as f32, (index / 4) as f32);
        let prop = Prop {
            size: Vec3::new(4.0, 1.6, 2.4),
            color: body.color(),
            seed: index as u32,
            body,
            ..Prop::of(PropKind::Block).topped(top)
        };
        let at = Vec3::new(column * 5.0 - 7.5, 0.0, row * -5.0);
        commands.spawn((prop, Transform::from_translation(at)));
    }
    let long = Prop {
        size: Vec3::new(14.0, 1.6, 3.0),
        moss: 0.7,
        litter: Litter::Crystals,
        ..Prop::of(PropKind::Block)
    };
    commands.spawn((long, Transform::from_xyz(0.0, 0.0, 6.0)));
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let Some(folder) = arguments.get(2).filter(|_| arguments[1] == "--shot") else {
        eprintln!("usage: platforms --shot <folder>");
        return;
    };
    let mut app = App::new();
    app.insert_resource(Quality {
        level: QualityLevel::High,
        auto_tune: false,
        ..Default::default()
    });
    app.insert_resource(real_audio::Audio::silent());
    app.add_plugin(real_runtime::plugin);
    app.add_systems(Stage::Startup, setup);
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");
    std::fs::create_dir_all(folder).expect("could not make the folder for the pictures");
    app.tick(0.02);
    app.tick(0.02);
    let mut props = app.world.query::<(&Prop, &Children)>();
    let props: Vec<(Prop, Vec<Entity>)> = props
        .iter(&app.world)
        .map(|(prop, parts)| (*prop, parts.to_vec()))
        .collect();
    for (prop, _) in props {
        let count = |low: bool| -> usize {
            let model = prop.model(low);
            model.meshes.iter().map(|it| it.1.indices.len() / 3).sum()
        };
        let (body, top, wide) = (prop.body, prop.top, prop.size.x);
        println!(
            "{body:?} with {top:?}, {wide} m: {} triangles, low-poly {}",
            count(false),
            count(true)
        );
    }
    for (style, name) in [(ArtStyle::Stylized, "full"), (ArtStyle::LowPoly, "low")] {
        app.insert_resource(style);
        for (view, from, to) in [
            ("all", Vec3::new(1.0, 7.0, 15.0), Vec3::new(0.0, 0.0, -1.0)),
            ("long", Vec3::new(2.0, 2.6, 11.5), Vec3::new(0.5, 0.8, 6.0)),
            (
                "bricks",
                Vec3::new(-4.6, 2.2, 4.0),
                Vec3::new(-5.6, 0.9, 0.0),
            ),
            ("rough", Vec3::new(8.6, 2.8, 4.2), Vec3::new(6.6, 0.9, 0.0)),
            ("back", Vec3::new(3.6, 3.4, -0.5), Vec3::new(0.4, 1.0, -5.0)),
        ] {
            let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
            for mut place in cameras.iter_mut(&mut app.world) {
                *place = Transform::from_translation(from).looking_at(to, Vec3::Y);
            }
            app.tick(0.0);
            let picture = renderer
                .capture(&mut app.world, 1200, 750)
                .expect("could not read the picture back");
            let path = format!("{folder}/{view}_{name}.png");
            let (width, height) = (picture.width, picture.height);
            image::save_buffer(&path, &picture.rgba, width, height, image::ColorType::Rgba8)
                .expect("could not save the picture");
        }
    }
    println!("saved the pictures in {folder}");
}
