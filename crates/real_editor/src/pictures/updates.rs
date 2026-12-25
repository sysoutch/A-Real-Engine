//! Everything the hub and an open project show about a new version of the
//! engine, in two sizes of the window. Nothing is looked up or downloaded.

use std::path::Path;

use egui::Pos2;

use super::Robot;
use crate::templates::{Game, Kind, Recipe};
use crate::updates::{For, Problem, Release, Said, Stage};

const SIZES: [(u32, u32); 2] = [(1600, 900), (900, 600)];
const SETTLE: u32 = 20;

fn release() -> Release {
    Release {
        version: "0.5.0".into(),
        bytes: 37_412_000,
        sha256: "ab".repeat(32),
        news: [
            "Levels made of tiles: paint them in the editor, with corners that fit by themselves",
            "Characters find their way around walls, in 2D and 3D",
            "Rules without code: connect boxes in a tab of their own",
            "Textures that take a quarter of the memory of the graphics card",
        ]
        .map(String::from)
        .to_vec(),
    }
}

/// Every state: its name, whether the installer put the editor there, and how
/// far the new version is.
fn stages() -> Vec<(&'static str, bool, Stage)> {
    let failed = |problem| Stage::Failed(problem);
    vec![
        ("01-found", true, Stage::Found),
        ("02-found-from-source", false, Stage::Found),
        ("03-loading", true, Stage::Loading(12_300_000, false)),
        ("04-trying-again", true, Stage::Loading(21_900_000, true)),
        ("05-stopped", true, Stage::Stopped(21_900_000)),
        ("06-checking", true, Stage::Checking),
        ("07-ready", true, Stage::Ready("setup.exe".into())),
        ("08-wrong-file", true, failed(Problem::Wrong)),
        ("09-no-connection", true, failed(Problem::Connection)),
        ("10-no-room", true, failed(Problem::NoRoom(437_000_000))),
        (
            "11-other-window",
            true,
            failed(Problem::OtherWindow(Some("Coin rush".into()))),
        ),
        ("12-not-started", true, failed(Problem::NotStarted)),
        ("13-not-installed", true, Stage::NotInstalled),
        ("14-updated", true, Stage::Updated),
        ("15-installing", true, Stage::Starting),
    ]
}

fn one_place(robot: &mut Robot, folder: &Path, place: &str) -> Result<(), String> {
    let updates = robot.editor.hub.updates.clone();
    let corner = Pos2::new(5.0, 300.0);
    for (width, height) in SIZES {
        robot.size = (width, height);
        let name = |what: &str| folder.join(format!("{place}-{width}-{what}.png"));
        updates.borrow_mut().release = None;
        updates.borrow_mut().looks = true;
        robot.wait(SETTLE);
        robot.save_picture(&name("00-nothing"))?;
        for (what, installed, stage) in stages() {
            {
                let mut updates = updates.borrow_mut();
                updates.release = Some(release());
                updates.installed = installed.then_some(For::Me);
                updates.stage = stage;
            }
            robot.wait(SETTLE);
            if what.starts_with("01") || what.starts_with("03") {
                robot.save_picture(&name(&format!("{what}-closed")))?;
            }
            if !what.starts_with("15") {
                let sign = match place {
                    "hub" => robot.hub_spot("newer version")?,
                    _ => robot.spot("newer version")?,
                };
                robot.click(sign);
            }
            robot.wait(SETTLE);
            robot.save_picture(&name(what))?;
            // A click beside the card closes it.
            robot.click(corner);
            robot.point(Pos2::ZERO);
            robot.wait(SETTLE);
        }
        let mut quiet = updates.borrow_mut();
        quiet.release = None;
        quiet.stage = Stage::Found;
        drop(quiet);
        for (what, said) in [
            ("16-newest", Said::Newest),
            ("17-no-answer", Said::NoAnswer),
        ] {
            if place == "project" {
                let menu = robot.spot("menu File")?;
                robot.click(menu);
                robot.wait(SETTLE);
                let check = robot.spot("look now")?;
                robot.click(check);
            } else {
                let check = robot.hub_spot("check for updates")?;
                robot.click(check);
            }
            robot.wait(SETTLE);
            robot.save_picture(&name(&format!("{what}-looking")))?;
            updates.borrow_mut().say(said, "15:42".into());
            robot.wait(SETTLE);
            robot.save_picture(&name(what))?;
            robot.click(corner);
            robot.point(Pos2::ZERO);
            robot.wait(SETTLE);
        }
    }
    Ok(())
}

pub fn tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    one_place(robot, folder, "hub")?;
    let project = folder.join(format!("project-{}", std::process::id()));
    robot
        .editor
        .create(&project, &Recipe::new("Boxes", Kind::ThreeD, Game::Empty));
    robot.wait(3);
    one_place(robot, folder, "project")?;
    for (width, height) in SIZES {
        robot.size = (width, height);
        let name = |what: &str| folder.join(format!("project-{width}-{what}.png"));
        // The settings are at the end of the panel on the right.
        let updates = robot.editor.hub.updates.clone();
        updates.borrow_mut().release = Some(release());
        robot.workspace().selection.clear();
        robot.wait(SETTLE);
        robot.scroll(Pos2::new(width as f32 - 150.0, height as f32 * 0.5), 400.0);
        robot.wait(SETTLE);
        robot.save_picture(&name("18-settings"))?;
        updates.borrow_mut().release = None;
        let menu = robot.spot("menu File")?;
        robot.click(menu);
        robot.wait(SETTLE);
        robot.save_picture(&name("19-menu"))?;
        robot.click(menu);
        robot.wait(3);
    }
    std::fs::remove_dir_all(&project).map_err(|error| error.to_string())
}
