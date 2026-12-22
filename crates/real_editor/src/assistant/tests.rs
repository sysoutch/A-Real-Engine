//! Runs the assistant's tools on an editor without a window.

use std::path::PathBuf;

use serde_json::{json, Value};

use super::{call, list, Outcome, State};
use crate::pictures::Robot;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("real_assistant_{}_{name}", std::process::id());
        Self(std::env::temp_dir().join(name))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

struct Hands {
    robot: Robot,
    state: State,
}

impl Hands {
    fn new() -> Self {
        Self {
            robot: Robot::new(|_| {}, None),
            state: State::default(),
        }
    }

    fn run(&mut self, tool: &str, arguments: Value) -> Result<String, String> {
        let outcome = call(&mut self.robot.editor, &mut self.state, tool, &arguments);
        self.robot.wait(2);
        outcome.map(|outcome| match outcome {
            Outcome::Done(text) | Outcome::After(_, text) => text,
            Outcome::Picture(..) => "a picture".into(),
        })
    }

    fn ok(&mut self, tool: &str, arguments: Value) -> String {
        self.run(tool, arguments)
            .unwrap_or_else(|problem| panic!("{tool}: {problem}"))
    }
}

#[test]
fn every_tool_is_described_well() {
    let tools = list();
    let tools = tools.as_array().unwrap();
    assert!(tools.len() >= 30);
    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        assert!(tool["description"].as_str().unwrap().len() > 30, "{name}");
        assert_eq!(tool["inputSchema"]["type"], "object", "{name}");
        assert!(tool["inputSchema"]["properties"].is_object(), "{name}");
    }
    let mut hands = Hands::new();
    let problem = hands.run("no_such_tool", json!({})).unwrap_err();
    assert!(problem.contains("no tool"), "{problem}");
    // Without a project, tools say what to do instead of failing oddly.
    let problem = hands.run("scene_objects", json!({})).unwrap_err();
    assert!(problem.contains("project_create"), "{problem}");
    assert!(hands.ok("editor_status", json!({})).contains("hub"));
}

