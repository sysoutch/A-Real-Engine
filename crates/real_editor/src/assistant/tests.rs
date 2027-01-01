//! Runs the assistant's tools on an editor without a window.

use std::path::PathBuf;
use std::time::Instant;

use real_engine::prelude::*;
use serde_json::{json, Value};

use super::{call, list, Outcome, State};
use crate::export::Target;
use crate::panels::find_by_name;
use crate::pictures::Robot;
use crate::workspace::{Action, Chosen, Dialog};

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

mod geometry;
mod input;
mod nodes;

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
        Ok(match outcome? {
            Outcome::Done(text) | Outcome::After(_, text) => text,
            Outcome::Shown(png, text) => {
                assert!(image::load_from_memory(&png).is_ok());
                text
            }
            Outcome::Picture(..) => "a picture".into(),
            Outcome::When(mut wait) => loop {
                if let Some(result) = wait(&mut self.robot.editor) {
                    break result?;
                }
                self.robot.wait(1);
                std::thread::sleep(std::time::Duration::from_millis(2));
            },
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
    // A shader file, with what it offers and what is wrong with it.
    let shader = "value fill: f32 = 0.5 in 0.0..1.0; // How full\nimage dirt;\n\
        fn surface(at: Place, look: Look) -> Look {\n    return look;\n}\n";
    let project = &hands.robot.workspace().project;
    project.write("shaders/juice.wgsl", shader).unwrap();
    let set = |change: &str| json!({ "material": "juice", "change": change });
    let juice = hands.ok(
        "material_set",
        set("(shader: Some(\"shaders/juice.wgsl\"), values: {\"fill\": 0.25})"),
    );
    assert!(
        juice.contains("Value fill: a number, usually 0.5, from 0 to 1. How full")
            && juice.contains("Image dirt")
            && juice.contains("\"fill\"")
            && !juice.contains("MISTAKE"),
        "{juice}"
    );
    let juice = hands.ok("material_set", set("(values: {\"full\": 1})"));
    assert!(
        juice.contains("0.25") && juice.contains("no value or image full"),
        "{juice}"
    );
    let project = &hands.robot.workspace().project;
    let broken = shader.replace("return look", "return lok");
    project.write("shaders/juice.wgsl", broken).unwrap();
    let juice = hands.ok("material_get", json!({ "material": "juice" }));
    assert!(
        juice.contains("MISTAKE") && juice.contains("line 4"),
        "{juice}"
    );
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
    let evening = hands.ok("sky_set", json!({ "sky": "golden hour" }));
    assert!(evening.contains("sun of the scene was turned"), "{evening}");
    let sky = hands.ok("environment_get", json!({}));
    assert!(sky.contains("glow_strength: 0.6"), "{sky}");
    let winter = json!({ "time": "night", "season": "Winter", "weather": "Snow", "minutes": 10 });
    let night = hands.ok("time_set", winter);
    assert!(
        night.contains("Winter") && night.contains("Snow"),
        "{night}"
    );
    let problem = hands.run("time_set", json!({ "time": "tea" }));
    assert!(problem.unwrap_err().contains("an hour from 0 to 24"));
    // A ready-made sky takes its place.
    hands.ok("sky_set", json!({ "sky": "Fair" }));
    let day = hands
        .robot
        .editor
        .workspace
        .as_ref()
        .and_then(|open| open.document.day());
    assert_eq!(day, None);
    let settings = hands.ok(
        "project_settings",
        json!({ "change": "(fix_mouse_jumps: false, most_frames: 30, platforms: [Desktop, Web])" }),
    );
    assert!(
        settings.contains("fix_mouse_jumps: false")
            && settings.contains("most_frames: 30")
            && settings.contains("Web"),
        "{settings}"
    );
    // An image that is not compressed on the graphics card.
    assert!(hands
        .run("image_exact", json!({ "file": "sign.png" }))
        .is_err());
    let mut sign = std::io::Cursor::new(Vec::new());
    let picture = image::RgbaImage::new(256, 256);
    picture
        .write_to(&mut sign, image::ImageFormat::Png)
        .unwrap();
    std::fs::write(folder.0.join("sign.png"), sign.into_inner()).unwrap();
    hands.ok("project_files", json!({ "kind": "image" }));
    let is_exact = |hands: &mut Hands| {
        let world = &hands.robot.workspace().live.app.world;
        let sign = world.resource::<Assets<Image>>().find("sign.png").unwrap();
        world.resource::<ImageCompression>().is_exact(sign)
    };
    let answer = hands.ok("image_exact", json!({ "file": "sign.png" }));
    assert!(answer.contains("Kept exact: sign.png."), "{answer}");
    assert!(is_exact(&mut hands));
    let answer = hands.ok("image_exact", json!({ "file": "sign.png", "exact": false }));
    assert!(answer.contains("No file is kept exact."), "{answer}");
    assert!(!is_exact(&mut hands));
    let sky = hands.ok(
        "environment_set",
        json!({ "change": "(fog_density: 0.02, look: (bloom: 0.5))" }),
    );
    assert!(
        sky.contains("fog_density: 0.02") && sky.contains("bloom: 0.5"),
        "{sky}"
    );
    let problem = hands.run("light_bake", json!({})).unwrap_err();
    assert!(problem.contains("BouncedLight"), "{problem}");
    hands.ok(
        "objects_create",
        json!({ "objects": [{ "name": "Room light", "components": { "BouncedLight": "(size: (4, 3, 4), spacing: 1)" } }] }),
    );
    let mut answer = hands.ok("light_bake", json!({ "quick": true }));
    while answer.contains("% is done") {
        answer = hands.ok("light_bake", json!({ "status": true }));
    }
    assert!(answer.contains("in use"), "{answer}");
    let light = hands.ok("object_get", json!({ "object": "Room light" }));
    assert!(light.contains(".light\""), "{light}");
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
    let copy = json!({ "name": "third", "copy_of": "main" });
    assert!(hands
        .ok("scene_new", copy)
        .contains("scenes/third.scene.ron"));
    let copied = std::fs::read_to_string(folder.0.join("scenes/third.scene.ron")).unwrap();
    assert!(copied.contains("Big pearl"));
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
    assert_eq!(written.renewed, [".mcp.json", "AGENTS.md"]);
    let note = std::fs::read_to_string(folder.0.join("AGENTS.md")).unwrap();
    assert!(
        note.starts_with("mine\n\n<!-- A Real Engine: begin."),
        "{note}"
    );
    let servers = std::fs::read_to_string(folder.0.join(".mcp.json")).unwrap();
    let servers: Value = serde_json::from_str(&servers).unwrap();
    assert_eq!(servers["mcpServers"]["other"]["command"], "x");
    assert!(servers["mcpServers"]["real-engine"]["command"].is_string());
    // A second time changes nothing.
    let again = super::set_up(&folder.0).unwrap();
    assert!(
        again.made.is_empty() && again.renewed.is_empty(),
        "{again:?}"
    );
}

#[test]
fn a_chosen_folder_gets_the_game_while_the_editor_goes_on() {
    let folder = Folder::new("chosen");
    let mut hands = Hands::new();
    hands.ok(
        "project_create",
        json!({ "folder": folder.0, "kind": "3D", "game": "Empty" }),
    );
    let wish = Chosen::Export(Target::HERE);
    let to = folder.0.join("exported");
    hands.robot.workspace().choosing.choose(wish, vec![to]);
    hands.robot.wait(1);
    assert!(!hands.robot.workspace().choosing.is_open());
    let begin = Instant::now();
    while hands.robot.workspace().exporting.is_some() {
        assert!(begin.elapsed().as_secs() < 60, "the export did not end");
        hands.robot.wait(1);
    }
    // Whether there is a player to export with depends on what was built.
    let dialog = &hands.robot.workspace().dialog;
    assert!(matches!(dialog, Some(Dialog::Exported(_))));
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

/// A new 3D project with little in it.
fn empty_project(name: &str) -> (Folder, Hands) {
    let folder = Folder::new(name);
    let mut hands = Hands::new();
    hands.ok(
        "project_create",
        json!({ "folder": folder.0, "kind": "3D", "game": "Empty" }),
    );
    (folder, hands)
}

#[test]
fn a_view_that_is_blocked_says_so() {
    let (_folder, mut hands) = empty_project("sight");
    hands.ok(
        "objects_create",
        json!({ "objects": [
            { "kind": "Sphere", "name": "Pearl", "position": [40, 1, 40], "scale": 0.5 },
            { "kind": "Cube", "name": "Wall", "position": [40, 1, 43], "scale": [6, 6, 0.5] },
            { "kind": "Cube", "name": "Far", "position": [40, 1, 30], "scale": 8 },
        ]}),
    );
    // Yaw 0 looks along -Z, so the camera stands behind the wall.
    let look = json!({ "object": "Pearl", "yaw": 0, "pitch": 0, "distance": 8 });
    let blocked = hands.ok("view_look", look);
    assert!(blocked.contains("Wall stands in between"), "{blocked}");
    assert!(blocked.contains("Pearl is hidden"), "{blocked}");
    // Selecting goes so close that the wall is behind the camera.
    let selected = hands.ok("objects_select", json!({ "objects": ["Pearl"] }));
    assert!(!selected.contains("in between"), "{selected}");
    let selected = hands.ok("objects_select", json!({ "objects": ["Far"] }));
    assert!(selected.contains("Wall stands in between"), "{selected}");
    // The direction it names is free.
    let (_, free) = blocked.split_once("free with yaw ").expect(&blocked);
    let yaw: f32 = free
        .split([' ', '.'])
        .next()
        .and_then(|yaw| yaw.parse().ok())
        .expect(&blocked);
    let free = hands.ok(
        "view_look",
        json!({ "object": "Pearl", "yaw": yaw, "pitch": 0, "distance": 8 }),
    );
    assert!(!free.contains("in between"), "{free}");
    // A point is checked as well, and what is looked at never blocks itself.
    let point = hands.ok(
        "view_look",
        json!({ "target": [40, 1, 40], "yaw": 0, "pitch": 0, "distance": 8 }),
    );
    assert!(
        point.contains("between the camera and that point"),
        "{point}"
    );
    let wall = hands.ok(
        "view_look",
        json!({ "object": "Wall", "yaw": 0, "pitch": 0, "distance": 8 }),
    );
    assert!(!wall.contains("in between"), "{wall}");
}

#[test]
fn prefabs_are_made_unpacked_and_replaced() {
    let (folder, mut hands) = empty_project("prefabs");
    hands.ok(
        "objects_create",
        json!({ "objects": [
            { "name": "Lamp", "position": [2, 0, 0] },
            { "kind": "Sphere", "name": "Bulb", "parent": "Lamp", "position": [0, 3, 0] },
            { "kind": "Cube", "name": "Post" },
            { "name": "Plain" },
        ]}),
    );
    let made = hands.ok(
        "prefab_make",
        json!({ "object": "Lamp", "name": "street lamp" }),
    );
    let file = "prefabs/street lamp.prefab.ron";
    assert!(made.contains(file) && made.contains("2 objects"), "{made}");
    assert!(folder.0.join(file).exists());
    // The object is the first use, and its parts are in the file now.
    let lamp = hands.ok("scene_objects", json!({ "under": "Lamp" }));
    assert!(lamp.contains("1 objects") && lamp.contains(file), "{lamp}");
    let problem = hands
        .run("prefab_make", json!({ "object": "Lamp" }))
        .unwrap_err();
    assert!(problem.contains("already"), "{problem}");
    let problem = hands
        .run("prefab_make", json!({ "object": "Post", "name": "a/b" }))
        .unwrap_err();
    assert!(problem.contains("letters"), "{problem}");
    hands.ok("prefab_make", json!({ "object": "Post" }));

    hands.ok(
        "objects_create",
        json!({ "objects": [{ "prefab": file, "name": "Lamp 2", "position": [5, 0, 0] }] }),
    );
    let all = hands.ok("prefab_get", json!({}));
    assert!(
        all.contains("street lamp.prefab.ron  made into 2 objects"),
        "{all}"
    );
    let parts = hands.ok("prefab_get", json!({ "prefab": "street lamp" }));
    assert!(
        parts.contains("2 parts") && parts.contains("  Bulb  [Collider, MeshRenderer]"),
        "{parts}"
    );
    let problem = hands
        .run("prefab_get", json!({ "prefab": "banana" }))
        .unwrap_err();
    assert!(problem.contains("prefabs/Post.prefab.ron"), "{problem}");

    // Replacing: a wrong name changes nothing, all alike go together, and it
    // is one step of undo.
    let problem = hands
        .run(
            "prefab_replace",
            json!({ "objects": ["Lamp 2"], "with": "banana" }),
        )
        .unwrap_err();
    assert!(problem.contains("street lamp"), "{problem}");
    let problem = hands
        .run(
            "prefab_replace",
            json!({ "objects": ["Lamp 2", "Plain"], "with": "Post" }),
        )
        .unwrap_err();
    assert!(problem.contains("not made from"), "{problem}");
    let replaced = hands.ok(
        "prefab_replace",
        json!({ "objects": ["Lamp 2"], "with": "Post", "all_alike": true }),
    );
    assert!(
        replaced.contains("2 objects now made from Post"),
        "{replaced}"
    );
    let lamp = hands.ok("object_get", json!({ "object": "Lamp 2" }));
    assert!(
        lamp.contains("Made from: prefabs/Post.prefab.ron"),
        "{lamp}"
    );
    assert!(lamp.contains("Position (5, 0, 0)"), "{lamp}");
    hands.ok("edit_undo", json!({}));
    let lamp = hands.ok("object_get", json!({ "object": "Lamp 2" }));
    assert!(lamp.contains(file), "{lamp}");

    // Unpacking brings the parts back as objects.
    let unpacked = hands.ok("prefab_unpack", json!({ "object": "Lamp 2" }));
    assert!(
        unpacked.contains("1 part") && unpacked.contains("Bulb"),
        "{unpacked}"
    );
    let lamp = hands.ok("object_get", json!({ "object": "Lamp 2" }));
    assert!(
        !lamp.contains("Made from") && lamp.contains("Inside it"),
        "{lamp}"
    );
    let problem = hands
        .run("prefab_unpack", json!({ "object": "Lamp 2" }))
        .unwrap_err();
    assert!(problem.contains("nothing to unpack"), "{problem}");
    hands.ok("edit_undo", json!({}));
    let lamp = hands.ok("object_get", json!({ "object": "Lamp 2" }));
    assert!(lamp.contains(file), "{lamp}");
}

/// A project with a street lamp that is a prefab with a bulb in it, used twice.
/// The second copy has a renderer of its own.
fn street(name: &str) -> (Folder, Hands) {
    let (folder, mut hands) = empty_project(name);
    hands.ok(
        "objects_create",
        json!({ "objects": [
            { "kind": "Cube", "name": "Lamp", "position": [2, 0, 0] },
            { "kind": "Sphere", "name": "Bulb", "parent": "Lamp", "position": [0, 3, 0] },
        ]}),
    );
    hands.ok("prefab_make", json!({ "object": "Lamp" }));
    hands.ok(
        "objects_create",
        json!({ "objects": [{ "prefab": LAMP, "name": "Lamp 2", "position": [5, 0, 0],
            "components": { "MeshRenderer": "(mesh: \"cylinder\", material: \"water\")" } }] }),
    );
    (folder, hands)
}

const LAMP: &str = "prefabs/Lamp.prefab.ron";

/// The names, meshes and places of what an object shows on screen, the parts
/// of its prefab included.
fn seen(hands: &mut Hands, name: &str) -> Vec<(String, String, Vec3)> {
    let id = find_by_name(&hands.robot.workspace().document, name).unwrap();
    let live = &hands.robot.workspace().live;
    let world = &live.app.world;
    let mut waiting = vec![live.entity(id).unwrap()];
    let mut all = Vec::new();
    while let Some(entity) = waiting.pop() {
        waiting.extend(world.get::<Children>(entity).into_iter().flatten());
        let mesh = world.get::<MeshRenderer>(entity);
        let mesh = mesh.and_then(|r| world.resource::<Assets<Mesh>>().name(r.mesh));
        all.push((
            world
                .get::<Name>(entity)
                .map(Name::to_string)
                .unwrap_or_default(),
            mesh.unwrap_or_default().to_string(),
            // Parts of the interface are nowhere in the world.
            world
                .get::<GlobalTransform>(entity)
                .map_or(Vec3::NAN, |place| place.translation()),
        ));
    }
    all
}

#[test]
fn a_prefab_is_changed_and_its_copies_follow() {
    let (folder, mut hands) = street("edit_prefab");
    // An unsaved change, and a step of undo, that have to survive.
    hands.ok(
        "objects_create",
        json!({ "objects": [{ "name": "Unsaved" }] }),
    );
    let scene = hands.ok("scene_objects", json!({}));
    let selection = hands.robot.workspace().selection.clone();
    let camera = hands.robot.workspace().camera.view();

    let opened = hands.ok("prefab_open", json!({ "prefab": "lamp" }));
    assert!(opened.contains("shows in 2 objects"), "{opened}");
    assert!(opened.contains("Bulb"), "{opened}");
    let status = hands.ok("editor_status", json!({}));
    assert!(
        status.contains("Editing the prefab prefabs/Lamp.prefab.ron with 2 objects."),
        "{status}"
    );
    // What only a scene has is refused.
    for (tool, arguments) in [
        ("game_start", json!({})),
        ("sky_set", json!({ "sky": "Night" })),
        ("environment_set", json!({ "change": "(ambient: 1.0)" })),
        ("world_build", json!({ "name": "x" })),
    ] {
        let problem = hands.run(tool, arguments).unwrap_err();
        assert!(problem.contains("prefab_close"), "{tool}: {problem}");
    }

    // The same tools as in a scene: create, change, delete, material,
    // particles and the interface.
    hands.ok(
        "material_set",
        json!({ "material": "glass", "from": "water", "change": "(color: (1.0, 0.0, 0.0, 1.0))" }),
    );
    hands.ok(
        "object_change",
        json!({ "object": "Bulb", "position": [0, 4, 0], "components": {
            "MeshRenderer": "(material: \"materials/glass.material.ron\")" } }),
    );
    hands.ok(
        "object_change",
        json!({ "object": "Lamp", "components": {
            "MeshRenderer": "(mesh: \"sphere\")", "RigidBody": "()" } }),
    );
    // Without a parent, it still belongs to the prefab.
    hands.ok(
        "objects_create",
        json!({ "objects": [{ "kind": "Cube", "name": "Foot" }, { "effect": "fire", "name": "Glow" },
            { "kind": "Text", "name": "Sign" }, { "name": "Mistake" }] }),
    );
    hands.ok("objects_delete", json!({ "objects": ["Mistake"] }));
    hands.ok(
        "particles_set",
        json!({ "object": "Glow", "set": { "rate": 7 } }),
    );
    hands.ok(
        "interface_set",
        json!({ "object": "Sign", "position": [11, 12] }),
    );
    let inside = hands.ok("scene_objects", json!({ "under": "Lamp" }));
    assert!(inside.contains("5 objects"), "{inside}");

    // It stays one object, and undo works like in a scene.
    for (tool, arguments) in [
        ("objects_delete", json!({ "objects": ["Lamp"] })),
        ("objects_duplicate", json!({ "objects": ["Lamp"] })),
    ] {
        let problem = hands.run(tool, arguments).unwrap_err();
        assert!(problem.contains("the prefab itself"), "{tool}: {problem}");
    }
    let problem = hands
        .run(
            "object_change",
            json!({ "object": "Bulb", "parent": "none" }),
        )
        .unwrap_err();
    assert!(problem.contains("first object"), "{problem}");
    hands.ok("objects_delete", json!({ "objects": ["Bulb"] }));
    hands.ok("edit_undo", json!({}));
    hands.ok("object_get", json!({ "object": "Bulb" }));

    let problem = hands.run("prefab_close", json!({})).unwrap_err();
    assert!(problem.contains("\"save\" or \"discard\""), "{problem}");
    let closed = hands.ok("prefab_close", json!({ "unsaved": "save" }));
    assert!(closed.contains("2 objects there are"), "{closed}");
    assert!(closed.contains("Lamp 2: MeshRenderer"), "{closed}");

    // The scene is as it was, down to the numbers of its objects.
    assert_eq!(hands.ok("scene_objects", json!({})), scene);
    assert_eq!(hands.robot.workspace().selection, selection);
    assert_eq!(hands.robot.workspace().camera.view(), camera);
    assert!(hands.robot.workspace().is_changed());
    hands.ok("edit_undo", json!({}));
    assert!(hands
        .run("object_get", json!({ "object": "Unsaved" }))
        .is_err());
    hands.ok("edit_redo", json!({}));

    // Both copies show the change where they are, each with what is its own.
    let place = |x, y| Vec3::new(x, y, 0.0);
    let lamp = seen(&mut hands, "Lamp");
    assert!(
        lamp.contains(&("Lamp".into(), "sphere".into(), place(2.0, 0.0))),
        "{lamp:?}"
    );
    assert!(
        lamp.contains(&("Bulb".into(), "sphere".into(), place(2.0, 4.0))),
        "{lamp:?}"
    );
    let second = seen(&mut hands, "Lamp 2");
    assert!(
        second.contains(&("Lamp 2".into(), "cylinder".into(), place(5.0, 0.0))),
        "{second:?}"
    );
    assert!(second.iter().any(|part| part.0 == "Foot"), "{second:?}");
    let named = second.iter().filter(|part| !part.0.is_empty());
    assert_eq!(named.count(), 5, "{second:?}");

    // The file has it all, with the material it uses. The scene's file has
    // not, because the scene was not saved.
    let text = std::fs::read_to_string(folder.0.join(LAMP)).unwrap();
    assert!(
        text.contains("Foot") && text.contains("RigidBody"),
        "{text}"
    );
    assert!(!text.contains("environment"), "{text}");
    assert!(folder.0.join("materials/glass.material.ron").exists());
    let scene = std::fs::read_to_string(folder.0.join("scenes/main.scene.ron")).unwrap();
    assert!(!scene.contains("Unsaved"));
    hands.ok("scene_save", json!({}));
    assert!(!hands.robot.workspace().is_any_changed());
}

#[test]
fn changes_of_a_prefab_can_be_dropped() {
    let (folder, mut hands) = street("drop_prefab");
    hands.ok("scene_save", json!({}));
    let before = std::fs::read_to_string(folder.0.join(LAMP)).unwrap();
    let shown = seen(&mut hands, "Lamp");
    hands.ok("prefab_open", json!({ "prefab": LAMP }));
    hands.ok("objects_delete", json!({ "objects": ["Bulb"] }));
    hands.ok(
        "material_set",
        json!({ "material": "glass", "from": "water" }),
    );
    let dropped = hands.ok("prefab_close", json!({ "unsaved": "discard" }));
    assert!(dropped.contains("Dropped"), "{dropped}");
    assert_eq!(
        std::fs::read_to_string(folder.0.join(LAMP)).unwrap(),
        before
    );
    assert_eq!(seen(&mut hands, "Lamp"), shown);
    assert!(!hands.robot.workspace().is_any_changed());
    assert!(!folder.0.join("materials/glass.material.ron").exists());
    let problem = hands.run("prefab_close", json!({})).unwrap_err();
    assert!(problem.contains("prefab_open"), "{problem}");

    // Leaving for another scene from inside of a prefab asks about both.
    hands.ok("objects_create", json!({ "objects": [{ "name": "New" }] }));
    hands.ok("prefab_open", json!({ "prefab": LAMP }));
    hands.ok(
        "object_change",
        json!({ "object": "Bulb", "name": "Light" }),
    );
    let problem = hands
        .run("scene_new", json!({ "name": "two" }))
        .unwrap_err();
    assert!(
        problem.contains("main") && problem.contains("Lamp"),
        "{problem}"
    );
    hands.ok("scene_new", json!({ "name": "two", "unsaved": "save" }));
    assert!(hands.robot.workspace().prefab().is_none());
    let read = |file: &str| std::fs::read_to_string(folder.0.join(file)).unwrap();
    assert!(read(LAMP).contains("Light"));
    assert!(read("scenes/main.scene.ron").contains("New"));
}

#[test]
fn prefabs_inside_prefabs_are_changed_and_never_contain_themselves() {
    let (_folder, mut hands) = street("nested");
    let post = "prefabs/Post.prefab.ron";
    hands.ok(
        "objects_create",
        json!({ "objects": [{ "name": "Post", "position": [0, 0, 9] },
            { "prefab": LAMP, "name": "Arm", "parent": "Post", "position": [0, 5, 0] }] }),
    );
    hands.ok("prefab_make", json!({ "object": "Post" }));
    assert!(seen(&mut hands, "Post").contains(&(
        "Bulb".into(),
        "sphere".into(),
        Vec3::new(0.0, 8.0, 9.0)
    )));

    // Neither directly nor through another one, and nothing is left behind.
    hands.ok("prefab_open", json!({ "prefab": LAMP }));
    let count = hands.robot.workspace().document.ids().len();
    for (prefab, says) in [(LAMP, "into itself"), (post, "would contain itself")] {
        let create = json!({ "objects": [{ "name": "Plain" }, { "prefab": prefab }] });
        let problem = hands.run("objects_create", create).unwrap_err();
        assert!(problem.contains(says), "{problem}");
    }
    assert_eq!(hands.robot.workspace().document.ids().len(), count);
    assert!(!hands.robot.workspace().is_changed());
    let choices = hands.robot.workspace().replacements("");
    assert!(choices.iter().all(|(_, name)| name != LAMP && name != post));
    // The clipboard is no way around it.
    let text = format!("(version: 1, entities: [(prefab: Some({post:?}))])");
    hands.robot.workspace().paste(&text);
    assert!(!hands.robot.workspace().is_changed());
    hands.ok("prefab_close", json!({}));

    // From the outer into the inner one, and back step by step. What is
    // unsaved in the outer one waits.
    hands.ok("prefab_open", json!({ "prefab": post }));
    hands.ok(
        "objects_create",
        json!({ "objects": [{ "name": "Outer" }] }),
    );
    let opened = hands.ok("prefab_open", json!({ "prefab": LAMP }));
    assert!(opened.contains("shows in 3 objects"), "{opened}");
    let problem = hands
        .run("prefab_open", json!({ "prefab": post }))
        .unwrap_err();
    assert!(problem.contains("open already"), "{problem}");
    let problem = hands
        .run("objects_create", json!({ "objects": [{ "prefab": post }] }))
        .unwrap_err();
    assert!(problem.contains("Post contains Lamp"), "{problem}");
    hands.ok(
        "object_change",
        json!({ "object": "Bulb", "position": [0, 1, 0] }),
    );
    let closed = hands.ok("prefab_close", json!({ "unsaved": "save" }));
    assert!(
        closed.contains("Back in the prefab prefabs/Post"),
        "{closed}"
    );
    hands.ok("object_get", json!({ "object": "Outer" }));
    assert!(hands.robot.workspace().is_changed());
    hands.ok("prefab_close", json!({ "unsaved": "discard" }));
    let parts = seen(&mut hands, "Post");
    assert!(
        parts.contains(&("Bulb".into(), "sphere".into(), Vec3::new(0.0, 6.0, 9.0))),
        "{parts:?}"
    );
    assert!(parts.iter().all(|part| part.0 != "Outer"));
    assert!(seen(&mut hands, "Lamp")
        .iter()
        .any(|part| part.2 == Vec3::new(2.0, 1.0, 0.0)));
}

#[test]
fn models_and_unknown_names_cannot_be_opened() {
    let (_folder, mut hands) = empty_project("open_model");
    let problem = hands
        .run("prefab_open", json!({ "prefab": "figure" }))
        .unwrap_err();
    assert!(
        problem.contains("is a model") || problem.contains("no prefab"),
        "{problem}"
    );
    let problem = hands
        .run("prefab_open", json!({ "prefab": "banana" }))
        .unwrap_err();
    assert!(problem.contains("There is no prefab"), "{problem}");
}

#[test]
fn the_interface_is_listed_and_placed_in_pixels() {
    let (_folder, mut hands) = empty_project("interface");
    hands.ok(
        "objects_create",
        json!({ "objects": [
            { "kind": "Panel", "name": "Frame",
              "components": { "UiElement": "(anchor: TopLeft, size: (300.0, 200.0))" } },
            { "kind": "Text", "name": "Score", "parent": "Frame",
              "components": { "UiText": "(text: \"Score: 0\")" } },
            { "kind": "Button", "name": "Play" },
            { "kind": "Cube", "name": "Crate" },
        ]}),
    );
    // A corner and a distance from it.
    let placed = hands.ok(
        "interface_set",
        json!({ "object": "Frame", "anchor": "TopRight", "position": [-20, 30] }),
    );
    assert!(placed.contains("1280 x 720"), "{placed}");
    assert!(
        placed.contains("anchor TopRight, position (-20, 30), size (300, 200)  ->"),
        "{placed}"
    );
    assert!(
        placed.contains("on screen at (960, 30), 300 x 200"),
        "{placed}"
    );
    // A place on the screen, whatever the anchor is.
    let placed = hands.ok(
        "interface_set",
        json!({ "object": "Play", "anchor": "BottomRight", "at": [100, 50], "size": [200, 60] }),
    );
    assert!(
        placed.contains("on screen at (100, 50), 200 x 60"),
        "{placed}"
    );
    // On another screen a pixel is not a unit, and the answer still is right.
    let placed = hands.ok(
        "interface_set",
        json!({ "object": "Play", "at": [300, 150], "screen": [1920, 1080] }),
    );
    assert!(placed.contains("1.5 pixels"), "{placed}");
    assert!(
        placed.contains("on screen at (300, 150), 300 x 90"),
        "{placed}"
    );
    let play = hands.ok("object_get", json!({ "object": "Play" }));
    assert!(play.contains("size:(200.0,60.0)"), "{play}");

    let tree = hands.ok("interface_get", json!({}));
    assert!(tree.contains("Frame  Panel  anchor TopRight"), "{tree}");
    assert!(
        tree.contains("\n  ")
            && tree.contains("Score  Text \"Score: 0\"  anchor Center, position (0, 0)  ->"),
        "{tree}"
    );
    assert!(tree.contains("Play  Button, Text \"Button\""), "{tree}");
    assert!(!tree.contains("Crate"), "{tree}");
    // The text is inside the box, which is 300 wide and 200 high.
    let score = tree.lines().find(|line| line.contains("Score")).unwrap();
    let (_, on_screen) = score.split_once("on screen at (").expect(score);
    let x: f32 = on_screen.split(',').next().unwrap().parse().unwrap();
    assert!((960.0..1260.0).contains(&x), "{score}");

    // What cannot be seen is marked.
    hands.ok(
        "interface_set",
        json!({ "object": "Frame", "visible": false }),
    );
    let tree = hands.ok("interface_get", json!({}));
    assert!(tree.contains("->  hidden"), "{tree}");
    assert!(tree.contains("inside a hidden part"), "{tree}");
    let away = hands.ok(
        "interface_set",
        json!({ "object": "Play", "at": [1270, 700] }),
    );
    assert!(away.contains("partly outside the screen"), "{away}");

    // Wrong input changes nothing.
    let before = hands.ok("object_get", json!({ "object": "Play" }));
    for (wrong, says) in [
        (json!({ "object": "Play", "anchor": "Middle" }), "TopLeft"),
        (json!({ "object": "Play", "size": [10] }), "two numbers"),
        (
            json!({ "object": "Play", "size": [50, 50], "position": [1, 1], "at": [1, 1] }),
            "not both",
        ),
        (json!({ "object": "Score", "at": [5, 5] }), "not shown"),
        (
            json!({ "object": "Crate", "position": [1, 1] }),
            "object_change",
        ),
    ] {
        let problem = hands.run("interface_set", wrong).unwrap_err();
        assert!(problem.contains(says), "{problem}");
    }
    assert_eq!(hands.ok("object_get", json!({ "object": "Play" })), before);
    // One call is one step of undo.
    hands.ok("edit_undo", json!({}));
    let play = hands.ok("interface_get", json!({ "under": "Play" }));
    assert!(play.contains("on screen at (200, 100)"), "{play}");
}

#[test]
fn particle_settings_are_shown_and_changed_one_by_one() {
    let (_folder, mut hands) = empty_project("particles");
    hands.ok(
        "objects_create",
        json!({ "objects": [
            { "effect": "fire", "name": "Fire" },
            { "kind": "Cube", "name": "Crate" },
        ]}),
    );
    let fire = hands.ok("particles_get", json!({ "object": "Fire" }));
    for line in [
        "rate: 46  (particles per second)",
        "lifetime: [0.45, 1.05]",
        "gravity: [0, 1.5, 0]",
        "shape: Cone(angle: 0.12, radius: 0.2)",
        "picture: Flame",
        "image: none",
        "particles are alive",
    ] {
        assert!(fire.contains(line), "{line} is missing in:\n{fire}");
    }
    let changed = hands.ok(
        "particles_set",
        json!({ "object": "Fire", "set": {
            "rate": 10, "lifetime": [1, 2], "gravity": [0, 3, 0], "max_particles": 50,
            "shape": "Sphere(radius: 2.0)", "blend": "Alpha", "looping": false,
            "size_curve": [[0, 1], [1, 0]],
            "color": [[0, [1, 0.5, 0.2, 1]], [1, [1, 0, 0, 0]]],
        }}),
    );
    for line in [
        "rate: 10 ",
        "lifetime: [1, 2]",
        "gravity: [0, 3, 0]",
        "max_particles: 50",
        "shape: Sphere(radius: 2.0)",
        "blend: Alpha",
        "looping: false",
        "size_curve: [[0, 1], [1, 0]]",
        "color: [[0, [1, 0.5, 0.2, 1]], [1, [1, 0, 0, 0]]]",
    ] {
        assert!(changed.contains(line), "{line} is missing in:\n{changed}");
    }
    // The others stay.
    assert!(!changed.contains("prewarm"), "{changed}");
    let fire = hands.ok("particles_get", json!({ "object": "Fire" }));
    assert!(
        fire.contains("prewarm: 1.5") && fire.contains("drag: 0.8"),
        "{fire}"
    );

    // Wrong names and values are refused with the right ones, and nothing
    // of the call stays.
    for (wrong, says) in [
        (json!({ "rate": 5, "colour": 1 }), "The settings are: rate"),
        (json!({ "rate": 5, "lifetime": [1, 2, 3] }), "[least, most]"),
        (
            json!({ "rate": 5, "shape": "Banana" }),
            "particles_get shows",
        ),
    ] {
        let problem = hands
            .run("particles_set", json!({ "object": "Fire", "set": wrong }))
            .unwrap_err();
        assert!(problem.contains(says), "{problem}");
        assert!(problem.contains("Nothing was changed"), "{problem}");
    }
    let fire = hands.ok("particles_get", json!({ "object": "Fire" }));
    assert!(fire.contains("rate: 10 "), "{fire}");
    hands.ok("edit_undo", json!({}));
    let fire = hands.ok("particles_get", json!({ "object": "Fire" }));
    assert!(
        fire.contains("rate: 46 ") && fire.contains("picture: Flame"),
        "{fire}"
    );

    // An object without particles says so, and can get an effect.
    let problem = hands
        .run("particles_get", json!({ "object": "Crate" }))
        .unwrap_err();
    assert!(problem.contains("no particle effect"), "{problem}");
    let problem = hands
        .run(
            "particles_set",
            json!({ "object": "Crate", "effect": "bananas" }),
        )
        .unwrap_err();
    assert!(problem.contains("smoke"), "{problem}");
    let smoke = hands.ok(
        "particles_set",
        json!({ "object": "Crate", "effect": "smoke", "set": { "rate": 3 } }),
    );
    assert!(
        smoke.contains("is now smoke") && smoke.contains("rate: 3 "),
        "{smoke}"
    );
    let crate_ = hands.ok("particles_get", json!({ "object": "Crate" }));
    assert!(crate_.contains("picture: Cloud"), "{crate_}");
    let problem = hands
        .run(
            "particles_set",
            json!({ "object": "Crate", "image": "images/none.png" }),
        )
        .unwrap_err();
    assert!(problem.contains("no image"), "{problem}");
}

#[test]
fn animations_are_listed_and_played_without_changing_the_scene() {
    use real_animation::Playback;

    let (folder, mut hands) = empty_project("animation");
    let none = hands.ok("animation_get", json!({}));
    assert!(none.contains("No model"), "{none}");
    let hero = include_bytes!("../../../../games/coin_rush/models/hero.glb");
    std::fs::create_dir_all(folder.0.join("models")).unwrap();
    std::fs::write(folder.0.join("models/hero.glb"), hero).unwrap();
    hands.ok("project_files", json!({}));
    hands.ok(
        "objects_create",
        json!({ "objects": [
            { "prefab": "models/hero.glb", "name": "Hero" },
            { "kind": "Cube", "name": "Crate" },
        ]}),
    );
    let all = hands.ok("animation_get", json!({}));
    assert!(all.contains("models/hero.glb: "), "{all}");
    let about = hands.ok("animation_get", json!({ "object": "Hero" }));
    assert!(about.contains("Animations of models/hero.glb:"), "{about}");
    assert!(about.contains("Starts in the game with"), "{about}");
    let rules = about.contains("rules");
    let clips: Vec<String> = about
        .lines()
        .filter(|line| line.starts_with("  "))
        .filter_map(|line| line.split_whitespace().next())
        .map(String::from)
        .collect();
    assert!(clips.len() >= 2, "{about}");
    let parts = hands.ok("prefab_get", json!({ "prefab": "hero" }));
    assert!(parts.contains("Animations: "), "{parts}");

    let shown = |hands: &mut Hands| {
        let workspace = hands.robot.workspace();
        let id = crate::panels::find_by_name(&workspace.document, "Hero").unwrap();
        let entity = workspace.live.entity(id).unwrap();
        let playback = workspace.live.app.world.get::<Playback>(entity);
        playback.and_then(Playback::current).map(String::from)
    };
    let starts_with = shown(&mut hands);
    let other = clips
        .iter()
        .find(|clip| Some(*clip) != starts_with.as_ref())
        .unwrap();
    hands.ok("scene_save", json!({}));
    let playing = hands.ok(
        "animation_play",
        json!({ "object": "Hero", "clip": other.to_lowercase(), "speed": 0.5 }),
    );
    assert!(playing.contains(&format!("plays {other} (")), "{playing}");
    assert!(playing.contains("at speed 0.5"), "{playing}");
    hands.robot.wait(3);
    assert_eq!(shown(&mut hands).as_ref(), Some(other));
    // Only shown: the scene has nothing to save.
    assert!(!hands.robot.workspace().is_changed());
    let about = hands.ok("animation_get", json!({ "object": "Hero" }));
    assert!(
        about.contains(&format!("Shown in the editor now: {other}")),
        "{about}"
    );
    assert_eq!(about.contains("rules"), rules, "{about}");

    let problem = hands
        .run(
            "animation_play",
            json!({ "object": "Hero", "clip": "Moonwalk" }),
        )
        .unwrap_err();
    assert!(problem.contains(other.as_str()), "{problem}");
    let problem = hands
        .run(
            "animation_play",
            json!({ "object": "Crate", "clip": "Run" }),
        )
        .unwrap_err();
    assert!(problem.contains("no animations"), "{problem}");

    // Stopped at a moment, it stays there. Another moment looks different.
    let length = |clip: &str| {
        let line = about.lines().find(|line| line.trim().starts_with(clip));
        let words: Vec<&str> = line.unwrap().split_whitespace().collect();
        words[words.len() - 2].parse::<f32>().unwrap()
    };
    let pose = |hands: &mut Hands, at: f32| {
        let arguments = json!({ "object": "Hero", "clip": other, "at": at });
        let answer = hands.ok("animation_play", arguments);
        assert!(answer.contains("stands still"), "{answer}");
        hands.robot.wait(3);
        let world = &mut hands.robot.workspace().live.app.world;
        let mut parts = world.query::<(
            real_engine::prelude::Entity,
            &real_engine::prelude::Transform,
        )>();
        let mut found: Vec<_> = parts.iter(world).map(|(e, t)| (e, *t)).collect();
        found.sort_by_key(|(entity, _)| *entity);
        format!("{found:?}")
    };
    let half = pose(&mut hands, length(other) * 0.5);
    hands.robot.wait(5);
    let early = pose(&mut hands, length(other) * 0.2);
    assert_ne!(half, early);
    assert_eq!(half, pose(&mut hands, length(other) * 0.5));
    let late = json!({ "object": "Hero", "clip": other, "at": 1000.0 });
    let problem = hands.run("animation_play", late).unwrap_err();
    assert!(problem.contains("must be between 0 and"), "{problem}");

    // Ending it shows what the scene says.
    let ended = hands.ok("animation_play", json!({ "object": "Hero" }));
    assert!(ended.contains("what the scene says"), "{ended}");
    hands.robot.wait(3);
    assert_eq!(shown(&mut hands), starts_with);

    // Keeping it changes the scene, as one step of undo.
    let kept = hands.ok(
        "animation_play",
        json!({ "object": "Hero", "clip": other, "keep": true }),
    );
    assert!(kept.contains("The scene now starts with it"), "{kept}");
    assert!(hands.robot.workspace().is_changed());
    let about = hands.ok("animation_get", json!({ "object": "Hero" }));
    assert!(
        about.contains(&format!("Starts in the game with: {other}")),
        "{about}"
    );
    hands.ok("edit_undo", json!({}));
    assert!(!hands.robot.workspace().is_changed());
}

#[test]
fn the_editor_draws_fast_for_a_while_after_a_call() {
    use std::time::{Duration, Instant};

    let now = Instant::now();
    assert!(!super::is_recent(None, now));
    assert!(super::is_recent(Some(now), now + Duration::from_secs(1)));
    assert!(!super::is_recent(Some(now), now + super::WATCHED));
    // A clock that went backwards does not put it to sleep.
    assert!(super::is_recent(Some(now + Duration::from_secs(1)), now));
}

/// Needs Via for its second half, so that only runs where it is installed.
#[test]
fn a_world_is_built_from_text() {
    let folder = Folder::new("world");
    let mut hands = Hands::new();
    let place = folder.0.to_str().unwrap();
    hands.ok(
        "project_create",
        json!({"folder": place, "kind": "3d", "game": "empty"}),
    );
    if !crate::via::is_installed() {
        let problem = hands.run("world_build", json!({"name": "valley"}));
        assert!(problem.unwrap_err().contains("not installed"));
        return;
    }
    let text = hands.ok("world_build", json!({"name": "valley"}));
    assert!(text.contains("160 by 160"), "{text}");
    // A second build renews the first one instead of adding another.
    hands.ok("world_build", json!({"name": "valley"}));
    let objects = hands.ok("scene_objects", json!({}));
    assert_eq!(objects.matches("valley.prefab.ron").count(), 1, "{objects}");
    hands.ok("edit_undo", json!({}));
    // Mistakes come back with their place in the text.
    let problem = hands.run("world_build", json!({"name": "bad", "text": "name = 3"}));
    assert!(problem.unwrap_err().contains("bad.toml"));
}

#[test]
fn ground_is_made_and_shaped() {
    let folder = Folder::new("terrain");
    let mut hands = Hands::new();
    hands.ok(
        "project_create",
        json!({ "folder": folder.0, "name": "Dig", "kind": "3D", "game": "Empty" }),
    );
    hands.ok("objects_delete", json!({ "objects": ["Ground"] }));
    let problem = hands.run("terrain_get", json!({})).unwrap_err();
    assert!(problem.contains("terrain_make"), "{problem}");
    let made = hands.ok(
        "terrain_make",
        json!({ "shape": "flat", "width": 32, "length": 32, "height": 16 }),
    );
    assert!(
        made.contains("from (-16, -8, -16) to (16, 8, 16)"),
        "{made}"
    );
    let shaped = hands.ok(
        "terrain_shape",
        json!({ "steps": [
            { "do": "add", "at": [0, 0], "radius": 6, "kind": "rock" },
            { "do": "dig", "at": [-9, 1.5, 0], "to": [9, 1.5, 0], "radius": 1.5 },
            { "do": "paint", "at": [10, 10], "radius": 3, "kind": "sand" },
            { "do": "flatten", "at": [-10, 10], "level": 1 },
        ]}),
    );
    assert!(shaped.contains("4 changes"), "{shaped}");
    let inside = hands.ok("terrain_get", json!({ "at": [0, 1.5, 0] }));
    assert!(
        inside.contains("in the air") && inside.contains("rock"),
        "{inside}"
    );
    let sand = hands.ok("terrain_get", json!({ "at": [10, -2, 10] }));
    assert!(
        sand.contains("inside of the ground") && sand.contains("(sand)"),
        "{sand}"
    );
    assert!(hands.ok("terrain_get", json!({})).contains('*'));
    let problem = hands
        .run(
            "terrain_shape",
            json!({ "steps": [{ "do": "dig", "at": [0, 7.5, 9] }] }),
        )
        .unwrap_err();
    assert!(problem.contains("Nothing was changed"), "{problem}");
    hands.ok("edit_undo", json!({}));
    assert!(!hands.ok("terrain_get", json!({})).contains("*  "));
    let problem = hands
        .run(
            "objects_create",
            json!({ "objects": [{ "kind": "Hills" }] }),
        )
        .unwrap_err();
    assert!(problem.contains("terrain_make"), "{problem}");
}

#[test]
fn levels_are_painted_with_tiles() {
    let folder = Folder::new("tilemap");
    let mut hands = Hands::new();
    hands.ok(
        "project_create",
        json!({ "folder": folder.0, "name": "Tiles", "kind": "2D", "game": "Empty" }),
    );
    hands.ok("objects_delete", json!({ "objects": ["Level"] }));
    let problem = hands.run("tilemap_get", json!({})).unwrap_err();
    assert!(problem.contains("tilemap_make"), "{problem}");
    let made = hands.ok("tilemap_make", json!({ "name": "Level", "size": 0.5 }));
    assert!(
        made.contains("0.5 by 0.5 m") && made.contains("Behind"),
        "{made}"
    );
    assert!(made.contains("grass: solid, chooses its edges"), "{made}");
    let painted = hands.ok(
        "tilemap_paint",
        json!({ "steps": [
            { "do": "rows", "at": [0, 3], "rows": ["..bb", "/ggg", "gggg"],
              "signs": { "g": "grass", "/": "slope", "b": "brick, mirrored" } },
            { "do": "fill", "at": [-3, 0], "to": [-1, 1], "tile": "stone" },
            { "do": "erase", "at": [3, 1] },
            { "do": "line", "at": [0, 6], "to": [3, 6], "tile": "planks" },
            { "do": "same", "at": [2, 3], "tile": "crate" },
            { "do": "fill", "layer": "Behind", "at": [0, 4], "tile": "wall" },
        ]}),
    );
    assert!(painted.contains("6 steps"), "{painted}");
    let shown = hands.ok("tilemap_get", json!({}));
    for row in [
        "     6 ...pppp",
        "     3 .....cc",
        "     2 ...sggg",
        "     1 aaaggg.",
    ] {
        assert!(shown.contains(row), "{row}\n{shown}");
    }
    let problem = hands
        .run(
            "tilemap_paint",
            json!({ "steps": [{ "do": "fill", "at": [0, 0], "tile": "lava" }] }),
        )
        .unwrap_err();
    assert!(
        problem.contains("no tile `lava`") && problem.contains("grass"),
        "{problem}"
    );
    let layer = hands.ok(
        "tilemap_layer",
        json!({ "layer": "Sky", "depth": -2, "color": [0.5, 0.5, 0.6] }),
    );
    assert!(layer.contains("Sky: depth -2, empty"), "{layer}");
    let set = hands.ok(
        "tileset_change",
        json!({ "tileset": "cave", "image": "tiles/meadow.png", "tile": [128, 128], "tiles": [
            { "name": "lava", "at": [0, 3], "frames": 4, "glows": true },
            { "name": "ramp", "at": [8, 2], "solid": "slope", "heights": [0, 1] },
        ]}),
    );
    assert!(
        set.contains("10 columns") && set.contains("lava: moves, glows"),
        "{set}"
    );
    hands.ok(
        "tileset_change",
        json!({ "tileset": "meadow", "tiles": [{ "name": "crate", "rename": "box" }] }),
    );
    assert!(hands.ok("tilemap_get", json!({})).contains("b box"));
    let problem = hands
        .run(
            "objects_create",
            json!({ "objects": [{ "kind": "Tilemap" }] }),
        )
        .unwrap_err();
    assert!(problem.contains("tilemap_make"), "{problem}");
}

#[test]
fn figures_find_their_way() {
    let (_folder, mut hands) = empty_project("walking");
    hands.ok(
        "objects_create",
        json!({ "objects": [
            { "name": "Floor", "kind": "Cube", "position": [40, -0.5, 0], "scale": [12, 1, 12] },
            { "name": "Tower", "kind": "Cube", "position": [42, 1, -4], "scale": [4, 2, 4] },
            { "name": "Wall", "kind": "Cube", "position": [40, 1, 3], "scale": [1, 2, 6] },
            { "name": "Goal", "position": [44, 0, 4] },
            { "name": "Guard", "kind": "Capsule", "position": [36, 1, 4] },
        ]}),
    );
    let problem = hands.run(
        "nav_agent",
        json!({ "objects": ["Guard"], "follow": "Nobody" }),
    );
    assert!(problem.unwrap_err().contains("Nobody"));
    let made = hands.ok(
        "nav_agent",
        json!({ "objects": ["Guard"], "follow": "Goal", "speed": 5, "slope": 30 }),
    );
    assert!(made.contains("CharacterController"), "{made}");
    let shown = hands.ok("nav_show", json!({ "agent": "Guard" }));
    assert!(shown.contains("0.8 m wide"), "{shown}");

    let ask = json!({ "from": "Guard", "to": "Goal" });
    let way = hands.ok("nav_path", ask.clone());
    assert!(way.contains("yellow"), "{way}");
    let up = json!({ "from": "Guard", "to": [42, 2, -4] });
    let way = hands.ok("nav_path", up.clone());
    assert!(way.contains("NO WAY"), "{way}");
    let far = json!({ "from": "Guard", "to": [42, 9, 200] });
    assert!(hands.run("nav_path", far).is_err());

    let bad = hands.ok(
        "nav_link",
        json!({ "from": [38, 0, -4], "to": [60, 2, -4] }),
    );
    assert!(bad.contains("`to`"), "{bad}");
    let ladder = json!({ "from": [38, 0, -4], "to": [41.5, 2, -4], "kind": "climb" });
    assert!(hands.ok("nav_link", ladder).contains("by themselves"));
    let way = hands.ok("nav_path", up);
    assert!(way.contains("yellow"), "{way}");

    // In the game the guard gets there.
    hands.ok("game_start", json!({}));
    // Ways are worked out in the background, which does not know that this
    // game runs faster than time.
    let start = std::time::Instant::now();
    let mut has_arrived = false;
    while !has_arrived && start.elapsed().as_secs() < 30 {
        hands.robot.wait(20);
        std::thread::sleep(std::time::Duration::from_millis(5));
        let live = hands.robot.workspace().shown();
        let mut agents = live.app.world.query::<&real_nav::NavState>();
        has_arrived = agents.single(&live.app.world).unwrap().has_arrived();
    }
    assert!(has_arrived);
    let way = hands.ok("nav_path", ask);
    assert!(way.contains("The way is"), "{way}");
    hands.ok("game_stop", json!({}));
    assert!(hands.ok("nav_show", json!({ "on": false })).contains("not"));
}

#[test]
fn things_are_made_to_melt() {
    let (_folder, mut hands) = empty_project("melting");
    hands.ok(
        "objects_create",
        json!({ "objects": [{ "name": "Wall", "kind": "Cube" }, { "name": "Pillar", "kind": "Cylinder" },
            { "name": "Boulder", "kind": "Meltable rock" }, { "name": "Stone", "kind": "Rock" }, { "name": "Nothing" }] }),
    );
    hands.ok("melt_make", json!({ "objects": ["Stone"] }));
    let problem = hands.run("melt_make", json!({ "objects": ["Wall", "Nothing"] }));
    assert!(problem.unwrap_err().contains("no mesh"));
    let made = hands.ok(
        "melt_make",
        json!({ "objects": ["Wall", "Pillar"], "hardness": 0.5, "inside": [0.4, 0.2, 0.1] }),
    );
    // Only what was not solid yet.
    assert_eq!(made.matches("MeshCollider").count(), 1, "{made}");
    let wall = hands.ok("object_get", json!({ "object": "Wall" }));
    assert!(wall.contains("0.5") && wall.contains("Meltable"), "{wall}");
}

#[test]
fn interface_parts_are_made_changed_and_themed() {
    let (_folder, mut hands) = empty_project("parts");
    let all = hands.ok("catalog", json!({}));
    assert!(all.contains("Settings window"), "{all}");
    hands.ok(
        "objects_create",
        json!({ "objects": [
            { "part": "Main button", "name": "Go" },
            { "part": "Switch", "name": "Sound" },
            { "part": "Text field", "name": "Player name" },
        ]}),
    );
    let go = hands.ok(
        "interface_set",
        json!({ "object": "Go", "text": "Jump \"in\"", "look": "Danger", "enabled": false }),
    );
    assert!(go.contains("Jump"), "{go}");
    let go = hands.ok("object_get", json!({ "object": "Go" }));
    assert!(
        go.contains("look:Danger") && go.contains("enabled:false"),
        "{go}"
    );
    hands.ok("interface_set", json!({ "object": "Sound", "on": false }));
    let sound = hands.ok("object_get", json!({ "object": "Sound" }));
    assert!(sound.contains("on:false"), "{sound}");

    let theme = hands.ok(
        "interface_theme",
        json!({ "theme": "Candy", "change": "(corner: 3.0)" }),
    );
    assert!(
        theme.contains("game's own") && theme.contains("corner: 3.0"),
        "{theme}"
    );
    for (tool, wrong, says) in [
        ("interface_theme", json!({ "theme": "Rainbow" }), "Midnight"),
        (
            "interface_theme",
            json!({ "change": "(colour: 1.0)" }),
            "colour",
        ),
        (
            "interface_theme",
            json!({ "change": "(font: Some(\"no.ttf\"))" }),
            "no.ttf",
        ),
        (
            "interface_set",
            json!({ "object": "Go", "on": true }),
            "UiToggle",
        ),
        (
            "interface_set",
            json!({ "object": "Go", "look": "Shiny" }),
            "Shiny",
        ),
        (
            "objects_create",
            json!({ "objects": [{ "part": "Wheel" }] }),
            "Wheel",
        ),
    ] {
        let problem = hands.run(tool, wrong).unwrap_err();
        assert!(problem.contains(says), "{problem}");
    }
    assert_eq!(
        hands.ok("interface_theme", json!({})),
        theme,
        "nothing changed"
    );
}

#[test]
fn a_built_in_thing_is_changed_and_written_as_a_model() {
    let (folder, mut hands) = empty_project("things");
    hands.ok(
        "objects_create",
        json!({ "objects": [
            { "kind": "Chest", "name": "Loot", "components": { "Prop": "(kind: Chest, open: 1.0)" } },
            { "kind": "Wizard", "name": "Old one" },
            { "kind": "Cube", "name": "Cube" },
        ]}),
    );
    for (object, name, nodes) in [
        ("Loot", "treasure", "Lid"),
        ("Old one", "Old one", "Hand left"),
    ] {
        hands.ok("model_save", json!({ "object": object, "name": name }));
        for ending in ["", "_low"] {
            let file = folder.0.join(format!("models/{name}{ending}.glb"));
            let model = real_engine::model::Model::from_bytes(&std::fs::read(file).unwrap());
            let model = model.unwrap();
            let found = model.nodes.iter().any(|node| node.name.starts_with(nodes));
            assert!(found, "{name}{ending} has no {nodes}");
        }
    }
    let problem = hands.run("model_save", json!({ "object": "Cube" }));
    assert!(problem.unwrap_err().contains("built-in"));

    // A model takes the place of a built-in thing.
    hands.ok(
        "prefab_replace",
        json!({ "objects": ["Old one"], "with": "models/treasure.glb" }),
    );
    let document = &hands.robot.workspace().document;
    let nodes = document.ids().iter().filter_map(|id| document.get(*id));
    let changed = nodes.into_iter().find(|node| node.name == "Old one");
    let changed = changed.unwrap();
    assert_eq!(changed.prefab.as_deref(), Some("models/treasure.glb"));
    let left = ["Figure", "AnimationPlayer"].map(|name| changed.components.contains_key(name));
    assert_eq!(left, [false, false]);

    // Another kind starts with its own usual numbers.
    let text = |text: &str| real_scene::RawValue::from_ron(text).unwrap().to_owned();
    let of = |before: &str, after: &str| {
        crate::inspector::of_new_kind("Prop", &text(before), &text(after))
    };
    let door = of(
        "(kind: Chest, size: (9, 9, 9))",
        "(kind: Door, size: (9, 9, 9))",
    );
    let door: real_props::Prop = door.unwrap().into_rust().unwrap();
    assert_eq!(door, real_props::Prop::of(real_props::PropKind::Door));
    assert!(of("(kind: Chest)", "(kind: Chest, open: 1.0)").is_none());
    // So do another topping and another body.
    let snow = of("(kind: Block)", "(kind: Block, body: Earth, top: Snow)");
    let snow: real_props::Prop = snow.unwrap().into_rust().unwrap();
    assert_eq!(snow.top_color, real_props::Topping::Snow.color());
    assert_eq!(snow.body, real_props::Body::Earth);
}

#[test]
fn models_and_objects_can_be_cleaned_up() {
    let folder = Folder::new("clean");
    let mut hands = Hands::new();
    hands.ok(
        "project_create",
        json!({"folder": folder.0, "name": "Clean", "kind": "3D", "game": "Empty"}),
    );
    let part = |name: &str, scale: Value| json!({"kind": "Cube", "name": name, "parent": "Cross", "scale": scale});
    hands.ok("objects_create", json!({"objects": [{"name": "Cross"}]}));
    hands.ok(
        "objects_create",
        json!({"objects": [part("Long", json!([3, 1, 1])), part("Tall", json!([1, 3, 1])), part("Core", json!(0.5))]}),
    );
    let answer = hands.ok(
        "model_clean_up",
        json!({"objects": ["Cross"], "only_look": true}),
    );
    assert!(answer.contains("36 to 44 triangles"), "{answer}");
    assert!(answer.contains("Nothing was changed"), "{answer}");
    let has_mesh = |hands: &mut Hands| {
        let document = &hands.robot.workspace().document;
        let core = find_by_name(document, "Core").and_then(|id| document.get(id));
        let core = core.expect("its collider stays");
        assert!(core.components.contains_key("Collider"));
        core.components.contains_key("MeshRenderer")
    };
    assert!(has_mesh(&mut hands));
    let answer = hands.ok(
        "model_clean_up",
        json!({"objects": ["Cross"], "closed": true}),
    );
    assert!(answer.contains("the shape is closed"), "{answer}");
    assert!(answer.contains("Cross original"), "{answer}");
    assert!(!has_mesh(&mut hands));
    hands.ok("edit_undo", json!({}));
    assert!(has_mesh(&mut hands));

    let answer = hands.ok("model_clean_up", json!({"model": "Cross original"}));
    assert!(
        answer.contains("Cross original clean.prefab.ron"),
        "{answer}"
    );
    let problem = hands.run(
        "model_clean_up",
        json!({"model": "Cross original", "objects": ["Cross"]}),
    );
    assert!(problem.unwrap_err().contains("either"));
    let problem = hands.run("model_clean_up", json!({"objects": ["Cross"], "weld": 5}));
    assert!(problem.unwrap_err().contains("weld"));
}

/// The tool with which an assistant does what a menu does. Without a `_`, so
/// that whoever teaches the editor something new has to name its tool here.
fn tool_of_action(action: &Action) -> &'static str {
    match action {
        Action::Create(..) | Action::Effect(..) | Action::Part(..) => "objects_create",
        Action::Rename(_) | Action::Switch(_) => "object_change",
        Action::Duplicate => "objects_duplicate",
        Action::Delete => "objects_delete",
        Action::Focus => "view_look",
        Action::MakePrefab(_) => "prefab_make",
        Action::MakeFlat(_) | Action::EditSprite(_) => "sprite_set",
        Action::Unpack(_) => "prefab_unpack",
        Action::EditPrefab(_) => "prefab_open",
        Action::Replace(..) => "prefab_replace",
        Action::SaveModel(_) => "model_save",
        Action::CleanUp => "model_clean_up",
        Action::SelectAll => "objects_select",
    }
}

/// The same for windows. `None` is for what only the user decides.
fn tool_of_dialog(dialog: &Dialog) -> Option<&'static str> {
    match dialog {
        Dialog::Unsaved(_) | Dialog::Recover(_) => None,
        Dialog::NewScene(..) => Some("scene_new"),
        // An assistant writes the file itself.
        Dialog::NewScript(..) | Dialog::NewShader(..) => Some("project_files"),
        Dialog::NewGeometry(..) => Some("geometry_from_markdown"),
        Dialog::Export | Dialog::Exported(_) => Some("project_export"),
        Dialog::Worlds => Some("world_build"),
        Dialog::Sprite => Some("sprite_set"),
        Dialog::FakeScene => Some("scene_fake_3d"),
        Dialog::Texture => Some("texture_set"),
        Dialog::NewModel => Some("model_build"),
        Dialog::Tileset(_) => Some("tileset_change"),
        Dialog::CleanUp(_) => Some("model_clean_up"),
    }
}

