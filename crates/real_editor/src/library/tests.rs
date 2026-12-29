//! A small library in a folder, and a project that takes from it.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use super::entry::{is_path, is_welcome, Shelf};
use super::*;
use crate::pictures::Robot;
use crate::templates::{Game, Kind as Dimension, Recipe};

const DOOR: &str = r#"(
    version: 1,
    entities: [(
        name: Some("Door"),
        components: {
            "MeshRenderer": (mesh: "cube", material: "library/paint/paint.material.ron"),
            "Scripts": [(file: "library/door/door.lua")],
        },
    )],
)"#;
const PAINT: &str = "(surface: Lit, color: (1, 0, 0, 1))";

fn about(name: &str, kind: &str, main: &str, more: &str) -> String {
    format!(
        "(name: {name:?}, about: \"For tests.\", kind: {kind}, tags: [\"test\"], author: \"Someone\", \
         license: \"CC0-1.0\", version: 1, engine: \"0.5.0\", main: {main:?}, {more})"
    )
}

struct Test {
    robot: Robot,
    folder: PathBuf,
}

impl Drop for Test {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.folder).ok();
    }
}

fn put(folder: &Path, files: &[(&str, &str)]) {
    for (name, text) in files {
        let place = folder.join(name);
        std::fs::create_dir_all(place.parent().unwrap()).unwrap();
        std::fs::write(place, text).unwrap();
    }
}

