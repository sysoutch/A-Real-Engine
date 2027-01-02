//! What a finished game shows before its first scene: "Made with A Real
//! Engine", or whatever its developer wants there instead.
//!
//! The first scene is loaded meanwhile, so most of this time would pass anyway.
//! Any key, click or touch ends it early.

pub mod ascii;
pub mod gem;
mod logo;
pub mod pixels;

use std::path::{Path, PathBuf};

use real_engine::input::Input;
use real_engine::prelude::*;
use real_scene::{Keep, Loading, SaveStore, Scenes};
use real_script::Saves;
use real_ui::{UiBar, UiElement, UiList, UiPanel, UiText, MEDIUM, MONOSPACE};
use serde::{Deserialize, Serialize};

use crate::pack::Files;
use crate::project::{add_all, Project};
pub use logo::Logo;

/// The gem, with 256 pixels to each side. `tools/share.py` of A-Real-Engine-Website writes it.
pub const LOGO: &[u8] = include_bytes!("logo.png");
/// The name of the engine, white on black. `tools/wordmark.py` of the editor
/// writes it.
pub const WORDMARK: &[u8] = include_bytes!("wordmark.png");

/// The longest that it can be set to, in seconds.
pub const LONGEST: f32 = 10.0;

/// All sizes are in units, of which the shorter side of the screen has 720.
pub const TEXT: f32 = 26.0;
/// The longest side of an image of the developer.
pub const IMAGE: f32 = 320.0;
pub const GAP: f32 = 22.0;
/// The small text and the name on dark and on light backgrounds, in sRGB.
const ON_DARK: ([u8; 3], [u8; 3]) = ([169, 179, 193], [255; 3]);
const ON_LIGHT: ([u8; 3], [u8; 3]) = ([84, 92, 106], [24, 27, 34]);

/// How long it takes to appear and to go away, in seconds.
const APPEAR: f32 = 0.45;
const LEAVE: f32 = 0.55;
/// The words go before the background does, or they would lie over a menu.
const WORDS_LEAVE: f32 = 0.25;
/// How far it comes up while it appears.
const RISE: f32 = 18.0;
/// The soft light behind it: how wide it is, and how strong.
pub const GLOW: f32 = 760.0;
const GLOW_STRENGTH: f32 = 0.10;
/// Of the engine's gem, in sRGB. Images of developers get a white one.
const GLOW_COLOR: [u8; 3] = [255, 196, 92];
/// The first pictures of a game take long. Nobody should miss the beginning.
const LONGEST_STEP: f32 = 1.0 / 30.0;
/// Above everything that a game shows.
const ON_TOP: i32 = i32::MAX / 2;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MadeWith {
    pub show: bool,
    /// Small, above the picture. It can be empty.
    pub text: String,
    /// Which version of the engine's gem and name is shown.
    pub logo: Logo,
    /// An image of the project instead of the engine's gem and name.
    pub image: String,
    /// Behind it, in sRGB from 0 to 255.
    pub background: [u8; 3],
    /// How long it stays, in seconds. Longer if the first scene is not loaded.
    pub seconds: f32,
}

impl Default for MadeWith {
    fn default() -> Self {
        Self {
            show: true,
            text: "Made with".into(),
            logo: Logo::default(),
            image: String::new(),
            background: [20, 22, 28],
            seconds: 2.0,
        }
    }
}

impl MadeWith {
    /// The colors of the small text and of the name, which can be read on the
    /// background.
    pub fn colors(&self) -> ([u8; 3], [u8; 3]) {
        match self.is_light() {
            true => ON_LIGHT,
            false => ON_DARK,
        }
    }

    /// The small text as a picture, if the logo is in pixel art and all letters can be drawn so.
    pub fn pixel_text(&self) -> Option<Image> {
        let is_drawn = self.logo == Logo::PixelArt && !self.text.is_empty();
        is_drawn.then(|| pixels::text(&self.text, self.colors().0))?
    }

    /// Whether what is on the background has to be dark.
    pub fn is_light(&self) -> bool {
        let [r, g, b] = self.background.map(f32::from);
        0.299 * r + 0.587 * g + 0.114 * b > 140.0
    }
}

/// What is on the screen, and how far it is.
#[derive(Resource)]
struct Opening {
    scene: String,
    seconds: f32,
    shown_for: f32,
    /// Seconds since the first scene is there.
    leaving: Option<f32>,
    screen: Entity,
    content: Entity,
    glow: Entity,
    bar: Entity,
    /// The engine's logo, unless there is an image of the developer.
    logo: Option<logo::Shown>,
}