#[test]
fn assistants_reach_what_the_menus_reach() {
    let id = crate::document::Id::default();
    let actions = [
        Action::Create("", None),
        Action::Rename(id),
        Action::Duplicate,
        Action::Delete,
        Action::Focus,
        Action::MakePrefab(id),
        Action::MakeFlat(id),
        Action::EditSprite(String::new()),
        Action::Unpack(id),
        Action::EditPrefab(String::new()),
        Action::Replace(id, String::new(), false),
        Action::SaveModel(id),
        Action::CleanUp,
        Action::SelectAll,
    ];
    let dialogs = [
        Dialog::NewScene(String::new(), None),
        Dialog::NewShader(String::new(), None),
        Dialog::NewGeometry(String::new(), None),
        Dialog::Export,
        Dialog::Worlds,
        Dialog::Sprite,
        Dialog::FakeScene,
        Dialog::Texture,
        Dialog::NewModel,
    ];
    let wanted = actions.iter().map(tool_of_action);
    let wanted = wanted.chain(dialogs.iter().filter_map(tool_of_dialog));
    let tools = super::tools::document();
    for tool in wanted.chain(["tileset_change", "quality_set"]) {
        assert!(tools.contains(&format!("## {tool}\n")), "no tool {tool}");
    }
}

/// An assistant that does not know that something exists builds it anew.
#[test]
fn the_skill_names_every_part_of_the_engine() {
    let skill = super::files::SKILL;
    let tools = super::tools::document();
    let groups = tools.lines().filter_map(|line| line.strip_prefix("## "));
    // Not the headings of an example in a description.
    let groups = groups.filter(|name| name.starts_with(char::is_lowercase));
    for tool in groups {
        let group = tool.split('_').next().unwrap_or(tool);
        assert!(skill.contains(group), "the skill says nothing about {tool}");
    }
    let mut app = App::new();
    app.add_plugin(real_runtime::plugin);
    let api = app.world.resource::<real_script::ScriptApi>();
    for item in api.items() {
        if let Some((group, _)) = item.name.split_once('.') {
            let group = format!("{group}.");
            assert!(
                skill.contains(&group) || skill.contains(&group.replace("object.", "entity.")),
                "the skill says nothing about {}",
                item.name
            );
        }
    }
}

