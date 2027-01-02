//! How many draw calls static batching saves in a game, and whether its picture stays
//! the same:
//! `cargo run -p real_runtime --example joined -- <project> [folder] [scene]`
//!
//! With a folder it saves the picture both ways.

use real_engine::prelude::*;
use real_engine::render::{Culling, FrameStats, Image, Quality, QualityLevel, Renderer};

const SIZE: (u32, u32) = (1280, 720);
const STEP: f32 = 1.0 / 60.0;
/// Seconds until the scene is there and everything that stands still is joined.
const PLAYED: f32 = 6.0;
const TIMED: u32 = 60;

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let project = arguments.first().expect("this needs the folder of a game");
    let mut app = real_runtime::open(project.as_ref()).expect("could not open the game");
    app.world.insert_resource(WindowState {
        width: SIZE.0,
        height: SIZE.1,
        ..Default::default()
    });
    app.world.insert_resource(Quality {
        level: QualityLevel::High,
        auto_tune: false,
        ..Default::default()
    });
    app.tick(STEP);
    if let Some(scene) = arguments.get(2) {
        real_scene::change_when_ready(&mut app.world, scene).expect("no such scene");
    }
    let mut renderer = pollster::block_on(Renderer::for_pictures()).expect("no graphics card");
    for _ in 0..(PLAYED / STEP) as u32 {
        app.tick(STEP);
    }
    let mut measure = |name: &str, joined: bool| {
        // Simpler versions of meshes come from another thread at any time, and looking
        // for what is hidden pauses now and then: both would blur the numbers.
        app.world.insert_resource(Culling {
            joined,
            steps: false,
            hidden: false,
            ..Default::default()
        });
        // Only the clock of real time goes on, so that both pictures show the same.
        for _ in 0..400 {
            app.world.resource_mut::<Time>().scale = 0.0;
            app.tick(STEP);
        }
        // The first ones prepare programs and simpler meshes.
        renderer.time_frames(&mut app.world, SIZE, TIMED * 3);
        let time = renderer.time_frames(&mut app.world, SIZE, TIMED);
        let (mut draws, mut triangles, mut prepare) = (0, 0, 0.0);
        for _ in 0..TIMED {
            renderer.time_frames(&mut app.world, SIZE, 1);
            let stats = app.world.resource::<FrameStats>();
            draws += stats.draws as u64;
            triangles += stats.triangles as u64;
            prepare += stats.prepare_ms;
        }
        let each = TIMED as u64;
        println!(
            "{name}: {} draw calls, {} triangles, prepared in {:.2} ms, drawn in {time:.2} ms",
            draws / each,
            triangles / each,
            prepare / TIMED as f32
        );
        let picture = renderer.capture(&mut app.world, SIZE.0, SIZE.1);
        let picture = picture.expect("no picture");
        if let Some(folder) = arguments.get(1) {
            save(&picture, &format!("{folder}/{name}.png"));
        }
        picture
    };
    measure("warm", false);
    measure("joined", true);
    let apart = measure("apart", false);
    let joined = measure("joined", true);
    let far = |(a, b): (&[u8; 4], &[u8; 4])| (0..3).any(|at| a[at].abs_diff(b[at]) > 12);
    let pairs = joined
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(apart.rgba.as_chunks::<4>().0);
    let other = pairs.filter(|pair| far(*pair)).count();
    let share = other as f32 * 100.0 / (SIZE.0 * SIZE.1) as f32;
    println!("{share:.2} % of the pixels look different");
}

fn save(picture: &Image, path: &str) {
    let kind = image::ColorType::Rgba8;
    image::save_buffer(path, &picture.rgba, picture.width, picture.height, kind)
        .expect("could not save the picture");
}
