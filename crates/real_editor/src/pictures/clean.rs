//! Pictures of cleaning up: the menus, the window in every state and size, and
//! what was cleaned before and after.

use std::path::Path;

use real_engine::prelude::Vec3;
use serde_json::{json, Value};

use super::{copy_folder, Robot, SIZE};
use crate::clean::Target;
use crate::panels::find_by_name;
use crate::templates::{Game, Kind, Recipe};
use crate::workspace::Dialog;
use real_runtime::AssetKind;

type Done = Result<(), String>;

const SIZES: [(&str, (u32, u32)); 4] = [
    ("", SIZE),
    ("-small", (1100, 620)),
    ("-tiny", (480, 640)),
    ("-large", (2560, 1440)),
];

/// A cannon from ordinary shapes, with wheels that turn by themselves.
pub(super) fn cannon() -> Value {
    let part = |kind: &str, name: &str, position: [f32; 3], scale: [f32; 3], material: &str| {
        json!({
            "kind": kind, "name": name, "parent": "Cannon", "position": position, "scale": scale,
            "components": {"MeshRenderer": format!("(material: {material:?})")},
        })
    };
    let (wood, iron) = ("materials/wood.material.ron", "materials/iron.material.ron");
    let mut parts = vec![
        part("Cube", "Bed", [0.0, 0.62, 0.0], [0.8, 0.22, 2.4], wood),
        part(
            "Cube",
            "Left side",
            [0.42, 0.75, 0.1],
            [0.14, 0.6, 2.0],
            wood,
        ),
        part(
            "Cube",
            "Right side",
            [-0.42, 0.75, 0.1],
            [0.14, 0.6, 2.0],
            wood,
        ),
        part(
            "Cube",
            "Front beam",
            [0.0, 0.62, 0.75],
            [1.1, 0.16, 0.2],
            wood,
        ),
        part(
            "Cube",
            "Back beam",
            [0.0, 0.62, -0.7],
            [1.1, 0.16, 0.2],
            wood,
        ),
        part(
            "Sphere",
            "Breech",
            [0.0, 1.12, -0.62],
            [0.62, 0.62, 0.62],
            iron,
        ),
        part("Sphere", "Knob", [0.0, 1.12, -1.0], [0.24, 0.24, 0.3], iron),
        part("Cube", "Pin", [0.0, 1.06, 0.25], [1.1, 0.14, 0.14], iron),
    ];
    for (name, at, size, length) in [
        ("Barrel", 0.35, 0.52, 2.0),
        ("Ring", 0.0, 0.62, 0.16),
        ("Muzzle", 1.3, 0.62, 0.2),
    ] {
        let mut barrel = part(
            "Cylinder",
            name,
            [0.0, 1.12, at],
            [size, length, size],
            iron,
        );
        barrel["rotation"] = json!([90.0, 0.0, 0.0]);
        parts.push(barrel);
    }
    for (name, x, z) in [
        ("Wheel front left", 0.66, 0.75),
        ("Wheel front right", -0.66, 0.75),
        ("Wheel back left", 0.66, -0.7),
        ("Wheel back right", -0.66, -0.7),
    ] {
        let mut wheel = part("Cylinder", name, [x, 0.42, z], [0.84, 0.18, 0.84], wood);
        wheel["rotation"] = json!([0.0, 0.0, 90.0]);
        wheel["components"]["RigidBody"] = json!("(kind: Kinematic)");
        parts.push(wheel);
    }
    json!({ "objects": parts })
}

impl Robot {
    /// An empty scene with the cannon in front of the camera.
    pub(super) fn with_cannon(&mut self) -> Done {
        let document = &mut self.workspace().document;
        let is_in_the_way = |id: &u64| {
            let node = document.get(*id);
            node.is_some_and(|node| node.components.contains_key("RigidBody"))
        };
        let ids: Vec<u64> = document
            .ids()
            .iter()
            .copied()
            .filter(is_in_the_way)
            .collect();
        document.remove(&ids);
        for (name, color, metal) in [
            ("wood", [0.42, 0.21, 0.09, 1.0], 0.0),
            ("iron", [0.1, 0.1, 0.11, 1.0], 0.3),
        ] {
            let settings = format!(
                "(color: ({}, {}, {}, {:.1}), params: ({metal:.1}, 0.5, 1.0, 0.0))",
                color[0], color[1], color[2], color[3]
            );
            self.tool(
                "material_set",
                json!({ "material": name, "change": settings }),
            )?;
        }
        self.tool("objects_create", json!({"objects": [{ "name": "Cannon" }]}))?;
        self.tool("objects_create", cannon())?;
        self.workspace().camera.turn_to(0.65, -0.32);
        let middle = Vec3::new(0.0, 0.8, 0.1);
        self.workspace().camera.look_at(middle, 1.25);
        self.wait(3);
        Ok(())
    }

    pub(super) fn open_clean_up(&mut self, target: Target) -> Done {
        self.workspace().open_clean_up(target);
        self.until(|workspace| match &workspace.dialog {
            Some(Dialog::CleanUp(cleaning)) => cleaning.is_settled(),
            _ => false,
        })?;
        self.wait(3);
        Ok(())
    }

