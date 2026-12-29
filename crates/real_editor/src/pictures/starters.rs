//! A finished game chosen in the hub, downloaded, cancelled, downloaded again and played.
//! Next to the folder `games` nothing has to be downloaded, so this runs in a copy of the
//! editor somewhere else, with `LOCALAPPDATA` set to an empty folder.

use std::path::Path;
use std::time::{Duration, Instant};

use super::Robot;
use crate::hub::Page;
use crate::templates::{Finished, Game, Kind, Recipe};

const SIZES: [(u32, u32); 4] = [(430, 800), (1280, 800), (1920, 1080), (2560, 1440)];
const LONGEST: Duration = Duration::from_secs(180);
const PLAYED: u32 = 60;

pub fn tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let place = folder.join(format!("projects-{}", std::process::id()));
    let before = robot.size;
    robot.editor.in_one_go = false;
    let race = Recipe::of_finished("My race", Finished::Race);
    let room = Recipe::new("My room", Kind::ThreeD, Game::Room);
    for (name, recipe) in [("race", race), ("room", room)] {
        choose(robot, &place, &recipe);
        for size in SIZES {
            robot.size = size;
            robot.wait(20);
            robot.save_picture(&folder.join(format!("{name}-1-chosen-{}.png", size.0)))?;
        }
        robot.size = (1280, 1200);
        create(robot)?;
        until(robot, |robot| share(robot).is_none_or(|share| share > 0.1))?;
        if cancel(robot).is_some() {
            for size in SIZES {
                robot.size = size;
                robot.wait(1);
                robot.save_picture(&folder.join(format!("{name}-2-downloads-{}.png", size.0)))?;
            }
        }
        robot.size = (1280, 1200);
        robot.wait(1);
        if let Some(at) = cancel(robot) {
            robot.click(at);
            if robot.editor.opening.is_some() || robot.editor.hub.page != Page::NewProject {
                return Err("cancel does not lead back to the choices".into());
            }
            robot.wait(3);
            robot.save_picture(&folder.join(format!("{name}-3-cancelled.png")))?;
            create(robot)?;
        }
        until(robot, |robot| robot.editor.opening.is_none())?;
        if robot.editor.workspace.is_none() {
            robot.wait(20);
            robot.save_picture(&folder.join(format!("{name}-4-problem.png")))?;
            println!("{name}: {:?}", robot.editor.hub.problem);
            continue;
        }
        robot.wait(5);
        robot.save_picture(&folder.join(format!("{name}-4-open.png")))?;
        robot.workspace().start();
        robot.wait(PLAYED);
        robot.save_picture(&folder.join(format!("{name}-5-played.png")))?;
        robot.workspace().stop();
        robot.editor.workspace = None;
        choose(robot, &place, &recipe);
        robot.editor.hub.recipe.name = "Another one".into();
        robot.wait(20);
        robot.save_picture(&folder.join(format!("{name}-6-is-here.png")))?;
    }
    robot.size = before;
    Ok(())
}

fn choose(robot: &mut Robot, place: &Path, recipe: &Recipe) {
    robot.editor.hub.page = Page::NewProject;
    robot.editor.hub.place = place.display().to_string();
    robot.editor.hub.choose(recipe.clone());
    robot.point(egui::Pos2::ZERO);
}

fn create(robot: &mut Robot) -> Result<(), String> {
    let button = robot.hub_spot("create")?;
    robot.click(button);
    match robot.editor.opening.is_some() {
        true => Ok(()),
        false => Err(format!("nothing opens: {:?}", robot.editor.hub.problem)),
    }
}

fn share(robot: &Robot) -> Option<f32> {
    robot.editor.opening.as_ref().map(|opening| opening.share())
}

fn cancel(robot: &Robot) -> Option<egui::Pos2> {
    let opening = robot.editor.opening.as_ref()?;
    opening.cancel.map(|place| place.center())
}

fn until(robot: &mut Robot, done: impl Fn(&Robot) -> bool) -> Result<(), String> {
    let start = Instant::now();
    while !done(robot) {
        robot.wait(1);
        if start.elapsed() > LONGEST {
            return Err("it takes too long".into());
        }
    }
    Ok(())
}
