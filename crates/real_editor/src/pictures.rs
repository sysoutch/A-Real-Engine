//! Runs the editor without a window, driven by made-up input. Used to look at
//! it and to test it.

mod by_mouse;
mod clean;
mod docs;
mod flat;
mod flying;
mod garage;
mod ground;
mod images;
mod nodes;
mod nodes_guide;
mod paths;
mod props;
mod tiles;
mod updates;
mod vehicles;
mod walking;

use std::path::Path;

use egui::{vec2, Event, Pos2, RawInput, Rect};
use real_engine::app::App;
use real_engine::prelude::{Input, SkyPreset, Vec3, WindowState};
use real_engine::render::Renderer;

use crate::editor::Editor;
use crate::export::Target;
use crate::gizmo::Tool;
use crate::hub::Page;
use crate::inspector::ICON_BUTTON;
use crate::panels::find_by_name;
use crate::parts::Shown;
use crate::screen::Screen;
use crate::scripts::ScriptLanguage;
use crate::templates::{Angle, Camera, Game, Kind, Platform, Recipe};
use crate::theme::style;
use crate::workspace::{Action, Dialog, Tab, Workspace};
use real_runtime::AssetKind;

const SIZE: (u32, u32) = (1600, 900);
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
        self.frame(Vec::new(), Some(&texture.create_view(&Default::default())));
        let (renderer, _) = self.screen.as_ref().ok_or("no graphics")?;
        let picture = renderer.read(&texture)?;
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
}

/// Saves pictures of a small tour through the editor. Creates its projects
/// inside `folder`.
pub fn save(folder: &Path, setup: fn(&mut App)) -> Result<(), String> {
    let number = std::process::id();
    let renderer = pollster::block_on(Renderer::headless(false))?;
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
    presets_tour(&mut robot, folder)
}

/// Saves the pictures of one part of the tour only, straight into `folder`.
pub fn save_part(folder: &Path, part: &str, setup: fn(&mut App)) -> Result<(), String> {
    let renderer = pollster::block_on(Renderer::headless(false))?;
    let mut robot = Robot::new(setup, Some(renderer));
    robot.wait(3);
    match part {
        "replacer" => replacer_tour(&mut robot, folder, folder),
        "website" => website_tour(&mut robot, folder),
        "assistant" => assistant_picture(&mut robot, folder),
        "hub" => hub_tour(&mut robot, folder),
        "updates" => updates::tour(&mut robot, folder),
        "logo" => logo_tour(&mut robot, folder),
        "previews" => previews_tour(&mut robot, folder),
        "phones" => phones_tour(&mut robot, folder),
        "export" => export_tour(&mut robot, folder),
        "web" => web_tour(&mut robot, folder),
        "letters" => letters_tour(&mut robot, folder),
        "shaders" => shaders_tour(&mut robot, folder, &PANEL_SIZES),
        "worlds" => worlds_tour(&mut robot, folder),
        "clean" => clean::tour(&mut robot, folder),
        "images" => images::tour(&mut robot, folder),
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
        "urage" => urage_tour(&mut robot, folder),
        "prefab" => prefab_tour(&mut robot, folder, &PANEL_SIZES),
        "prefab small" => prefab_tour(&mut robot, folder, &PANEL_SIZES[..2]),
        "prefab large" => prefab_tour(&mut robot, folder, &PANEL_SIZES[2..]),
        "parts" => parts_tour(&mut robot, folder),
        "panels" => panels_tour(&mut robot, folder, &PANEL_SIZES),
        "panels small" => panels_tour(&mut robot, folder, &PANEL_SIZES[..2]),
        "panels large" => panels_tour(&mut robot, folder, &PANEL_SIZES[2..]),
        "ground" => ground::tour(&mut robot, folder, &PANEL_SIZES),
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
            "there is no part named `{part}`. Known: docs, clean, replacer, website, assistant, hub, updates, previews, phones, export, worlds, ground, nodes, nodes game, nodes export, tiles, paths, garage, flying, plants, props, kinds, prefab, sprites, flat, urage, panels, parts, letters, shaders"
        )),
    }
}

/// A picture of the crate on white, as URage Now would paint it.
pub(crate) fn painted_crate() -> Result<Vec<u8>, String> {
    let recipe = real_sprites::SpriteRecipe {
        model: "crate.glb".into(),
        turn: 32.0,
        tilt: 18.0,
        height: 1.0,
        pixels_per_meter: 700,
        looks: real_sprites::Looks::Smooth,
        ..Default::default()
    };
    let mut studio = real_sprites::Studio::open()?;
    let source = real_sprites::Source::model(&crate::kinds::crate_file(false));
    let made = studio.make(&recipe, &source, &mut |_, _| true)?;
    let made = made.and_then(|made| made.smooth).ok_or("no picture")?;
    let mut white = image::RgbaImage::from_pixel(1024, 1024, image::Rgba([255; 4]));
    let room = |all: u32, own: u32| (all as i64 - own as i64) / 2;
    let (left, top) = (
        room(1024, made.colors.width()),
        room(1024, made.colors.height()),
    );
    image::imageops::overlay(&mut white, &made.colors, left, top);
    let mut png = std::io::Cursor::new(Vec::new());
    white
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(png.into_inner())
}

/// The window for models from URage Now in every state, with a program that
/// only pretends to be URage Now.
fn urage_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    use crate::urage::{Fake, Step};
    let mut number = 0;
    let mut save = |robot: &mut Robot, name: &str| {
        number += 1;
        robot.save_picture(&folder.join(format!("{number:02}-{name}.png")))
    };
    let project = folder.join(format!("project-{}-urage", std::process::id()));
    robot
        .editor
        .create(&project, &Recipe::new("Models", Kind::ThreeD, Game::Empty));
    robot.wait(3);
    save(robot, "without")?;
    let fake = Fake::start(painted_crate()?, std::time::Duration::from_millis(100));
    robot.urage_at(&fake)?;
    robot.workspace().open_urage(None);
    robot.wait(20);
    save(robot, "form")?;
    robot.workspace().urage.form.about =
        "A wooden crate with iron corners and rivets, painted by hand".into();
    robot.wait(3);
    save(robot, "filled")?;
    robot.workspace().urage.form.about = "A sandy beach with a few palms".into();
    robot.wait(3);
    save(robot, "terrain")?;
    robot.workspace().urage.form.about = "A wooden crate with iron corners".into();
    let pictures = robot.spot("from a picture")?;
    robot.click(pictures);
    robot.wait(3);
    save(robot, "from-picture")?;
    let file = folder.join("crate photo.png");
    std::fs::write(&file, painted_crate()?).map_err(|error| error.to_string())?;
    robot.workspace().choose_picture_file(&file);
    std::fs::remove_file(&file).ok();
    robot.wait(3);
    save(robot, "picture-chosen")?;
    let words = robot.spot("from words")?;
    robot.click(words);
    robot.wait(2);

    fake.state().busy = true;
    let make = robot.spot("make model")?;
    robot.click(make);
    robot.until(|workspace| workspace.urage.waiting)?;
    save(robot, "waiting")?;
    fake.state().time = std::time::Duration::from_secs(3);
    fake.state().busy = false;
    robot.until(|workspace| !workspace.urage.waiting)?;
    robot.workspace().urage.since -= std::time::Duration::from_secs(41);
    robot.wait(2);
    save(robot, "painting")?;
    robot.until(|workspace| !workspace.urage.is_working())?;
    save(robot, "look")?;
    let go_on = robot.spot("go on")?;
    robot.click(go_on);
    robot.until(|workspace| workspace.urage.step == Step::Model)?;
    robot.wait(5);
    robot.workspace().urage.since -= std::time::Duration::from_secs(74);
    robot.wait(2);
    save(robot, "building")?;
    robot.workspace().dialog = None;
    robot.wait(20);
    save(robot, "closed")?;
    robot.workspace().open_urage(None);
    fake.state().time = std::time::Duration::from_millis(100);
    fake.state().broken = Some("/api/model3d-remesh");
    robot.wait(20);
    robot.until(|workspace| !workspace.urage.is_working())?;
    save(robot, "failed")?;
    fake.state().broken = None;
    let again = robot.spot("try again")?;
    robot.click(again);
    robot.until(|workspace| !workspace.urage.is_working())?;
    robot.show_folder(AssetKind::Model, folder)?;
    save(robot, "finished")?;
    for (name, size) in [("small", (800, 600)), ("tiny", (480, 640))] {
        robot.size = size;
        robot.wait(3);
        save(robot, &format!("finished-{name}"))?;
    }
    robot.workspace().open_urage(None);
    robot.workspace().urage.form.about = "A wooden crate with iron corners".into();
    robot.workspace().urage.form.name = "crate".into();
    robot.wait(3);
    save(robot, "form-tiny")?;
    robot.workspace().urage.form.replace = true;
    robot.size = (800, 600);
    robot.wait(3);
    save(robot, "form-small")?;
    fake.state().time = std::time::Duration::from_secs(5);
    let make = robot.spot("make model")?;
    robot.click(make);
    robot.until(|workspace| workspace.urage.usual[0].is_some())?;
    robot.size = (480, 640);
    robot.wait(5);
    save(robot, "painting-tiny")?;
    let stop = robot.spot("stop model")?;
    robot.click(stop);
    robot.until(|workspace| !workspace.urage.is_working())?;
    robot.size = SIZE;
    // The steps after the model come to their end first.
    fake.state().time = std::time::Duration::from_secs(1);
    robot.workspace().urage.form.look_first = false;
    robot.workspace().make_model()?;
    robot.until(|workspace| workspace.urage.step == Step::Mesh)?;
    robot.wait(2);
    let stop = robot.spot("stop model")?;
    robot.click(stop);
    robot.wait(1);
    save(robot, "stopping")?;
    robot.until(|workspace| !workspace.urage.is_working())?;
    // A model that got ready while the window was closed.
    fake.state().time = std::time::Duration::from_millis(100);
    robot.workspace().urage.form.look_first = false;
    robot.workspace().make_model()?;
    robot.workspace().dialog = None;
    robot.until(|workspace| !workspace.urage.is_working())?;
    robot.wait(3);
    save(robot, "ready")?;
    let button = robot.spot("urage")?;
    robot.click(button);
    robot.wait(20);
    save(robot, "ready-opened")?;
    let new = robot.spot("new model")?;
    robot.click(new);
    robot.workspace().urage.form.about = "A wooden crate".into();
    for (name, size) in [("", SIZE), ("-tiny", (480, 640))] {
        robot.size = size;
        // Nobody listens there.
        robot
            .workspace()
            .urage
            .set_address("http://127.0.0.1:9", true)?;
        robot.until(|workspace| !workspace.urage.answers)?;
        save(robot, &format!("not-running{name}"))?;
    }
    robot.workspace().dialog = None;
    robot.size = SIZE;
    let picture = painted_crate()?;
    robot
        .workspace()
        .project
        .write("images/chest.png", &picture)?;
    robot.show_folder(AssetKind::Image, folder)?;
    let tile = robot.spot("asset images/chest.png")?;
    robot.right_click(tile);
    robot.wait(20);
    save(robot, "image-menu")?;
    robot.workspace().open_urage(Some("images/chest.png"));
    robot.wait(20);
    save(robot, "from-project")
}

