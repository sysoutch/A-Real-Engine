//! Images on the graphics card: what the project's settings say about them, and
//! the entry of images and models that keeps them exact.

use std::path::Path;

use egui::Pos2;
use real_runtime::made_with::Logo;
use real_runtime::AssetKind;

use super::{copy_folder, Robot};

const SIZES: [(u32, u32); 3] = [(900, 600), (1280, 720), (2560, 1440)];
const STONES: &str = "models/basalt.glb";
const ISLAND: &str = "images/island.png";
const LONG: &str = "images/a_very_long_name_that_somebody_gave_to_a_picture.png";

pub(super) fn tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    for (width, height) in SIZES {
        robot.size = (width, height);
        let project = folder.join(format!("project-{}-{width}", std::process::id()));
        copy_folder(Path::new("games/coin_rush"), &project).map_err(|error| error.to_string())?;
        let copied = std::fs::copy(project.join(ISLAND), project.join(LONG));
        copied.map_err(|error| error.to_string())?;
        robot.editor.open(&project);
        robot.wait(3);
        let mut number = 0;
        let mut save = |robot: &mut Robot, name: &str| {
            number += 1;
            robot.save_picture(&folder.join(format!("{width}-{number}-{name}.png")))
        };
        let inspector = Pos2::new(width as f32 - 150.0, height as f32 * 0.5);
        robot.workspace().selection.clear();
        robot.show_folder(AssetKind::Image, folder)?;
        robot.scroll(inspector, 400.0);
        robot.wait(20);
        save(robot, "settings")?;
        let version = robot.spot("version")?;
        robot.click(version);
        robot.press(egui::Key::A, egui::Modifiers::COMMAND);
        robot.write_text("0.2.1");
        robot.wait(5);
        save(robot, "version")?;
        let kept = &robot.workspace().project.settings.version;
        if kept != "0.2.1" {
            return Err(format!("the version is {kept} after typing"));
        }
        for (kind, name) in [
            (AssetKind::Image, ISLAND),
            (AssetKind::Image, LONG),
            (AssetKind::Model, STONES),
        ] {
            robot.show_folder(kind, folder)?;
            let what = name.split(['/', '.']).nth(1).unwrap_or(name);
            for state in ["menu", "menu-exact"] {
                let tile = robot.spot(&format!("asset {name}"))?;
                robot.right_click(tile);
                robot.wait(20);
                save(robot, &format!("{what}-{state}"))?;
                if state == "menu" {
                    let entry = robot.spot("exact entry")?;
                    robot.click(entry);
                    robot.wait(10);
                    let exact = &robot.workspace().project.settings.exact_images;
                    if !exact.iter().any(|file| file == name) {
                        return Err(format!("{name} is not exact after the click"));
                    }
                }
            }
            robot.click(Pos2::new(width as f32 * 0.5, 4.0));
            robot.wait(10);
        }
        robot.scroll(inspector, 400.0);
        robot.wait(20);
        save(robot, "exact-files")?;
        let button = robot.spot(&format!("compress {LONG}"))?;
        robot.click(button);
        robot.wait(20);
        save(robot, "one-less")?;
        let check = robot.spot("compress images")?;
        robot.click(check);
        robot.wait(20);
        save(robot, "turned-off")?;
        let tile = robot.spot(&format!("asset {STONES}"))?;
        robot.right_click(tile);
        robot.wait(20);
        save(robot, "menu-turned-off")?;
        robot.click(Pos2::new(width as f32 * 0.5, 4.0));
    }
    Ok(())
}

/// The limit of a paused game: its line, its choices, one of them chosen with the
/// mouse and what it says about itself.
pub(super) fn frame_limits(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    for (width, height) in SIZES {
        robot.size = (width, height);
        let project = folder.join(format!("frames-{}-{width}", std::process::id()));
        copy_folder(Path::new("games/coin_rush"), &project).map_err(|error| error.to_string())?;
        robot.editor.open(&project);
        robot.wait(20);
        robot.workspace().selection.clear();
        robot.wait(20);
        let inspector = Pos2::new(width as f32 - 150.0, height as f32 * 0.5);
        for _ in 0..200 {
            if robot.spot("frames paused")?.y < height as f32 * 0.5 {
                break;
            }
            robot.scroll(inspector, 1.0);
            robot.wait(2);
        }
        let aside = Pos2::new(width as f32 * 0.5, 4.0);
        robot.point(aside);
        robot.wait(20);
        robot.save_picture(&folder.join(format!("{width}-frames.png")))?;
        for most in [60, 0, 15] {
            let list = robot.spot("frames paused")?;
            robot.click(list);
            robot.wait(20);
            robot.save_picture(&folder.join(format!("{width}-frames-menu-{most}.png")))?;
            let entry = robot.spot(&format!("frames paused {most}"))?;
            robot.click(entry);
            robot.wait(10);
            let kept = robot.workspace().project.settings.most_frames_in_pause;
            if kept != most {
                return Err(format!("the limit is {kept} instead of {most}"));
            }
        }
        let list = robot.spot("frames paused")?;
        robot.point(list);
        robot.wait(60);
        robot.save_picture(&folder.join(format!("{width}-frames-hint.png")))?;
    }
    Ok(())
}