/// A game in a folder as players see it, with what it shows at the start.
pub fn play(folder: &Path) -> Result<App, String> {
    let project = Project::load(folder)?;
    let mut app = App::new();
    start_with(&mut app, project.files(), |_| {
        Some(folder.join(crate::SHADER_LIST))
    })?;
    Ok(app)
}

/// The same with another start screen than the project's, to look at one.
pub fn play_with(folder: &Path, look: &MadeWith) -> Result<App, String> {
    let project = Project::load(folder)?;
    let mut app = App::new();
    let settings = add_all(&mut app, project.files(), true)?;
    show(&mut app, look, settings.main_scene)?;
    Ok(app)
}

/// The scene that is open in the editor, for one more player on the same computer.
pub fn play_beside(folder: &Path, player: &str, scene: &str, text: Vec<u8>) -> Result<App, String> {
    let project = Project::load(folder)?;
    let mut files = project.files();
    files.retain(|(name, _)| name != scene);
    files.push((scene.into(), text));
    let mut app = App::new();
    add_all(&mut app, files, false)?;
    let window = &mut *app.world.resource_mut::<WindowConfig>();
    window.title = format!("{}: player {player}", project.settings.name);
    // Beside the first player, not over them.
    window.fullscreen = false;
    // Trying the game out does not touch what a player of it has saved, or another window.
    let saves = SaveStore::new(folder.join(format!(".editor/saves_{player}")));
    app.insert_resource(Saves::new(Some(saves)));
    real_scene::change(&mut app.world, scene).map_err(|error| error.to_string())?;
    Ok(app)
}

/// The same from the files of a project.
pub fn start(app: &mut App, files: Files) -> Result<(), String> {
    start_with(app, files, crate::shader_list::file_of_game)
}

/// `place` tells by the name of the game where the list of its shaders is written.
fn start_with(
    app: &mut App,
    mut files: Files,
    place: impl Fn(&str) -> Option<PathBuf>,
) -> Result<(), String> {
    let shaders = crate::shader_list::take(&mut files);
    let settings = add_all(app, files, true)?;
    // Browsers build shaders in their own time.
    let place = place(&settings.name).filter(|_| !cfg!(target_arch = "wasm32"));
    if let Some(place) = place {
        crate::shader_list::follow(app, shaders, place);
    }
    show(app, &settings.made_with, settings.main_scene)
}

fn show(app: &mut App, look: &MadeWith, scene: String) -> Result<(), String> {
    let world = &mut app.world;
    if !look.show {
        real_scene::change(world, &scene).map_err(|error| error.to_string())?;
        return Ok(());
    }
    if !world.resource::<Scenes>().all.contains_key(&scene) {
        return Err(format!("there is no scene {scene}"));
    }
    world.resource_mut::<Loading>().hurry(&scene);
    open(world, look, scene);
    app.add_systems(Stage::Update, go_on);
    Ok(())
}

