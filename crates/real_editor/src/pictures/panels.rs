//! Pictures of the panels of a project, of its prefabs and shaders, and of ready-made parts.

use super::hub::SETTLE;
use super::outside::copy_folder;
use super::{Robot, SIZE};
use crate::panels::find_by_name;
use crate::parts::Shown;
use crate::scripts::ScriptLanguage;
use crate::templates::{Game, Kind, Recipe};
use crate::workspace::{Action, Dialog, Tab};
use egui::Pos2;
use real_engine::prelude::Vec3;
use real_runtime::AssetKind;
use std::path::Path;

/// Editing a prefab: from a copy in the scene, alone, one inside of another,
/// one with an interface, and what is asked when leaving.
pub(super) fn prefab_tour(
    robot: &mut Robot,
    folder: &Path,
    sizes: &[(u32, u32)],
) -> Result<(), String> {
    use serde_json::json;
    let project = folder.join(format!("project-{}-prefab", std::process::id()));
    copy_folder(Path::new("games/coin_rush"), &project).map_err(|error| error.to_string())?;
    robot.editor.open(&project);
    robot.wait(3);
    let call = |robot: &mut Robot, tool: &str, arguments: serde_json::Value| {
        let mut state = crate::assistant::State::default();
        crate::assistant::call(&mut robot.editor, &mut state, tool, &arguments).map(|_| ())
    };
    let long = "a wooden crate with a very long name";
    call(
        robot,
        "objects_create",
        json!({ "objects": [
            { "name": "Stall" },
            { "kind": "Cube", "name": "Table", "parent": "Stall", "position": [0, 0.5, 0], "scale": [2, 0.2, 1] },
            { "prefab": "models/rock.glb", "name": "Rock", "parent": "Stall", "position": [1.6, 0, 0] },
            { "name": long, "parent": "Stall", "position": [0, 1, 0] },
            { "kind": "Cube", "name": "Box", "parent": long },
            { "kind": "Panel", "name": "Badge" },
            { "kind": "Text", "name": "Words", "parent": "Badge" },
        ]}),
    )?;
    for object in [long, "Stall", "Badge"] {
        call(robot, "prefab_make", json!({ "object": object }))?;
    }
    let (stall, inner) = (
        "prefabs/Stall.prefab.ron",
        format!("prefabs/{long}.prefab.ron"),
    );
    call(
        robot,
        "objects_duplicate",
        json!({ "objects": ["Stall"], "offset": [4, 0, 0] }),
    )?;
    robot.workspace().save();
    for &(width, height) in sizes {
        robot.size = (width, height);
        robot.editor.open(&project);
        robot.wait(2);
        let name = |what: &str| folder.join(format!("{width}-{what}.png"));
        let copy = find_by_name(&robot.workspace().document, "Stall").ok_or("no stall")?;
        robot.workspace().select(copy, false);
        robot.workspace().run(Action::Focus);
        robot.show_folder(AssetKind::Prefab, folder)?;
        robot.save_picture(&name("1-copy"))?;
        let edit = robot.spot("edit prefab")?;
        robot.click(edit);
        robot.show_folder(AssetKind::Prefab, folder)?;
        robot.save_picture(&name("2-editing"))?;
        let row = robot.spot("row Table")?;
        robot.click(row);
        robot.workspace().run(Action::Duplicate);
        robot.wait(10);
        robot.save_picture(&name("3-changed"))?;
        robot.workspace().open_prefab(&inner)?;
        robot.workspace().selection.clear();
        robot.wait(10);
        robot.save_picture(&name("4-inner"))?;
        let back = robot.spot("leave prefab")?;
        robot.click(back);
        let back = robot.spot("leave prefab")?;
        robot.click(back);
        robot.wait(SETTLE);
        robot.save_picture(&name("5-leaving"))?;
        robot.workspace().dialog = None;
        robot
            .workspace()
            .go_without_saving(crate::workspace::Next::Back);
        robot.workspace().open_prefab("prefabs/Badge.prefab.ron")?;
        robot.wait(10);
        robot.save_picture(&name("6-interface"))?;
        robot.workspace().close_prefab();
        robot.workspace().open_prefab(stall)?;
        robot.workspace().show = Some(Tab::Game);
        robot.wait(10);
        robot.save_picture(&name("7-game"))?;
        robot.workspace().close_prefab();
        robot.wait(2);
        for spot in ["row Stall", "asset prefabs/Stall.prefab.ron"] {
            let at = robot.spot(spot)?;
            robot.right_click(at);
            robot.wait(8);
            let what = if spot.starts_with("row") {
                "8-row-menu"
            } else {
                "9-file-menu"
            };
            robot.save_picture(&name(what))?;
            robot.workspace().selection.clear();
            robot.click(Pos2::new(width as f32 * 0.5, 4.0));
            robot.wait(3);
        }
    }
    Ok(())
}