/// The window for sprites in every state, and the sprite in a scene.
fn sprites_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let mut number = 0;
    let mut save = |robot: &mut Robot, name: &str| {
        number += 1;
        robot.save_picture(&folder.join(format!("{number:02}-{name}.png")))
    };
    let project = folder.join(format!("project-{}-sprites", std::process::id()));
    robot
        .editor
        .create(&project, &Recipe::new("Sprites", Kind::TwoD, Game::Empty));
    robot.wait(3);
    robot.workspace().open_sprite(None);
    robot.wait(20);
    save(robot, "no-models")?;
    robot.workspace().dialog = None;
    for (name, bytes) in [
        ("hero", crate::kinds::figure_file()),
        ("crate", crate::kinds::crate_file(false)),
    ] {
        let file = format!("models/{name}.glb");
        robot.workspace().project.write(&file, bytes)?;
    }
    robot.workspace().refresh();
    robot.workspace().open_sprite(None);
    robot.show_folder(AssetKind::Model, folder)?;
    save(robot, "choose")?;
    let hero = robot.spot("model models/hero.glb")?;
    robot.click(hero);
    save(robot, "first")?;
    robot.finish_sprite()?;
    robot.wait(2);
    save(robot, "new")?;
    let right = robot.spot("quarter 90")?;
    robot.click(right);
    robot.finish_sprite()?;
    let more = robot.spot("more 0")?;
    robot.click(more);
    robot.wait(3);
    save(robot, "turned")?;
    let make = robot.spot("make images")?;
    robot.click(make);
    robot.wait(3);
    save(robot, "made")?;
    for view in ["Smooth", "Normal map", "Pixel art"] {
        let button = robot.spot(&format!("view {view}"))?;
        robot.click(button);
        robot.wait(8);
        save(robot, &view.to_lowercase().replace(' ', "-"))?;
    }
    let all = robot.spot("view All")?;
    robot.click(all);
    let turning = robot.spot("choice Turning")?;
    robot.click(turning);
    robot.finish_sprite()?;
    robot.wait(3);
    save(robot, "outdated")?;
    // Somebody painted on it.
    let image = image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 0, 0, 255]));
    let path = robot.workspace().project.path("images/hero.png");
    image.save(path).map_err(|error| error.to_string())?;
    let make = robot.spot("make images")?;
    robot.click(make);
    robot.wait(3);
    save(robot, "in-the-way")?;
    let replace = robot.spot("replace images")?;
    robot.click(replace);
    robot.wait(3);
    let place = robot.spot("place sprite")?;
    robot.click(place);
    robot.wait(3);
    save(robot, "placed")?;
    let animated = robot.spot("choice Animated")?;
    robot.click(animated);
    robot.finish_sprite()?;
    for (name, size) in [
        ("laptop", (1280, 720)),
        ("small", (800, 600)),
        ("tiny", (480, 640)),
        ("large", (2560, 1300)),
    ] {
        robot.size = size;
        robot.wait(3);
        save(robot, name)?;
    }
    robot.size = SIZE;
    // The model disappears.
    let model = robot.workspace().project.path("models/hero.glb");
    std::fs::remove_file(model).map_err(|error| error.to_string())?;
    robot.workspace().stamps.remove("models/hero.glb");
    robot.workspace().refresh();
    let left = robot.spot("quarter -90")?;
    robot.click(left);
    robot.wait(3);
    save(robot, "failed")?;
    robot.workspace().dialog = None;
    robot.workspace().close_sprite();
    let crates = robot.workspace().new_sprite("models/crate.glb", None)?;
    robot.wait(3);
    robot.show_folder(AssetKind::Sprite, folder)?;
    save(robot, "assets")?;
    let tile = robot.spot(&format!("asset {crates}"))?;
    robot.right_click(tile);
    robot.wait(20);
    save(robot, "menu")
}

/// The window for worlds without and with Via, and the starter world in the
/// scene view, from above and from a place in it.
fn worlds_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let project = folder.join(format!("project-{}-worlds", std::process::id()));
    robot
        .editor
        .create(&project, &Recipe::new("Worlds", Kind::ThreeD, Game::Empty));
    robot.wait(3);
    robot.workspace().dialog = Some(Dialog::Worlds);
    robot.workspace().worlds.pretend(false);
    robot.wait(3);
    robot.save_picture(&folder.join("1-offer.png"))?;
    robot.workspace().worlds.look_again();
    robot.workspace().write_world("meadow", None)?;
    robot.wait(3);
    robot.save_picture(&folder.join("2-list.png"))?;
    let build = robot.spot("build meadow")?;
    robot.click(build);
    robot
        .workspace()
        .wait_for_worlds(std::time::Duration::from_secs(60));
    robot.wait(3);
    robot.save_picture(&folder.join("3-built.png"))?;
    robot.workspace().dialog = None;
    // What the empty preset brings would stand in the middle of the world.
    for name in ["Ground", "Scenery", "Box", "Box", "Ball"] {
        if let Some(id) = find_by_name(&robot.workspace().document, name) {
            robot.workspace().select(id, false);
            robot.workspace().run(Action::Delete);
        }
    }
    robot.workspace().selection.clear();
    robot.workspace().grid = false;
    for (name, target, distance, yaw, pitch) in [
        ("4-above", Vec3::new(0.0, 0.0, 5.0), 95.0, 25.0, -38.0),
        ("5-lane", Vec3::new(-22.0, 1.0, 8.0), 26.0, -60.0, -14.0),
        ("6-stream", Vec3::new(12.0, -1.0, 6.0), 18.0, 30.0, -24.0),
    ] {
        let camera = &mut robot.workspace().camera;
        camera.turn_to(f32::to_radians(yaw), f32::to_radians(pitch));
        camera.look_at(target, distance / 3.0);
        robot.wait(30);
        robot.save_picture(&folder.join(format!("{name}.png")))?;
    }
    // The picture on the website, in the size of the others there.
    robot.size = (1440, 860);
    robot.scale = 1.5;
    let environment = &mut robot.workspace().document.environment;
    std::sync::Arc::make_mut(environment).fog_density = 0.0006;
    let camera = &mut robot.workspace().camera;
    camera.turn_to(f32::to_radians(-40.0), f32::to_radians(-24.0));
    camera.look_at(Vec3::new(-8.0, 0.0, 7.0), 15.0);
    robot.wait(120);
    robot.save_picture(&folder.join("worlds.png"))
}

