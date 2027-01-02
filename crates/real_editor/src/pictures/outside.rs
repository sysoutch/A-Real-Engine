//! Pictures of exports, and those for the website.

use super::hub::SETTLE;
use super::Robot;
use crate::export::{Exporting, Target};
use crate::panels::find_by_name;
use crate::scripts::ScriptLanguage;
use crate::templates::{Finished, Game, Kind, Language, Platform, Recipe};
use crate::workspace::{Action, Dialog, Tab};
use egui::Pos2;
use real_engine::prelude::Vec3;
use real_runtime::AssetKind;
use std::path::Path;

/// The File menu, and what the editor shows after an export: one that worked,
/// one with everything there is to say, and one that did not work.
pub(super) fn export_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let project = folder.join(format!("project-{}-export", std::process::id()));
    robot
        .editor
        .create(&project, &Recipe::new("Boxes", Kind::ThreeD, Game::Empty));
    robot.wait(3);
    let menu = robot.spot("menu File")?;
    robot.click(menu);
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("export-1-menu.png"))?;
    robot.click(Pos2::new(900.0, 600.0));
    robot.wait(2);

    robot.workspace().dialog = Some(Dialog::Export);
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("export-1-choice.png"))?;

    // With JavaScript, there is one more choice, and three.js turns it on.
    let page = "import * as THREE from \"three\";\n";
    let page_file = "scripts/page.js";
    robot.workspace().project.write(page_file, page)?;
    robot.workspace().refresh();
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("export-1-javascript.png"))?;
    robot.workspace().set_fast_javascript(false);
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("export-1-javascript-off.png"))?;
    robot.workspace().set_fast_javascript(true);

    robot.workspace().dialog = None;
    robot.workspace().exporting = Some(Exporting::pretend(14_300_000, 38_100_000));
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("export-1-download.png"))?;
    robot.workspace().exporting = None;

    let web = folder.join("exported page");
    let result = robot.workspace().export_to(Target::Web, &web);
    robot.workspace().dialog = Some(Dialog::Exported(Box::new(result)));
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("export-2-web.png"))?;

    let linux = folder.join("exported for linux");
    let result = robot.workspace().export_to(Target::Linux, &linux);
    robot.workspace().dialog = Some(Dialog::Exported(Box::new(result)));
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("export-2-linux.png"))?;

    let to = folder.join("exported game");
    let result = robot.workspace().export_to(Target::HERE, &to);
    robot.workspace().dialog = Some(Dialog::Exported(Box::new(result)));
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("export-2-done.png"))?;

    robot.workspace().run(Action::Create("Cube", None));
    robot
        .workspace()
        .new_script("spinner", None, ScriptLanguage::CSharp);
    robot.workspace().refresh();
    let result = robot.workspace().export_to(Target::HERE, &to);
    robot.workspace().dialog = Some(Dialog::Exported(Box::new(result)));
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("export-3-notes.png"))?;

    robot.workspace().project.settings.main_scene = "scenes/gone.scene.ron".into();
    let result = robot.workspace().export_to(Target::HERE, &to);
    robot.workspace().dialog = Some(Dialog::Exported(Box::new(result)));
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("export-4-failed.png"))
}

/// Exports a new project of every game type for browsers, for
/// `web/check_export.mjs` to play them.
pub(super) fn web_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let made = folder.join(format!("projects-{}", std::process::id()));
    let mut done = Vec::new();
    for mut recipe in Recipe::all(Platform::Desktop) {
        if done.contains(&(recipe.kind, recipe.game)) {
            continue;
        }
        done.push((recipe.kind, recipe.game));
        recipe.platforms = vec![Platform::Web, Platform::Mobile];
        let name = recipe.slug();
        robot.editor.create(&made.join(&name), &recipe);
        robot.wait(3);
        let to = folder.join(&name);
        robot.workspace().export_to(Target::Web, &to)?;
    }
    std::fs::remove_dir_all(&made).map_err(|error| error.to_string())
}