pub(super) const PANEL_SIZES: [(u32, u32); 4] =
    [(900, 600), (1280, 720), (1920, 1080), (2560, 1440)];

/// Every panel, menu and dialog with a real game in them, in windows from small
/// to large.
pub(super) fn panels_tour(
    robot: &mut Robot,
    folder: &Path,
    sizes: &[(u32, u32)],
) -> Result<(), String> {
    let project = folder.join(format!("project-{}-panels", std::process::id()));
    copy_folder(Path::new("games/coin_rush"), &project).map_err(|error| error.to_string())?;
    robot.editor.open(&project);
    robot.wait(3);
    for &(width, height) in sizes {
        robot.size = (width, height);
        // As if the project had been opened in a window of this size.
        robot.editor.open(&project);
        robot.wait(2);
        let camera = &mut robot.workspace().camera;
        camera.turn_to(0.5, -0.5);
        camera.look_at(Vec3::new(1.0, 0.0, 1.5), 7.2);
        let player = find_by_name(&robot.workspace().document, "Player").ok_or("no player")?;
        let coin = find_by_name(&robot.workspace().document, "Coin").ok_or("no coin")?;
        let name = |what: &str| folder.join(format!("{width}-{what}.png"));
        robot.workspace().select(player, false);
        robot.workspace().content.folder = None;
        robot.workspace().show = Some(Tab::Scene);
        robot.wait(10);
        robot.save_picture(&name("1-folders"))?;
        for (number, kind) in [(2, AssetKind::Model), (3, AssetKind::Material)] {
            robot.workspace().select(coin, false);
            robot.show_folder(kind, folder)?;
            robot.save_picture(&name(&format!("{number}-{kind:?}")))?;
        }
        robot.workspace().material = Some("materials/grass.material.ron".into());
        robot.workspace().content.folder = Some(AssetKind::Script);
        robot.wait(5);
        robot.save_picture(&name("4-material-and-scripts"))?;
        robot.workspace().material = None;
        robot.workspace().selection.clear();
        robot.workspace().content.folder = Some(AssetKind::Image);
        robot.workspace().show = Some(Tab::Game);
        robot.wait(5);
        robot.save_picture(&name("5-scene-settings-and-game"))?;
        // The project's settings are at the end of the same panel.
        let inspector = Pos2::new(width as f32 - 150.0, height as f32 * 0.5);
        robot.scroll(inspector, 400.0);
        robot.wait(20);
        robot.save_picture(&name("5-project-settings"))?;
        robot.scroll(inspector, -400.0);
        robot.workspace().content.folder = Some(AssetKind::Sound);
        robot.workspace().start();
        robot.wait(60);
        robot.save_picture(&name("6-playing"))?;
        robot.workspace().stop();
        log::error!("scripts/player.lua:12: a made-up error, long enough to need more than one line in a small window: attempt to index a nil value (field 'velocity')");
        log::warn!("a made-up warning");
        log::info!("a made-up message");
        robot.workspace().show = Some(Tab::Console);
        robot.wait(5);
        robot.save_picture(&name("7-console"))?;
        robot.workspace().show = Some(Tab::Assets);
        for dialog in ["unsaved", "script", "script-csharp", "scene"] {
            robot.workspace().dialog = Some(match dialog {
                "unsaved" => Dialog::Unsaved(crate::workspace::Next::Quit),
                "script" => Dialog::NewScript("new script".into(), None, ScriptLanguage::Lua),
                "script-csharp" => {
                    Dialog::NewScript("new script".into(), None, ScriptLanguage::CSharp)
                }
                _ => Dialog::NewScene("scene".into(), None),
            });
            robot.wait(SETTLE);
            robot.save_picture(&name(&format!("8-dialog-{dialog}")))?;
        }
        robot.workspace().dialog = None;
        for menu in ["File", "Edit", "Create"] {
            let at = robot.spot(&format!("menu {menu}"))?;
            robot.click(at);
            robot.wait(8);
            robot.save_picture(&name(&format!("9-menu-{menu}")))?;
            robot.click(at);
            robot.wait(3);
        }
    }
    Ok(())
}

