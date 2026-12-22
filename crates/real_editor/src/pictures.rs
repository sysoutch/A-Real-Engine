//! Runs the editor without a window, driven by made-up input. Used to look at
//! it and to test it.

use std::path::Path;

use egui::{vec2, Event, Pos2, RawInput, Rect};
use real_engine::app::App;
use real_engine::render::Renderer;

use crate::editor::{style, Editor};
use crate::gizmo::Tool;
use crate::hub::Page;
use crate::panels::find_by_name;
use crate::screen::Screen;
use crate::templates::{Angle, Camera, Game, Kind, Platform, Recipe};
use crate::workspace::{Action, Workspace};

const SIZE: (u32, u32) = (1600, 900);
const STEP: f32 = 1.0 / 60.0;

pub struct Robot {
    pub editor: Editor,
    context: egui::Context,
    screen: Option<(Renderer, Screen)>,
    time: f64,
    pointer: Pos2,
    /// Of the made-up window, in pixels.
    pub size: (u32, u32),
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
        }
    }

    pub fn workspace(&mut self) -> &mut Workspace {
        self.editor.workspace.as_mut().expect("a project is open")
    }

    /// Runs one frame. Returns the picture if `target` is given.
    fn frame(&mut self, events: Vec<Event>, target: Option<&wgpu::TextureView>) {
        self.time += STEP as f64;
        let input = RawInput {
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
        let editor = &mut self.editor;
        let mut output = self.context.run_ui(input, |ui| editor.ui(ui, STEP));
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
                self.size,
            );
        }
        screen.free(output.textures_delta);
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

    #[cfg(test)]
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
    fn save_picture(&mut self, path: &Path) -> Result<(), String> {
        let (renderer, _) = self.screen.as_ref().ok_or("no graphics")?;
        let texture = renderer.device().create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: wgpu::Extent3d {
                width: self.size.0,
                height: self.size.1,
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

    let ground = find_by_name(&robot.workspace().document, "Ground").ok_or("no ground")?;
    robot.workspace().select(ground, false);
    robot.workspace().tool = Tool::Scale;
    robot.workspace().new_material(Some("snow and ice"));
    robot.wait(2);
    robot.save_picture(&folder.join("4-material.png"))?;

    let script = robot.workspace().new_script("jumper", Some(ball), false);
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
    // Where the inspector shows the icon's name.
    robot.click(Pos2::new(1400.0, 387.0));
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
    presets_tour(&mut robot, folder)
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

/// Pictures of every page and state of the hub.
fn hub_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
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