/// The pictures of the editor on the website, with Coin rush in it.
/// The page shows parts of them.
pub(super) fn website_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    robot.size = (1440, 860);
    robot.scale = 1.5;
    let new = robot.hub_spot("new project")?;
    robot.click(new);
    let mut recipe = Recipe::new("Space shooter", Kind::ThreeD, Game::Shooter);
    recipe.platforms = vec![Platform::Desktop];
    robot.editor.hub.choose(recipe);
    // Not the folder of whoever takes the picture.
    robot.editor.hub.place = r"C:\Games".into();
    robot.point(Pos2::ZERO);
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("hub.png"))?;
    // High enough for the whole sidebar, with the languages at its end.
    let usual = robot.size;
    robot.size = (usual.0, 1180);
    let mut recipe = Recipe::new("Space shooter", Kind::ThreeD, Game::Shooter);
    recipe.language = Language::CSharp;
    robot.editor.hub.choose(recipe);
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("languages.png"))?;
    robot.size = usual;
    let landscape = Recipe::of_finished("My landscape", Finished::Landscape);
    robot.editor.hub.choose(landscape);
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("finished-games.png"))?;

    // A copy, so that nothing here can change the game.
    let project = folder.join(format!("project-{}", std::process::id()));
    copy_folder(Path::new("games/coin_rush"), &project).map_err(|error| error.to_string())?;
    robot.editor.open(&project);
    robot.wait(3);
    let workspace = robot.workspace();
    let camera = &mut workspace.camera;
    camera.turn_to(0.5, -0.5);
    camera.look_at(Vec3::new(1.0, 0.0, 1.5), 7.2);
    let player = find_by_name(&workspace.document, "Player").ok_or("no player")?;
    workspace.select(player, false);
    robot.show_models(folder)?;
    robot.wait(120);
    robot.save_picture(&folder.join("editor.png"))?;

    let pause = find_by_name(&robot.workspace().document, "Pause").ok_or("no pause")?;
    robot.workspace().select(pause, false);
    robot.workspace().show = Some(Tab::Game);
    robot.wait(5);
    robot.click_icon()?;
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("icon-picker.png"))?;

    // Made by hand in the editor: a bush, and grass with other flowers.
    robot.point(Pos2::ZERO);
    let flat = folder.join(format!("project-{}-meadow", std::process::id()));
    let recipe = Recipe::new("Meadow", Kind::ThreeD, Game::Empty);
    robot.editor.create(&flat, &recipe);
    robot.wait(3);
    for name in ["Box", "Box", "Ball"] {
        let found = find_by_name(&robot.workspace().document, name).ok_or("no box")?;
        robot.workspace().select(found, false);
        robot.workspace().run(Action::Delete);
    }
    robot.workspace().run(Action::Create("Bush", None));
    robot.wait(30);
    robot.save_picture(&folder.join("bush.png"))?;
    robot.workspace().run(Action::Create("Grass", None));
    let grass = robot.workspace().selection[0];
    let material = robot.workspace().new_material(Some("grass"));
    let workspace = robot.workspace();
    workspace.drop_asset(AssetKind::Material, &material, Vec3::ZERO, Some(grass));
    workspace.material = Some(material);
    robot.wait(5);
    let workspace = robot.workspace();
    if let Some(name) = &workspace.material {
        let mut file = (*workspace.document.materials[name]).clone();
        let names = real_runtime::MaterialFile::extra_names(file.surface);
        let flowers = names.iter().position(|(name, _)| *name == "Flowers");
        file.extra[flowers.ok_or("no flowers")?] = 3.0;
        let file = std::sync::Arc::new(file);
        workspace.document.materials.insert(name.clone(), file);
    }
    let camera = &mut robot.workspace().camera;
    camera.look_at(Vec3::new(0.0, 0.3, 0.0), 1.2);
    robot.wait(30);
    robot.save_picture(&folder.join("flowers.png"))?;

    // Every kind of path edge, with grass in tufts next to them.
    let workspace = robot.workspace();
    workspace.select(grass, false);
    workspace.run(Action::Delete);
    let bush = find_by_name(&workspace.document, "Bush").ok_or("no bush")?;
    workspace.select(bush, false);
    workspace.run(Action::Delete);
    let edges = crate::objects::TEMPLATES
        .iter()
        .filter(|template| template.group == crate::objects::PATH_EDGES);
    for (index, edge) in edges.enumerate() {
        workspace.run(Action::Create(edge.name, None));
        let id = workspace.selection[0];
        let (row, column) = ((index / 3) as f32, (index % 3) as f32);
        workspace.document.edit(id, |node| {
            let mut transform = node.transform().unwrap_or_default();
            transform.translation = Vec3::new(column * 4.0 - 4.0, 0.0, row * 2.2 - 1.1);
            // The path lies between the two rows.
            transform.rotation =
                real_engine::prelude::Quat::from_rotation_y(row * std::f32::consts::PI);
            node.set_transform(&transform);
        });
    }
    workspace.run(Action::Create("Grass tufts", None));
    let id = workspace.selection[0];
    workspace.document.edit(id, |node| {
        let mut transform = node.transform().unwrap_or_default();
        transform.translation.z = -4.4;
        node.set_transform(&transform);
    });
    workspace.camera.look_at(Vec3::new(0.0, 0.2, -0.4), 5.5);
    robot.wait(30);
    robot.save_picture(&folder.join("path-edges.png"))?;

    // A path from three pieces with a railway on it, and what its material
    // offers.
    let workspace = robot.workspace();
    workspace.run(Action::SelectAll);
    for id in workspace.selection.clone() {
        let keep = workspace.document.get(id).is_none_or(|node| {
            node.components.contains_key("Camera")
                || node.components.contains_key("DirectionalLight")
        });
        if !keep {
            workspace.select(id, false);
            workspace.run(Action::Delete);
        }
    }
    let mut tile = None;
    for (name, x, z) in [
        ("Straight path", -8.0, 0.0),
        ("Path crossing", 0.0, 0.0),
        ("Path bend", 8.0, 0.0),
        ("Railway track", -8.0, 0.0),
        ("Railway bend", 8.0, 0.0),
    ] {
        workspace.run(Action::Create(name, None));
        let id = workspace.selection[0];
        workspace.document.edit(id, |node| {
            let mut transform = node.transform().unwrap_or_default();
            transform.translation = Vec3::new(x, 0.0, z);
            node.set_transform(&transform);
        });
        if name == "Path crossing" {
            tile = Some(id);
        }
    }
    let material = robot.workspace().new_material(Some("path crossing"));
    let workspace = robot.workspace();
    workspace.drop_asset(AssetKind::Material, &material, Vec3::ZERO, tile);
    workspace.material = Some(material);
    workspace.camera.look_at(Vec3::new(0.0, 0.0, 0.5), 7.5);
    robot.wait(30);
    robot.save_picture(&folder.join("paths.png"))?;
    assistant_picture(robot, folder)
}