    fn in_all_sizes(&mut self, folder: &Path, name: &str) -> Done {
        for (end, size) in SIZES {
            self.size = size;
            self.wait(4);
            self.save_picture(&folder.join(format!("{name}{end}.png")))?;
        }
        self.size = SIZE;
        self.wait(3);
        Ok(())
    }
}

pub fn tour(robot: &mut Robot, folder: &Path) -> Done {
    let projects = folder.join(format!("projects-{}", std::process::id()));
    robot.editor.create(
        &projects.join("Cannon"),
        &Recipe::new("Cannon", Kind::ThreeD, Game::Empty),
    );
    robot.wait(3);
    robot.with_cannon()?;
    let cannon = find_by_name(&robot.workspace().document, "Cannon").ok_or("no cannon")?;
    robot.workspace().selection.clear();
    robot.wait(3);
    robot.save_picture(&folder.join("1-before.png"))?;
    let row = robot.spot("row Cannon")?;
    robot.right_click(row);
    robot.wait(20);
    robot.save_picture(&folder.join("2-menu.png"))?;
    robot.click(egui::Pos2::new(600.0, 14.0));

    robot.click(egui::Pos2::new(126.0, 16.0));
    robot.wait(20);
    robot.save_picture(&folder.join("2-edit-menu.png"))?;
    robot.click(egui::Pos2::new(600.0, 14.0));

    // Before the first result is there.
    robot
        .workspace()
        .open_clean_up(Target::Objects(vec![cannon]));
    robot.wait(1);
    robot.save_picture(&folder.join("3-working.png"))?;
    robot.open_clean_up(Target::Objects(vec![cannon]))?;
    robot.in_all_sizes(folder, "4-game")?;
    // The choices below the numbers are reached with the wheel.
    robot.size = SIZES[2].1;
    robot.wait(4);
    robot.scroll(egui::pos2(240.0, 300.0), 20.0);
    robot.wait(30);
    robot.save_picture(&folder.join("4-game-tiny-scrolled.png"))?;
    robot.size = SIZE;
    robot.wait(4);
    for spot in ["one closed shape", "turn"] {
        let spot = robot.spot(spot)?;
        robot.click(spot);
    }
    robot.until(|workspace| match &workspace.dialog {
        Some(Dialog::CleanUp(cleaning)) => cleaning.is_settled(),
        _ => false,
    })?;
    robot.wait(3);
    robot.in_all_sizes(folder, "5-closed")?;
    let game = robot.spot("a game")?;
    robot.click(game);
    robot.until(|workspace| match &workspace.dialog {
        Some(Dialog::CleanUp(cleaning)) => cleaning.is_settled(),
        _ => false,
    })?;
    let now = robot.spot("clean up now")?;
    robot.click(now);
    robot.wait(20);
    robot.workspace().selection.clear();
    robot.wait(3);
    robot.save_picture(&folder.join("6-after.png"))?;

    // Many with long names.
    let copies: Vec<Value> = (0..12)
        .map(|index| {
            json!({
                "kind": "Cube", "position": [index as f32 * 0.8 - 6.0, 0.5, -4.0],
                "name": format!("A crate with quite a long name that somebody gave it, number {index}"),
                "components": {"RigidBody": if index < 9 { "()" } else { "(kind: Fixed)" }},
            })
        })
        .collect();
    robot.tool("objects_create", json!({ "objects": copies }))?;
    robot.tool(
        "objects_create",
        json!({ "objects": [{"kind": "Cube", "name": "One"},
        {"kind": "Cube", "name": "Two"}, {"kind": "Cube", "name": "Three"}] }),
    )?;
    let document = &robot.workspace().document;
    let is_meant = |id: &u64| {
        let node = document.get(*id);
        node.is_some_and(|node| {
            ["One", "Two", "Three"].contains(&&*node.name) || node.name.starts_with("A crate with")
        })
    };
    let many: Vec<u64> = document.ids().iter().copied().filter(is_meant).collect();
    robot.open_clean_up(Target::Objects(many))?;
    robot.in_all_sizes(folder, "7-many")?;
    robot.workspace().dialog = None;

    // What cannot be cleaned up says why.
    let sun = find_by_name(&robot.workspace().document, "Sun").ok_or("no sun")?;
    robot.open_clean_up(Target::Objects(vec![sun]))?;
    robot.in_all_sizes(folder, "7-nothing")?;
    robot.workspace().dialog = None;

    let game = projects.join("Coin rush");
    copy_folder(Path::new("games/coin_rush"), &game).map_err(|error| error.to_string())?;
    robot.editor.open(&game);
    robot.wait(3);
    robot.workspace().content.folder = Some(AssetKind::Model);
    robot.show_models(folder)?;
    let chest = robot.spot("asset models/block_tall.glb")?;
    robot.right_click(chest);
    robot.wait(20);
    robot.save_picture(&folder.join("8-asset-menu.png"))?;
    robot.click(egui::Pos2::new(600.0, 14.0));
    robot.open_clean_up(Target::File("models/chest.glb".into()))?;
    robot.in_all_sizes(folder, "9-model")?;
    robot.workspace().dialog = None;
    // Bones move all of this one.
    robot.open_clean_up(Target::File("models/hero.glb".into()))?;
    robot.in_all_sizes(folder, "10-hero")?;
    robot.workspace().dialog = None;
    robot.wait(2);
    Ok(())
}