/// Rock that melts and the weapons for it: in the menu, in the scene, in the
/// inspector, and in the hand while the game runs.
fn melting_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let project = folder.join(format!("project-{}-melting", std::process::id()));
    let recipe = Recipe::new("Melting", Kind::ThreeD, Game::Empty);
    robot.editor.create(&project, &recipe);
    robot.wait(3);
    robot.size = (1600, 1000);
    robot.workspace().run(Action::Create("Meltable rock", None));
    robot.wait(60);
    robot.save_picture(&folder.join("1-rock.png"))?;
    for (number, name) in [(2, "Heat beam"), (3, "Plasma cannon")] {
        robot.workspace().run(Action::Create(name, None));
        robot.wait(30);
        robot.save_picture(&folder.join(format!("{number}-weapon.png")))?;
        if number == 2 {
            robot.workspace().start();
            robot.wait(60);
            robot.save_picture(&folder.join("4-game.png"))?;
            robot.workspace().stop();
            robot.wait(2);
            robot.workspace().run(Action::Delete);
        }
    }
    let menu = robot.spot("menu Create")?;
    robot.click(menu);
    robot.wait(8);
    robot.save_picture(&folder.join("5-menu.png"))
}

/// Every plant of the menu, its settings, and the same place as a cartoon.
fn plants_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let project = folder.join(format!("project-{}-plants", std::process::id()));
    let recipe = Recipe::new("Plants", Kind::ThreeD, Game::Empty);
    robot.editor.create(&project, &recipe);
    robot.wait(3);
    robot.size = (1600, 1000);
    let mut x = -8.0;
    for kind in crate::objects::TEMPLATES {
        if kind.group == crate::objects::PLANTS {
            robot.workspace().run(Action::Create(kind.name, None));
            robot.wait(2);
            let id = robot.workspace().selection[0];
            let place = real_engine::prelude::Transform::from_xyz(x, 0.0, -4.0);
            robot
                .workspace()
                .document
                .edit(id, |node| node.set_transform(&place));
            x += 3.4;
        }
    }
    let camera = &mut robot.workspace().camera;
    camera.turn_to(0.35, -0.22);
    camera.look_at(Vec3::new(0.5, 1.2, -3.0), 4.6);
    robot.wait(30);
    robot.save_picture(&folder.join("1-plants.png"))?;
    let menu = robot.spot("menu Create")?;
    robot.click(menu);
    robot.wait(8);
    robot.save_picture(&folder.join("2-menu.png"))?;
    robot.click(menu);
    for (number, name) in [(3, "toon"), (4, "toon dots")] {
        let object = find_by_name(&robot.workspace().document, "Ball").ok_or("no ball")?;
        let material = robot.workspace().new_material(Some(name));
        let workspace = robot.workspace();
        workspace.drop_asset(AssetKind::Material, &material, Vec3::ZERO, Some(object));
        workspace.select(object, false);
        workspace.camera.look_at(Vec3::new(1.0, 0.6, 0.0), 2.4);
        workspace.material = Some(material);
        workspace.content.folder = Some(AssetKind::Material);
        robot.wait(60);
        robot.save_picture(&folder.join(format!("{number}-{name}.png")))?;
    }
    robot.workspace().start();
    robot.wait(30);
    robot.save_picture(&folder.join("5-playing.png"))?;
    robot.workspace().stop();
    Ok(())
}

/// Editing a prefab: from a copy in the scene, alone, one inside of another,
/// one with an interface, and what is asked when leaving.
fn prefab_tour(robot: &mut Robot, folder: &Path, sizes: &[(u32, u32)]) -> Result<(), String> {
    use serde_json::json;
    let project = folder.join(format!("project-{}-prefab", std::process::id()));
    copy_folder(Path::new("games/coin_rush"), &project).map_err(|error| error.to_string())?;
    robot.editor.open(&project);
    robot.wait(3);
    let call = |robot: &mut Robot, tool: &str, arguments: serde_json::Value| {
        let mut state = crate::assistant::State::default();
        crate::assistant::call(&mut robot.editor, &mut state, tool, &arguments).map(|_| ())
    };
    let long = "a wooden crate with a very long name";
    call(
        robot,
        "objects_create",
        json!({ "objects": [
            { "name": "Stall" },
            { "kind": "Cube", "name": "Table", "parent": "Stall", "position": [0, 0.5, 0], "scale": [2, 0.2, 1] },
            { "prefab": "models/rock.glb", "name": "Rock", "parent": "Stall", "position": [1.6, 0, 0] },
            { "name": long, "parent": "Stall", "position": [0, 1, 0] },
            { "kind": "Cube", "name": "Box", "parent": long },
            { "kind": "Panel", "name": "Badge" },
            { "kind": "Text", "name": "Words", "parent": "Badge" },
        ]}),
    )?;
    for object in [long, "Stall", "Badge"] {
        call(robot, "prefab_make", json!({ "object": object }))?;
    }
    let (stall, inner) = (
        "prefabs/Stall.prefab.ron",
        format!("prefabs/{long}.prefab.ron"),
    );
    call(
        robot,
        "objects_duplicate",
        json!({ "objects": ["Stall"], "offset": [4, 0, 0] }),
    )?;
    robot.workspace().save();
    for &(width, height) in sizes {
        robot.size = (width, height);
        robot.editor.open(&project);
        robot.wait(2);
        let name = |what: &str| folder.join(format!("{width}-{what}.png"));
        let copy = find_by_name(&robot.workspace().document, "Stall").ok_or("no stall")?;
        robot.workspace().select(copy, false);
        robot.workspace().run(Action::Focus);
        robot.show_folder(AssetKind::Prefab, folder)?;
        robot.save_picture(&name("1-copy"))?;
        let edit = robot.spot("edit prefab")?;
        robot.click(edit);
        robot.show_folder(AssetKind::Prefab, folder)?;
        robot.save_picture(&name("2-editing"))?;
        let row = robot.spot("row Table")?;
        robot.click(row);
        robot.workspace().run(Action::Duplicate);
        robot.wait(10);
        robot.save_picture(&name("3-changed"))?;
        robot.workspace().open_prefab(&inner)?;
        robot.workspace().selection.clear();
        robot.wait(10);
        robot.save_picture(&name("4-inner"))?;
        let back = robot.spot("leave prefab")?;
        robot.click(back);
        let back = robot.spot("leave prefab")?;
        robot.click(back);
        robot.wait(SETTLE);
        robot.save_picture(&name("5-leaving"))?;
        robot.workspace().dialog = None;
        robot
            .workspace()
            .go_without_saving(crate::workspace::Next::Back);
        robot.workspace().open_prefab("prefabs/Badge.prefab.ron")?;
        robot.wait(10);
        robot.save_picture(&name("6-interface"))?;
        robot.workspace().close_prefab();
        robot.workspace().open_prefab(stall)?;
        robot.workspace().show = Some(Tab::Game);
        robot.wait(10);
        robot.save_picture(&name("7-game"))?;
        robot.workspace().close_prefab();
        robot.wait(2);
        for spot in ["row Stall", "asset prefabs/Stall.prefab.ron"] {
            let at = robot.spot(spot)?;
            robot.right_click(at);
            robot.wait(8);
            let what = if spot.starts_with("row") {
                "8-row-menu"
            } else {
                "9-file-menu"
            };
            robot.save_picture(&name(what))?;
            robot.workspace().selection.clear();
            robot.click(Pos2::new(width as f32 * 0.5, 4.0));
            robot.wait(3);
        }
    }
    Ok(())
}

const PANEL_SIZES: [(u32, u32); 4] = [(900, 600), (1280, 720), (1920, 1080), (2560, 1440)];

