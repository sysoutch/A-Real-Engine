//! Paths on ground made of volume: every kind, moving a point with the mouse,
//! and what the inspector and the menu show.

use std::path::Path;

use real_engine::prelude::*;

use super::Robot;
use crate::panels::find_by_name;
use crate::templates::{Game, Kind, Recipe};
use crate::workspace::Action;

pub fn tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let project = folder.join(format!("project-{}-paths", std::process::id()));
    robot.size = (1600, 1000);
    let recipe = Recipe::new("Paths", Kind::ThreeD, Game::Empty);
    robot.editor.create(&project, &recipe);
    robot.wait(3);
    for old in ["Ground", "Scenery", "Ball"] {
        if let Some(old) = find_by_name(&robot.workspace().document, old) {
            robot.workspace().select(old, false);
            robot.workspace().run(Action::Delete);
        }
    }
    robot.workspace().run(Action::Create("Hills", None));
    robot.wait(40);
    let kinds = crate::objects::TEMPLATES.iter();
    let kinds: Vec<_> = kinds
        .filter(|kind| kind.group == crate::objects::PATHS)
        .collect();
    let mut ids = Vec::new();
    for (index, kind) in kinds.iter().enumerate() {
        robot.workspace().run(Action::Create(kind.name, None));
        let id = robot.workspace().selection[0];
        let place = Transform::from_xyz(0.0, 0.0, index as f32 * 6.0 - 18.0);
        let workspace = robot.workspace();
        workspace
            .document
            .edit(id, |node| node.set_transform(&place));
        ids.push(id);
    }
    let camera = &mut robot.workspace().camera;
    camera.turn_to(0.35, -0.62);
    camera.look_at(Vec3::new(0.0, 0.0, 1.0), 19.0);
    robot.wait(20);
    robot.save_picture(&folder.join("1-kinds.png"))?;

    let workspace = robot.workspace();
    workspace.select(ids[1], false);
    workspace.camera.look_at(Vec3::new(0.0, 0.5, -12.0), 8.0);
    robot.wait(20);
    robot.save_picture(&folder.join("2-points.png"))?;
    let entity = robot.workspace().live.entity(ids[1]).ok_or("no path")?;
    let at = |robot: &mut Robot, which: usize| {
        let workspace = robot.workspace();
        let screen = workspace.camera.screen(workspace.view_rect);
        let places = real_paths::places(&workspace.live.app.world, entity)?;
        screen.project(places.points[which])
    };
    let from = at(robot, 2).ok_or("the point is not in view")?;
    robot.drag(from, from + egui::vec2(20.0, 120.0));
    robot.wait(5);
    robot.save_picture(&folder.join("3-moved.png"))?;
    for (style, name) in [(ArtStyle::LowPoly, "3-low-poly"), (ArtStyle::Stylized, "")] {
        let world = &mut robot.workspace().live.app.world;
        world.insert_resource(style);
        robot.wait(20);
        if !name.is_empty() {
            robot.save_picture(&folder.join(format!("{name}.png")))?;
        }
    }
    let menu = robot.spot("menu Create")?;
    robot.click(menu);
    robot.wait(8);
    robot.save_picture(&folder.join("4-menu.png"))?;
    robot.click(menu);
    let camera = find_by_name(&robot.workspace().document, "Camera").ok_or("no camera")?;
    let high = Transform::from_xyz(4.0, 9.0, 2.0).looking_at(Vec3::new(0.0, 1.0, -9.0), Vec3::Y);
    let document = &mut robot.workspace().document;
    document.edit(camera, |node| node.set_transform(&high));
    robot.workspace().start();
    robot.wait(20);
    robot.save_picture(&folder.join("5-playing.png"))?;
    robot.workspace().stop();
    Ok(())
}
