//! Small games that show and test Real Engine.

pub mod coin_party;
pub mod coin_rush;
pub mod crate_crash;
pub mod custom_shaders;
pub mod gem_digger;

pub mod glyph_mine;
pub mod guide;
pub mod hybrid;
pub mod interface_parts;
pub mod knockdown;
pub mod landscape;
pub mod makers;
pub mod meltdown;
pub mod platformer;
pub mod quiet_room;
pub mod race;
pub mod sky_garden;
#[cfg(not(target_arch = "wasm32"))]
mod tour;

use real_engine::prelude::*;

/// Plays the game by setting input. Gets the seconds since the start.
pub type Bot = fn(&mut World, f32);

/// Opens the game in a window. With `--shot <folder>`, the bot plays instead,
/// and pictures are saved at the given times. A size like `2000x1000` may
/// follow the folder, after it `"low poly"` for that style, and after that
/// `plain` to leave out the interface, and after that `solid` or `wire` for
/// that view of things, and after that a ready-made sky such as `Night`. A
/// number at the end makes a picture for behind a text: without any interface,
/// and with the camera turned aside by so many degrees.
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
            // And after the size, the style.
            if let Some(style) = arguments.get(4).and_then(|name| ArtStyle::from_name(name)) {
                *app.world.resource_mut::<ArtStyle>() = style;
            }
            if arguments.get(5).is_some_and(|plain| plain == "plain") {
                app.add_systems(Stage::Update, hide_interface);
            }
            // And last how things are drawn: `solid` or `wire`.
            let view = arguments.get(6).and_then(|name| ViewMode::from_name(name));
            if let Some(view) = view {
                app.insert_resource(view);
            }
            // Or in which light.
            let sky = arguments.get(7).and_then(|name| SkyPreset::from_name(name));
            if let Some(sky) = sky {
                sky.apply(&mut app.world);
            }
            // `2880x1620@2` is the same on a display with two pixels to a point.
            let size = arguments.get(3).map(String::as_str).unwrap_or_default();
            let (size, scale) = size.split_once('@').unwrap_or((size, "1"));
            app.world.resource_mut::<WindowState>().scale_factor = scale.parse().unwrap_or(1.0);
            let size = Some(size)
                .and_then(|size| size.split_once('x'))
                .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)))
                .unwrap_or((1280, 720));
            let mut camera = Camera::new(folder, size);
            camera.aside = arguments.get(8).and_then(|degrees| degrees.parse().ok());
            save_pictures(app, bot, pictures, camera);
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

#[cfg(not(target_arch = "wasm32"))]
fn hide_interface(mut elements: Query<(&mut real_ui::UiElement, &Name)>) {
    for (mut element, name) in &mut elements {
        if name.as_str() == "Interface" {
            element.visible = false;
        }
    }
}

pub(crate) const STEP: f32 = 1.0 / 60.0;
/// Pictures with this name become a film together, instead of a file each.
pub const FILM: &str = "film";

/// Lets the bot play until `done` or the time is up. Returns whether it is done.
pub fn play(app: &mut App, bot: Bot, seconds: f32, mut done: impl FnMut(&mut App) -> bool) -> bool {
    // What a bot reaches is not kept for whoever plays here.
    app.insert_resource(real_script::Saves::default());
    for frame in 0..(seconds / STEP) as u32 {
        bot(&mut app.world, frame as f32 * STEP);
        app.tick(STEP);
        if done(app) {
            return true;
        }
    }
    false
}

/// Takes pictures of a game without a window.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) struct Camera {
    renderer: real_engine::render::Renderer,
    folder: String,
    size: (u32, u32),
    /// Leaves out the interface, and turns to the left by so many degrees, so
    /// that a text has room beside what matters.
    pub(crate) aside: Option<f32>,
    film: Option<real_engine::render::Film>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Camera {
    pub(crate) fn new(folder: &str, size: (u32, u32)) -> Self {
        let renderer = pollster::block_on(real_engine::render::Renderer::for_pictures())
            .expect("no graphics card available");
        std::fs::create_dir_all(folder).expect("could not make the folder for the pictures");
        Self {
            renderer,
            folder: folder.into(),
            size,
            aside: None,
            film: None,
        }
    }

    /// Shows the game at the size of the pictures and at its best.
    pub(crate) fn prepare(&self, app: &mut App) {
        // Games that fit themselves to the window need to know the size.
        let mut window = app.world.resource_mut::<WindowState>();
        (window.width, window.height) = self.size;
        app.world.resource_mut::<Quality>().level = QualityLevel::Ultra;
    }

    /// Adds the next picture to `film.mkv`.
    fn film(&mut self, app: &mut App) {
        let picture = self.renderer.capture_next(&mut app.world, self.size);
        let picture = picture.expect("could not read the picture back");
        let film = self.film.get_or_insert_with(|| {
            let path = std::path::Path::new(&self.folder).join("film.mkv");
            real_engine::render::Film::new(&path, self.size).expect("could not begin the film")
        });
        film.add(picture).expect("could not add to the film");
    }

    pub(crate) fn save(&mut self, app: &mut App, name: &str) {
        // The scene brings its own surroundings, so this waits until it is there.
        app.world.resource_mut::<Environment>().shadow_resolution = 8192;
        if let Some(degrees) = self.aside {
            let mut elements = app.world.query::<&mut real_ui::UiElement>();
            for mut element in elements.iter_mut(&mut app.world) {
                element.visible = false;
            }
            // Only for this picture: the next tick puts the camera back.
            let mut cameras = app
                .world
                .query_filtered::<&mut GlobalTransform, With<real_engine::prelude::Camera>>();
            for mut place in cameras.iter_mut(&mut app.world) {
                place.0 *= Mat4::from_rotation_y(degrees.to_radians());
            }
        }
        if name == FILM {
            return self.film(app);
        }
        let picture = self
            .renderer
            .capture(&mut app.world, self.size.0, self.size.1)
            .expect("could not read the picture back");
        let path = format!("{}/{name}.png", self.folder);
        image::save_buffer(
            &path,
            &picture.rgba,
            picture.width,
            picture.height,
            image::ColorType::Rgba8,
        )
        .expect("could not save the picture");
        println!("saved {path}");
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn save_pictures(mut app: App, bot: Bot, pictures: &[(f32, &str)], mut camera: Camera) {
    camera.prepare(&mut app);
    let end = pictures.last().map_or(0.0, |picture| picture.0) + 1.0;
    let mut next = 0;
    let mut time = 0.0;
    play(&mut app, bot, end, |app| {
        time += STEP;
        while let Some((_, name)) = pictures.get(next).filter(|picture| picture.0 <= time) {
            camera.save(app, name);
            next += 1;
        }
        next == pictures.len()
    });
    if let Some(film) = camera.film {
        film.finish().expect("could not finish the film");
    }
}
