//! Runs the editor without a window, driven by made-up input. Used to look at
//! it and to test it.

mod by_mouse;
mod clean;
mod company;
mod console;
mod day;
mod docs;
mod fake_3d;
mod fake_scene;
mod fields;
mod fields_web;
mod flat;
mod flying;
mod fur;
mod garage;
mod geometry;
mod geometry_nodes;
mod ground;
mod hub;
mod hybrid;
mod images;
mod input;
mod languages;
mod library;
mod library_inventory;
mod library_systems;
mod light;
mod new_model;
mod nodes;
mod nodes_guide;
mod opening;
mod outside;
mod panels;
mod paths;
mod props;
mod race;
mod room;
mod starters;
mod textures;
mod tiles;
mod updates;
mod vehicles;
mod walking;
mod world;

use hub::{hub_tour, logo_tour, phones_tour, presets_tour, previews_tour, PLAY_FRAMES, SETTLE};
use outside::{assistant_picture, copy_folder, export_tour, web_tour, website_tour, CAMPFIRE};
use panels::{letters_tour, panels_tour, parts_tour, prefab_tour, shaders_tour, PANEL_SIZES};
pub(super) use world::painted_crate;
#[cfg(test)]
pub use world::SQUARE;
use world::{melting_tour, plants_tour, replacer_tour, sprites_tour, worlds_tour};

use std::path::Path;

use egui::{vec2, Event, Pos2, RawInput, Rect};
use real_engine::app::App;
use real_engine::prelude::SkyPreset;
use real_engine::render::{Image, Renderer};

use crate::editor::Editor;
use crate::gizmo::Tool;
use crate::inspector::ICON_BUTTON;
use crate::panels::find_by_name;
use crate::screen::Screen;
use crate::scripts::ScriptLanguage;
use crate::templates::{Game, Kind, Recipe};
use crate::theme::style;
use crate::workspace::{Action, Workspace};
use real_runtime::AssetKind;

const SIZE: (u32, u32) = (1600, 900);
/// How long a picture waits for the programs of the graphics card.
const PATIENCE: std::time::Duration = std::time::Duration::from_secs(60);
const STEP: f32 = 1.0 / 60.0;

pub struct Robot {
    pub editor: Editor,
    context: egui::Context,
    screen: Option<(Renderer, Screen)>,
    time: f64,
    pointer: Pos2,
    /// Of the made-up window, in points.
    pub size: (u32, u32),
    /// Shows a mouse in the pictures, and whether its button is held.
    pub hand: Option<bool>,
    /// Pixels per point: above 1 the pictures get larger and sharper.
    pub scale: f32,
    /// A text to look for in the next frame, and where it is.
    wanted: Option<(String, Option<Pos2>)>,
}

impl Robot {
    pub fn new(setup: fn(&mut App), renderer: Option<Renderer>) -> Self {
        let context = egui::Context::default();
        style(&context);
        Self {
            editor: Editor::new(setup, true),
            context,
            screen: renderer.map(|renderer| {
                let screen = Screen::new(&renderer);
                (renderer, screen)
            }),
            time: 0.0,
            pointer: Pos2::ZERO,
            size: SIZE,
            scale: 1.0,
            wanted: None,
            hand: None,
        }
    }

    pub fn workspace(&mut self) -> &mut Workspace {
        self.editor.workspace.as_mut().expect("a project is open")
    }

