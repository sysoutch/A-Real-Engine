//! Images on the graphics card: what the project's settings say about them, and
//! the entry of images and models that keeps them exact.

use std::path::Path;

use egui::Pos2;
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
