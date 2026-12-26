//! Every look of a hybrid project through every camera it has.

use std::path::Path;

use real_engine::prelude::*;
use real_ui::UiText;

use super::Robot;
use crate::templates::{Angle, Camera, Game, Kind, Platform, Recipe};

const LOOKS: usize = 6;

/// `cargo run -p real_editor -- --shot <folder> hybrid`, or `"hybrid wide"` and
/// `"hybrid high"` for a phone held both ways. A name after that takes only looks that
/// begin like it, such as `"hybrid wide Pixel"`. `"hybrid project"` only writes the files.
pub fn tour(robot: &mut Robot, folder: &Path, how: &str) -> Result<(), String> {
    let (way, only) = how.split_once(' ').unwrap_or((how, ""));
    let (size, phone) = match way {
        "wide" => ((1688, 780), true),
        "high" => ((780, 1688), true),
        _ => ((1280, 720), false),
    };
    let made = std::env::temp_dir().join(format!("real_editor_hybrid_{}", std::process::id()));
    let mut recipe = Recipe::new("Hybrid", Kind::ThreeD, Game::Hybrid);
    recipe.platforms = vec![Platform::Desktop, Platform::Mobile];
    recipe.default_camera = Some(Camera::ThirdPerson);
    recipe.angle = Some(Angle::Free);
    if way == "project" {
        // For `games/tools/hybrid/build.py`, which makes the game of it.
        robot.editor.create(&folder.join("project"), &recipe);
        robot.wait(3);
        return Ok(());
    }
    robot.editor.create(&made, &recipe);
    robot.wait(3);
    if robot.editor.workspace.is_none() {
        return Err(format!("not made: {:?}", robot.editor.hub.problem));
    }
    // The groups that wait for their look have a closed eye in the hierarchy.
    let group = super::find_by_name(&robot.workspace().document, "Cutouts");
    let group = group.ok_or("no group for 2D in 3D")?;
    robot.workspace().select(group, false);
    robot.wait(20);
    robot.save_picture(&folder.join("editor.png"))?;
    robot.workspace().start();
    let world = &mut robot.workspace().shown().app.world;
    world.resource_mut::<Input>().touch_device = phone;
    resize(robot, size);
    robot.wait(30);
    for _ in 0..LOOKS {
        let first = chosen(robot)?;
        let mut now = first.clone();
        loop {
            if now.starts_with(only) {
                hold(robot, KeyCode::KeyD, 25);
                resize(robot, size);
                robot.wait(70);
                resize(robot, size);
                robot.workspace().shown().app.tick(1.0 / 60.0);
                for _ in 0..2 {
                    let name = chosen(robot)?.replace(", ", "-").replace(' ', "_");
                    let name = format!("{}.png", name.to_lowercase());
                    robot.save_game(&folder.join(name), size, true)?;
                    // Once more made of letters, or without them again.
                    hold(robot, KeyCode::KeyT, 2);
                    robot.wait(4);
                    robot.workspace().shown().app.tick(1.0 / 60.0);
                }
                hold(robot, KeyCode::KeyA, 25);
            }
            hold(robot, KeyCode::KeyV, 2);
            now = chosen(robot)?;
            if now == first {
                break;
            }
        }
        hold(robot, KeyCode::KeyL, 2);
    }
    robot.workspace().stop();
    robot.wait(1);
    std::fs::remove_dir_all(&made).ok();
    Ok(())
}

fn resize(robot: &mut Robot, size: (u32, u32)) {
    let world = &mut robot.workspace().shown().app.world;
    let mut window = world.resource_mut::<WindowState>();
    (window.width, window.height) = size;
}

fn hold(robot: &mut Robot, key: KeyCode, frames: u32) {
    for pressed in [true, false] {
        let world = &mut robot.workspace().shown().app.world;
        world.resource_mut::<Input>().set_key(key, pressed);
        robot.wait(if pressed { frames } else { 2 });
    }
}

/// The look and the camera, as the game says it itself.
fn chosen(robot: &mut Robot) -> Result<String, String> {
    let world = &mut robot.workspace().shown().app.world;
    let mut texts = world.query::<(&Name, &UiText)>();
    let found = texts
        .iter(world)
        .find(|(name, _)| name.as_str() == "Chosen");
    let (_, text) = found.ok_or("nothing says what is chosen")?;
    Ok(text.text.clone())
}
