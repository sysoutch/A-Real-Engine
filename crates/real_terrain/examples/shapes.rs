//! Pictures of the ground that new scenes can start with, before and after
//! somebody dug in it.
//!
//! `cargo run --release -p real_terrain --example shapes -- <folder> [width]x[height] [part of a name]`

use real_engine::prelude::*;
use real_engine::render::Renderer;
use real_terrain::{sights, Form, Start, StartShape, Terrain, Volume};

/// A name, a shape, where the camera is and what it looks at.
type View = (&'static str, StartShape, [f32; 3], [f32; 3]);

const VIEWS: [View; 9] = [
    ("flat", StartShape::Flat, [0.0, 7.0, 22.0], [0.0, 0.0, 0.0]),
    (
        "hills",
        StartShape::Hills,
        [0.0, 16.0, 42.0],
        [0.0, 2.0, 0.0],
    ),
    (
        "cliffs",
        StartShape::Cliffs,
        [-30.0, 9.0, 12.0],
        [0.0, 3.0, -2.0],
    ),
    (
        "arch",
        StartShape::Arch,
        [-34.0, 9.0, 10.0],
        [0.0, 4.0, -4.0],
    ),
    (
        "arch_above",
        StartShape::Arch,
        [-36.0, 34.0, 44.0],
        [0.0, 2.0, 0.0],
    ),
    (
        "arch_low",
        StartShape::Arch,
        [-17.0, 2.4, 3.0],
        [2.0, 4.5, 0.0],
    ),
    (
        "tunnels",
        StartShape::Arch,
        [-10.0, 3.0, 2.0],
        [-8.0, 3.0, 22.0],
    ),
    (
        "wall",
        StartShape::Arch,
        [-9.0, 2.2, 6.0],
        [-9.0, 2.6, 14.0],
    ),
    ("dug", StartShape::Hills, [-6.0, 9.0, 12.0], [0.0, 3.0, 0.0]),
];

fn game(shape: StartShape) -> App {
    let mut app = App::new();
    app.add_plugin(real_terrain::plugin);
    let start = Start {
        shape,
        ..Default::default()
    };
    let volume = app
        .world
        .resource_mut::<Assets<Volume>>()
        .add(real_terrain::make(&start));
    let mut materials = app.world.resource_mut::<Assets<Material>>();
    let [ground, grass, water] =
        [shape.material(), Material::grass(), Material::water()].map(|one| materials.add(one));
    app.world
        .spawn(Terrain::new(volume, ground).with_grass(grass));
    app.world.spawn((
        DirectionalLight::default(),
        Transform::default().looking_at(Vec3::new(0.55, -0.75, -0.45), Vec3::Y),
    ));
    app.world.spawn((Camera::default(), Transform::default()));
    if shape.has_river() {
        let mesh = app
            .world
            .resource_mut::<Assets<Mesh>>()
            .add(Mesh::plane(94.0, 90));
        app.world.spawn((
            MeshRenderer {
                mesh,
                material: water,
            },
            Transform::default(),
        ));
    }
    if shape == StartShape::Arch {
        for lamp in sights(&start).lamps {
            app.world.spawn((
                PointLight {
                    color: Vec3::new(1.0, 0.62, 0.28),
                    intensity: 9.0,
                    range: 14.0,
                },
                Transform::from_translation(lamp),
            ));
        }
    }
    app
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let folder = arguments.first().map_or("target/shapes", String::as_str);
    let size = arguments.get(1).and_then(|size| size.split_once('x'));
    let size = size.and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
    let (width, height) = size.unwrap_or((1280, 720));
    let part = arguments.get(2).map_or("", String::as_str);
    std::fs::create_dir_all(folder).expect("could not make the folder");
    let mut renderer = pollster::block_on(Renderer::headless(false)).expect("no graphics card");
    for (name, shape, from, to) in VIEWS {
        if !name.contains(part) {
            continue;
        }
        let mut app = game(shape);
        *app.world.resource_mut::<ArtStyle>() = match arguments.get(3).map(String::as_str) {
            Some("low") => ArtStyle::LowPoly,
            _ => ArtStyle::default(),
        };
        let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
        for mut camera in cameras.iter_mut(&mut app.world) {
            *camera = Transform::from_translation(from.into()).looking_at(to.into(), Vec3::Y);
        }
        app.tick(1.0 / 60.0);
        if name == "dug" {
            for step in 0..8 {
                let at = Vec3::new(step as f32 * 0.7 - 3.0, 3.5 - step as f32 * 0.35, 0.0);
                real_terrain::dig(&mut app.world, &Form::Ball { at, radius: 2.0 }, 0.5);
            }
        }
        for _ in 0..90 {
            app.tick(1.0 / 60.0);
        }
        let picture = renderer
            .capture(&mut app.world, width, height)
            .expect("could not read the picture back");
        let path = format!("{folder}/{name}.png");
        image::save_buffer(&path, &picture.rgba, width, height, image::ColorType::Rgba8)
            .expect("could not save the picture");
        println!("saved {path}");
    }
}
