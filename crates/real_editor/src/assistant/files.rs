//! The files a project needs so that an assistant can work in it: where the
//! MCP server is, the skill that says how to use it, and a note for
//! assistants that read `AGENTS.md`.

use std::path::Path;

use serde_json::{json, Value};

pub(super) const SKILL: &str = include_str!("../../../../.claude/skills/real-engine/SKILL.md");
const SKILL_FILE: &str = ".claude/skills/real-engine/SKILL.md";
const SERVERS_FILE: &str = ".mcp.json";
const SERVER: &str = "real-engine";

const NOTE: &str = "# NAME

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
- Scripts are plain files in `scripts`, in Lua, JavaScript, TypeScript or C#. Write them directly.
- Files that end in `.nodes.ron` are scripts made of nodes. Read and change them with the
  `nodes_…` tools.
- Look at a picture (`view_picture`) after every change that can be seen,
  and play the game (`game_start`) before saying that something works.
";

/// What [`set_up`] did.
#[derive(Debug, Default)]
pub struct Written {
    pub made: Vec<&'static str>,
    pub kept: Vec<&'static str>,
}

impl Written {
    pub fn summary(&self) -> String {
        let mut text = String::new();
        if !self.made.is_empty() {
            text += &format!("Wrote {}.", self.made.join(", "));
        }
        if !self.kept.is_empty() {
            let space = if text.is_empty() { "" } else { " " };
            text += &format!("{space}Left {} as it is.", self.kept.join(", "));
        }
        text + " Start the assistant in the project's folder to use them."
    }
}

/// How an assistant starts the MCP server: the program next to this editor.
fn server() -> Value {
    let name = format!("real_mcp{}", std::env::consts::EXE_SUFFIX);
    let editor = std::env::current_exe().ok();
    let next_to_this = editor
        .as_ref()
        .and_then(|path| Some(path.parent()?.join(&name)))
        .filter(|path| path.exists());
    let command = match &next_to_this {
        Some(path) => path.to_string_lossy().into_owned(),
        // Then it has to be on the PATH.
        None => "real_mcp".into(),
    };
    let mut server = json!({ "command": command, "args": [] });
    // A game with components of its own is its own editor.
    let own_editor = editor.filter(|path| {
        let stem = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned());
        next_to_this.is_some() && stem.as_deref() != Some("real_editor")
    });
    if let Some(editor) = own_editor {
        server["args"] = json!(["--editor", editor.to_string_lossy()]);
    }
    server
}

/// Whether an assistant finds what it needs in a project.
pub fn is_set_up(folder: &Path) -> bool {
    [SKILL_FILE, SERVERS_FILE]
        .iter()
        .all(|file| folder.join(file).is_file())
}

/// Writes what is missing, and renews the skill. Never changes the user's own
/// notes, and keeps other servers in `.mcp.json`.
pub fn set_up(folder: &Path) -> Result<Written, String> {
    let mut written = Written::default();
    let problem = |file: &str, error: std::io::Error| format!("could not write {file}: {error}");
    let write = |file: &'static str, text: &str| {
        let path = folder.join(file);
        let made = path.parent().map_or(Ok(()), std::fs::create_dir_all);
        made.and_then(|()| std::fs::write(&path, text))
            .map_err(|error| problem(file, error))
    };

    let old = std::fs::read_to_string(folder.join(SKILL_FILE)).ok();
    if old.as_deref() == Some(SKILL) {
        written.kept.push(SKILL_FILE);
    } else {
        write(SKILL_FILE, SKILL)?;
        written.made.push(SKILL_FILE);
    }

    let servers = std::fs::read_to_string(folder.join(SERVERS_FILE)).ok();
    let mut servers: Value = match &servers {
        Some(text) => serde_json::from_str(text)
            .map_err(|error| format!("{SERVERS_FILE} is not valid JSON: {error}"))?,
        None => json!({}),
    };
    let known = servers.get("mcpServers").and_then(|all| all.get(SERVER));
    if known.is_some() {
        written.kept.push(SERVERS_FILE);
    } else {
        if !servers.get("mcpServers").is_some_and(Value::is_object) {
            servers["mcpServers"] = json!({});
        }
        servers["mcpServers"][SERVER] = server();
        let text = serde_json::to_string_pretty(&servers).map_err(|error| error.to_string())?;
        write(SERVERS_FILE, &(text + "\n"))?;
        written.made.push(SERVERS_FILE);
    }

    let name = real_runtime::Project::load(folder).map(|project| project.settings.name);
    let note = NOTE.replace("NAME", name.as_deref().unwrap_or("This game"));
    for (file, text) in [("AGENTS.md", note.as_str()), ("CLAUDE.md", "@AGENTS.md\n")] {
        if folder.join(file).exists() {
            written.kept.push(file);
        } else {
            write(file, text)?;
            written.made.push(file);
        }
    }
    Ok(written)
}