/// Every panel, menu and dialog with a real game in them, in windows from small
/// to large.
fn panels_tour(robot: &mut Robot, folder: &Path, sizes: &[(u32, u32)]) -> Result<(), String> {
    let project = folder.join(format!("project-{}-panels", std::process::id()));
    copy_folder(Path::new("games/coin_rush"), &project).map_err(|error| error.to_string())?;
    robot.editor.open(&project);
    robot.wait(3);
    for &(width, height) in sizes {
        robot.size = (width, height);
        // As if the project had been opened in a window of this size.
        robot.editor.open(&project);
        robot.wait(2);
        let camera = &mut robot.workspace().camera;
        camera.turn_to(0.5, -0.5);
        camera.look_at(Vec3::new(1.0, 0.0, 1.5), 7.2);
        let player = find_by_name(&robot.workspace().document, "Player").ok_or("no player")?;
        let coin = find_by_name(&robot.workspace().document, "Coin").ok_or("no coin")?;
        let name = |what: &str| folder.join(format!("{width}-{what}.png"));
        robot.workspace().select(player, false);
        robot.workspace().content.folder = None;
        robot.workspace().show = Some(Tab::Scene);
        robot.wait(10);
        robot.save_picture(&name("1-folders"))?;
        for (number, kind) in [(2, AssetKind::Model), (3, AssetKind::Material)] {
            robot.workspace().select(coin, false);
            robot.show_folder(kind, folder)?;
            robot.save_picture(&name(&format!("{number}-{kind:?}")))?;
        }
        robot.workspace().material = Some("materials/grass.material.ron".into());
        robot.workspace().content.folder = Some(AssetKind::Script);
        robot.wait(5);
        robot.save_picture(&name("4-material-and-scripts"))?;
        robot.workspace().material = None;
        robot.workspace().selection.clear();
        robot.workspace().content.folder = Some(AssetKind::Image);
        robot.workspace().show = Some(Tab::Game);
        robot.wait(5);
        robot.save_picture(&name("5-scene-settings-and-game"))?;
        // The project's settings are at the end of the same panel.
        let inspector = Pos2::new(width as f32 - 150.0, height as f32 * 0.5);
        robot.scroll(inspector, 400.0);
        robot.wait(20);
        robot.save_picture(&name("5-project-settings"))?;
        robot.scroll(inspector, -400.0);
        robot.workspace().content.folder = Some(AssetKind::Sound);
        robot.workspace().start();
        robot.wait(60);
        robot.save_picture(&name("6-playing"))?;
        robot.workspace().stop();
        log::error!("scripts/player.lua:12: a made-up error, long enough to need more than one line in a small window: attempt to index a nil value (field 'velocity')");
        log::warn!("a made-up warning");
        log::info!("a made-up message");
        robot.workspace().show = Some(Tab::Console);
        robot.wait(5);
        robot.save_picture(&name("7-console"))?;
        robot.workspace().show = Some(Tab::Assets);
        for dialog in ["unsaved", "script", "script-csharp", "scene"] {
            robot.workspace().dialog = Some(match dialog {
                "unsaved" => Dialog::Unsaved(crate::workspace::Next::Quit),
                "script" => Dialog::NewScript("new script".into(), None, ScriptLanguage::Lua),
                "script-csharp" => {
                    Dialog::NewScript("new script".into(), None, ScriptLanguage::CSharp)
                }
                _ => Dialog::NewScene("scene".into()),
            });
            robot.wait(SETTLE);
            robot.save_picture(&name(&format!("8-dialog-{dialog}")))?;
        }
        robot.workspace().dialog = None;
        for menu in ["File", "Edit", "Create"] {
            let at = robot.spot(&format!("menu {menu}"))?;
            robot.click(at);
            robot.wait(8);
            robot.save_picture(&name(&format!("9-menu-{menu}")))?;
            robot.click(at);
            robot.wait(3);
        }
    }
    Ok(())
}

/// Everything about shader files: the material with one, without one and with a
/// broken one, values of a single object, the files, and the window for a new one.
fn shaders_tour(robot: &mut Robot, folder: &Path, sizes: &[(u32, u32)]) -> Result<(), String> {
    let project = folder.join(format!("project-{}-shaders", std::process::id()));
    copy_folder(Path::new("games/custom_shaders"), &project).map_err(|error| error.to_string())?;
    robot.editor.open(&project);
    robot.wait(3);
    let glass = "shaders/glass.wgsl";
    let good = std::fs::read_to_string(project.join(glass)).map_err(|error| error.to_string())?;
    for &(width, height) in sizes {
        robot.size = (width, height);
        robot.editor.open(&project);
        robot.wait(3);
        let name = |what: &str| folder.join(format!("{width}-{what}.png"));
        robot.workspace().show = Some(Tab::Scene);
        robot.workspace().camera.turn_to(0.0, -0.1);
        let middle = Vec3::new(0.2, 1.6, 0.0);
        robot.workspace().camera.look_at(middle, 2.6);
        robot.show_folder(AssetKind::Shader, folder)?;
        for (number, material) in [(1, "liquid"), (2, "rippled_glass"), (3, "wood")] {
            robot.workspace().material = Some(format!("materials/{material}.material.ron"));
            robot.wait(5);
            robot.save_picture(&name(&format!("{number}-{material}")))?;
        }
        robot.workspace().material = None;
        let liquid = find_by_name(&robot.workspace().document, "Liquid").ok_or("no liquid")?;
        robot.workspace().select(liquid, false);
        let values = r#"{"fill": 0.3, "liquid": (0.1, 0.3, 0.9, 1.0)}"#;
        let values = ron::value::RawValue::from_ron(values).map_err(|error| error.to_string())?;
        robot.workspace().document.edit(liquid, |node| {
            node.components
                .insert("ShaderValues".into(), values.to_owned());
        });
        robot.wait(5);
        robot.save_picture(&name("4-object"))?;
        // The mistake shows in the scene, the inspector, the files and the console.
        let broken = good.replace("out.alpha", "out.alhpa");
        robot.workspace().project.write(glass, broken)?;
        robot.workspace().refresh();
        robot.workspace().material = Some("materials/rippled_glass.material.ron".into());
        robot.show_folder(AssetKind::Shader, folder)?;
        robot.save_picture(&name("5-mistake"))?;
        robot.workspace().show = Some(Tab::Console);
        robot.wait(5);
        robot.save_picture(&name("6-console"))?;
        robot.workspace().show = Some(Tab::Assets);
        robot.workspace().project.write(glass, &good)?;
        robot.workspace().refresh();
        robot.workspace().dialog = Some(Dialog::NewShader("new shader".into(), None));
        robot.wait(SETTLE);
        robot.save_picture(&name("7-dialog"))?;
        robot.workspace().dialog = None;
        robot.show_folder(AssetKind::Material, folder)?;
        robot.save_picture(&name("8-materials"))?;
    }
    Ok(())
}

/// The File menu, and what the editor shows after an export: one that worked,
/// one with everything there is to say, and one that did not work.
fn export_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let project = folder.join(format!("project-{}-export", std::process::id()));
    robot
        .editor
        .create(&project, &Recipe::new("Boxes", Kind::ThreeD, Game::Empty));
    robot.wait(3);
    let menu = robot.spot("menu File")?;
    robot.click(menu);
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("export-1-menu.png"))?;
    robot.click(Pos2::new(900.0, 600.0));
    robot.wait(2);

    robot.workspace().dialog = Some(Dialog::Export);
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("export-1-choice.png"))?;

    let web = folder.join("exported page");
    let result = robot.workspace().export_to(Target::Web, &web);
    robot.workspace().dialog = Some(Dialog::Exported(Box::new(result)));
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("export-2-web.png"))?;

    let to = folder.join("exported game");
    let result = robot.workspace().export_to(Target::Windows, &to);
    robot.workspace().dialog = Some(Dialog::Exported(Box::new(result)));
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("export-2-done.png"))?;

    robot.workspace().run(Action::Create("Cube", None));
    robot
        .workspace()
        .new_script("spinner", None, ScriptLanguage::CSharp);
    robot.workspace().refresh();
    let result = robot.workspace().export_to(Target::Windows, &to);
    robot.workspace().dialog = Some(Dialog::Exported(Box::new(result)));
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("export-3-notes.png"))?;

    robot.workspace().project.settings.main_scene = "scenes/gone.scene.ron".into();
    let result = robot.workspace().export_to(Target::Windows, &to);
    robot.workspace().dialog = Some(Dialog::Exported(Box::new(result)));
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("export-4-failed.png"))
}

