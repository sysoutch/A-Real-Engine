//! A new project in every language: chosen with the mouse, made through the
//! page of the hub, and played in the editor.

use std::path::Path;

use egui::Pos2;
use real_engine::prelude::KeyCode;

use super::Robot;
use crate::hub::Page;
use crate::templates::{Camera, Game, Kind, Language, Platform, Recipe};
use crate::workspace::Next;

/// What is made in each language, so that different scripts are seen running.
const MADE: [(Language, Kind, Game); 5] = [
    (Language::Lua, Kind::TwoD, Game::Adventure),
    (Language::JavaScript, Kind::ThreeD, Game::Kart),
    (Language::TypeScript, Kind::ThreeD, Game::Flying),
    (Language::CSharp, Kind::ThreeD, Game::Kart),
    (Language::Nodes, Kind::TwoD, Game::Platformer),
];
const END_OF_PAGE: f32 = 3000.0;
const SUMMARY_BELOW: f32 = 17.0;
const SMALL_WINDOW: (u32, u32) = (900, 640);

/// The scripts are at the end of the page, so the wheel brings them up.
fn to_scripts(robot: &mut Robot) {
    robot.wait(3);
    let (width, height) = robot.size;
    let middle = Pos2::new(width as f32 * 0.4, height as f32 * 0.6);
    robot.scroll(middle, END_OF_PAGE);
    robot.wait(20);
}

pub(super) fn tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let place = folder.join(format!("projects-{}", std::process::id()));
    let usual = robot.size;
    for (number, (language, kind, game)) in MADE.into_iter().enumerate() {
        let label = language.label();
        let name = |what: &str| folder.join(format!("{}-{what}.png", number + 1));
        robot.editor.hub.page = Page::NewProject;
        robot.editor.hub.place = place.display().to_string();
        let title = format!("Made with {}", label.replace('#', " Sharp"));
        let mut recipe = Recipe::new(&title, kind, game);
        if kind == Kind::ThreeD {
            recipe.camera = Some(Camera::Both);
        }
        robot.editor.hub.choose(recipe);
        robot.wait(3);
        to_scripts(robot);
        let chip = robot.hub_spot(&format!("scripts {label}"))?;
        robot.click(chip);
        robot.point(Pos2::ZERO);
        if robot.editor.hub.recipe.language != language {
            return Err(format!("{label} was not chosen"));
        }
        robot.wait(20);
        robot.save_picture(&name("chosen"))?;
        robot.size = SMALL_WINDOW;
        to_scripts(robot);
        // The summary is below them here.
        robot.scroll(Pos2::new(400.0, 400.0), -SUMMARY_BELOW);
        robot.wait(20);
        robot.save_picture(&name("chosen-small"))?;
        robot.size = usual;
        robot.wait(3);

        let create = robot.hub_spot("create")?;
        robot.click(create);
        robot.wait(3);
        if robot.editor.workspace.is_none() {
            let problem = &robot.editor.hub.problem;
            return Err(format!("{label}: not made, {problem:?}"));
        }
        crate::console::clear();
        robot.workspace().start();
        robot.wait(30);
        if game == Game::Kart {
            robot.save_picture(&name("choosing"))?;
            robot.hold_in_game(KeyCode::Enter, true);
            robot.wait(2);
            robot.hold_in_game(KeyCode::Enter, false);
        }
        robot.hold_in_game(KeyCode::KeyW, true);
        robot.wait(70);
        robot.save_picture(&name("playing"))?;
        robot.hold_in_game(KeyCode::KeyW, false);
        robot.workspace().stop();
        robot.workspace().go(Next::CloseProject);
        robot.wait(3);
    }

    // C# fits browsers and phones too.
    robot.editor.hub.page = Page::NewProject;
    let mut recipe = Recipe::new("For browsers", Kind::ThreeD, Game::Shooter);
    recipe.platforms = vec![Platform::Desktop, Platform::Web, Platform::Mobile];
    robot.editor.hub.choose(recipe);
    to_scripts(robot);
    let chip = robot.hub_spot("scripts C#")?;
    robot.click(chip);
    robot.wait(3);
    robot.save_picture(&folder.join("6-c-sharp-everywhere.png"))
}
