//! Objects of a 3D scene that become sprites: the menus, the window with all
//! its choices, the sprite in the place of the object, and all of them in the
//! light of a lamp that moves.

use std::path::Path;

use real_engine::prelude::*;
use serde_json::{json, Value};

use super::{Robot, SIZE};
use crate::assistant::{call, State};
use crate::kinds::{crate_file, figure_file};
use crate::panels::find_by_name;
use crate::templates::{Game, Kind, Recipe};
use crate::workspace::Dialog;

type Done = Result<(), String>;

fn tool(robot: &mut Robot, name: &str, arguments: Value) -> Done {
    let state = &mut State::default();
    let answer = call(&mut robot.editor, state, name, &arguments);
    answer.map_err(|error| format!("{name}: {error}"))?;
    robot.wait(1);
    Ok(())
}

/// Things of every kind beside each other.
fn scene(robot: &mut Robot, folder: &Path) -> Done {
    let project = folder.join(format!("project-{}-flat", std::process::id()));
    let recipe = Recipe::new("Turn into 2D", Kind::ThreeD, Game::Empty);
    robot.editor.create(&project, &recipe);
    robot.wait(3);
    for (name, bytes) in [("figure", figure_file()), ("crate", crate_file(false))] {
        let file = format!("models/{name}.glb");
        robot.workspace().project.write(&file, bytes)?;
    }
    robot.workspace().refresh();
    let all = robot.workspace().document.ids().to_vec();
    robot.workspace().document.remove(&all);
    robot.workspace().project.write(
        "materials/paint.material.ron",
        "(color: (0.62, 0.12, 0.2, 1.0), params: (0.0, 0.45, 0.0, 0.0))",
    )?;
    robot.workspace().refresh();
    tool(
        robot,
        "objects_create",
        json!({ "objects": [
            { "kind": "Sun", "name": "Sun", "rotation": [-50, 30, 0] },
            { "kind": "Plane", "name": "Floor", "scale": [40, 1, 40] },
            { "kind": "Pickup", "name": "Pickup", "position": [-4.5, 0, 0], "rotation": [0, -90, 0],
              "scale": [0.8, 0.8, 0.8] },
            { "kind": "Tree", "name": "Tree", "position": [4.2, 0, -1] },
            { "kind": "Pirate ship", "name": "Ship", "position": [-3, 0, -16], "rotation": [0, -90, 0] },
            { "name": "Figure", "prefab": "models/figure.glb", "position": [-1, 0, 1], "rotation": [0, 180, 0] },
            { "kind": "Cube", "name": "Painted box", "position": [0.6, 0.5, 0], "rotation": [0, 30, 0],
              "scale": [0.7, 1, 0.7], "components": {
                "MeshRenderer": "(mesh: \"cube\", material: \"materials/paint.material.ron\")" } },
            { "name": "Loaded crate", "prefab": "models/crate.glb", "position": [2, 0, 0.6], "rotation": [0, 20, 0] },
            { "kind": "Sphere", "name": "Fruit", "parent": "Loaded crate", "position": [0.1, 0.74, 0], "scale": [0.5, 0.5, 0.5],
              "components": { "PointLight": "(intensity: 3.0)" } },
        ]}),
    )?;
    robot.workspace().save();
    let camera = &mut robot.workspace().camera;
    camera.turn_to(0.0, -0.12);
    camera.look_at(Vec3::new(0.0, 1.4, 0.0), 3.6);
    robot.wait(30);
    Ok(())
}

