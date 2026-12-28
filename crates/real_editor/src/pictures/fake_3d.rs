//! Sprites with pictures from all around: the window for them, and a sprite beside the
//! object that it was made from, from all sides, in the sun, with a lamp and in pixel art.

use std::path::Path;

use real_engine::prelude::*;
use serde_json::{json, Value};

use super::{Robot, SIZE};
use crate::assistant::{call, State};
use crate::export::Target;
use crate::kinds::figure_file;
use crate::panels::find_by_name;
use crate::templates::{Game, Kind, Recipe};

type Done = Result<(), String>;

const VAN: &str = "sprites/Van.prefab.ron";

pub(super) fn tool(robot: &mut Robot, name: &str, arguments: Value) -> Done {
    let state = &mut State::default();
    let answer = call(&mut robot.editor, state, name, &arguments);
    answer.map_err(|error| format!("{name}: {error}"))?;
    robot.wait(1);
    Ok(())
}

pub(super) fn scene(robot: &mut Robot, folder: &Path) -> Done {
    let project = folder.join(format!("project-{}-fake", std::process::id()));
    let recipe = Recipe::new("Fake 3D", Kind::ThreeD, Game::Empty);
    robot.editor.create(&project, &recipe);
    robot.wait(3);
    let figure = "models/figure.glb";
    robot.workspace().project.write(figure, figure_file())?;
    robot.workspace().refresh();
    let all = robot.workspace().document.ids().to_vec();
    robot.workspace().document.remove(&all);
    tool(
        robot,
        "objects_create",
        json!({ "objects": [
            { "kind": "Sun", "name": "Sun", "position": [0, 40, 0], "rotation": [-42, 35, 0] },
            { "kind": "Plane", "name": "Floor", "scale": [60, 1, 60] },
            { "name": "Van", "position": [-2, 0, 0], "rotation": [0, 25, 0], "components": {
                "Car": "(kind: Van, color: (0.85, 0.52, 0.03))" } },
            { "name": "Figure", "prefab": figure, "position": [-5.5, 0, 1.5] },
        ]}),
    )?;
    robot.workspace().save();
    Ok(())
}

/// Looks from an angle around and above, in degrees.
fn look(robot: &mut Robot, around: f32, above: f32, at: Vec3, size: f32) {
    let camera = &mut robot.workspace().camera;
    camera.turn_to(around.to_radians(), -above.to_radians());
    camera.look_at(at, size);
    robot.wait(30);
}

/// The van and a figure that runs, as sprites beside the objects they are made from.
pub(super) fn sprites(robot: &mut Robot) -> Done {
    tool(
        robot,
        "sprite_set",
        json!({ "sprite": "Van", "object": "Van", "change":
            "(views: Some((sides: 24, heights: 4, highest: 90.0)), pixels_per_meter: 72, pixel_art: (pixels_per_meter: 20))" }),
    )?;
    tool(
        robot,
        "sprite_set",
        json!({ "sprite": "runner", "model": "models/figure.glb", "change":
            "(views: Some((sides: 16, heights: 2, highest: 50.0)), pixels_per_meter: 64, show: Animations([(animation: \"Run\", name: \"run\", pictures: 8)]))" }),
    )?;
    tool(
        robot,
        "objects_create",
        json!({ "objects": [
            { "name": "Sprite van", "prefab": VAN, "position": [2, 0, 0], "rotation": [0, 25, 0] },
            { "name": "Runner", "prefab": "sprites/runner.prefab.ron", "position": [5.5, 0, 1.5] },
        ]}),
    )
}

const TURNS: &str = "local Turns = {}

function Turns:update(delta)
    local turned = self.entity.rotation
    self.entity.rotation = vec(turned.x, turned.y + 40 * delta, turned.z)
end

return Turns
";

/// The same as a game for browsers, where both vans turn. On the roof of each lies a crate,
/// which sticks into the sprite as it does into the model. Play it with
/// `node web/fields.mjs <folder>/web <pictures>`.
pub fn web(robot: &mut Robot, folder: &Path) -> Done {
    scene(robot, folder)?;
    robot
        .workspace()
        .project
        .write("scripts/turns.lua", TURNS)?;
    sprites(robot)?;
    tool(
        robot,
        "objects_create",
        json!({ "objects": [
            { "name": "Camera", "position": [0, 4, 9], "rotation": [-22, 0, 0], "components": { "Camera": "()" } },
            { "kind": "Crate", "name": "Crate", "position": [-2, 1.6, 0] },
            { "kind": "Crate", "name": "Crate on the sprite", "position": [2, 1.6, 0] },
        ]}),
    )?;
    for name in ["Van", "Sprite van", "Runner"] {
        tool(
            robot,
            "object_change",
            json!({ "object": name, "scripts": ["scripts/turns.lua"] }),
        )?;
    }
    robot.workspace().save();
    let place = folder.join("web");
    std::fs::create_dir_all(&place).map_err(|error| error.to_string())?;
    let made = robot.workspace().export_to(Target::Web, &place)?;
    println!("{}: {}", made.program().display(), made.summary());
    Ok(())
}

