//! Pictures of the hub, the logo, and of presets for new projects.

use super::{flying, Robot, SIZE};
use crate::hub::Page;
use crate::templates::{Angle, Camera, Finished, Game, Kind, Platform, Recipe};
use egui::Pos2;
use real_engine::prelude::{Input, WindowState};
use std::path::Path;

/// How large the pictures of the presets are that the hub shows.
const PREVIEW: (u32, u32) = (640, 360);

impl Robot {
    /// What the running game shows, without the editor around it. Without `texts`, also without
    /// the game's interface.
    pub(super) fn game_picture(
        &mut self,
        size: (u32, u32),
        texts: bool,
    ) -> Result<real_engine::render::Image, String> {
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
        renderer.read(&texture)
    }

    /// Saves [`Self::game_picture`].
    pub(super) fn save_game(
        &mut self,
        path: &Path,
        size: (u32, u32),
        texts: bool,
    ) -> Result<(), String> {
        let picture = self.game_picture(size, texts)?;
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
            .as_chunks::<4>()
            .0
            .iter()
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
pub(super) fn previews_tour(robot: &mut Robot, folder: &Path, only: &str) -> Result<(), String> {
    let number = std::process::id();
    let made = std::env::temp_dir().join(format!("real_editor_previews_{number}"));
    let mut list = String::from(
        "// Written by `cargo run -p real_editor -- --shot crates/real_editor/previews previews`.\n\
         // One picture per preset, by the preset's short name.\n\
         pub const ALL: &[(&str, &[u8])] = &[\n",
    );
    let finished = Finished::ALL.map(|game| Recipe::of_finished(game.label(), game));
    let recipes = Recipe::all(Platform::Desktop).into_iter().chain(finished);
    for recipe in recipes {
        let name = recipe.slug();
        // Those with both cameras look like one that has only the first of them.
        if !name.starts_with(only)
            || (recipe.camera == Some(Camera::Both) && recipe.game != Game::Hybrid)
        {
            continue;
        }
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
        // Without its interface, there is not much to see of these.
        let texts = matches!(
            recipe.finished,
            Some(Finished::InterfaceParts | Finished::GlyphMine)
        );
        if texts {
            let world = &mut robot.workspace().shown().app.world;
            let mut window = world.resource_mut::<WindowState>();
            (window.width, window.height) = PREVIEW;
            robot.workspace().shown().app.tick(1.0 / 60.0);
        }
        robot.save_game(&folder.join(format!("{name}.jpg")), PREVIEW, texts)?;
        robot.workspace().stop();
        robot.wait(1);
        list += &format!(
            "    ({name:?}, include_bytes!({:?})),\n",
            format!("{name}.jpg")
        );
    }
    list += "];\n";
    if only.is_empty() {
        std::fs::write(folder.join("list.rs"), list).map_err(|error| error.to_string())?;
    }
    std::fs::remove_dir_all(&made).ok();
    Ok(())
}

/// New projects as they look on a phone, held both ways, with the buttons for
/// fingers. `only` is the start of their names.
pub(super) fn phones_tour(robot: &mut Robot, folder: &Path, only: &str) -> Result<(), String> {
    let made = folder.join(format!("projects-{}", std::process::id()));
    for mut recipe in Recipe::all(Platform::Desktop) {
        let name = recipe.slug();
        // First person looks alike where there is also another camera.
        let again = recipe.camera == Some(Camera::FirstPerson) && recipe.cameras().len() > 1;
        if recipe.game == Game::Empty || again || !name.starts_with(only) {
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

/// Frames until what moves smoothly in the hub has arrived.
pub(super) const SETTLE: u32 = 20;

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
    pub(super) fn hub_spot(&mut self, name: &str) -> Result<Pos2, String> {
        self.wait(2);
        let spot = self.editor.hub.spot(name);
        spot.map(|rect| rect.center())
            .ok_or_else(|| format!("the hub shows no `{name}`"))
    }
}

/// The menu behind the logo, in the hub and in an open project.
pub(super) fn logo_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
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
pub(super) fn hub_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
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
            if game.problem(kind).is_some() {
                // Clicked anyway, it says why.
                let card = robot.hub_spot(&format!("game {}", game.label()))?;
                robot.click(card);
                robot.hub_picture(folder, "04-new-2d-needs-depth")?;
                continue;
            }
            let mut recipe = Recipe::new(game.label(), kind, game);
            recipe.platforms = robot.editor.hub.recipe.platforms.clone();
            let name = format!("04-new-{}", recipe.slug());
            robot.editor.hub.choose(recipe);
            robot.hub_picture(folder, &name)?;
        }
    }

    // Finished games, each with what one gets.
    robot.point(Pos2::ZERO);
    let start = robot.hub_spot("start Finished game")?;
    robot.click(start);
    for finished in Finished::ALL {
        let card = robot.hub_spot(&format!("finished {}", finished.label()))?;
        robot.click(card);
        if robot.editor.hub.recipe.finished != Some(finished) {
            return Err(format!("{} was not chosen", finished.label()));
        }
        robot.point(Pos2::ZERO);
        let name = format!("04-new-{}", robot.editor.hub.recipe.slug());
        robot.hub_picture(folder, &name)?;
    }
    let start = robot.hub_spot("start Preset")?;
    robot.click(start);
    if robot.editor.hub.recipe.finished.is_some() {
        return Err("there is no way back to the presets".into());
    }

    // What does not fit says why, when the mouse is on it and after a click.
    let mut kart = Recipe::new("Speedy", Kind::ThreeD, Game::Kart);
    kart.platforms = vec![Platform::Desktop, Platform::Web, Platform::Mobile];
    robot.editor.hub.choose(kart);
    let sidescroller = robot.hub_spot("angle Sidescroller")?;
    let platform = robot.hub_spot("platform Desktop")?;
    if sidescroller.x < platform.x + 500.0 {
        return Err("the angle is not in the sidebar".into());
    }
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
        // The finished games, and what is below them.
        let preset = robot.editor.hub.recipe.clone();
        let finished = Recipe::of_finished(&preset.name, Finished::SkyGarden);
        robot.editor.hub.choose(finished);
        let name = format!("20-{}x{}-finished", size.0, size.1);
        robot.hub_picture(folder, &name)?;
        let below = Pos2::new(size.0 as f32 * 0.4, size.1 as f32 * 0.6);
        robot.scroll(below, 2000.0);
        robot.hub_picture(folder, &format!("{name}-scrolled"))?;
        robot.scroll(below, -2000.0);
        robot.editor.hub.choose(preset);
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
pub(super) const PLAY_FRAMES: u32 = 75;

/// A picture of every project the hub can make whose name starts with `only`, in the
/// editor and while it is played.
pub(super) fn presets_tour(robot: &mut Robot, folder: &Path, only: &str) -> Result<(), String> {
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
    recipes.extend(Finished::ALL.map(|game| Recipe::of_finished(game.label(), game)));
    recipes.retain(|recipe| recipe.slug().starts_with(only));
    for recipe in recipes {
        let phone = if recipe.platforms == [Platform::Mobile] {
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