#[test]
fn assistants_see_how_fast_a_game_is_and_change_its_quality() {
    let (_folder, mut hands) = empty_project("quality");
    let shown = hands.ok("quality_set", json!({}));
    assert!(
        shown.contains("quality high") && shown.contains("shadows: high"),
        "{shown}"
    );
    let low = hands.ok(
        "quality_set",
        json!({ "level": "low", "auto": true, "textures": "half",
                "parts": { "shadows": "Ultra", "soft_edges": "off" } }),
    );
    for part in [
        "quality low, auto is on",
        "models: half",
        "shadows: ultra, set",
        "soft edges: off, set",
    ] {
        assert!(low.contains(part), "{part}\n{low}");
    }
    let back = hands.ok("quality_set", json!({ "parts": { "shadows": "auto" } }));
    assert!(back.contains("shadows: low ("), "{back}");
    for (bad, said) in [
        (json!({ "level": "best" }), "lowest, low, medium"),
        (json!({ "parts": { "sun": "low" } }), "clouds"),
        (json!({ "parts": { "glow": "low" } }), "off, high"),
    ] {
        let problem = hands.run("quality_set", bad).unwrap_err();
        assert!(problem.contains(said), "{problem}");
    }
    hands.ok("game_start", json!({}));
    hands.robot.wait(60);
    let status = hands.ok("game_status", json!({}));
    assert!(status.contains("pictures a second"), "{status}");
    assert!(status.contains("Quality: low, auto"), "{status}");
    hands.ok("game_stop", json!({}));
}

