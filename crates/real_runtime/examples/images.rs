//! Draws a project with its images compressed and exactly as they are, and says
//! what that changes: memory, the time to the first picture and for each one.
//!
//! `cargo run --release -p real_runtime --example images -- games/coin_rush
//! [folder for pictures] [seconds to play first] [scene]`. The pictures are
//! `exact.png`, `compressed.png` and `difference.png`, which is ten times as
//! strong as in truth.

use std::path::Path;
use std::time::Instant;

use real_engine::prelude::*;
use real_engine::render::Renderer;

const SIZE: (u32, u32) = (1920, 1080);
const FRAMES: u32 = 200;
/// How much stronger differences are shown than they are.
const STRONGER: u8 = 10;

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let folder = arguments.first().map_or("games/coin_rush", String::as_str);
    let pictures = arguments.get(1);
    let seconds = arguments.get(2).and_then(|text| text.parse().ok());
    let seconds: f32 = seconds.unwrap_or(2.0);
    // The first renderer also waits for the driver to wake up.
    pollster::block_on(Renderer::headless(true)).expect("a graphics card");
    let mut made = Vec::new();
    for on in [false, true] {
        let mut app = real_runtime::open(Path::new(folder)).expect("a project");
        app.world
            .get_resource_or_insert_with(ImageCompression::default)
            .on = on;
        if let Some(scene) = arguments.get(3) {
            real_scene::change(&mut app.world, scene).expect("a scene");
        }
        for _ in 0..(seconds * 60.0) as u32 {
            app.tick(1.0 / 60.0);
        }
        let mut renderer = pollster::block_on(Renderer::headless(true)).expect("the same");
        let started = Instant::now();
        let picture = renderer.capture(&mut app.world, SIZE.0, SIZE.1);
        let first = started.elapsed().as_secs_f32() * 1000.0;
        let each = renderer.time_frames(&mut app.world, SIZE, FRAMES);
        let stats = app.world.resource::<FrameStats>();
        println!(
            "{}: images {:.1} MB (saves {:.1}), meshes {:.1} MB, first picture {first:.0} ms, then {each:.2} ms each",
            if on { "compressed" } else { "exact     " },
            stats.image_memory as f64 / 1e6,
            stats.image_memory_saved as f64 / 1e6,
            stats.mesh_memory as f64 / 1e6,
        );
        made.push(picture.expect("a picture"));
    }
    let [exact, compressed] = &made[..] else {
        return;
    };
    let away: Vec<u8> = (exact.rgba.iter())
        .zip(&compressed.rgba)
        .map(|(a, b)| a.abs_diff(*b))
        .collect();
    let mean = away.iter().map(|&away| away as f64).sum::<f64>() / (away.len() / 4 * 3) as f64;
    let clear = away
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p.iter().any(|&c| c > 16));
    let share = clear.count() as f64 / (away.len() / 4) as f64 * 100.0;
    println!("colors differ by {mean:.2} of 255 on average, and by more than 16 in {share:.2}% of the pixels");
    let Some(pictures) = pictures.map(Path::new) else {
        return;
    };
    std::fs::create_dir_all(pictures).expect("the folder can be made");
    let strong = away.as_chunks::<4>().0.iter().flat_map(|pixel| {
        let [r, g, b] = [0, 1, 2].map(|c| pixel[c].saturating_mul(STRONGER));
        [r, g, b, 255]
    });
    let strong: Vec<u8> = strong.collect();
    for (name, rgba) in [
        ("exact", &exact.rgba),
        ("compressed", &compressed.rgba),
        ("difference", &strong),
    ] {
        let picture = image::RgbaImage::from_raw(SIZE.0, SIZE.1, rgba.clone());
        let picture = picture.expect("all pixels are there");
        let picture = image::DynamicImage::from(picture).to_rgb8();
        picture
            .save(pictures.join(format!("{name}.png")))
            .expect("it can be written");
    }
}
