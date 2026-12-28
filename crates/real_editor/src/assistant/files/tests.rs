use super::*;

/// A project and an engine in a folder that is removed again.
struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Self {
        let name = format!("real_set_up_{}_{name}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        std::fs::create_dir_all(folder.join("engine")).unwrap();
        for program in ["real_mcp", "real_mcp.exe", "own_editor"] {
            std::fs::write(folder.join("engine").join(program), "").unwrap();
        }
        Self(folder)
    }

    fn engine(&self) -> Engine {
        Engine {
            server: Some(self.0.join("engine/real_mcp")),
            own_editor: None,
        }
    }

    fn write(&self, file: &str, text: &str) {
        write(&self.0, file, text).unwrap();
    }

    fn read(&self, file: &str) -> String {
        read(&self.0, file).unwrap().unwrap()
    }

    fn entry(&self) -> Value {
        servers_in(&self.read(SERVERS_FILE)).unwrap()["mcpServers"][SERVER].clone()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

const ELSEWHERE: &str = r#"{ "mcpServers": {
    "other": { "command": "x" },
    "real-engine": { "command": "C:\\Programs\\A Real Engine\\real_mcp.exe", "args": [], "env": { "A": "b" } }
} }"#;

#[test]
fn a_project_from_another_computer_finds_the_engine_here() {
    let place = Place::new("elsewhere");
    let engine = place.engine();
    let here = engine.server.as_ref().unwrap().to_str().unwrap();
    place.write(SERVERS_FILE, ELSEWHERE);
    place.write(SKILL_FILE, SKILL);
    assert!(!is_set_up(&place.0));

    // Opening it is enough, and changes nothing else.
    assert!(mend_with(&place.0, &engine).unwrap());
    assert_eq!(place.entry()["command"], here);
    assert_eq!(place.entry()["env"]["A"], "b");
    assert!(place.read(SERVERS_FILE).contains("other"));
    assert!(is_set_up(&place.0));
    assert!(!place.0.join(NOTE_FILE).exists());
    assert!(!mend_with(&place.0, &engine).unwrap());

    // So does the menu.
    place.write(SERVERS_FILE, ELSEWHERE);
    let written = set_up_with(&place.0, &engine).unwrap();
    assert_eq!(written.renewed, [SERVERS_FILE]);
    assert_eq!(place.entry()["command"], here);
}

#[test]
fn the_menu_names_this_engine_also_if_the_other_one_is_there() {
    let place = Place::new("moved");
    let engine = place.engine();
    let other = place.0.join("engine/real_mcp.exe");
    let text = json!({ "mcpServers": { SERVER: { "command": other, "args": [] } } });
    place.write(SERVERS_FILE, &text.to_string());
    assert!(!mend_with(&place.0, &engine).unwrap());
    set_up_with(&place.0, &engine).unwrap();
    assert_eq!(place.entry()["command"], json!(engine.server));
}

#[test]
fn servers_that_the_user_wrote_stay() {
    let place = Place::new("own");
    for entry in [
        json!({ "command": "cargo", "args": ["run", "-q", "-p", "real_mcp"] }),
        json!({ "command": "${ENGINE}/real_mcp" }),
        json!({ "type": "http", "url": "http://localhost:1" }),
    ] {
        let text = json!({ "mcpServers": { SERVER: entry } }).to_string();
        place.write(SERVERS_FILE, &text);
        assert!(!mend_with(&place.0, &place.engine()).unwrap());
        set_up_with(&place.0, &place.engine()).unwrap();
        assert_eq!(place.read(SERVERS_FILE), text);
        assert!(is_set_up(&place.0), "{text}");
    }
    // A file that cannot be read is not replaced, and nothing else is written.
    std::fs::remove_file(place.0.join(SKILL_FILE)).unwrap();
    place.write(SERVERS_FILE, "{ broken");
    assert!(set_up_with(&place.0, &place.engine()).is_err());
    assert_eq!(place.read(SERVERS_FILE), "{ broken");
    assert!(!place.0.join(SKILL_FILE).exists());
}