    /// Runs one frame. Returns the picture if `target` is given.
    fn frame(&mut self, events: Vec<Event>, target: Option<&wgpu::TextureView>) {
        self.time += STEP as f64;
        let mut viewports = egui::ViewportIdMap::default();
        let viewport = egui::ViewportInfo {
            native_pixels_per_point: Some(self.scale),
            ..Default::default()
        };
        viewports.insert(egui::ViewportId::ROOT, viewport);
        let input = RawInput {
            viewports,
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                vec2(self.size.0 as f32, self.size.1 as f32),
            )),
            time: Some(self.time),
            events,
            focused: true,
            ..Default::default()
        };
        if let Some((_, screen)) = &self.screen {
            screen.connect(&mut self.editor);
        }
        let pixels = self.pixels();
        let editor = &mut self.editor;
        let hand = self.hand.map(|held| (self.pointer, held));
        let mut output = self.context.run_ui(input, |ui| {
            editor.ui(ui, STEP);
            if let Some((at, held)) = hand {
                nodes_guide::paint_mouse(ui.ctx(), at, held);
            }
        });
        if let Some((text, place)) = &mut self.wanted {
            for shape in &output.shapes {
                if let egui::Shape::Text(own) = &shape.shape {
                    // Icons are letters in front of the words.
                    let words = own
                        .galley
                        .text()
                        .trim_start_matches(|c: char| !c.is_ascii());
                    if words.trim() == text {
                        *place = Some(own.visual_bounding_rect().center());
                    }
                }
            }
        }
        let Some((renderer, screen)) = &mut self.screen else {
            output.textures_delta.clear();
            return;
        };
        screen.update(renderer, &output.textures_delta);
        if let Some(target) = target {
            let shapes = self
                .context
                .tessellate(output.shapes, output.pixels_per_point);
            let editor = &mut self.editor;
            screen.draw(
                renderer,
                editor,
                &shapes,
                output.pixels_per_point,
                target,
                pixels,
            );
        }
        screen.take_portrait(renderer, &mut self.editor);
        screen.free(output.textures_delta);
    }

    fn pixels(&self) -> (u32, u32) {
        let pixels = |points: u32| (points as f32 * self.scale).round() as u32;
        (pixels(self.size.0), pixels(self.size.1))
    }

    pub fn wait(&mut self, frames: u32) {
        for _ in 0..frames {
            self.frame(Vec::new(), None);
        }
    }
}

impl Robot {
    pub fn point(&mut self, at: Pos2) {
        self.pointer = at;
        self.frame(vec![Event::PointerMoved(at)], None);
    }

    pub fn button(&mut self, pressed: bool) {
        let event = Event::PointerButton {
            pos: self.pointer,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(vec![event], None);
    }

    /// Turns the mouse wheel over a place. Positive goes down the page.
    pub fn scroll(&mut self, at: Pos2, lines: f32) {
        self.point(at);
        let event = Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(0.0, -lines),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::NONE,
        };
        self.frame(vec![event], None);
        // Scrolling is smooth, so it takes a moment.
        self.wait(30);
    }

    pub fn click(&mut self, at: Pos2) {
        self.point(at);
        self.button(true);
        self.button(false);
        self.wait(1);
    }

    /// A click with the right mouse button, which opens menus.
    pub fn right_click(&mut self, at: Pos2) {
        self.point(at);
        for pressed in [true, false] {
            let event = Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Secondary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            self.frame(vec![event], None);
        }
        self.wait(2);
    }

    /// The middle of something an open project drew in the last frame.
    pub fn spot(&mut self, name: &str) -> Result<Pos2, String> {
        self.wait(1);
        let spot = self.workspace().spot(name);
        spot.map(|rect| rect.center())
            .ok_or_else(|| format!("the editor shows no `{name}`"))
    }

    /// Where a text is written, such as the name of a menu's entry.
    pub fn words(&mut self, text: &str) -> Result<Pos2, String> {
        self.wanted = Some((text.into(), None));
        self.wait(1);
        let found = self.wanted.take().and_then(|(_, place)| place);
        found.ok_or_else(|| format!("nobody reads `{text}` in the editor"))
    }

    pub fn drag(&mut self, from: Pos2, to: Pos2) {
        self.point(from);
        self.button(true);
        for step in 1..=8 {
            self.point(from + (to - from) * (step as f32 / 8.0));
        }
        self.button(false);
        self.wait(1);
    }
}

impl Robot {
    /// Opens a folder of the project, until all pictures in it are there. One
    /// is made every second frame, and only when a frame is really drawn.
    fn show_folder(&mut self, kind: AssetKind, folder: &Path) -> Result<(), String> {
        self.workspace().content.folder = Some(kind);
        let unused = folder.join(format!("unused-{}.png", std::process::id()));
        for _ in 0..60 {
            self.save_picture(&unused)?;
        }
        std::fs::remove_file(unused).map_err(|error| error.to_string())
    }

    /// Waits until the program that pretends to be URage Now was found.
    pub(crate) fn urage_at(&mut self, fake: &crate::urage::Fake) -> Result<(), String> {
        self.workspace().urage.set_address(&fake.address, true)?;
        self.until(|workspace| workspace.urage.answers)
    }