#[test]
fn a_project_is_made_built_and_played() {
    let folder = Folder::new("build");
    let mut hands = Hands::new();
    let made = hands.ok(
        "project_create",
        json!({ "folder": folder.0, "kind": "3D", "game": "Empty", "name": "Test game" }),
    );
    assert!(made.contains("Made the project"), "{made}");
    for file in [
        ".mcp.json",
        "AGENTS.md",
        "CLAUDE.md",
        ".claude/skills/real-engine/SKILL.md",
    ] {
        assert!(folder.0.join(file).exists(), "{file} is missing");
    }
    assert!(hands.ok("editor_status", json!({})).contains("Test game"));
    assert!(hands.ok("catalog", json!({})).contains("MeshRenderer"));
    let described = hands.ok("component_describe", json!({ "name": "MeshRenderer" }));
    assert!(described.contains("material"), "{described}");

    // A group with two things in it, in one call.
    let added = hands.ok(
        "objects_create",
        json!({ "objects": [
            { "name": "Things" },
            { "kind": "Sphere", "name": "Pearl", "parent": "Things", "position": [1, 2, 3],
              "scale": 2, "components": { "MeshRenderer": "(material: \"water\")" } },
            { "kind": "cube", "name": "Crate", "parent": "Things", "rotation": [0, 90, 0],
              "components": { "RigidBody": "()", "Collider": null } },
        ]}),
    );
    assert!(added.contains("Added 3 objects"), "{added}");
    assert!(added.contains("Things  at (0, 0, 0)"), "{added}");
    let pearl = hands.ok("object_get", json!({ "object": "Pearl" }));
    assert!(pearl.contains("mesh:\"sphere\""), "{pearl}");
    assert!(pearl.contains("material:\"water\""), "{pearl}");
    assert!(pearl.contains("Position (1, 2, 3)"), "{pearl}");
    assert!(pearl.contains("scale (2, 2, 2)"), "{pearl}");
    let crate_ = hands.ok("object_get", json!({ "object": "Crate" }));
    assert!(
        crate_.contains("RigidBody") && !crate_.contains("Collider"),
        "{crate_}"
    );
    assert!(
        crate_.contains("rotation in degrees (0, 90, 0)"),
        "{crate_}"
    );

    // A wrong field is refused, and nothing stays behind.
    let count = hands.robot.workspace().document.ids().len();
    let problem = hands
        .run(
            "objects_create",
            json!({ "objects": [{ "kind": "Cube" }, { "kind": "Cube",
                "components": { "MeshRenderer": "(colour: 3)" } }] }),
        )
        .unwrap_err();
    assert!(problem.contains("no field `colour`"), "{problem}");
    assert_eq!(hands.robot.workspace().document.ids().len(), count);
    let problem = hands.run(
        "objects_create",
        json!({ "objects": [{ "kind": "Banana" }] }),
    );
    assert!(problem.unwrap_err().contains("catalog"));

    // Only the named field changes.
    hands.ok(
        "object_change",
        json!({ "object": "Pearl", "name": "Big pearl", "position": [0, 5, 0],
                "components": { "MeshRenderer": "(mesh: \"cube\")" } }),
    );
    let pearl = hands.ok("object_get", json!({ "object": "Big pearl" }));
    assert!(
        pearl.contains("mesh:\"cube\"") && pearl.contains("material:\"water\""),
        "{pearl}"
    );
    let tree = hands.ok("scene_objects", json!({ "under": "Things" }));
    assert!(
        tree.contains("\n  ") && tree.contains("Big pearl"),
        "{tree}"
    );

    let copies = hands.ok(
        "objects_duplicate",
        json!({ "objects": ["Crate"], "offset": [3, 0, 0] }),
    );
    assert!(copies.contains("at (3, 0, 0)"), "{copies}");
    let problem = hands
        .run("object_get", json!({ "object": "Crate" }))
        .unwrap_err();
    assert!(problem.contains("2 objects are named"), "{problem}");
    hands.ok("edit_undo", json!({}));
    hands.ok("object_get", json!({ "object": "Crate" }));
    hands.ok("objects_delete", json!({ "objects": ["Crate"] }));
    assert!(hands
        .run("object_get", json!({ "object": "Crate" }))
        .is_err());

    // Materials and the environment.
    assert!(hands
        .run("material_set", json!({ "material": "water" }))
        .is_err());
    let lake = hands.ok(
        "material_set",
        json!({ "material": "lake", "from": "water", "change": "(color: (0.1, 0.3, 0.4, 1.0))" }),
    );
    assert!(
        lake.contains("materials/lake.material.ron") && lake.contains("Water"),
        "{lake}"
    );
    assert!(lake.contains("0.3"), "{lake}");
    hands.ok(
        "object_change",
        json!({ "object": "Big pearl",
                "components": { "MeshRenderer": "(material: \"materials/lake.material.ron\")" } }),
    );
    let problem = hands
        .run(
            "material_set",
            json!({ "material": "lake", "change": "(colr: 1)" }),
        )
        .unwrap_err();
    assert!(problem.contains("no field `colr`"), "{problem}");
    // What the skill says about paths.
    for (index, kind) in [
        "Straight path",
        "Path bend",
        "Path crossing",
        "Railway track",
        "Railway bend",
        "Grass tufts",
    ]
    .into_iter()
    .enumerate()
    {
        assert!(crate::assistant::files::SKILL
            .replace("\n  ", " ")
            .contains(kind));
        hands.ok(
            "objects_create",
            json!({ "objects": [{ "kind": kind, "position": [index * 8, 0, 20] }] }),
        );
    }
    for from in ["path", "path bend", "path crossing"] {
        let road = hands.ok(
            "material_set",
            json!({ "material": format!("my {from}"), "from": from,
                    "change": "(extra: (0.0, 1.0, 0.6, 3.0))" }),
        );
        assert!(
            road.contains("3 Cobblestones") && road.contains("1 Stones"),
            "{road}"
        );
    }
    let sky = hands.ok(
        "environment_set",
        json!({ "change": "(fog_density: 0.02, look: (bloom: 0.5))" }),
    );
    assert!(
        sky.contains("fog_density: 0.02") && sky.contains("bloom: 0.5"),
        "{sky}"
    );
    let look = hands.ok(
        "view_look",
        json!({ "object": "Big pearl", "yaw": 90, "pitch": -30 }),
    );
    assert!(look.contains("yaw 90"), "{look}");

    // Unsaved changes are never lost silently.
    let problem = hands
        .run("scene_new", json!({ "name": "second" }))
        .unwrap_err();
    assert!(problem.contains("unsaved"), "{problem}");
    hands.ok("scene_save", json!({}));
    assert!(folder.0.join("materials/lake.material.ron").exists());
    let saved = std::fs::read_to_string(folder.0.join("scenes/main.scene.ron")).unwrap();
    assert!(saved.contains("Big pearl"));

    // Playing: the scene is locked, keys are held and released.
    hands.ok(
        "objects_create",
        json!({ "objects": [{ "kind": "Button", "name": "Go button",
                "components": { "UiText": "(text: \"Go\")" } }] }),
    );
    hands.ok("scene_save", json!({}));
    hands.ok("game_start", json!({}));
    let problem = hands
        .run("objects_create", json!({ "objects": [{}] }))
        .unwrap_err();
    assert!(problem.contains("game_stop"), "{problem}");
    assert!(hands.ok("game_status", json!({})).contains("running"));
    let held = hands.ok(
        "game_input",
        json!({ "keys": ["w", "space"], "seconds": 0.1 }),
    );
    assert!(held.contains("w + space"), "{held}");
    assert_eq!(hands.state.held.len(), 2);
    assert!(hands
        .run("game_input", json!({ "keys": ["banana"] }))
        .is_err());
    // Clicking: by the text on a button, by its name, and at a point.
    let clicked = hands.ok("game_click", json!({ "button": "go" }));
    assert!(clicked.contains("Clicked \"go\" at ("), "{clicked}");
    assert!(hands.state.mouse.is_some());
    hands.ok("game_click", json!({ "button": "Go button" }));
    hands.ok("game_click", json!({ "at": [10, 20] }));
    let problem = hands
        .run("game_click", json!({ "button": "Nope" }))
        .unwrap_err();
    assert!(problem.contains("Go"), "{problem}");
    hands.ok("game_stop", json!({}));
    assert!(hands.state.mouse.is_none());
    assert!(hands.state.held.is_empty());

    hands.ok("scene_new", json!({ "name": "second" }));
    let files = hands.ok("project_files", json!({ "kind": "scene" }));
    assert!(files.contains("scenes/second.scene.ron"), "{files}");
    let opened = hands.ok("scene_open", json!({ "scene": "main" }));
    assert!(opened.contains("scenes/main.scene.ron"), "{opened}");
    assert!(hands
        .ok("console_read", json!({ "level": "errors" }))
        .contains("no such messages"));
}

