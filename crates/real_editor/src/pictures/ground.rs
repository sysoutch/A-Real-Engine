//! Shaping ground made of volume, in windows from small to large.

use std::path::Path;

use egui::vec2;
use real_runtime::AssetKind;
use real_terrain::{Layer, Tool as Way};

use super::Robot;
use crate::gizmo::Tool;
use crate::panels::find_by_name;
use crate::templates::{Game, Kind, Recipe};
use crate::workspace::Action;

pub fn tour(robot: &mut Robot, folder: &Path, sizes: &[(u32, u32)]) -> Result<(), String> {
    for &(width, height) in sizes {
        robot.size = (width, height);
        let project = folder.join(format!("project-{}-ground-{width}", std::process::id()));
        let recipe = Recipe::new("Ground", Kind::ThreeD, Game::Empty);
        robot.editor.create(&project, &recipe);
        robot.wait(3);
        let name = |what: &str| folder.join(format!("{width}-{what}.png"));
        // Without any ground first.
        let tool = robot.spot("tool Shape")?;
        robot.click(tool);
        robot.wait(3);
        robot.save_picture(&name("1-none"))?;
        let create = robot.spot("create ground")?;
        robot.click(create);
        robot.wait(10);
        robot.save_picture(&name("2-menu"))?;
        robot
            .workspace()
            .run(Action::Create("Rock arch and tunnels", None));
        robot.wait(40);
        robot.save_picture(&name("3-arch"))?;
        for old in ["Ground", "Scenery"] {
            if let Some(old) = find_by_name(&robot.workspace().document, old) {
                robot.workspace().select(old, false);
                robot.workspace().run(Action::Delete);
            }
        }
        let ground = robot.workspace().grounds()[0].0;
        robot.workspace().select(ground, false);
        let shape = robot.spot("shape ground");
        if shape.is_err() {
            log::warn!("{width}: the inspector shows no way to shape the ground");
        }
        for (number, way) in Way::ALL.into_iter().enumerate() {
            let button = robot.spot(&format!("brush {}", way.name()))?;
            robot.click(button);
            if way == Way::Paint {
                let kind = robot.spot(&format!("kind {}", Layer::Sand.name()))?;
                robot.click(kind);
            }
            let view = robot.workspace().view_rect;
            let across = view.width() / 7.0;
            let from = view.center() + vec2(across * (number as f32 - 1.6), view.height() * 0.12);
            robot.point(from);
            robot.button(true);
            for step in 0..60 {
                robot.point(from + vec2(across * 0.4 * step as f32 / 60.0, 0.0));
            }
            robot.save_picture(&name(&format!("4-{}", way.name())))?;
            robot.button(false);
            robot.wait(3);
        }
        robot.workspace().tool = Tool::Move;
        robot.workspace().save();
        robot.show_folder(AssetKind::Terrain, folder)?;
        robot.save_picture(&name("5-files"))?;
        robot.workspace().material = Some("terrain with beach".into());
        let link = robot.workspace().new_material(Some("terrain with beach"));
        let _ = link;
        robot.wait(10);
        robot.save_picture(&name("6-material"))?;
    }
    Ok(())
}