#[test]
fn the_assistant_wires_objects_and_events() {
    let (folder, mut hands) = empty_project("wiring");
    let scripts = folder.0.join("scripts");
    std::fs::create_dir_all(&scripts).unwrap();
    let bell = "local Bell = {\n\
        \t-- Who hears it.\n\
        \tguest = object(),\n\
        \trung = event(),\n}\n\
        function Bell:ring() self.rung:fire(3) end\n\
        return Bell";
    std::fs::write(scripts.join("bell.lua"), bell).unwrap();
    hands.ok(
        "objects_create",
        json!({"objects": [
            {"name": "Lamp", "kind": "Cube"},
            {"name": "Bell", "kind": "Cube", "scripts": ["scripts/bell.lua"]},
        ]}),
    );
    let shown = hands.ok("script_describe", json!({"object": "Bell"}));
    for words in [
        "guest (object): none. Who hears it.",
        "ring",
        "object.visible",
    ] {
        assert!(shown.contains(words), "{words} is not in {shown}");
    }
    let call = json!([{"object": "Lamp", "function": "object.visible", "value": false}]);
    let shown = hands.ok(
        "script_set",
        json!({"object": "Bell", "values": {"guest": "Lamp", "rung": call},
            "events": {"on_click": [{"function": "ring"}]}}),
    );
    for words in [
        "Lamp here",
        "object.visible of Lamp with false",
        "ring of itself",
    ] {
        assert!(shown.contains(words), "{words} is not in {shown}");
    }
    // A new name of the object is a new name in all fields.
    hands.ok("object_change", json!({"object": "Lamp", "name": "Light"}));
    let shown = hands.ok("script_describe", json!({"object": "Bell"}));
    assert!(shown.contains("object.visible of Light"), "{shown}");
    for wrong in [
        json!({"object": "Bell", "values": {"guest": "Nobody"}}),
        json!({"object": "Bell", "values": {"speed": 1}}),
        json!({"object": "Bell", "events": {"on_click": [{"function": "sing"}]}}),
        json!({"object": "Bell", "events": {"on_rain": []}}),
    ] {
        assert!(hands.run("script_set", wrong).is_err());
    }
}