/// Exports a new project of every game type for browsers, for
/// `web/check_export.mjs` to play them.
fn web_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let made = folder.join(format!("projects-{}", std::process::id()));
    let mut done = Vec::new();
    for mut recipe in Recipe::all(Platform::Desktop) {
        if done.contains(&(recipe.kind, recipe.game)) {
            continue;
        }
        done.push((recipe.kind, recipe.game));
        recipe.platforms = vec![Platform::Web, Platform::Mobile];
        let name = recipe.slug();
        robot.editor.create(&made.join(&name), &recipe);
        robot.wait(3);
        let to = folder.join(&name);
        robot.workspace().export_to(Target::Web, &to)?;
    }
    std::fs::remove_dir_all(&made).map_err(|error| error.to_string())
}

/// A world made of letters, a figure in it, and the two kinds of new letters.
fn letters_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let project = folder.join(format!("letters-{}", std::process::id()));
    copy_folder(Path::new("games/glyph_mine"), &project).map_err(|error| error.to_string())?;
    robot.editor.open(&project);
    robot.wait(5);
    let hero = find_by_name(&robot.workspace().document, "Hero").ok_or("no hero")?;
    robot.workspace().select(hero, false);
    robot.workspace().run(Action::Focus);
    robot.wait(5);
    robot.save_picture(&folder.join("letters-game.png"))?;
    robot.editor.create(
        &folder.join(format!("letters-new-{}", std::process::id())),
        &Recipe::new("Letters", Kind::TwoD, Game::Empty),
    );
    robot.wait(3);
    for (kind, picture) in [
        ("Text (2D)", "letters-text.png"),
        ("Letter picture", "letters-picture.png"),
    ] {
        robot.workspace().run(Action::Create(kind, None));
        robot.workspace().run(Action::Focus);
        robot.wait(5);
        robot.save_picture(&folder.join(picture))?;
    }
    Ok(())
}

/// How large the pictures of the presets are that the hub shows.
const PREVIEW: (u32, u32) = (640, 360);

impl Robot {
    /// Saves what the running game shows, without the editor around it and
    /// without the game's interface.
    fn save_game(&mut self, path: &Path, size: (u32, u32), texts: bool) -> Result<(), String> {
        let (renderer, _) = self.screen.as_mut().ok_or("no graphics")?;
        let texture = renderer.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("preview"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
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
        let workspace = self.editor.workspace.as_mut().ok_or("no project is open")?;
        let world = &mut workspace.shown().app.world;
        if !texts {
            world
                .resource_mut::<real_engine::render::Overlay>()
                .0
                .clear();
        }
        workspace.render(1, renderer, &target, size);
        let picture = renderer.read(&texture)?;
        if path.extension().is_some_and(|kind| kind == "png") {
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
            }
            let (width, height) = size;
            let kind = image::ColorType::Rgba8;
            println!("saved {}", path.display());
            return image::save_buffer(path, &picture.rgba, width, height, kind)
                .map_err(|error| error.to_string());
        }
        let colors: Vec<u8> = picture
            .rgba
            .chunks_exact(4)
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
            .collect();
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        }
        let file = std::fs::File::create(path).map_err(|error| error.to_string())?;
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(file, 84);
        encoder
            .encode(&colors, size.0, size.1, image::ExtendedColorType::Rgb8)
            .map_err(|error| error.to_string())?;
        println!("saved {}", path.display());
        Ok(())
    }
}

/// A small picture of what every preset makes, for the hub's page for new
/// projects. They belong into `crates/real_editor/previews`, together with
/// the list that this writes:
/// `cargo run -p real_editor -- --shot crates/real_editor/previews previews`
fn previews_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let number = std::process::id();
    let made = std::env::temp_dir().join(format!("real_editor_previews_{number}"));
    let mut list = String::from(
        "// Written by `cargo run -p real_editor -- --shot crates/real_editor/previews previews`.\n\
         // One picture per preset, by the preset's short name.\n\
         pub const ALL: &[(&str, &[u8])] = &[\n",
    );
    for recipe in Recipe::all(Platform::Desktop) {
        let name = recipe.slug();
        robot.editor.create(&made.join(&name), &recipe);
        robot.wait(3);
        if robot.editor.workspace.is_none() {
            let problem = &robot.editor.hub.problem;
            return Err(format!("{name} was not made: {problem:?}"));
        }
        robot.workspace().start();
        robot.drive_off(&recipe);
        robot.wait(PLAY_FRAMES);
        if recipe.game == Game::Flying {
            // Close to the first ring.
            let steps = if recipe.kind == Kind::TwoD { 430 } else { 600 };
            flying::Pilot::default().fly_on(robot, steps);
        }
        robot.save_game(&folder.join(format!("{name}.jpg")), PREVIEW, false)?;
        robot.workspace().stop();
        robot.wait(1);
        list += &format!(
            "    ({name:?}, include_bytes!({:?})),\n",
            format!("{name}.jpg")
        );
    }
    list += "];\n";
    std::fs::write(folder.join("list.rs"), list).map_err(|error| error.to_string())?;
    std::fs::remove_dir_all(&made).ok();
    Ok(())
}

/// New projects as they look on a phone, held both ways, with the buttons for
/// fingers.
fn phones_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let made = folder.join(format!("projects-{}", std::process::id()));
    for mut recipe in Recipe::all(Platform::Desktop) {
        let name = recipe.slug();
        let first = recipe
            .camera
            .is_none_or(|camera| camera != Camera::FirstPerson);
        if recipe.game == Game::Empty || (recipe.kind == Kind::ThreeD && !first) {
            continue;
        }
        recipe.platforms = vec![Platform::Desktop, Platform::Mobile];
        robot.editor.create(&made.join(&name), &recipe);
        robot.wait(3);
        robot.workspace().start();
        for (way, size) in [("wide", (1688, 780)), ("high", (780, 1688))] {
            let world = &mut robot.workspace().shown().app.world;
            world.resource_mut::<Input>().touch_device = true;
            if way == "wide" {
                robot.drive_off(&recipe);
            }
            robot.wait(PLAY_FRAMES);
            // The interface is laid out for the size it had last.
            let world = &mut robot.workspace().shown().app.world;
            let mut window = world.resource_mut::<WindowState>();
            (window.width, window.height) = size;
            robot.workspace().shown().app.tick(1.0 / 60.0);
            robot.save_game(&folder.join(format!("{name}-{way}.png")), size, true)?;
        }
        robot.workspace().stop();
        robot.wait(1);
    }
    std::fs::remove_dir_all(&made).map_err(|error| error.to_string())
}

