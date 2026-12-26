//! What shows while the editor starts and while a project opens.

use std::path::Path;

use super::Robot;
use crate::templates::{Game, Kind, Recipe};
use crate::{logo, splash};

const SIZES: [(u32, u32); 3] = [(1600, 900), (900, 600), (2560, 1080)];
/// Frames that a fade is long, with some to spare.
const LONG_ENOUGH: u32 = 2000;

pub fn tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let place = folder.join(format!("projects-{}", std::process::id()));
    let folder = folder.join("opening");
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    for (scale, hue) in [(1.0, logo::GOLD), (2.0, 200)] {
        let mut card = splash::card(scale, hue);
        splash::draw_bar(&mut card, scale, 0.5);
        card.save(folder.join(format!("start-{scale}.png")))
            .map_err(|error| error.to_string())?;
    }
    robot.editor.in_one_go = false;
    let new = Recipe::new("Sunny Hills", Kind::ThreeD, Game::Platformer);
    let long = "The Long Way Home of a Very Small Robot Who Lost the Map of Everything";
    let long = Recipe::new(long, Kind::TwoD, Game::Platformer);
    for (recipe, name) in [(&new, "new"), (&long, "long name")] {
        robot.editor.begin(&place.join(name), Some(recipe));
        look(robot, &folder, name)?;
    }
    // Again, with the picture of its scene, then without any.
    let known = place.join("new");
    robot.editor.begin(&known, None);
    look(robot, &folder, "known")?;
    robot.editor.hub = crate::hub::Hub::new(true);
    robot.editor.begin(&known, None);
    look(robot, &folder, "no picture")?;
    // One with many files.
    let game = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/coin_rush");
    robot.editor.begin(&game, None);
    look(robot, &folder, "large")
}

/// Pictures in all sizes in the middle of it, then its end.
fn look(robot: &mut Robot, folder: &Path, name: &str) -> Result<(), String> {
    robot.editor.workspace = None;
    let share = |robot: &Robot| robot.editor.opening.as_ref().map(|opening| opening.share());
    for _ in 0..LONG_ENOUGH {
        if share(robot).is_none_or(|share| share > 0.35) {
            break;
        }
        robot.wait(1);
    }
    if share(robot).is_none() {
        return Err(format!("{name}: it was open before a picture was taken"));
    }
    let hold = |robot: &mut Robot, held: bool| {
        if let Some(opening) = &mut robot.editor.opening {
            opening.held = held;
        }
    };
    hold(robot, true);
    robot.wait(20);
    let before = robot.size;
    for size in SIZES {
        robot.size = size;
        let file = format!("{name}-{}.png", size.0);
        robot.save_picture(&folder.join(file.replace(' ', "-")))?;
    }
    robot.size = before;
    hold(robot, false);
    while robot
        .editor
        .opening
        .as_ref()
        .is_some_and(|o| !o.is_fading())
    {
        robot.wait(1);
    }
    robot.wait(5);
    robot.save_picture(&folder.join(format!("{name}-end.png").replace(' ', "-")))?;
    robot.wait(20);
    robot.save_picture(&folder.join(format!("{name}-open.png").replace(' ', "-")))?;
    match robot.editor.opening.is_none() && robot.editor.workspace.is_some() {
        true => Ok(()),
        false => Err(format!("{name}: the project did not open")),
    }
}