/// Everything about shader files: the material with one, without one and with a
/// broken one, values of a single object, the files, and the window for a new one.
pub(super) fn shaders_tour(
    robot: &mut Robot,
    folder: &Path,
    sizes: &[(u32, u32)],
) -> Result<(), String> {
    let project = folder.join(format!("project-{}-shaders", std::process::id()));
    copy_folder(Path::new("games/custom_shaders"), &project).map_err(|error| error.to_string())?;
    robot.editor.open(&project);
    robot.wait(3);
    let glass = "shaders/glass.wgsl";
    let good = std::fs::read_to_string(project.join(glass)).map_err(|error| error.to_string())?;
    for &(width, height) in sizes {
        robot.size = (width, height);
        robot.editor.open(&project);
        robot.wait(3);
        let name = |what: &str| folder.join(format!("{width}-{what}.png"));
        robot.workspace().show = Some(Tab::Scene);
        robot.workspace().camera.turn_to(0.0, -0.1);
        let middle = Vec3::new(0.2, 1.6, 0.0);
        robot.workspace().camera.look_at(middle, 2.6);
        robot.show_folder(AssetKind::Shader, folder)?;
        for (number, material) in [(1, "liquid"), (2, "rippled_glass"), (3, "wood")] {
            robot.workspace().material = Some(format!("materials/{material}.material.ron"));
            robot.wait(5);
            robot.save_picture(&name(&format!("{number}-{material}")))?;
        }
        robot.workspace().material = None;
        let liquid = find_by_name(&robot.workspace().document, "Liquid").ok_or("no liquid")?;
        robot.workspace().select(liquid, false);
        let values = r#"{"fill": 0.3, "liquid": (0.1, 0.3, 0.9, 1.0)}"#;
        let values = ron::value::RawValue::from_ron(values).map_err(|error| error.to_string())?;
        robot.workspace().document.edit(liquid, |node| {
            node.components
                .insert("ShaderValues".into(), values.to_owned());
        });
        robot.wait(5);
        robot.save_picture(&name("4-object"))?;
        // The mistake shows in the scene, the inspector, the files and the console.
        let broken = good.replace("out.alpha", "out.alhpa");
        robot.workspace().project.write(glass, broken)?;
        robot.workspace().refresh();
        robot.workspace().material = Some("materials/rippled_glass.material.ron".into());
        robot.show_folder(AssetKind::Shader, folder)?;
        robot.save_picture(&name("5-mistake"))?;
        robot.workspace().show = Some(Tab::Console);
        robot.wait(5);
        robot.save_picture(&name("6-console"))?;
        robot.workspace().show = Some(Tab::Assets);
        robot.workspace().project.write(glass, &good)?;
        robot.workspace().refresh();
        robot.workspace().dialog = Some(Dialog::NewShader("new shader".into(), None));
        robot.wait(SETTLE);
        robot.save_picture(&name("7-dialog"))?;
        robot.workspace().dialog = None;
        robot.show_folder(AssetKind::Material, folder)?;
        robot.save_picture(&name("8-materials"))?;
    }
    Ok(())
}

