//! Every kind of prop close by, and twice as a player sees it from afar: with all triangles, and
//! with the fewer ones that the renderer picks. Both are cut out of a picture of 1920 by 1080 and
//! enlarged. Prints how far their colors are apart, and the triangles.
//!
//! `cargo run --example props_far -- --shot <folder>` saves a picture for each kind. Bands and
//! patterns that get lost show up there.

use real_engine::prelude::*;
use real_engine::render::{AllTriangles, FrameStats};
use real_props::{Prop, PropKind};

const SIDE: u32 = 420;
/// Small parts are compared, so that a band counts that covers only one of them.
const PART: u32 = 42;
/// So much of the picture from afar is cut out: it is enlarged seven times.
const CUT: u32 = SIDE / 7;
/// Pictures until the renderer has made its versions with fewer triangles.
const WAIT: u32 = 60;
/// As many times their size away props are far.
const FAR: f32 = 26.0;

fn setup(mut commands: Commands) {
    commands.spawn((Camera::perspective(), Transform::default()));
    commands.spawn((
        DirectionalLight::default(),
        Transform::default().looking_at(Vec3::new(-0.6, -0.8, -0.7), Vec3::Y),
    ));
}

/// Shows everything with all its triangles, however far away it is.
fn keep_triangles(world: &mut World) {
    let mut all = world.query_filtered::<Entity, With<MeshRenderer>>();
    let all: Vec<Entity> = all.iter(world).collect();
    for entity in all {
        world.entity_mut(entity).insert(AllTriangles);
    }
}

/// The average color of every small part of a picture.
fn parts(rgba: &[u8]) -> Vec<Vec3> {
    let wide = SIDE / PART;
    let mut sums = vec![Vec3::ZERO; (wide * wide) as usize];
    for (index, pixel) in rgba.as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = (index as u32 % SIDE / PART, index as u32 / SIDE / PART);
        sums[(y * wide + x) as usize] +=
            Vec3::new(pixel[0] as f32, pixel[1] as f32, pixel[2] as f32);
    }
    sums.iter().map(|sum| *sum / (PART * PART) as f32).collect()
}

fn main() {
    let arguments: Vec<String> = std::env::args().collect();
    let Some(folder) = arguments.get(2).filter(|_| arguments[1] == "--shot") else {
        eprintln!("usage: props_far --shot <folder>");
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
    let mut renderer = pollster::block_on(real_engine::render::Renderer::for_pictures())
        .expect("no graphics card available");
    std::fs::create_dir_all(folder).expect("could not make the folder for the pictures");
    app.tick(0.02);
    for kind in PropKind::ALL {
        let prop = Prop::of(kind);
        let size = prop.size.max_element();
        let middle = match kind {
            PropKind::Coin => Vec3::ZERO,
            _ => Vec3::Y * prop.size.y * 0.5,
        };
        let direction = Vec3::new(0.75, 0.55, 1.0).normalize();
        let mut sheet = vec![0u8; (SIDE * 3 * SIDE * 4) as usize];
        let mut pictures = Vec::new();
        let mut triangles = Vec::new();
        let views = [(1.9, true), (FAR, true), (FAR, false)];
        for (column, (away, whole)) in views.into_iter().enumerate() {
            let from = middle + direction * size * away;
            let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
            for mut place in cameras.iter_mut(&mut app.world) {
                *place = Transform::from_translation(from).looking_at(middle, Vec3::Y);
            }
            let shown = app.world.spawn((prop, Transform::default())).id();
            app.tick(0.0);
            if whole {
                keep_triangles(&mut app.world);
            }
            // The renderer makes its versions with fewer triangles a little at a time.
            let near = column == 0;
            let (width, height) = if near { (SIDE, SIDE) } else { (1920, 1080) };
            for _ in 0..if whole { 0 } else { WAIT } {
                app.tick(0.0);
                renderer.capture(&mut app.world, width, height).ok();
            }
            app.tick(0.0);
            let picture = renderer
                .capture(&mut app.world, width, height)
                .expect("could not read the picture back");
            app.world.despawn(shown);
            triangles.push(app.world.resource::<FrameStats>().triangles);
            let mut cut = Vec::new();
            for index in 0..SIDE * SIDE {
                let (x, y) = (index % SIDE, index / SIDE);
                let (x, y) = match near {
                    true => (x, y),
                    false => {
                        let part = SIDE / CUT;
                        ((width - CUT) / 2 + x / part, (height - CUT) / 2 + y / part)
                    }
                };
                let at = ((y * width + x) * 4) as usize;
                cut.extend_from_slice(&picture.rgba[at..at + 4]);
            }
            for y in 0..SIDE as usize {
                let line = SIDE as usize * 4;
                let to = (y * 3 + column) * line;
                sheet[to..to + line].copy_from_slice(&cut[y * line..(y + 1) * line]);
            }
            pictures.push(parts(&cut));
        }
        let apart = |other: &[Vec3]| {
            let all = pictures[1].iter().zip(other);
            all.map(|(a, b)| (*a - *b).abs().max_element())
                .fold(0.0f32, f32::max)
        };
        println!(
            "{kind:?}: colors {:.0} apart, {} triangles instead of {}",
            apart(&pictures[2]),
            triangles[2],
            triangles[1]
        );
        let path = format!("{folder}/{kind:?}.png").to_lowercase();
        image::save_buffer(&path, &sheet, SIDE * 3, SIDE, image::ColorType::Rgba8)
            .expect("could not save the picture");
    }
    println!("saved the pictures in {folder}");
}