/// The pictures of the editor on the website, with Coin rush in it.
/// The page shows parts of them.
fn website_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    robot.size = (1440, 860);
    robot.scale = 1.5;
    let new = robot.hub_spot("new project")?;
    robot.click(new);
    let mut recipe = Recipe::new("Space shooter", Kind::ThreeD, Game::Shooter);
    recipe.platforms = vec![Platform::Desktop];
    robot.editor.hub.choose(recipe);
    // Not the folder of whoever takes the picture.
    robot.editor.hub.place = r"C:\Games".into();
    robot.point(Pos2::ZERO);
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("hub.png"))?;

    // A copy, so that nothing here can change the game.
    let project = folder.join(format!("project-{}", std::process::id()));
    copy_folder(Path::new("games/coin_rush"), &project).map_err(|error| error.to_string())?;
    robot.editor.open(&project);
    robot.wait(3);
    let workspace = robot.workspace();
    let camera = &mut workspace.camera;
    camera.turn_to(0.5, -0.5);
    camera.look_at(Vec3::new(1.0, 0.0, 1.5), 7.2);
    let player = find_by_name(&workspace.document, "Player").ok_or("no player")?;
    workspace.select(player, false);
    robot.show_models(folder)?;
    robot.wait(120);
    robot.save_picture(&folder.join("editor.png"))?;

    let pause = find_by_name(&robot.workspace().document, "Pause").ok_or("no pause")?;
    robot.workspace().select(pause, false);
    robot.workspace().show = Some(Tab::Game);
    robot.wait(5);
    robot.click_icon()?;
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("icon-picker.png"))?;

    // Made by hand in the editor: a bush, and grass with other flowers.
    robot.point(Pos2::ZERO);
    let flat = folder.join(format!("project-{}-meadow", std::process::id()));
    let recipe = Recipe::new("Meadow", Kind::ThreeD, Game::Empty);
    robot.editor.create(&flat, &recipe);
    robot.wait(3);
    for name in ["Box", "Box", "Ball"] {
        let found = find_by_name(&robot.workspace().document, name).ok_or("no box")?;
        robot.workspace().select(found, false);
        robot.workspace().run(Action::Delete);
    }
    robot.workspace().run(Action::Create("Bush", None));
    robot.wait(30);
    robot.save_picture(&folder.join("bush.png"))?;
    robot.workspace().run(Action::Create("Grass", None));
    let grass = robot.workspace().selection[0];
    let material = robot.workspace().new_material(Some("grass"));
    let workspace = robot.workspace();
    workspace.drop_asset(AssetKind::Material, &material, Vec3::ZERO, Some(grass));
    workspace.material = Some(material);
    robot.wait(5);
    let workspace = robot.workspace();
    if let Some(name) = &workspace.material {
        let mut file = (*workspace.document.materials[name]).clone();
        let names = real_runtime::MaterialFile::extra_names(file.surface);
        let flowers = names.iter().position(|(name, _)| *name == "Flowers");
        file.extra[flowers.ok_or("no flowers")?] = 3.0;
        let file = std::sync::Arc::new(file);
        workspace.document.materials.insert(name.clone(), file);
    }
    let camera = &mut robot.workspace().camera;
    camera.look_at(Vec3::new(0.0, 0.3, 0.0), 1.2);
    robot.wait(30);
    robot.save_picture(&folder.join("flowers.png"))?;

    // Every kind of path edge, with grass in tufts next to them.
    let workspace = robot.workspace();
    workspace.select(grass, false);
    workspace.run(Action::Delete);
    let bush = find_by_name(&workspace.document, "Bush").ok_or("no bush")?;
    workspace.select(bush, false);
    workspace.run(Action::Delete);
    let edges = crate::objects::TEMPLATES
        .iter()
        .filter(|template| template.group == crate::objects::PATH_EDGES);
    for (index, edge) in edges.enumerate() {
        workspace.run(Action::Create(edge.name, None));
        let id = workspace.selection[0];
        let (row, column) = ((index / 3) as f32, (index % 3) as f32);
        workspace.document.edit(id, |node| {
            let mut transform = node.transform().unwrap_or_default();
            transform.translation = Vec3::new(column * 4.0 - 4.0, 0.0, row * 2.2 - 1.1);
            // The path lies between the two rows.
            transform.rotation =
                real_engine::prelude::Quat::from_rotation_y(row * std::f32::consts::PI);
            node.set_transform(&transform);
        });
    }
    workspace.run(Action::Create("Grass tufts", None));
    let id = workspace.selection[0];
    workspace.document.edit(id, |node| {
        let mut transform = node.transform().unwrap_or_default();
        transform.translation.z = -4.4;
        node.set_transform(&transform);
    });
    workspace.camera.look_at(Vec3::new(0.0, 0.2, -0.4), 5.5);
    robot.wait(30);
    robot.save_picture(&folder.join("path-edges.png"))?;

    // A path from three pieces with a railway on it, and what its material
    // offers.
    let workspace = robot.workspace();
    workspace.run(Action::SelectAll);
    for id in workspace.selection.clone() {
        let keep = workspace.document.get(id).is_none_or(|node| {
            node.components.contains_key("Camera")
                || node.components.contains_key("DirectionalLight")
        });
        if !keep {
            workspace.select(id, false);
            workspace.run(Action::Delete);
        }
    }
    let mut tile = None;
    for (name, x, z) in [
        ("Straight path", -8.0, 0.0),
        ("Path crossing", 0.0, 0.0),
        ("Path bend", 8.0, 0.0),
        ("Railway track", -8.0, 0.0),
        ("Railway bend", 8.0, 0.0),
    ] {
        workspace.run(Action::Create(name, None));
        let id = workspace.selection[0];
        workspace.document.edit(id, |node| {
            let mut transform = node.transform().unwrap_or_default();
            transform.translation = Vec3::new(x, 0.0, z);
            node.set_transform(&transform);
        });
        if name == "Path crossing" {
            tile = Some(id);
        }
    }
    let material = robot.workspace().new_material(Some("path crossing"));
    let workspace = robot.workspace();
    workspace.drop_asset(AssetKind::Material, &material, Vec3::ZERO, tile);
    workspace.material = Some(material);
    workspace.camera.look_at(Vec3::new(0.0, 0.0, 0.5), 7.5);
    robot.wait(30);
    robot.save_picture(&folder.join("paths.png"))?;
    assistant_picture(robot, folder)
}

/// Where the assistant's campfire stands in Coin rush: on the free grass
/// near the jetty.
const CAMPFIRE: [f32; 3] = [5.6, 0.0, 5.4];
/// How far the stones around it lie from its middle, in meters.
const STONE_RING: f32 = 0.85;

/// Coin rush after an assistant was asked for a campfire by the jetty. The
/// objects come from the same tool an assistant calls, so the new objects
/// are selected and the bar at the top says what was done.
fn assistant_picture(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    use serde_json::json;
    robot.size = (1440, 860);
    robot.scale = 1.5;
    let project = folder.join(format!("project-{}-assistant", std::process::id()));
    copy_folder(Path::new("games/coin_rush"), &project).map_err(|error| error.to_string())?;
    robot.editor.open(&project);
    robot.wait(3);
    let [x, y, z] = CAMPFIRE;
    let stone = |angle: f32, size: f32| {
        let (sin, cos) = angle.to_radians().sin_cos();
        json!({
            "prefab": "models/rock.glb", "name": "Fire stone",
            "position": [x + cos * STONE_RING, y - 0.12, z + sin * STONE_RING],
            "rotation": [0.0, angle * 2.0, 0.0], "scale": size,
        })
    };
    let objects = json!([
        {"effect": "fire", "name": "Campfire", "position": [x, y + 0.15, z], "scale": 1.7},
        {"kind": "Point light", "name": "Firelight", "position": [x, y + 2.2, z]},
        stone(10.0, 0.42), stone(82.0, 0.36), stone(154.0, 0.44), stone(226.0, 0.38), stone(298.0, 0.41),
        {"kind": "Bush", "position": [x + 1.9, y, z - 1.1], "scale": 0.9},
        {"kind": "Bush", "position": [x + 0.9, y, z + 2.0], "scale": 0.65},
        // The last one carries the handles, so it stands away from the fire.
        {"kind": "Bush", "position": [x - 2.2, y, z - 1.0], "scale": 0.8},
    ]);
    let mut state = crate::assistant::State::default();
    let arguments = json!({ "objects": objects });
    let outcome =
        crate::assistant::call(&mut robot.editor, &mut state, "objects_create", &arguments)?;
    let crate::assistant::Outcome::Done(made) = outcome else {
        return Err("objects_create answered with something else than text".into());
    };
    let camera = &mut robot.workspace().camera;
    camera.turn_to(0.35, -0.5);
    camera.look_at(Vec3::new(x - 0.4, 0.5, z), 3.3);
    robot.show_models(folder)?;
    // Until the fire burns.
    robot.wait(120);
    // The bar shows a line for a few seconds only, and the frames above took longer.
    crate::assistant::note(&made);
    robot.wait(2);
    robot.save_picture(&folder.join("assistant.png"))
}

fn copy_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// A model with one part, as the text of a `.gltf` file: a flat square.
pub const SQUARE: &str = r#"{
    "asset": {"version": "2.0"}, "scenes": [{"nodes": [0]}],
    "nodes": [{"name": "Slab", "mesh": 0, "translation": [0, 1, 0]}],
    "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "mode": 5, "material": 0}]}],
    "materials": [{"name": "Stone"}],
    "accessors": [{"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3",
        "min": [-1, 0, -1], "max": [1, 0, 1]}],
    "bufferViews": [{"buffer": 0, "byteLength": 48}],
    "buffers": [{"byteLength": 48, "uri": "data:application/octet-stream;base64,AACAvwAAAAAAAIC/AACAvwAAAAAAAIA/AACAPwAAAAAAAIC/AACAPwAAAAAAAIA/"}]
}"#;