    pub(crate) fn until(&mut self, done: impl Fn(&Workspace) -> bool) -> Result<(), String> {
        for _ in 0..600 {
            self.wait(1);
            if done(self.workspace()) {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        Err("this takes too long".into())
    }

    /// Waits for the pictures of the open sprite recipe.
    fn finish_sprite(&mut self) -> Result<(), String> {
        for _ in 0..600 {
            self.wait(1);
            if !self.workspace().sprites.is_busy() {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        Err("the pictures of the sprite are not finished".into())
    }

    fn show_models(&mut self, folder: &Path) -> Result<(), String> {
        self.show_folder(AssetKind::Model, folder)
    }

    /// Clicks the button that chooses an icon, wherever the inspector has it.
    fn click_icon(&mut self) -> Result<(), String> {
        let id = egui::Id::unique(ICON_BUTTON);
        let button = self.context.data(|data| data.get_temp::<Rect>(id));
        self.click(button.ok_or("no icon button")?.center());
        Ok(())
    }

    fn save_picture(&mut self, path: &Path) -> Result<(), String> {
        let picture = self.picture()?;
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        }
        image::save_buffer(
            path,
            &picture.rgba,
            picture.width,
            picture.height,
            image::ColorType::Rgba8,
        )
        .map_err(|error| error.to_string())?;
        println!("saved {}", path.display());
        Ok(())
    }

    /// What the whole editor shows now.
    fn picture(&mut self) -> Result<Image, String> {
        let (width, height) = self.pixels();
        let (renderer, _) = self.screen.as_ref().ok_or("no graphics")?;
        let texture = renderer.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: renderer.format(),
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let target = texture.create_view(&Default::default());
        self.frame(Vec::new(), Some(&target));
        // A view stays empty until its programs are made, a few with each frame.
        let start = std::time::Instant::now();
        while self.screen.as_ref().is_some_and(|(_, s)| s.is_waiting) && start.elapsed() < PATIENCE
        {
            self.frame(Vec::new(), Some(&target));
        }
        let (renderer, _) = self.screen.as_ref().ok_or("no graphics")?;
        renderer.read(&texture)
    }
}

/// Saves pictures of a small tour through the editor. Creates its projects
/// inside `folder`.
pub fn save(folder: &Path, setup: fn(&mut App)) -> Result<(), String> {
    let number = std::process::id();
    let renderer = pollster::block_on(Renderer::for_pictures())?;
    let mut robot = Robot::new(setup, Some(renderer));
    robot.wait(3);
    hub_tour(&mut robot, folder)?;

    let project = folder.join(format!("project-{number}-3d"));
    robot
        .editor
        .create(&project, &Recipe::new("Boxes", Kind::ThreeD, Game::Empty));
    robot.wait(3);
    let ball = find_by_name(&robot.workspace().document, "Ball").ok_or("no ball")?;
    robot.workspace().select(ball, false);
    robot.wait(2);
    robot.save_picture(&folder.join("2-select.png"))?;

    robot.workspace().run(Action::Effect("fire", None));
    robot.workspace().tool = Tool::Rotate;
    robot.wait(90);
    robot.save_picture(&folder.join("3-fire.png"))?;

    // Nothing selected shows the settings of the scene.
    robot.workspace().selection.clear();
    robot.workspace().document.set_sky(SkyPreset::Sunset);
    robot.wait(3);
    robot.save_picture(&folder.join("10-sky.png"))?;

    let ground = find_by_name(&robot.workspace().document, "Ground").ok_or("no ground")?;
    robot.workspace().select(ground, false);
    robot.workspace().tool = Tool::Scale;
    robot.workspace().new_material(Some("snow and ice"));
    robot.wait(2);
    robot.save_picture(&folder.join("4-material.png"))?;

    let script = robot
        .workspace()
        .new_script("jumper", Some(ball), ScriptLanguage::Lua);
    let script = script.ok_or("no script")?;
    let text = "local Jumper = {\n\theight = 5, -- meters per second\n\tevery_seconds = 1.5,\n\tsound = \"jump\",\n}\n\
        function Jumper:start()\n\tself:every(self.every_seconds, function()\n\
        \t\tself.entity.velocity = vec(0, self.height, 0)\n\t\taudio.play(self.sound)\n\tend)\nend\n\
        return Jumper\n";
    robot.workspace().project.write(&script, text)?;
    robot.workspace().refresh();
    robot.workspace().select(ball, false);
    robot.wait(2);
    robot.save_picture(&folder.join("7-script.png"))?;

    robot.workspace().start();
    robot.wait(100);
    robot.save_picture(&folder.join("5-play.png"))?;

    robot.workspace().stop();
    robot.wait(2);
    robot.workspace().run(Action::Create("List", None));
    let list = robot.workspace().selection[0];
    for part in ["Text", "Icon", "Button", "Slider", "Bar"] {
        robot.workspace().run(Action::Create(part, Some(list)));
    }
    let button = find_by_name(&robot.workspace().document, "Button").ok_or("no button")?;
    robot.workspace().select(button, false);
    robot.wait(5);
    robot.save_picture(&folder.join("8-interface.png"))?;
    let icon = find_by_name(&robot.workspace().document, "Icon").ok_or("no icon")?;
    robot.workspace().select(icon, false);
    robot.wait(2);
    robot.click_icon()?;
    robot.wait(5);
    robot.save_picture(&folder.join("9-icons.png"))?;

    let project = folder.join(format!("project-{number}-2d"));
    robot
        .editor
        .create(&project, &Recipe::new("Flat", Kind::TwoD, Game::Empty));
    robot.wait(3);
    let camera = find_by_name(&robot.workspace().document, "Camera").ok_or("no camera")?;
    robot.workspace().select(camera, false);
    robot.wait(2);
    robot.save_picture(&folder.join("6-2d.png"))?;
    replacer_tour(&mut robot, folder, &folder.join("replacer"))?;
    presets_tour(&mut robot, folder, "")
}

/// Saves the pictures of one part of the tour only, straight into `folder`.
pub fn save_part(folder: &Path, part: &str, setup: fn(&mut App)) -> Result<(), String> {
    let renderer = pollster::block_on(Renderer::for_pictures())?;
    let mut robot = Robot::new(setup, Some(renderer));
    robot.wait(3);
    match part {
        "replacer" => replacer_tour(&mut robot, folder, folder),
        "website" => website_tour(&mut robot, folder),
        "assistant" => assistant_picture(&mut robot, folder),
        "hub" => hub_tour(&mut robot, folder),
        "languages" => languages::tour(&mut robot, folder),
        "opening" => opening::tour(&mut robot, folder),
        "starters" => starters::tour(&mut robot, folder),
        "updates" => updates::tour(&mut robot, folder),
        "logo" => logo_tour(&mut robot, folder),
        "previews" => previews_tour(&mut robot, folder, ""),
        // Only those whose names begin like this, such as `previews 3d-kart`.
        some if some.starts_with("previews ") => {
            previews_tour(&mut robot, folder, &some["previews ".len()..])
        }
        // The pictures of 2D presets, and those that begin like this.
        some if some == "art" || some.starts_with("art ") => {
            crate::templates::make_art(folder, some["art".len()..].trim())
        }
        // In the editor and played, such as `presets finished`.
        some if some.starts_with("presets ") => {
            presets_tour(&mut robot, folder, &some["presets ".len()..])
        }
        "phones" => phones_tour(&mut robot, folder, ""),
        some if some.starts_with("phones ") => {
            phones_tour(&mut robot, folder, &some["phones ".len()..])
        }
        some if some == "hybrid" || some.starts_with("hybrid ") => {
            hybrid::tour(&mut robot, folder, some["hybrid".len()..].trim())
        }
        "race project" => race::project(&mut robot, folder),
        "race" => race::project(&mut robot, folder).and_then(|()| race::play(&mut robot, folder)),
        "export" => export_tour(&mut robot, folder),
        "web" => web_tour(&mut robot, folder),
        "letters" => letters_tour(&mut robot, folder),
        "shaders" => shaders_tour(&mut robot, folder, &PANEL_SIZES),
        "worlds" => worlds_tour(&mut robot, folder),
        "clean" => clean::tour(&mut robot, folder),
        "images" => images::tour(&mut robot, folder),
        "start" => images::start_screen(&mut robot, folder),
        "frames" => images::frame_limits(&mut robot, folder),
        "copy" => images::copy_scene(&mut robot, folder),
        "paths" => paths::tour(&mut robot, folder),
        "garage" => garage::tour(&mut robot, folder),
        "driving" => garage::driving(&mut robot, folder),
        "flying" => flying::tour(&mut robot, folder),
        "vehicles" => vehicles::tour(&mut robot, folder),
        "kinds" => props::pictures(&mut robot, folder),
        "props" => props::tour(&mut robot, folder),
        "plants" => plants_tour(&mut robot, folder),
        "melting" => melting_tour(&mut robot, folder),
        "walking" => walking::tour(&mut robot, folder),
        "sprites" => sprites_tour(&mut robot, folder),
        "flat" => flat::tour(&mut robot, folder),
        "fake 3d" => fake_3d::tour(&mut robot, folder),
        "fake 3d scene" => fake_scene::tour(&mut robot, folder),
        _ if part.starts_with("fake 3d games") => {
            let only = part.trim_start_matches("fake 3d games").trim();
            fake_scene::games(&mut robot, folder, only)
        }
        "fake 3d few" => fake_3d::few_sides(&mut robot, folder),
        "fake 3d web" => fake_3d::web(&mut robot, folder),
        "textures" => textures::tour(&mut robot, folder),
        "urage" => new_model::urage(&mut robot, folder),
        "new model" => new_model::tour(&mut robot, folder),
        "prefab" => prefab_tour(&mut robot, folder, &PANEL_SIZES),
        "prefab small" => prefab_tour(&mut robot, folder, &PANEL_SIZES[..2]),
        "prefab large" => prefab_tour(&mut robot, folder, &PANEL_SIZES[2..]),
        "console" => console::tour(&mut robot, folder),
        "day" => day::tour(&mut robot, folder),
        "room" => room::tour(&mut robot, folder),
        "flat presets" => room::flat(&mut robot, folder),
        "parts" => parts_tour(&mut robot, folder),
        // With a folder that has the repository of the library.
        some if some.starts_with("library-camp ") => {
            let shop = Path::new(&some["library-camp ".len()..]);
            library::camp(&mut robot, shop, folder)
        }
        some if some.starts_with("library-link ") => {
            let shop = Path::new(&some["library-link ".len()..]);
            library::link(&mut robot, shop, folder)
        }
        some if some.starts_with("library-systems ") => {
            let shop = Path::new(&some["library-systems ".len()..]);
            library_systems::tour(&mut robot, shop, folder)
        }
        some if some.starts_with("library-inventory ") => {
            let shop = Path::new(&some["library-inventory ".len()..]);
            library_inventory::tour(&mut robot, shop, folder)
        }
        some if some.starts_with("library ") => {
            let shop = Path::new(&some["library ".len()..]);
            library::tour(&mut robot, shop, folder)
        }
        "panels" => panels_tour(&mut robot, folder, &PANEL_SIZES),
        "panels small" => panels_tour(&mut robot, folder, &PANEL_SIZES[..2]),
        "panels large" => panels_tour(&mut robot, folder, &PANEL_SIZES[2..]),
        "ground" => ground::tour(&mut robot, folder, &PANEL_SIZES),
        _ if part.starts_with("light") => light::tour(&mut robot, folder, part[5..].trim()),
        "fur" => fur::tour(&mut robot, folder),
        "fields web" => fields_web::export(&mut robot, folder),
        "company" => company::tour(&mut robot, folder),
        "input" => input::tour(&mut robot, folder),
        "fields" => fields::tour(&mut robot, folder),
        "geometry" => geometry::tour(&mut robot, folder),
        "geometry nodes" => geometry_nodes::tour(&mut robot, folder),
        "nodes" => nodes::tour(&mut robot, folder),
        "nodes export" => by_mouse::exports(&mut robot, folder),
        "nodes game" => by_mouse::tour(&mut robot, folder),
        "ground small" => ground::tour(&mut robot, folder, &PANEL_SIZES[1..2]),
        "tiles" => tiles::tour(&mut robot, folder, &PANEL_SIZES),
        "tiles preset" => tiles::preset(&mut robot, folder),
        "tiles narrow" => tiles::tour(&mut robot, folder, &PANEL_SIZES[..1]),
        "tiles small" => tiles::tour(&mut robot, folder, &PANEL_SIZES[1..2]),
        "tiles large" => tiles::tour(&mut robot, folder, &PANEL_SIZES[2..]),
        "ground large" => ground::tour(&mut robot, folder, &PANEL_SIZES[2..]),
        _ if part.starts_with("docs") => docs::tour(&mut robot, folder, part[4..].trim()),
        _ => Err(format!(
            "there is no part named `{part}`. Known: docs, clean, company, replacer, website, assistant, hub, languages, updates, previews, art, phones, export, worlds, ground, light, fur, fields, fields web, geometry, input, nodes, nodes game, nodes export, tiles, paths, garage, flying, plants, props, kinds, prefab, sprites, flat, urage, panels, parts, letters, shaders"
        )),
    }
}