/// A world made of letters, a figure in it, and the two kinds of new letters.
pub(super) fn letters_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let project = folder.join(format!("letters-{}", std::process::id()));
    copy_folder(Path::new("games/glyph_mine"), &project).map_err(|error| error.to_string())?;
    robot.editor.open(&project);
    robot.wait(5);
    let hero = find_by_name(&robot.workspace().document, "Hero").ok_or("no hero")?;
    robot.workspace().select(hero, false);
    robot.workspace().run(Action::Focus);
    robot.wait(5);
    robot.save_picture(&folder.join("letters-game.png"))?;
    robot.editor.create(
        &folder.join(format!("letters-new-{}", std::process::id())),
        &Recipe::new("Letters", Kind::TwoD, Game::Empty),
    );
    robot.wait(3);
    for (kind, picture) in [
        ("Text (2D)", "letters-text.png"),
        ("Letter picture", "letters-picture.png"),
    ] {
        robot.workspace().run(Action::Create(kind, None));
        robot.workspace().run(Action::Focus);
        robot.wait(5);
        robot.save_picture(&folder.join(picture))?;
    }
    Ok(())
}

/// The tab with ready-made parts of an interface, its themes and a part that
/// was placed, at several sizes of the window.
pub(super) fn parts_tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let made = folder.join(format!("projects-{}", std::process::id()));
    let recipe = Recipe::new("Parts", Kind::ThreeD, Game::Empty);
    robot.editor.create(&made.join("Parts"), &recipe);
    robot.wait(3);
    let unused = folder.join("unused.png");
    for size in [(1600, 900), (1280, 720)] {
        robot.size = size;
        let name = |what: &str| folder.join(format!("{what}-{}.png", size.0));
        robot.workspace().show = Some(Tab::Interface);
        for (what, shown) in [
            ("all", Shown::All),
            ("group", Shown::Group("Settings")),
            ("theme", Shown::Theme),
        ] {
            robot.workspace().parts.shown = shown;
            // Pictures of parts are made one after the other.
            for _ in 0..45 {
                robot.save_picture(&unused)?;
            }
            robot.save_picture(&name(what))?;
        }
        robot.scroll(Pos2::new(size.0 as f32 * 0.45, size.1 as f32 - 90.0), 30.0);
        robot.save_picture(&name("theme-end"))?;
        robot.workspace().parts.shown = Shown::All;
        robot.workspace().parts.search = "zebra".into();
        robot.wait(SETTLE);
        robot.save_picture(&name("nothing-found"))?;
        robot.workspace().parts.search.clear();
        let menu = robot.spot("menu Create")?;
        robot.click(menu);
        robot.wait(8);
        robot.point(Pos2::new(220.0, 345.0));
        robot.wait(SETTLE);
        robot.save_picture(&name("create"))?;
        robot.click(menu);
        robot.wait(3);
    }
    robot.size = SIZE;
    for part in ["Settings window", "Main button"] {
        robot.workspace().place_part(part, None, None);
        robot.wait(SETTLE);
        robot.save_picture(&folder.join(format!("placed-{part}.png")))?;
    }
    robot.click(Pos2::new(SIZE.0 as f32 - 46.0, 53.0));
    robot.wait(SETTLE);
    robot.scroll(Pos2::new(SIZE.0 as f32 - 180.0, 600.0), 100.0);
    robot.save_picture(&folder.join("settings.png"))?;
    std::fs::remove_file(unused).map_err(|error| error.to_string())?;
    std::fs::remove_dir_all(&made).map_err(|error| error.to_string())
}