fn linear([r, g, b]: [u8; 3]) -> Vec4 {
    srgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

/// The name as white letters that let through what is behind them.
fn wordmark() -> Image {
    let mut words = Image::from_bytes(WORDMARK).expect("it is a picture");
    for pixel in words.rgba.as_chunks_mut::<4>().0 {
        pixel[3] = pixel[0];
        pixel[..3].fill(255);
    }
    words
}

/// A round light that ends softly. `side` is in pixels.
pub fn glow(side: u32, own_image: bool) -> Image {
    let color = if own_image { [255; 3] } else { GLOW_COLOR };
    let middle = side as f32 * 0.5;
    let pixel = |x: u32, y: u32| {
        let from_middle = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - Vec2::splat(middle);
        let light = (1.0 - from_middle.length() / middle).max(0.0).powi(2);
        let [r, g, b] = color;
        [r, g, b, (light * GLOW_STRENGTH * 255.0).round() as u8]
    };
    Image {
        width: side,
        height: side,
        rgba: (0..side)
            .flat_map(|y| (0..side).flat_map(move |x| pixel(x, y)))
            .collect(),
        nearest: false,
    }
}

/// The size of an image so that its longer side has the wanted length.
pub fn fitted(width: u32, height: u32) -> Vec2 {
    let size = Vec2::new(width as f32, height as f32).max(Vec2::ONE);
    size * (IMAGE / size.max_element())
}

fn open(world: &mut World, look: &MadeWith, scene: String) {
    let known = world.resource::<Assets<Image>>();
    let own = known.find(&look.image).filter(|_| !look.image.is_empty());
    if own.is_none() && !look.image.is_empty() {
        log::error!("{}: the image for the start is not there", look.image);
    }
    let own_size = own.and_then(|image| known.get(image));
    let own_size = own_size.map(|image| fitted(image.width, image.height));
    // The small text goes with the letters below it.
    let font = match own.is_none() && look.logo.is_old_school() {
        true => MONOSPACE,
        false => MEDIUM,
    };
    let font = world.resource::<Assets<real_ui::Font>>().find(font);
    let (text_color, _) = look.colors();
    let screen = world
        .spawn((
            UiElement {
                fill: Vec2::ONE,
                order: ON_TOP,
                ..UiElement::default()
            },
            UiPanel {
                color: linear(look.background),
                corner: 0.0,
                ..UiPanel::default()
            },
            Keep,
        ))
        .id();
    let light = glow(256, own.is_some());
    let light = world.resource_mut::<Assets<Image>>().add(light);
    let glow = world
        .spawn((
            UiElement {
                size: Vec2::splat(GLOW),
                opacity: 0.0,
                order: -1,
                ..UiElement::default()
            },
            UiPanel {
                color: Vec4::ONE,
                image: Some(light),
                corner: 0.0,
                ..UiPanel::default()
            },
            ChildOf(screen),
        ))
        .id();
    let content = world
        .spawn((
            UiElement {
                opacity: 0.0,
                ..UiElement::default()
            },
            UiList {
                gap: GAP,
                ..UiList::default()
            },
            ChildOf(screen),
        ))
        .id();
    // In pixel art the logo brings it along.
    let is_drawn = own.is_none() && look.pixel_text().is_some();
    if !look.text.is_empty() && !is_drawn {
        let text = UiText {
            color: linear(text_color),
            font,
            ..UiText::new(look.text.clone(), TEXT)
        };
        world.spawn((UiElement::default(), text, ChildOf(content)));
    }
    let logo = match own {
        Some(image) => {
            let element = UiElement {
                order: 1,
                size: own_size.unwrap_or(Vec2::splat(IMAGE)),
                ..UiElement::default()
            };
            let picture = UiPanel {
                color: Vec4::ONE,
                image: Some(image),
                corner: 0.0,
                ..UiPanel::default()
            };
            world.spawn((element, picture, ChildOf(content)));
            None
        }
        None => Some(logo::Shown::new(world, look, content, 1)),
    };
    // Only seen if the first scene takes longer than all of this.
    let bar = world
        .spawn((
            UiElement {
                anchor: real_ui::Anchor::Bottom,
                position: Vec2::new(0.0, -70.0),
                size: Vec2::new(200.0, 4.0),
                visible: false,
                ..UiElement::default()
            },
            UiPanel {
                color: linear(text_color) * Vec4::new(1.0, 1.0, 1.0, 0.25),
                corner: 2.0,
                ..UiPanel::default()
            },
            UiBar {
                value: 0.0,
                color: linear(text_color),
                ..UiBar::default()
            },
            ChildOf(screen),
        ))
        .id();
    world.insert_resource(Opening {
        scene,
        seconds: look.seconds.clamp(0.0, LONGEST),
        shown_for: 0.0,
        leaving: None,
        screen,
        content,
        glow,
        bar,
        logo,
    });
}

/// Whether the player does not want to wait.
fn is_skipped(input: &Input) -> bool {
    let buttons = [MouseButton::Left, MouseButton::Right];
    let pad = [
        GamepadButton::South,
        GamepadButton::East,
        GamepadButton::Start,
    ];
    input.keys_pressed().next().is_some()
        || buttons.iter().any(|&button| input.mouse_pressed(button))
        || pad.iter().any(|&button| input.pad_pressed(button))
}

fn smooth(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

fn go_on(world: &mut World) {
    let Some(mut opening) = world.remove_resource::<Opening>() else {
        return;
    };
    let step = world.resource::<Time>().real_delta.min(LONGEST_STEP);
    if let Some(logo) = &mut opening.logo {
        logo.go_on(world, step);
    }
    if let Some(leaving) = &mut opening.leaving {
        *leaving += step;
        let words = 1.0 - smooth(*leaving / WORDS_LEAVE);
        let left = 1.0 - smooth((*leaving - WORDS_LEAVE * 0.5) / (LEAVE - WORDS_LEAVE * 0.5));
        if *leaving >= LEAVE {
            world.despawn(opening.screen);
            return;
        }
        set(world, opening.screen, |element| element.opacity = left);
        // One that is skipped early was not all there yet.
        for part in [opening.content, opening.glow] {
            set(world, part, |element| {
                element.opacity = element.opacity.min(words)
            });
        }
        set(world, opening.bar, |element| element.visible = false);
        world.insert_resource(opening);
        return;
    }
    opening.shown_for += step;
    if is_skipped(world.resource::<Input>()) {
        opening.shown_for = opening.shown_for.max(opening.seconds);
    }
    let seen = smooth(opening.shown_for / APPEAR);
    set(world, opening.content, |element| {
        element.opacity = seen;
        element.position.y = RISE * (1.0 - seen);
    });
    let light = smooth(opening.shown_for / (APPEAR * 2.0));
    set(world, opening.glow, |element| element.opacity = light);
    if opening.shown_for >= opening.seconds {
        if let Err(error) = real_scene::change_when_ready(world, &opening.scene) {
            log::error!("could not show the first scene: {error}");
            world.despawn(opening.screen);
            return;
        }
        if world.resource::<Loading>().next_scene().is_none() {
            opening.leaving = Some(0.0);
        }
        let progress = world.resource::<Loading>().progress(Some(&opening.scene));
        let waits = opening.leaving.is_none() && opening.shown_for > opening.seconds + APPEAR;
        set(world, opening.bar, |element| element.visible = waits);
        if let Some(mut bar) = world.get_mut::<UiBar>(opening.bar) {
            bar.value = progress;
        }
    }
    world.insert_resource(opening);
}

fn set(world: &mut World, entity: Entity, change: impl FnOnce(&mut UiElement)) {
    if let Some(mut element) = world.get_mut::<UiElement>(entity) {
        change(&mut element);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(settings: &str) -> App {
        let text = |name: &str, text: &str| (name.to_string(), text.as_bytes().to_vec());
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        let files = vec![
            text("project.ron", settings),
            text(
                "a.scene.ron",
                r#"(version: 1, entities: [(name: Some("Hero"))])"#,
            ),
        ];
        start(&mut app, files).unwrap();
        app
    }

    fn has_hero(app: &mut App) -> bool {
        let mut names = app.world.query::<&Name>();
        names.iter(&app.world).any(|name| name.as_str() == "Hero")
    }

    fn texts(app: &mut App) -> Vec<String> {
        let mut texts = app.world.query::<&UiText>();
        texts
            .iter(&app.world)
            .map(|text| text.text.clone())
            .collect()
    }

    #[test]
    fn a_game_says_what_it_was_made_with_and_then_begins() {
        let mut app = game(r#"(main_scene: "a.scene.ron")"#);
        for _ in 0..30 {
            app.tick(1.0 / 30.0);
        }
        assert_eq!(texts(&mut app), ["Made with"]);
        assert!(!has_hero(&mut app), "the scene waits");
        for _ in 0..60 {
            app.tick(1.0 / 30.0);
        }
        assert!(has_hero(&mut app));
        assert!(texts(&mut app).is_empty(), "it is gone");
    }

    #[test]
    fn every_version_of_the_logo_moves() {
        for logo in ["ThreeD", "Image", "Ascii", "PixelArt"] {
            let settings = format!(r#"(main_scene: "a.scene.ron", made_with: (logo: {logo}))"#);
            let mut app = game(&settings);
            let seen = |app: &mut App| {
                let opening = app.world.resource::<Opening>();
                let gem = opening.logo.as_ref().unwrap().gem;
                if let Some(text) = app.world.get::<UiText>(gem) {
                    return text.text.clone().into_bytes();
                }
                let image = app.world.get::<UiPanel>(gem).unwrap().image.unwrap();
                let images = app.world.resource::<Assets<Image>>();
                images.get(image).unwrap().rgba.clone()
            };
            app.tick(1.0 / 30.0);
            let first = seen(&mut app);
            // In the middle of the gleam that runs over the golden one.
            for _ in 0..28 {
                app.tick(1.0 / 30.0);
            }
            assert!(first != seen(&mut app), "{logo} stands still");
        }
    }

    #[test]
    fn a_key_ends_it_and_developers_change_or_remove_it() {
        let mut app = game(r#"(main_scene: "a.scene.ron", made_with: (text: "Blue Fox Games"))"#);
        app.tick(1.0 / 30.0);
        assert_eq!(texts(&mut app), ["Blue Fox Games"]);
        app.world
            .resource_mut::<Input>()
            .set_key(KeyCode::Space, true);
        app.tick(1.0 / 30.0);
        assert!(has_hero(&mut app));

        let mut app = game(r#"(main_scene: "a.scene.ron", made_with: (show: false))"#);
        assert!(has_hero(&mut app) && texts(&mut app).is_empty());
    }
}