#[test]
fn arguments_stay_unless_they_lead_nowhere() {
    let place = Place::new("arguments");
    let mut engine = place.engine();
    let own = json!(place.0.join("engine/own_editor"));
    let old = |arguments: Value| json!({ "command": "/gone/real_mcp", "args": arguments });
    let cases = [
        (json!(["--editor", "/gone/game"]), json!([])),
        (json!(["--project", "/gone", "-x"]), json!(["-x"])),
        (json!(["--editor", own]), json!(["--editor", own])),
    ];
    for (before, after) in cases {
        let mut entry = old(before);
        engine.renew(&mut entry);
        assert_eq!(entry["args"], after);
    }
    // The editor of a game names itself.
    engine.own_editor = Some(place.0.join("engine/own_editor"));
    let mut entry = old(json!(["--editor", "/gone/game"]));
    engine.renew(&mut entry);
    assert_eq!(entry["args"], json!(["--editor", own]));
}

#[test]
fn notes_are_renewed_and_words_of_the_user_stay() {
    let new = note(None, "Pond");
    assert!(new.starts_with("# Pond\n"));
    assert_eq!(note(Some(&new), "Pond"), new);

    // Only the part of the engine changes.
    let begin = new.find(BEGINS).unwrap();
    let old = format!("# Mine\n\nBefore\n\n{BEGINS} -->\nOutdated\n{END}\n\nAfter\n");
    let renewed = note(Some(&old), "Pond");
    assert!(renewed.starts_with("# Mine\n\nBefore\n\n"));
    assert!(renewed.ends_with(&format!("{}\n\nAfter\n", new[begin..].trim_end())));
    assert!(!renewed.contains("Outdated"));

    // Notes without such a part get one below.
    let added = note(Some("# Mine\n\nWords\n"), "Pond");
    assert_eq!(added, format!("# Mine\n\nWords\n\n{}", &new[begin..]));
    assert_eq!(note(Some(&added), "Pond"), added);

    // Without its end, the part is left alone.
    let cut = format!("{BEGINS} -->\nWords\n");
    assert_eq!(note(Some(&cut), "Pond"), cut);
}

/// As the engine wrote it at first.
const FIRST_NOTE: &str = "# Pond

A game made with A Real Engine. The project is this folder: `project.ron`,
scenes in `scenes`, scripts in `scripts`, and models, images, sounds and
materials in their folders.

## For assistants

- Work in the open editor through the tools of the `real-engine` MCP server
  (see `.mcp.json`), so the user can watch. Start with `editor_status`.
- Read the skill in `.claude/skills/real-engine/SKILL.md` first. It says how
  scenes, components, materials, scripts and play testing work.
- Do not edit `.scene.ron` or `.material.ron` files by hand while the editor
  has the project open.
- Scripts are plain files in `scripts`, in Lua or C#. Write them directly.
- Look at a picture (`view_picture`) after every change that can be seen,
  and play the game (`game_start`) before saying that something works.
";

#[test]
fn old_notes_of_the_engine_are_replaced_unless_the_user_changed_them() {
    let new = note(None, "Pond");
    assert_eq!(note(Some(FIRST_NOTE), "Pond"), new);
    let on_windows = FIRST_NOTE.replace('\n', "\r\n");
    assert_eq!(note(Some(&on_windows), "Pond"), new);
    let changed = format!("{FIRST_NOTE}- Ask before you delete anything.\n");
    assert!(note(Some(&changed), "Pond").starts_with(&changed));
}

#[test]
fn claude_reads_the_notes_and_lines_end_as_before() {
    let place = Place::new("claude");
    place.write(CLAUDE_FILE, "Be brief.\r\nUse Lua.\r\n");
    place.write(NOTE_FILE, "Mine\r\n");
    let written = set_up_with(&place.0, &place.engine()).unwrap();
    assert_eq!(written.renewed, [NOTE_FILE, CLAUDE_FILE]);
    let claude = place.read(CLAUDE_FILE);
    assert_eq!(claude, "Be brief.\r\nUse Lua.\r\n\r\n@AGENTS.md\r\n");
    let note = place.read(NOTE_FILE);
    assert!(note.starts_with("Mine\r\n\r\n<!--"));
    assert_eq!(note.matches('\n').count(), note.matches("\r\n").count());
    let again = set_up_with(&place.0, &place.engine()).unwrap();
    assert!(
        again.made.is_empty() && again.renewed.is_empty(),
        "{again:?}"
    );
}