impl Test {
    fn new(name: &str) -> Self {
        let folder = format!("real_library_{}_{name}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        let shop = folder.join("shop");
        let door = about("Door", "Play", "door.prefab.ron", "needs: [\"paint\"]");
        let paint = about("Paint", "Materials", "paint.material.ron", "");
        put(
            &shop,
            &[
                ("entries/door/entry.ron", &door),
                ("entries/door/door.prefab.ron", DOOR),
                ("entries/door/door.lua", "local Door = {}\nreturn Door\n"),
                ("entries/paint/entry.ron", &paint),
                ("entries/paint/paint.material.ron", PAINT),
            ],
        );
        let index = build::index_of(&shop).unwrap();
        put(&shop, &[("index.json", &index)]);
        let mut robot = Robot::new(|_| {}, None);
        let recipe = Recipe::new("Library", Dimension::ThreeD, Game::Empty);
        robot.editor.create(&folder.join("project"), &recipe);
        robot.wait(2);
        robot.workspace().library.store = Store::new(folder.join("kept"));
        robot.workspace().library.read_from(shop);
        let mut test = Self { robot, folder };
        test.until(|library| !library.is_looking());
        assert_eq!(test.library().problem(), None);
        test
    }

    fn library(&mut self) -> &mut Library {
        &mut self.robot.workspace().library
    }

    fn until(&mut self, done: impl Fn(&Library) -> bool) {
        for _ in 0..2000 {
            self.robot.wait(1);
            if done(self.library()) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("it takes too long");
    }

    fn add(&mut self, id: &str) -> Added {
        self.robot.workspace().add_entry(id, Place::Scene).unwrap();
        self.until(|library| library.added.is_some());
        self.library().added.clone().unwrap().unwrap()
    }

    fn text(&mut self, name: &str) -> String {
        let place = self.robot.workspace().project.path(name);
        std::fs::read_to_string(place).unwrap()
    }
}

#[test]
fn what_is_added_brings_all_it_needs_and_replaces_nothing() {
    let mut test = Test::new("add");
    let added = test.add("door");
    assert_eq!(added.main, "library/door/door.prefab.ron");
    assert_eq!(added.files.len(), 3, "{:?}", added.files);
    assert_eq!(test.text("library/paint/paint.material.ron"), PAINT);
    let workspace = test.robot.workspace();
    let node = workspace.document.get(added.object.unwrap()).unwrap();
    assert_eq!(node.name, "Door");
    // The player of the game can read who made it.
    let credits = credits_text(&workspace.project).unwrap();
    assert!(
        credits.contains("Door by Someone: CC0-1.0, scripts and shaders MIT"),
        "{credits}"
    );
    assert!(credits.contains("Paint by Someone: CC0-1.0\n"), "{credits}");

    // What the user changed stays, and a second one stands next to the first.
    let own = "local Door = { own = true }\nreturn Door\n";
    workspace
        .project
        .write("library/door/door.lua", own)
        .unwrap();
    let again = test.add("door");
    assert!(again.files.is_empty());
    assert_ne!(again.object, added.object);
    assert_eq!(test.text("library/door/door.lua"), own);

    // Undo takes the object, not the files.
    let workspace = test.robot.workspace();
    workspace.undo();
    assert!(workspace.document.get(again.object.unwrap()).is_none());
    assert!(workspace.project.path("library/door/door.lua").exists());

    // Materials only come into the project.
    assert_eq!(test.add("paint").object, None);
}

#[test]
fn files_that_were_changed_on_the_way_are_refused() {
    let mut test = Test::new("changed");
    put(
        &test.folder,
        &[("shop/entries/paint/paint.material.ron", "(surface: Lat)")],
    );
    test.robot
        .workspace()
        .add_entry("door", Place::Scene)
        .unwrap();
    test.until(|library| library.added.is_some());
    assert!(test.library().added.clone().unwrap().is_err());
    let workspace = test.robot.workspace();
    assert!(!workspace.project.path("library").exists());
}

#[test]
fn without_a_connection_the_last_list_does() {
    let mut test = Test::new("offline");
    test.add("door");
    let nowhere = test.folder.join("nowhere");
    let library = test.library();
    library.index = None;
    library.read_from(nowhere);
    test.until(|library| !library.is_looking());
    let library = test.library();
    assert!(library.problem().is_some());
    assert_eq!(library.index.as_ref().unwrap().entries.len(), 2);
    // What was fetched once can be added again.
    std::fs::remove_dir_all(test.robot.workspace().project.path("library")).unwrap();
    assert_eq!(test.add("door").files.len(), 3);
}

#[test]
fn a_link_shows_an_entry_and_adds_nothing() {
    let mut test = Test::new("link");
    test.robot.editor.follow("arealengine://library/door");
    test.until(|library| !library.is_finding());
    assert_eq!(test.library().shown.picked.as_deref(), Some("door"));
    assert!(!test.folder.join("project/library/door").exists());
    // One that is not in the list: it is looked for once more, then said.
    test.robot.editor.follow("arealengine://library/zebra");
    test.until(|library| !library.is_finding());
    assert_eq!(test.library().shown.picked, None);

    // In the hub it waits for a project.
    let project = test.folder.join("project");
    test.robot.editor.workspace = None;
    test.robot.editor.follow("arealengine://library/door");
    test.robot.wait(1);
    assert_eq!(test.robot.editor.hub.kept_entry.as_deref(), Some("door"));
    test.robot.editor.open(&project);
    assert_eq!(test.robot.editor.hub.kept_entry, None);
    assert!(test.library().is_finding());
}

#[test]
fn an_assistant_finds_and_adds() {
    let mut test = Test::new("assistant");
    let mut ask = |tool: &str, arguments: Value| {
        let state = &mut Default::default();
        let answer = crate::assistant::call(&mut test.robot.editor, state, tool, &arguments);
        let Ok(crate::assistant::Outcome::When(mut wait)) = answer else {
            panic!("{tool} has to wait");
        };
        loop {
            if let Some(result) = wait(&mut test.robot.editor) {
                return result;
            }
            test.robot.wait(1);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    };
    let found = ask("library_search", json!({ "kind": "ready to play" })).unwrap();
    assert!(
        found.contains("`door` Door") && !found.contains("Paint"),
        "{found}"
    );
    let at = json!({ "entry": "door", "position": [3, 0, -2] });
    let added = ask("library_add", at).unwrap();
    assert!(added.contains("library/door/door.lua"), "{added}");
    let unknown = ask("library_add", json!({ "entry": "dragon" })).unwrap_err();
    assert!(unknown.contains("library_search"), "{unknown}");
}

#[test]
fn lists_that_want_to_leave_the_folder_are_not_believed() {
    for bad in [
        "../x.lua",
        "/x.lua",
        "c:/x.lua",
        "a//x.lua",
        "a/../x.lua",
        "con.lua",
        "X.lua",
        "",
    ] {
        assert!(!is_path(bad), "{bad}");
    }
    for bad in ["run.exe", "x.cs", "main.scene.ron", "x", "x.gltf"] {
        assert!(!is_welcome(bad), "{bad}");
    }
    assert!(is_path("sounds/open.wav") && is_welcome("sounds/open.wav"));
    let file = json!({ "path": "../../x.lua", "bytes": 1, "sha256": "0".repeat(64) });
    let card = json!({
        "name": "Bad", "about": "No.", "kind": "Play", "author": "x", "license": "CC0-1.0",
        "version": 1, "engine": "0.5.0", "main": "../../x.lua",
    });
    let list = json!({ "format": 1, "entries": [{ "id": "bad", "card": card, "files": [file] }] });
    assert!(Index::read(&list.to_string()).unwrap().entries.is_empty());
}

/// Reads the library that is online: `cargo test -p real_editor online -- --ignored`.
#[test]
#[ignore = "needs a connection"]
fn the_library_online_can_be_read() {
    let mut test = Test::new("online");
    let store = test.library().store.clone();
    let job = fetch::index(fetch::Source::Servers(fetch::SERVERS), store.clone());
    let index = wait_for(&job).unwrap();
    let chest = index.entries.iter().find(|one| one.id == "treasure-chest");
    let wanted: Vec<_> = fetch::Wanted::of(chest.unwrap()).collect();
    let files = wanted.iter().map(|one| one.file.clone());
    let files: Vec<_> = files.collect();
    wait_for(&fetch::files(
        fetch::Source::Servers(fetch::SERVERS),
        store.clone(),
        wanted,
    ))
    .unwrap();
    assert!(files.iter().all(|file| store.read(file).is_some()));
}

fn wait_for<T: Send + 'static>(job: &fetch::Job<T>) -> Result<T, String> {
    loop {
        if let Some(result) = job.result() {
            return result;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Every kind is on one shelf, and those of models also on the one they share.
#[test]
fn models_share_a_shelf() {
    for kind in Kind::ALL {
        let on: Vec<Shelf> = Shelf::all().filter(|shelf| shelf.has(kind)).collect();
        let shared = Shelf::Of(kind).is_part();
        assert_eq!(on.len(), if shared { 3 } else { 2 }, "{kind:?}");
        assert_eq!(on.contains(&Shelf::Models), shared);
    }
    assert_eq!(Shelf::from_name("models"), Some(Shelf::Models));
    assert_eq!(Shelf::from_name("play"), Some(Shelf::Of(Kind::Play)));
    assert_eq!(Shelf::from_name("zebras"), None);
}
