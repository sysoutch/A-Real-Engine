//! Small games that show and test Real Engine.

pub mod coin_rush;
pub mod knockdown;
pub mod platformer;

use real_engine::prelude::*;

/// Plays the game by setting input. Gets the seconds since the start.
pub type Bot = fn(&mut World, f32);

/// Opens the game in a window. With `--shot <folder>`, the bot plays instead,
/// and pictures are saved at the given times.
pub fn launch(title: &str, game: fn(&mut App), bot: Bot, pictures: &[(f32, &str)]) {
    // Problems while loading should be visible too.
    real_engine::show_log();
    let mut app = App::new();
    #[cfg(not(target_arch = "wasm32"))]
    {
        let arguments: Vec<String> = std::env::args().collect();
        if arguments.get(1).map(String::as_str) == Some("--shot") {
            let folder = arguments.get(2).expect("--shot needs a folder");
            app.insert_resource(real_audio::Audio::silent());
            game(&mut app);
            save_pictures(app, bot, pictures, folder);
            return;
        }
    }
    let _ = (bot, pictures);
    app.insert_resource(WindowConfig {
        title: title.into(),
        ..Default::default()
    });
    game(&mut app);
    app.run().expect("the window closed with an error");
}

const STEP: f32 = 1.0 / 60.0;

/// Lets the bot play until `done` or the time is up. Returns whether it is done.
pub fn play(app: &mut App, bot: Bot, seconds: f32, mut done: impl FnMut(&mut App) -> bool) -> bool {
    for frame in 0..(seconds / STEP) as u32 {
        bot(&mut app.world, frame as f32 * STEP);
        app.tick(STEP);
        if done(app) {
            return true;
        }
    }
    false
}

#[cfg(not(target_arch = "wasm32"))]
fn save_pictures(mut app: App, bot: Bot, pictures: &[(f32, &str)], folder: &str) {
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");
    std::fs::create_dir_all(folder).expect("could not make the folder for the pictures");
    let end = pictures.last().map_or(0.0, |picture| picture.0) + 1.0;
    let mut next = 0;
    let mut time = 0.0;
    play(&mut app, bot, end, |app| {
        time += STEP;
        while let Some((_, name)) = pictures.get(next).filter(|picture| picture.0 <= time) {
            let picture = renderer
                .capture(&mut app.world, 1280, 720)
                .expect("could not read the picture back");
            let path = format!("{folder}/{name}.png");
            image::save_buffer(
                &path,
                &picture.rgba,
                picture.width,
                picture.height,
                image::ColorType::Rgba8,
            )
            .expect("could not save the picture");
            println!("saved {path}");
            next += 1;
        }
        next == pictures.len()
    });
}