/// With 1, 4 and 8 sides, chosen with the mouse. Each takes the place of the van, which is
/// then seen from several sides.
pub fn few_sides(robot: &mut Robot, folder: &Path) -> Done {
    scene(robot, folder)?;
    robot.workspace().grid = false;
    for sides in ["8 sides", "4 sides", "1 side"] {
        let van = find_by_name(&robot.workspace().document, "Van").ok_or("no van")?;
        robot.workspace().open_sprite_of(van);
        robot.finish_sprite()?;
        let choice = robot.spot(&format!("choice {sides}"))?;
        robot.click(choice);
        robot.finish_sprite()?;
        robot.wait(3);
        robot.save_picture(&folder.join(format!("{sides}-window.png")))?;
        let place = robot.spot("put in its place")?;
        robot.click(place);
        robot.finish_sprite()?;
        robot.wait(10);
        robot.workspace().close_sprite();
        robot.workspace().dialog = None;
        robot.workspace().selection.clear();
        for around in [0.0, 60.0, 115.0, 205.0] {
            look(robot, around, 15.0, Vec3::new(-3.0, 0.9, 0.5), 3.6);
            robot.save_picture(&folder.join(format!("{sides}-{around}.png")))?;
        }
        robot.workspace().undo();
        robot.wait(3);
    }
    Ok(())
}

pub fn tour(robot: &mut Robot, folder: &Path) -> Done {
    let mut number = 0;
    let mut save = |robot: &mut Robot, name: &str| {
        number += 1;
        robot.save_picture(&folder.join(format!("{number:02}-{name}.png")))
    };
    scene(robot, folder)?;
    // In the window, with the mouse.
    let van = find_by_name(&robot.workspace().document, "Van").ok_or("no van")?;
    robot.workspace().open_sprite_of(van);
    robot.finish_sprite()?;
    let fake = robot.spot("choice Fake 3D")?;
    robot.click(fake);
    robot.finish_sprite()?;
    robot.wait(3);
    save(robot, "window")?;
    let stage = robot.spot("view All")? + egui::vec2(200.0, 260.0);
    robot.drag(stage, stage + egui::vec2(180.0, 90.0));
    robot.wait(3);
    save(robot, "window-turned")?;
    for size in [(900, 600), (430, 800), (2560, 1300)] {
        robot.size = size;
        robot.wait(4);
        save(robot, &format!("window-{}", size.0))?;
    }
    robot.size = SIZE;
    robot.wait(3);
    robot.workspace().close_sprite();
    robot.workspace().dialog = None;

    sprites(robot)?;
    robot.workspace().selection.clear();
    robot.workspace().grid = false;
    let middle = Vec3::new(0.0, 0.9, 0.0);
    for (around, above) in [
        (0.0, 12.0),
        (50.0, 25.0),
        (140.0, 25.0),
        (180.0, 5.0),
        (-70.0, 45.0),
        (20.0, 80.0),
    ] {
        look(robot, around, above, middle, 3.6);
        save(robot, &format!("sun-{around}-{above}"))?;
    }
    // Small steps between two sides.
    for step in 0..4 {
        look(
            robot,
            40.0 + step as f32 * 5.0,
            20.0,
            Vec3::new(2.0, 0.9, 0.0),
            2.0,
        );
        save(robot, &format!("step-{step}"))?;
    }
    robot
        .workspace()
        .live
        .app
        .world
        .insert_resource(ArtStyle::PixelArt);
    look(robot, 50.0, 25.0, middle, 3.6);
    save(robot, "pixel-art")?;
    robot
        .workspace()
        .live
        .app
        .world
        .insert_resource(ArtStyle::Stylized);
    // Only half of the sides, the others are mirrored.
    tool(
        robot,
        "sprite_set",
        json!({ "sprite": "Van", "change":
            "(views: Some((sides: 24, heights: 4, highest: 90.0, mirrored: true)))" }),
    )?;
    for around in [60.0, 240.0] {
        look(robot, around, 20.0, middle, 3.6);
        save(robot, &format!("mirrored-{around}"))?;
    }
    // At night with a lamp between both.
    let sun = find_by_name(&robot.workspace().document, "Sun").ok_or("no sun")?;
    robot.workspace().document.remove(&[sun]);
    tool(
        robot,
        "objects_create",
        json!({ "objects": [{ "kind": "Point light", "name": "Lamp", "position": [0, 1.6, 2.4], "components": {
            "PointLight": "(color: (1.0, 0.7, 0.4), intensity: 30.0, range: 12.0)" } }]}),
    )?;
    look(robot, 20.0, 20.0, middle, 3.6);
    save(robot, "lamp")?;
    // As in old games, with hard steps from side to side. The rest stays as it is.
    let file = robot.workspace().project.path(VAN);
    let text = std::fs::read_to_string(file).map_err(|error| error.to_string())?;
    let views = text
        .split_once("\"SpriteViews\": ")
        .and_then(|(_, rest)| rest.split_once("smooth:true)"))
        .ok_or("no views in the prefab")?
        .0
        .replace("blend:0.6,size_steps:0", "blend:0.0,size_steps:6");
    tool(
        robot,
        "object_change",
        json!({ "object": "Sprite van", "components": { "SpriteViews": format!("{views}smooth:false)") } }),
    )?;
    for around in [35.0, 41.0, 50.0] {
        look(robot, around, 20.0, middle, 3.6);
        save(robot, &format!("steps-{around}"))?;
    }
    Ok(())
}