pub fn tour(robot: &mut Robot, folder: &Path) -> Done {
    let mut number = 0;
    let mut save = |robot: &mut Robot, name: &str| {
        number += 1;
        robot.save_picture(&folder.join(format!("{number:02}-{name}.png")))
    };
    scene(robot, folder)?;
    save(robot, "scene")?;

    // The menu in the hierarchy.
    let row = robot.spot("row Pickup")?;
    robot.right_click(row);
    robot.wait(20);
    save(robot, "menu-hierarchy")?;
    let flat = robot.spot("turn into 2D")?;
    robot.click(flat);
    robot.finish_sprite()?;
    robot.wait(3);
    save(robot, "pickup")?;
    let place = robot.spot("put in its place")?;
    robot.click(place);
    robot.wait(4);
    save(robot, "pickup-in-its-place")?;
    robot.workspace().close_sprite();
    robot.workspace().dialog = None;
    robot.wait(20);
    save(robot, "scene-with-sprite")?;
    robot.workspace().undo();
    robot.wait(20);
    save(robot, "undone")?;

    // The menu in the scene.
    let screen = {
        let workspace = robot.workspace();
        workspace.camera.screen(workspace.view_rect)
    };
    let at = screen.project(Vec3::new(0.6, 0.6, 0.35));
    robot.right_click(at.ok_or("the box is not in the picture")?);
    robot.wait(20);
    save(robot, "menu-scene")?;
    let flat = robot.spot("turn into 2D")?;
    robot.click(flat);
    robot.finish_sprite()?;
    robot.wait(3);
    save(robot, "painted-box")?;
    robot.workspace().close_sprite();
    robot.workspace().dialog = None;

    // The figure to all sides, in the colors of an old computer.
    let figure = find_by_name(&robot.workspace().document, "Figure").ok_or("no figure")?;
    robot.workspace().select(figure, false);
    robot.workspace().open_sprite(None);
    robot.wait(20);
    save(robot, "choose")?;
    // In a 2D project, where scripts choose the side. In 3D, the camera does.
    robot.workspace().project.settings.two_d = true;
    robot.workspace().open_sprite_of(figure);
    robot.finish_sprite()?;
    let eight = robot.spot("choice 8 sides")?;
    robot.click(eight);
    robot.finish_sprite()?;
    robot.wait(3);
    let way = robot.spot("way up right")?;
    robot.click(way);
    robot.wait(3);
    save(robot, "eight-sides")?;
    // The left sides are the right ones, mirrored.
    let mirrored = robot.spot("mirrored views")?;
    robot.click(mirrored);
    robot.finish_sprite()?;
    for way in ["up left", "up right"] {
        let button = robot.spot(&format!("way {way}"))?;
        robot.click(button);
        robot.wait(3);
        save(robot, &format!("mirrored-{}", way.replace(' ', "-")))?;
    }
    for size in [(1600, 900), (900, 600), (430, 800), (2560, 1300)] {
        robot.size = size;
        robot.wait(4);
        save(robot, &format!("sides-{}", size.0))?;
        // Down to the settings of the pixel art.
        let below = robot.spot("seen Above")?;
        for _ in 0..14 {
            robot.scroll(below, 6.0);
        }
        save(robot, &format!("pixels-{}", size.0))?;
        let palette = robot.spot("palette")?;
        robot.click(palette);
        robot.wait(20);
        save(robot, &format!("palettes-{}", size.0))?;
        robot.click(palette);
        robot.wait(10);
        for _ in 0..14 {
            robot.scroll(below, -6.0);
        }
    }
    robot.size = SIZE;
    let below = robot.spot("seen Above")?;
    for _ in 0..14 {
        robot.scroll(below, 6.0);
    }
    for (list, entry) in [("palette", "palette PICO-8"), ("mix colors", "mix Pattern")] {
        let list = robot.spot(list)?;
        robot.click(list);
        robot.wait(10);
        let entry = robot.spot(entry)?;
        robot.click(entry);
        robot.wait(10);
    }
    robot.finish_sprite()?;
    robot.wait(3);
    let pixels = robot.spot("view Pixel art")?;
    robot.click(pixels);
    robot.wait(5);
    save(robot, "pico")?;
    robot.workspace().close_sprite();
    robot.workspace().dialog = None;
    lamps(robot, folder)
}