#[test]
fn the_files_for_an_assistant_keep_what_the_user_wrote() {
    let folder = Folder::new("files");
    std::fs::create_dir_all(&folder.0).unwrap();
    std::fs::write(folder.0.join("AGENTS.md"), "mine").unwrap();
    let other = r#"{"mcpServers": {"other": {"command": "x"}}}"#;
    std::fs::write(folder.0.join(".mcp.json"), other).unwrap();
    let written = super::set_up(&folder.0).unwrap();
    assert_eq!(written.kept, ["AGENTS.md"]);
    assert_eq!(
        std::fs::read_to_string(folder.0.join("AGENTS.md")).unwrap(),
        "mine"
    );
    let servers = std::fs::read_to_string(folder.0.join(".mcp.json")).unwrap();
    let servers: Value = serde_json::from_str(&servers).unwrap();
    assert_eq!(servers["mcpServers"]["other"]["command"], "x");
    assert!(servers["mcpServers"]["real-engine"]["command"].is_string());
    // A second time changes nothing.
    assert!(super::set_up(&folder.0).unwrap().made.is_empty());
}

#[test]
fn the_list_of_tools_in_the_docs_is_current() {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/assistant-tools.md");
    let written = std::fs::read_to_string(file).unwrap_or_default();
    assert!(
        written.replace("\r\n", "\n") == super::tools::document(),
        "run `cargo run -p real_editor -- --tools docs/assistant-tools.md`"
    );
}

#[test]
fn discarding_leaves_nothing_to_bring_back() {
    let folder = Folder::new("discard");
    let mut hands = Hands::new();
    hands.ok(
        "project_create",
        json!({ "folder": folder.0, "kind": "3D", "game": "Empty" }),
    );
    hands.ok("objects_create", json!({ "objects": [{ "name": "Gone" }] }));
    hands.robot.workspace().write_recovery();
    let recovery = folder.0.join(".editor/recovery.ron");
    assert!(recovery.exists());
    hands.ok(
        "project_open",
        json!({ "folder": folder.0, "unsaved": "discard" }),
    );
    assert!(!recovery.exists());
    assert!(hands.robot.workspace().dialog.is_none());
}

#[test]
fn hidden_texts_are_not_reported_and_the_list_follows_the_selection() {
    let folder = Folder::new("shown");
    let mut hands = Hands::new();
    hands.ok(
        "project_create",
        json!({ "folder": folder.0, "kind": "3D", "game": "Empty" }),
    );
    let many: Vec<Value> = (0..80)
        .map(|n| json!({ "name": format!("Box {n}") }))
        .collect();
    hands.ok("objects_create", json!({ "objects": many }));
    hands.ok(
        "objects_create",
        json!({ "objects": [
            { "name": "Seen", "kind": "Text", "components": { "UiText": "(text: \"seen\")" } },
            { "name": "Away", "kind": "Text", "components": {
                "UiText": "(text: \"away\")", "UiElement": "(visible: false)" } },
        ] }),
    );
    hands.ok("objects_select", json!({ "objects": ["Box 70"] }));
    hands.robot.wait(3);
    assert!(hands.robot.workspace().listed.rows.start > 0);

    hands.ok("game_start", json!({}));
    hands.robot.wait(5);
    let status = hands.ok("game_status", json!({}));
    assert!(status.contains("seen"), "{status}");
    assert!(!status.contains("away"), "{status}");
    hands.ok("game_stop", json!({}));
}
