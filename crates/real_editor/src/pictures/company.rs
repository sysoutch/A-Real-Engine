//! Several players on one computer: the menu for it, and a game over the network
//! with the windows that it opens.

use std::path::Path;
use std::time::{Duration, Instant};

use real_engine::prelude::*;
use real_ui::UiState;

use super::nodes::Done;
use super::{copy_folder, Robot, PANEL_SIZES};
use crate::workspace::Tab;

const GAME: &str = "games/coin_party";
/// Long enough for a second program to start and to find this one.
const PATIENCE: Duration = Duration::from_secs(40);
const MOST_SCROLLS: u32 = 60;
const FRAME: Duration = Duration::from_millis(16);
/// The other windows cannot be clicked from here, so they join by themselves.
const JOINS: &str = r#"
local usual = Menu.update
function Menu:update()
	usual(self)
	if save.read("joins") and net.state() == "off" then
		net.join("", { name = save.read("name") })
		print("Looking for a game")
	end
end

return Menu
"#;

fn game(robot: &mut Robot) -> Result<&mut World, String> {
    let play = robot.workspace().play.as_mut();
    Ok(&mut play.ok_or("the game does not run")?.live.app.world)
}

fn figures(robot: &mut Robot) -> Result<usize, String> {
    let world = game(robot)?;
    let mut names = world.query::<&Name>();
    let figures = names.iter(world).filter(|name| name.as_str() == "Player");
    Ok(figures.count())
}

/// Presses a button of the game with the mouse.
fn press(robot: &mut Robot, wanted: &str) -> Done {
    let world = game(robot)?;
    let mut names = world.query::<(Entity, &Name)>();
    let found = names.iter(world).find(|(_, name)| name.as_str() == wanted);
    let entity = found.ok_or("the button is missing")?.0;
    let area = world.resource::<UiState>().area(entity);
    let at = area.ok_or("the button is hidden")?.center();
    for down in [true, false] {
        let mut input = game(robot)?.resource_mut::<Input>();
        input.cursor = at;
        input.set_mouse(MouseButton::Left, down);
        robot.wait(4);
    }
    Ok(())
}

/// As fast as outside, because others play too.
fn really_wait(robot: &mut Robot, seconds: f32) {
    let end = Instant::now() + Duration::from_secs_f32(seconds);
    while Instant::now() < end {
        let begin = Instant::now();
        robot.wait(1);
        std::thread::sleep(FRAME.saturating_sub(begin.elapsed()));
    }
}

pub fn tour(robot: &mut Robot, folder: &Path) -> Done {
    let project = folder.join(format!("project-{}-company", std::process::id()));
    copy_folder(Path::new(GAME), &project).map_err(|error| format!("{GAME}: {error}"))?;
    let menu = project.join("scripts/menu.lua");
    let text = std::fs::read_to_string(&menu).map_err(|error| error.to_string())?;
    std::fs::write(&menu, text.replace("\nreturn Menu\n", JOINS))
        .map_err(|error| error.to_string())?;
    let saves = project.join(".editor/saves_2");
    std::fs::create_dir_all(&saves).map_err(|error| error.to_string())?;
    for (name, value) in [("name", "Text(\"Ben\")"), ("joins", "Bool(true)")] {
        std::fs::write(saves.join(format!("{name}.ron")), value)
            .map_err(|error| error.to_string())?;
    }

    robot.editor.open(&project);
    robot.wait(5);
    let name = |what: &str| folder.join(format!("{what}.png"));
    for (label, size) in [("narrow", PANEL_SIZES[0]), ("wide", (1600, 900))] {
        robot.size = size;
        robot.wait(10);
        let at = robot.spot("company")?;
        robot.click(at);
        robot.wait(20);
        robot.save_picture(&name(&format!("1-menu-{label}")))?;
        robot.click(egui::pos2(300.0, 300.0));
        robot.wait(10);
    }
    let at = robot.spot("company")?;
    robot.click(at);
    robot.wait(20);
    for spot in ["players 2", "network Far away"] {
        let at = robot.spot(spot)?;
        robot.click(at);
        robot.wait(4);
    }
    robot.save_picture(&name("2-chosen"))?;
    robot.click(egui::pos2(300.0, 300.0));
    robot.wait(10);

    robot.workspace().start();
    really_wait(robot, 1.0);
    press(robot, "Host")?;
    let begin = Instant::now();
    while figures(robot)? < 2 {
        if begin.elapsed() > PATIENCE {
            robot.workspace().show = Some(Tab::Console);
            robot.wait(5);
            robot.save_picture(&name("failed"))?;
            return Err("nobody joined".into());
        }
        really_wait(robot, 0.1);
    }
    really_wait(robot, 3.0);
    robot.save_picture(&name("3-playing"))?;
    robot.workspace().show = Some(Tab::Console);
    robot.wait(10);
    robot.save_picture(&name("4-console"))?;
    let company = &mut robot.workspace().company;
    if company.windows() != 1 {
        return Err("the window of the other player is not there".into());
    }
    robot.workspace().stop();
    if robot.workspace().company.windows() != 0 {
        return Err("the window of the other player stayed open".into());
    }
    robot.workspace().selection.clear();
    robot.wait(5);
    let inspector = egui::pos2(1450.0, 450.0);
    for _ in 0..MOST_SCROLLS {
        if robot.spot("lobby").is_ok_and(|at| at.y < 300.0) {
            break;
        }
        robot.scroll(inspector, 2.0);
    }
    robot.point(egui::pos2(800.0, 5.0));
    robot.wait(20);
    robot.save_picture(&name("5-lobby"))?;
    // Without a lobby, it says what is missing.
    let at = robot.spot("relay only")?;
    robot.click(at);
    robot.wait(20);
    robot.save_picture(&name("6-relay-only"))?;
    if !robot.workspace().project.settings.relay_only {
        return Err("\"Relay only\" cannot be ticked".into());
    }
    robot.size = PANEL_SIZES[0];
    robot.wait(20);
    robot.save_picture(&name("7-relay-only-narrow"))?;
    robot.editor.workspace = None;
    std::fs::remove_dir_all(&project).map_err(|error| error.to_string())
}