/// The settings of the start screen of a game: as they are, with an image of
/// the project on a light background, and turned off with the mouse.
pub(super) fn start_screen(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    for (width, height) in SIZES {
        robot.size = (width, height);
        let project = folder.join(format!("start-{}-{width}", std::process::id()));
        copy_folder(Path::new("games/coin_rush"), &project).map_err(|error| error.to_string())?;
        robot.editor.open(&project);
        robot.wait(20);
        robot.workspace().selection.clear();
        robot.wait(20);
        let inspector = Pos2::new(width as f32 - 150.0, height as f32 * 0.5);
        for _ in 0..200 {
            // With room for all that is below it.
            if robot.spot("start screen")?.y < height as f32 * 0.35 {
                break;
            }
            robot.scroll(inspector, 1.0);
            robot.wait(2);
        }
        // Away from what explains itself under the mouse.
        robot.point(Pos2::new(width as f32 * 0.5, 4.0));
        robot.wait(20);
        robot.save_picture(&folder.join(format!("{width}-start.png")))?;
        // The versions of the engine's logo, chosen with the mouse.
        for logo in Logo::ALL {
            let combo = robot.spot("start picture")?;
            robot.click(combo);
            robot.wait(10);
            if logo == Logo::ALL[0] {
                robot.save_picture(&folder.join(format!("{width}-start-menu.png")))?;
            }
            let entry = robot.spot(&format!("start logo {logo:?}"))?;
            robot.click(entry);
            robot.point(Pos2::new(width as f32 * 0.5, 4.0));
            robot.wait(20);
            if robot.workspace().project.settings.made_with.logo != logo {
                return Err(format!("the logo {logo:?} was not chosen"));
            }
            robot.save_picture(&folder.join(format!("{width}-start-{logo:?}.png")))?;
            // It plays under the mouse.
            let picture = robot.spot("start preview")?;
            robot.point(picture);
            robot.wait(12);
            robot.save_picture(&folder.join(format!("{width}-start-{logo:?}-plays.png")))?;
            robot.point(Pos2::new(width as f32 * 0.5, 4.0));
            robot.wait(10);
        }
        let look = &mut robot.workspace().project.settings.made_with;
        look.background = [236, 232, 220];
        robot.wait(10);
        robot.save_picture(&folder.join(format!("{width}-start-light.png")))?;
        let look = &mut robot.workspace().project.settings.made_with;
        look.text = "A game by".into();
        look.image = ISLAND.into();
        robot.wait(10);
        robot.save_picture(&folder.join(format!("{width}-start-own.png")))?;
        let check = robot.spot("start screen")?;
        robot.click(check);
        robot.wait(10);
        robot.save_picture(&folder.join(format!("{width}-start-off.png")))?;
        let settings = real_runtime::Project::load(&project)?.settings;
        if settings.made_with.logo != Logo::ALL[Logo::ALL.len() - 1] {
            return Err("the version of the logo was not saved".into());
        }
        if settings.made_with.show || settings.made_with.text != "A game by" {
            return Err("the start screen was not saved".into());
        }
    }
    Ok(())
}

/// A scene of a project gets a copy, from the menu that a right-click on it opens.
pub(super) fn copy_scene(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    for (width, height) in SIZES {
        robot.size = (width, height);
        let project = folder.join(format!("copy-{}-{width}", std::process::id()));
        copy_folder(Path::new("games/coin_rush"), &project).map_err(|error| error.to_string())?;
        robot.editor.open(&project);
        robot.wait(20);
        let scene = robot.workspace().scene_name.clone();
        robot.show_folder(AssetKind::Scene, folder)?;
        let tile = robot.spot(&format!("asset {scene}"))?;
        robot.right_click(tile);
        robot.wait(20);
        robot.save_picture(&folder.join(format!("{width}-copy-menu.png")))?;
        let entry = robot.spot("copy entry")?;
        robot.click(entry);
        robot.wait(20);
        robot.save_picture(&folder.join(format!("{width}-copy-dialog.png")))?;
        robot.press(egui::Key::Enter, egui::Modifiers::NONE);
        robot.wait(20);
        robot.save_picture(&folder.join(format!("{width}-copy-open.png")))?;
        if robot.workspace().scene_name == scene {
            return Err(format!("no copy of {scene} is open"));
        }
    }
    Ok(())
}
