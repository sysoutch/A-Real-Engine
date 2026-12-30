//! Messages of the Console, clicked and chosen with keys, and the objects they lead to.

use egui::{Key, Modifiers};

use super::*;
use crate::workspace::Tab;

/// Says something from many objects, one far down in the Hierarchy.
const TALKS: &str = r#"local Talks = {}

function Talks:start()
    print("Hello from " .. self.entity.name)
end

return Talks
"#;
const MANY: usize = 60;

pub(super) fn tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let project = folder.join(format!("console-{}", std::process::id()));
    robot.size = (1600, 900);
    let recipe = Recipe::new("console", Kind::ThreeD, Game::Empty);
    robot.editor.create(&project, &recipe);
    robot.wait(20);
    std::fs::create_dir_all(project.join("scripts")).map_err(|error| error.to_string())?;
    std::fs::write(project.join("scripts/talks.lua"), TALKS).map_err(|error| error.to_string())?;
    let nodes = &mut robot.workspace().document;
    for number in 0..MANY {
        let mut node = crate::document::Node {
            name: format!("Thing {number}"),
            ..Default::default()
        };
        if number % 20 == 5 {
            let script = r#"[(file: "scripts/talks.lua")]"#;
            let script = real_scene::RawValue::from_ron(script).map_err(|e| e.to_string())?;
            node.components.insert("Scripts".into(), script.to_owned());
        }
        nodes.add(node);
    }
    robot.wait(30);
    robot.press(Key::P, Modifiers::COMMAND);
    robot.wait(40);
    robot.workspace().show = Some(Tab::Console);
    robot.wait(20);
    robot.save_picture(&folder.join("1-messages.png"))?;
    let check = |robot: &mut Robot, wanted: &str| {
        let workspace = robot.workspace();
        let name = |id: &crate::document::Id| Some(workspace.document.get(*id)?.name.clone());
        let names: Vec<String> = workspace.selection.iter().filter_map(name).collect();
        match names == [wanted] {
            true => Ok(()),
            false => Err(format!("{names:?} is selected instead of {wanted}")),
        }
    };
    for (size, thing) in [((1600, 900), 45), ((900, 640), 25), ((2560, 1440), 5)] {
        robot.size = size;
        robot.wait(10);
        if size.0 < 1000 {
            // Few messages fit in here, but keys reach all of them.
            robot.press(Key::ArrowUp, Modifiers::NONE);
        } else {
            let message = robot.spot(&format!("message Hello from Thing {thing}"))?;
            robot.click(message);
        }
        robot.wait(20);
        robot.save_picture(&folder.join(format!("2-clicked-{}.png", size.0)))?;
        check(robot, &format!("Thing {thing}"))?;
        // It is in sight.
        robot.spot(&format!("row Thing {thing}"))?;
    }
    robot.size = (1600, 900);
    robot.wait(5);
    for _ in 0..2 {
        robot.press(Key::ArrowDown, Modifiers::NONE);
    }
    robot.wait(20);
    robot.save_picture(&folder.join("3-arrow-down.png"))?;
    check(robot, "Thing 45")?;
    robot.press(Key::Escape, Modifiers::NONE);
    robot.wait(5);
    let message = robot.spot("message Hello from Thing 25")?;
    robot.right_click(message);
    robot.wait(10);
    robot.save_picture(&folder.join("4-menu.png"))?;
    robot.press(Key::Escape, Modifiers::NONE);
    robot.workspace().stop();
    robot.wait(10);
    let message = robot.spot("message Hello from Thing 5")?;
    robot.click(message);
    robot.wait(10);
    check(robot, "Thing 5")?;
    robot.save_picture(&folder.join("5-after-the-game.png"))
}
