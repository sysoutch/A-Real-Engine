//! Pictures of the cars and ships of the Create menu, and of their numbers.

use std::path::Path;

use real_engine::prelude::*;

use super::Robot;
use crate::panels::find_by_name;
use crate::templates::{Game, Kind, Recipe};
use crate::workspace::Action;

pub fn tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let project = folder.join(format!("project-{}-vehicles", std::process::id()));
    robot.size = (1600, 1000);
    let recipe = Recipe::new("Vehicles", Kind::ThreeD, Game::Empty);
    robot.editor.create(&project, &recipe);
    robot.wait(3);
    for old in ["Scenery", "Ball"] {
        if let Some(old) = find_by_name(&robot.workspace().document, old) {
            robot.workspace().select(old, false);
            robot.workspace().run(Action::Delete);
        }
    }
    let kinds = crate::objects::TEMPLATES.iter();
    let kinds: Vec<_> = kinds
        .filter(|kind| kind.group == crate::objects::VEHICLES)
        .collect();
    for (index, kind) in kinds.iter().enumerate() {
        robot.workspace().run(Action::Create(kind.name, None));
        let workspace = robot.workspace();
        let id = workspace.selection[0];
        let place = match index {
            0..6 => Transform::from_xyz(index as f32 * 3.0 - 7.5, 0.0, 0.0),
            _ => Transform::from_xyz(index as f32 * 14.0 - 98.0, 1.5, 24.0),
        };
        workspace
            .document
            .edit(id, |node| node.set_transform(&place));
    }
    let camera = &mut robot.workspace().camera;
    camera.turn_to(3.6, -0.22);
    camera.look_at(Vec3::new(0.0, 3.5, 8.0), 24.0);
    robot.wait(20);
    robot.save_picture(&folder.join("1-kinds.png"))?;
    for (name, picture, middle, away) in [
        ("Sports car", "2-car", Vec3::new(-1.5, 0.6, 0.0), 7.0),
        ("Pirate ship", "3-ship", Vec3::new(-14.0, 6.0, 24.0), 26.0),
    ] {
        let id = find_by_name(&robot.workspace().document, name).ok_or("no vehicle")?;
        robot.workspace().select(id, false);
        robot.workspace().camera.look_at(middle, away);
        robot.wait(20);
        robot.save_picture(&folder.join(format!("{picture}.png")))?;
    }
    Ok(())
}