/// Every object as a smooth sprite and in pixel art, with a lamp at three
/// places.
fn lamps(robot: &mut Robot, folder: &Path) -> Done {
    let all = [
        ("Pickup", -7.6),
        ("Figure", -4.6),
        ("Painted box", -2.9),
        ("Loaded crate", -1.0),
        ("Tree", 1.6),
        ("Ship", 80.0),
    ];
    let mut objects = vec![
        json!({ "kind": "Sprite", "name": "Wall", "position": [0, 0, -5], "components": {
            "Sprite": "(size: (300, 120), color: (0.10, 0.12, 0.16, 1.0))" }}),
        json!({ "kind": "Surroundings (2D)", "name": "Night", "components": {
            "Light2d": "(kind: Surroundings, color: (0.10, 0.12, 0.20))" }}),
        json!({ "kind": "Lamp (2D)", "name": "Lamp", "position": [0, 0, 1], "components": {
            "Light2d": "(color: (1.0, 0.8, 0.55), intensity: 2.0, range: 9.0)" }}),
        json!({ "kind": "Lamp (2D)", "name": "Lamp below", "position": [0, 0, 1], "components": {
            "Light2d": "(color: (1.0, 0.8, 0.55), intensity: 2.0, range: 9.0)" }}),
        json!({ "kind": "Sprite", "name": "Line", "position": [0, -0.02, -1], "components": {
            "Sprite": "(size: (300, 0.04), unlit: true)" }}),
        json!({ "kind": "Sprite", "name": "Line", "position": [0, -6.02, -1], "components": {
            "Sprite": "(size: (300, 0.04), unlit: true)" }}),
    ];
    for (name, x) in all {
        let file = format!("2d {}", name.to_lowercase());
        tool(
            robot,
            "sprite_set",
            json!({ "sprite": file, "object": name, "change": "(show: Still, height: 0.0)" }),
        )?;
        let made = robot.workspace().known_sprites();
        let made = made.get(&format!("sprites/{file}.sprite.ron"));
        made.ok_or_else(|| format!("no recipe for {name}"))?;
        let prefab = format!("sprites/{file}.prefab.ron");
        let text = std::fs::read_to_string(robot.workspace().project.path(&prefab))
            .map_err(|error| error.to_string())?;
        // Pixel art is the same prefab with the other image.
        let pixel = format!("sprites/{file} pixel.prefab.ron");
        let text = text.replace(&format!("{file}.png"), &format!("{file}_pixel.png"));
        robot.workspace().project.write(&pixel, text.as_str())?;
        robot.workspace().refresh();
        // Their lowest pixel that can be seen stands on the line. The ship is
        // so large that its versions are beside each other.
        let large = name == "Ship";
        let places = [(prefab, "", x, 0.0), (pixel, "_pixel", x, -6.0)];
        for (prefab, look, x, y) in places {
            let (x, y) = match large && y < 0.0 {
                true => (x + 34.0, 0.0),
                false => (x, y),
            };
            let image = robot
                .workspace()
                .project
                .path(&format!("images/{file}{look}.png"));
            let y = y + feet(&image, &text)?;
            objects.push(json!({ "name": file, "prefab": prefab, "position": [x, y, 0] }));
        }
    }
    robot.workspace().save();
    tool(
        robot,
        "scene_new",
        json!({ "name": "lamps", "unsaved": "discard" }),
    )?;
    robot.wait(3);
    let old = robot.workspace().document.ids().to_vec();
    robot.workspace().document.remove(&old);
    tool(robot, "objects_create", json!({ "objects": objects }))?;
    robot.workspace().camera.two_d = true;
    robot.workspace().selection.clear();
    robot.workspace().dialog = None::<Dialog>;
    let shots = [
        (
            "lamp",
            Vec3::new(-2.0, -1.6, 0.0),
            3.6,
            [-9.5, 0.0, 5.0],
            1.0,
        ),
        (
            "ship",
            Vec3::new(97.0, 9.0, 0.0),
            11.0,
            [66.0, 97.0, 128.0],
            5.0,
        ),
    ];
    for (shot, center, radius, places, large) in shots {
        robot.workspace().camera.look_at(center, radius);
        for (name, x) in ["left", "middle", "right"].into_iter().zip(places) {
            for (lamp, y) in [("Lamp", 3.0 * large), ("Lamp below", -3.0)] {
                let id = find_by_name(&robot.workspace().document, lamp).ok_or("no lamp")?;
                robot.workspace().document.edit(id, |node| {
                    let light = format!(
                        "(color: (1.0, 0.8, 0.55), intensity: 2.0, range: {:.1})",
                        9.0 * large
                    );
                    if let Ok(light) = real_scene::RawValue::from_boxed_ron(light.into()) {
                        node.components.insert("Light2d".into(), light);
                    }
                    node.set_transform(&Transform::from_xyz(x, y, large));
                });
            }
            robot.wait(15);
            robot.save_picture(&folder.join(format!("{shot}-{name}.png")))?;
        }
    }
    Ok(())
}

/// How far the middle of a sprite is above its lowest pixel that can be seen.
fn feet(image: &Path, prefab: &str) -> Result<f32, String> {
    let size = prefab
        .split("size:(")
        .nth(1)
        .and_then(|rest| rest.split([',', ')']).nth(1));
    let height: f32 = size
        .and_then(|high| high.trim().parse().ok())
        .ok_or("no size")?;
    let image = image::open(image)
        .map_err(|error| error.to_string())?
        .into_rgba8();
    let seen = image
        .enumerate_pixels()
        .filter(|(_, _, pixel)| pixel.0[3] > 40);
    let last = seen
        .map(|(_, y, _)| y + 1)
        .max()
        .ok_or("an empty picture")?;
    Ok((last as f32 / image.height() as f32 - 0.5) * height)
}