/// Pictures of the quality picker of the game view, and of the menu that
/// replaces objects with another prefab or model. The project is made inside
/// `place`, and the pictures go into `folder`.
fn replacer_tour(robot: &mut Robot, place: &Path, folder: &Path) -> Result<(), String> {
    let project = place.join(format!("project-{}-replace", std::process::id()));
    robot
        .editor
        .create(&project, &Recipe::new("Forest", Kind::ThreeD, Game::Empty));
    robot.wait(3);
    let models = [
        "tree",
        "tree_low",
        "rock",
        "rock_low",
        "barrel",
        "bench",
        "bush",
        "fence",
        "lamp post",
        "a market stall with a very long name that does not fit",
    ];
    for model in models {
        let name = format!("models/{model}.gltf");
        robot.workspace().project.write(&name, SQUARE)?;
    }
    robot.workspace().refresh();
    let model = real_runtime::AssetKind::Model;
    for x in [-3.0, 0.0, 3.0] {
        let at = real_engine::prelude::Vec3::new(x, 0.0, 2.0);
        robot
            .workspace()
            .drop_asset(model, "models/tree.gltf", at, None);
    }
    robot
        .workspace()
        .drop_asset(model, "models/rock_low.gltf", Default::default(), None);
    robot.wait(3);

    // The game view, as a weak computer shows it.
    robot.workspace().show = Some(Tab::Game);
    robot.wait(3);
    robot.save_picture(&folder.join("1-quality-high.png"))?;
    let low = robot.spot("quality Low")?;
    robot.click(low);
    let auto = robot.spot("quality Auto")?;
    robot.click(auto);
    // Long enough for the hover text.
    robot.wait(60);
    robot.save_picture(&folder.join("2-quality-low-auto.png"))?;
    let details = robot.spot("quality details")?;
    robot.click(details);
    robot.wait(3);
    let shadows = robot.spot("shadows High")?;
    robot.click(shadows);
    robot.wait(60);
    robot.save_picture(&folder.join("2b-quality-details.png"))?;
    let mut smaller = robot.workspace().quality_shown();
    smaller.auto_resolution = 0.8;
    robot.workspace().set_quality(smaller);
    let now = robot.spot("models Low")?;
    robot.point(now);
    robot.wait(20);
    robot.save_picture(&folder.join("2c-quality-smaller.png"))?;
    robot.click(details);
    robot.wait(3);
    let medium = robot.spot("quality Medium")?;
    robot.point(medium);
    robot.wait(60);
    robot.save_picture(&folder.join("3-quality-hover.png"))?;
    robot.workspace().start();
    robot.wait(30);
    robot.save_picture(&folder.join("4-quality-playing.png"))?;
    robot.workspace().stop();
    robot.wait(2);

    // The menu of an object made from a model.
    let row = robot.spot("row tree")?;
    robot.right_click(row);
    robot.save_picture(&folder.join("5-object-menu.png"))?;
    let with = robot.spot("Replace with")?;
    robot.point(with);
    robot.wait(20);
    robot.save_picture(&folder.join("6-replace-with.png"))?;
    robot.workspace().replace_search.1 = "ro".into();
    robot.wait(3);
    robot.save_picture(&folder.join("7-replace-search.png"))?;
    robot.workspace().replace_search.1 = "zebra".into();
    robot.wait(3);
    robot.save_picture(&folder.join("8-replace-search-finds-nothing.png"))?;
    robot.workspace().replace_search.1.clear();
    let all = robot.spot("Replace all like this")?;
    robot.point(all);
    robot.wait(20);
    robot.save_picture(&folder.join("9-replace-all.png"))?;
    // The low-poly version, at the top of the open list.
    let first = all + vec2(200.0, 22.0);
    robot.point(first);
    robot.wait(5);
    robot.save_picture(&folder.join("10-replace-all-hover.png"))?;
    robot.click(first);
    robot.wait(5);
    robot.save_picture(&folder.join("11-replaced-all.png"))?;

    // The other way round, and a project with nothing else to choose.
    let row = robot.spot("row rock_low")?;
    robot.right_click(row);
    let with = robot.spot("Replace with")?;
    robot.point(with);
    robot.wait(20);
    robot.save_picture(&folder.join("12-low-poly-object-menu.png"))?;
    robot.point(Pos2::ZERO);
    robot.click(Pos2::new(800.0, 20.0));
    Ok(())
}

/// Frames until what moves smoothly in the hub has arrived.
const SETTLE: u32 = 20;
/// Window sizes to look at the hub in, from a small window to a large monitor.
const HUB_SIZES: [(u32, u32); 5] = [
    (640, 480),
    (900, 600),
    (1280, 720),
    (1920, 1080),
    (2560, 1440),
];

impl Robot {
    fn hub_picture(&mut self, folder: &Path, name: &str) -> Result<(), String> {
        self.wait(SETTLE);
        self.save_picture(&folder.join("hub").join(format!("{name}.png")))
    }

    /// The middle of something the hub drew in the last frame.
    fn hub_spot(&mut self, name: &str) -> Result<Pos2, String> {
        self.wait(2);
        let spot = self.editor.hub.spot(name);
        spot.map(|rect| rect.center())
            .ok_or_else(|| format!("the hub shows no `{name}`"))
    }
}

/// The menu behind the logo, in the hub and in an open project.
fn logo_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let folder = folder.join("logo");
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    let place = folder.join(format!("project-{}", std::process::id()));
    for part in ["hub", "project"] {
        if part == "project" {
            let recipe = Recipe::new("Gem", Kind::ThreeD, Game::Empty);
            robot.editor.create(&place, &recipe);
            robot.wait(SETTLE);
        }
        let picture = |robot: &mut Robot, name: &str| {
            robot.wait(SETTLE);
            robot.save_picture(&folder.join(format!("{part}-{name}.png")))
        };
        let spot = |robot: &mut Robot, name: &str| match part {
            "hub" => robot.hub_spot(name),
            _ => robot.spot(name),
        };
        let logo = spot(robot, "logo")?;
        robot.click(logo);
        picture(robot, "1-open")?;
        for (name, click) in [("2-letters", "logo ASCII"), ("3-blue", "logo Blue")] {
            let at = spot(robot, click)?;
            robot.click(at);
            picture(robot, name)?;
        }
        let hue = spot(robot, "logo hue")?;
        robot.click(hue);
        if robot.editor.hub.look_of_logo.hue.abs_diff(180) > 2 {
            return Err("a click in the middle of all colors did not choose that one".into());
        }
        robot.click(Pos2::new(700.0, 600.0));
        picture(robot, "4-closed")?;
        robot.click(logo);
        for click in ["logo Image", "logo Gold"] {
            let at = spot(robot, click)?;
            robot.click(at);
        }
        robot.click(Pos2::new(700.0, 600.0));
    }
    Ok(())
}