/// Where the assistant's campfire stands in Coin rush: on the free grass
/// near the jetty.
pub(super) const CAMPFIRE: [f32; 3] = [5.6, 0.0, 5.4];

/// How far the stones around it lie from its middle, in meters.
pub(super) const STONE_RING: f32 = 0.85;

/// Coin rush after an assistant was asked for a campfire by the jetty. The
/// objects come from the same tool an assistant calls, so the new objects
/// are selected and the bar at the top says what was done.
pub(super) fn assistant_picture(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    use serde_json::json;
    robot.size = (1440, 860);
    robot.scale = 1.5;
    let project = folder.join(format!("project-{}-assistant", std::process::id()));
    copy_folder(Path::new("games/coin_rush"), &project).map_err(|error| error.to_string())?;
    robot.editor.open(&project);
    robot.wait(3);
    let [x, y, z] = CAMPFIRE;
    let stone = |angle: f32, size: f32| {
        let (sin, cos) = angle.to_radians().sin_cos();
        json!({
            "prefab": "models/rock.glb", "name": "Fire stone",
            "position": [x + cos * STONE_RING, y - 0.12, z + sin * STONE_RING],
            "rotation": [0.0, angle * 2.0, 0.0], "scale": size,
        })
    };
    let objects = json!([
        {"effect": "fire", "name": "Campfire", "position": [x, y + 0.15, z], "scale": 1.7},
        {"kind": "Point light", "name": "Firelight", "position": [x, y + 2.2, z]},
        stone(10.0, 0.42), stone(82.0, 0.36), stone(154.0, 0.44), stone(226.0, 0.38), stone(298.0, 0.41),
        {"kind": "Bush", "position": [x + 1.9, y, z - 1.1], "scale": 0.9},
        {"kind": "Bush", "position": [x + 0.9, y, z + 2.0], "scale": 0.65},
        // The last one carries the handles, so it stands away from the fire.
        {"kind": "Bush", "position": [x - 2.2, y, z - 1.0], "scale": 0.8},
    ]);
    let mut state = crate::assistant::State::default();
    let arguments = json!({ "objects": objects });
    let outcome =
        crate::assistant::call(&mut robot.editor, &mut state, "objects_create", &arguments)?;
    let crate::assistant::Outcome::Done(made) = outcome else {
        return Err("objects_create answered with something else than text".into());
    };
    let camera = &mut robot.workspace().camera;
    camera.turn_to(0.35, -0.5);
    camera.look_at(Vec3::new(x - 0.4, 0.5, z), 3.3);
    robot.show_models(folder)?;
    // Until the fire burns.
    robot.wait(120);
    // The bar shows a line for a few seconds only, and the frames above took longer.
    crate::assistant::note(&made);
    robot.wait(2);
    robot.save_picture(&folder.join("assistant.png"))
}

pub(super) fn copy_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}