/// Pictures of every page and state of the hub.
fn hub_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    // High enough to click everything on the page without scrolling.
    robot.size.1 = 1200;
    // A new folder every time, because a project is never made over another.
    let place = folder.join(format!("projects-{}", std::process::id()));
    robot.wait(3);
    robot.hub_picture(folder, "01-no-projects")?;

    let new = robot.hub_spot("new project")?;
    robot.click(new);
    if robot.editor.hub.page != Page::NewProject {
        return Err("the button did not lead to the new project".into());
    }
    robot.point(Pos2::ZERO);
    robot.hub_picture(folder, "02-new-needs-a-folder")?;
    robot.editor.hub.place = place.display().to_string();
    robot.hub_picture(folder, "03-new-3d-jump-and-run")?;

    // Every game type, in the camera it starts with.
    for kind in Kind::ALL {
        for game in Game::ALL {
            let mut recipe = Recipe::new(game.label(), kind, game);
            recipe.platforms = robot.editor.hub.recipe.platforms.clone();
            let name = format!("04-new-{}", recipe.slug());
            robot.editor.hub.choose(recipe);
            robot.hub_picture(folder, &name)?;
        }
    }

    // What does not fit says why, when the mouse is on it and after a click.
    let mut kart = Recipe::new("Speedy", Kind::ThreeD, Game::Kart);
    kart.platforms = vec![Platform::Desktop, Platform::Web, Platform::Mobile];
    robot.editor.hub.choose(kart);
    let sidescroller = robot.hub_spot("angle Sidescroller")?;
    robot.point(sidescroller);
    robot.hub_picture(folder, "05-angle-does-not-fit-hover")?;
    robot.click(sidescroller);
    robot.point(Pos2::ZERO);
    robot.hub_picture(folder, "06-angle-does-not-fit-clicked")?;
    let both = robot.hub_spot("camera Both")?;
    robot.click(both);
    robot.point(both);
    robot.hub_picture(folder, "07-camera-both-hover")?;
    let first = robot.hub_spot("camera First person")?;
    robot.click(first);
    robot.point(Pos2::ZERO);
    robot.hub_picture(folder, "08-first-person-has-no-angle")?;

    // Scripts made of nodes, where they fit and where they do not.
    robot
        .editor
        .hub
        .choose(Recipe::new("Hills", Kind::ThreeD, Game::Platformer));
    let nodes = robot.hub_spot("scripts Nodes")?;
    robot.click(nodes);
    robot.point(Pos2::ZERO);
    robot.hub_picture(folder, "08-scripts-of-nodes")?;
    robot
        .editor
        .hub
        .choose(Recipe::new("Speedy", Kind::ThreeD, Game::Kart));
    let nodes = robot.hub_spot("scripts Nodes")?;
    robot.point(nodes);
    robot.hub_picture(folder, "08-nodes-do-not-fit-hover")?;

    // The last platform cannot be taken away.
    robot
        .editor
        .hub
        .choose(Recipe::new("My game", Kind::TwoD, Game::Shooter));
    let desktop = robot.hub_spot("platform Desktop")?;
    robot.click(desktop);
    robot.point(Pos2::ZERO);
    robot.hub_picture(folder, "09-needs-a-platform")?;

    for (name, picture) in [("", "10-no-name"), ("What?", "11-bad-name")] {
        robot.editor.hub.recipe.name = name.into();
        robot.hub_picture(folder, picture)?;
    }
    let long = "A very long name for a game that somebody could not stop typing at all";
    robot.editor.hub.recipe.name = long.into();
    robot.hub_picture(folder, "12-long-name")?;

    // Makes three projects through the page itself.
    let made = [
        (
            "Coin hunt",
            Kind::TwoD,
            Game::Platformer,
            vec![Platform::Desktop],
        ),
        (
            "Speedy",
            Kind::ThreeD,
            Game::Kart,
            vec![Platform::Desktop, Platform::Web],
        ),
        (long, Kind::ThreeD, Game::Puzzle, PLATFORMS_ALL.to_vec()),
    ];
    for (name, kind, game, platforms) in made {
        robot.editor.hub.page = Page::NewProject;
        let mut recipe = Recipe::new(name, kind, game);
        recipe.platforms = platforms;
        robot.editor.hub.choose(recipe);
        let create = robot.hub_spot("create")?;
        robot.click(create);
        robot.wait(3);
        if robot.editor.workspace.is_none() {
            return Err(format!(
                "{name} was not made: {:?}",
                robot.editor.hub.problem
            ));
        }
        robot.workspace().go(crate::workspace::Next::CloseProject);
        robot.wait(3);
    }
    robot
        .editor
        .hub
        .choose(Recipe::new("Speedy", Kind::ThreeD, Game::Kart));
    robot.editor.hub.page = Page::NewProject;
    robot.hub_picture(folder, "13-folder-is-taken")?;

    robot.editor.hub.page = Page::Projects;
    robot.editor.hub.recent.add(&place.join("Gone away"));
    robot.hub_picture(folder, "14-projects")?;
    let first = robot.hub_spot("open Coin hunt")?;
    robot.point(first);
    robot.hub_picture(folder, "15-projects-hover")?;
    robot.point(Pos2::ZERO);
    robot.editor.open(&place.join("Nothing here"));
    robot.hub_picture(folder, "16-could-not-open")?;
    robot.editor.hub.problem = None;

    // A long list gets a search field and scrolls.
    for number in 1..=9 {
        robot
            .editor
            .hub
            .recent
            .add(&place.join(format!("Old game {number}")));
    }
    robot.editor.hub.recent.add(&place.join("Speedy"));
    robot.hub_picture(folder, "17-many-projects")?;
    robot.editor.hub.search = "spee".into();
    robot.hub_picture(folder, "18-search")?;
    robot.editor.hub.search = "zebra".into();
    robot.hub_picture(folder, "19-search-finds-nothing")?;
    robot.editor.hub.search.clear();

    // The same pages in small and large windows.
    let mut kart = Recipe::new("Speedy 2", Kind::ThreeD, Game::Kart);
    kart.camera = Some(Camera::Both);
    kart.angle = Some(Angle::Isometric);
    kart.platforms = PLATFORMS_ALL.to_vec();
    robot.editor.hub.choose(kart);
    for size in HUB_SIZES {
        robot.size = size;
        for (page, name) in [(Page::Projects, "projects"), (Page::NewProject, "new")] {
            robot.editor.hub.page = page;
            robot.hub_picture(folder, &format!("20-{}x{}-{name}", size.0, size.1))?;
        }
        // What the wheel brings up from below.
        let middle = Pos2::new(size.0 as f32 * 0.5, size.1 as f32 * 0.6);
        robot.scroll(middle, 200.0);
        robot.point(Pos2::ZERO);
        robot.hub_picture(folder, &format!("20-{}x{}-new-scrolled", size.0, size.1))?;
        robot.scroll(middle, -200.0);
    }
    robot.size = SIZE;
    for number in 1..=9 {
        robot
            .editor
            .hub
            .recent
            .remove(&place.join(format!("Old game {number}")));
    }
    robot.editor.hub.page = Page::Projects;
    Ok(())
}

const PLATFORMS_ALL: [Platform; 3] = [Platform::Desktop, Platform::Web, Platform::Mobile];
/// Frames a new game runs before its picture is taken.
const PLAY_FRAMES: u32 = 75;

/// A picture of every project the hub can make, while it is played.
fn presets_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let number = std::process::id();
    let mut recipes = Recipe::all(Platform::Desktop);
    // And what phones add to some of them.
    let phones = recipes.iter().filter(|recipe| {
        let usual = recipe.game.usual(recipe.kind);
        (recipe.camera, recipe.angle) == usual && recipe.game != Game::Empty
    });
    let phones: Vec<Recipe> = phones.cloned().collect();
    recipes.extend(phones.into_iter().map(|mut recipe| {
        recipe.platforms = vec![Platform::Mobile];
        recipe
    }));
    for recipe in recipes {
        let phone = if recipe.has(Platform::Mobile) {
            "-phone"
        } else {
            ""
        };
        let name = format!("{}{phone}", recipe.slug());
        let project = folder.join(format!("presets-{number}")).join(&name);
        robot.editor.create(&project, &recipe);
        robot.wait(3);
        if robot.editor.workspace.is_none() {
            return Err(format!(
                "{name} was not made: {:?}",
                robot.editor.hub.problem
            ));
        }
        robot.save_picture(&folder.join("presets").join(format!("{name}-edit.png")))?;
        robot.workspace().start();
        robot.wait(PLAY_FRAMES);
        robot.save_picture(&folder.join("presets").join(format!("{name}-play.png")))?;
        robot.workspace().stop();
        robot.wait(1);
    }
    Ok(())
}

/// The tab with ready-made parts of an interface, its themes and a part that
/// was placed, at several sizes of the window.
fn parts_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let made = folder.join(format!("projects-{}", std::process::id()));
    let recipe = Recipe::new("Parts", Kind::ThreeD, Game::Empty);
    robot.editor.create(&made.join("Parts"), &recipe);
    robot.wait(3);
    let unused = folder.join("unused.png");
    for size in [(1600, 900), (1280, 720)] {
        robot.size = size;
        let name = |what: &str| folder.join(format!("{what}-{}.png", size.0));
        robot.workspace().show = Some(Tab::Interface);
        for (what, shown) in [
            ("all", Shown::All),
            ("group", Shown::Group("Settings")),
            ("theme", Shown::Theme),
        ] {
            robot.workspace().parts.shown = shown;
            // Pictures of parts are made one after the other.
            for _ in 0..45 {
                robot.save_picture(&unused)?;
            }
            robot.save_picture(&name(what))?;
        }
        robot.scroll(Pos2::new(size.0 as f32 * 0.45, size.1 as f32 - 90.0), 30.0);
        robot.save_picture(&name("theme-end"))?;
        robot.workspace().parts.shown = Shown::All;
        robot.workspace().parts.search = "zebra".into();
        robot.wait(SETTLE);
        robot.save_picture(&name("nothing-found"))?;
        robot.workspace().parts.search.clear();
        let menu = robot.spot("menu Create")?;
        robot.click(menu);
        robot.wait(8);
        robot.point(Pos2::new(220.0, 345.0));
        robot.wait(SETTLE);
        robot.save_picture(&name("create"))?;
        robot.click(menu);
        robot.wait(3);
    }
    robot.size = SIZE;
    for part in ["Settings window", "Main button"] {
        robot.workspace().place_part(part, None, None);
        robot.wait(SETTLE);
        robot.save_picture(&folder.join(format!("placed-{part}.png")))?;
    }
    robot.click(Pos2::new(SIZE.0 as f32 - 46.0, 53.0));
    robot.wait(SETTLE);
    robot.scroll(Pos2::new(SIZE.0 as f32 - 180.0, 600.0), 100.0);
    robot.save_picture(&folder.join("settings.png"))?;
    std::fs::remove_file(unused).map_err(|error| error.to_string())?;
    std::fs::remove_dir_all(&made).map_err(|error| error.to_string())
}
