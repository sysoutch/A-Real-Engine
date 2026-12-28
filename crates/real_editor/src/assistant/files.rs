//! The files a project needs so that an assistant can work in it: where the
//! MCP server is, the skill that says how to use it, and a note for
//! assistants that read `AGENTS.md`.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

pub(super) const SKILL: &str = include_str!("../../../../.claude/skills/real-engine/SKILL.md");
const SKILL_FILE: &str = ".claude/skills/real-engine/SKILL.md";
const SERVERS_FILE: &str = ".mcp.json";
const SERVER: &str = "real-engine";
const NOTE_FILE: &str = "AGENTS.md";
const CLAUDE_FILE: &str = "CLAUDE.md";
/// The programs, without the end of their names.
const PROGRAM: &str = "real_mcp";
const EDITOR: &str = "real_editor";
/// In the user's settings folder: where the editor is.
const ADDRESS_FILE: &str = "engine.txt";

/// What comes first in an `AGENTS.md` that is new.
const INTRODUCTION: &str = "# NAME

A game made with A Real Engine. The project is this folder: `project.ron`,
scenes in `scenes`, scripts in `scripts`, and models, images, sounds and
materials in their folders.
";

/// Between these two lines of `AGENTS.md` is what the engine wrote. The rest
/// is the user's.
const BEGIN: &str = "<!-- A Real Engine: begin. \"Set up for this project\" renews this part. \
    Your own notes are safe above and below it. -->";
const BEGINS: &str = "<!-- A Real Engine: begin.";
const END: &str = "<!-- A Real Engine: end -->";

const NOTE: &str = "## For assistants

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

### If the `real-engine` tools are missing

`.mcp.json` names a program of the engine with its full path, which is another one
on each computer. If that file does not exist here, the project was set up elsewhere:

1. Find the editor. Each time it starts, it writes its own path into `engine.txt`:
   - Windows: `%APPDATA%\\RealEngine\\engine.txt`
   - Linux: `$XDG_CONFIG_HOME/RealEngine/engine.txt`, usually `~/.config/RealEngine/engine.txt`
2. Run that program with `--set-up` and this folder: `<editor> --set-up .`
   It writes the path for this computer into `.mcp.json` and renews this part and the skill.
3. Ask the user to start the assistant again in this folder, because it reads `.mcp.json` only then.

Without an `engine.txt`, the engine is not installed here or was never started. Ask the user to
get it from <https://arealengine.com/> and to open this project in it once, which writes the path too.
";

/// Notes for assistants as the engine and its website had them before the part
/// had a beginning and an end. A file that still is one of them, whatever the
/// name in its first line, holds nothing of the user's.
const OLD_NOTES: [u64; 8] = [
    0xdbe5_f6e3_a9ff_d0f0,
    0x25ed_e556_0cc8_46a4,
    0x15ad_8d68_382f_ae45,
    0xe19e_1499_4b26_5e70,
    0x27db_2bfa_4481_6668,
    0x9939_e3bf_807a_75ec,
    0x06d3_7932_384f_f19b,
    0xa68f_6880_e3c3_2e3f,
];

/// The text without its first line, as a number that stays the same (FNV-1a).
/// Ends of lines do not count.
fn fingerprint(text: &str) -> u64 {
    let lines: Vec<&str> = text.trim().lines().skip(1).map(str::trim_end).collect();
    let bytes = lines.join("\n");
    bytes.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// What `AGENTS.md` says after a setup.
fn note(old: Option<&str>, name: &str) -> String {
    let part = format!("{BEGIN}\n\n{NOTE}\n{END}");
    let new = || format!("{}\n{part}\n", INTRODUCTION.replace("NAME", name));
    let Some(old) = old.filter(|old| !old.trim().is_empty()) else {
        return new();
    };
    if OLD_NOTES.contains(&fingerprint(old)) {
        return new();
    }
    let begin = old.find(BEGINS);
    let end = begin.and_then(|begin| Some(begin + old[begin..].find(END)? + END.len()));
    match (begin, end) {
        (Some(begin), Some(end)) => format!("{}{part}{}", &old[..begin], &old[end..]),
        // Without its end, nobody can say where the user's words go on.
        (Some(_), None) => old.into(),
        (None, _) => format!("{}\n\n{part}\n", old.trim_end()),
    }
}

/// What [`set_up`] did.
#[derive(Debug, Default)]
pub struct Written {
    pub made: Vec<&'static str>,
    pub renewed: Vec<&'static str>,
    pub kept: Vec<&'static str>,
}

impl Written {
    pub fn summary(&self) -> String {
        let parts = [
            ("Wrote", &self.made, ""),
            ("Renewed", &self.renewed, ""),
            ("Left", &self.kept, " as it is"),
        ];
        let mut text = String::new();
        for (did, files, end) in parts {
            if !files.is_empty() {
                text += &format!("{did} {}{end}. ", files.join(", "));
            }
        }
        text + "Start the assistant in the project's folder to use them."
    }

    fn add(&mut self, file: &'static str, old: Option<&str>, new: &str) -> bool {
        let files = match old {
            None => &mut self.made,
            Some(old) if old == new => &mut self.kept,
            Some(_) => &mut self.renewed,
        };
        files.push(file);
        old != Some(new)
    }
}

/// The engine on this computer.
#[derive(Debug, Clone)]
struct Engine {
    /// The MCP server next to the editor.
    server: Option<PathBuf>,
    /// The editor, if it is one of a game with components of its own.
    own_editor: Option<PathBuf>,
}

/// The name of a program without its folder, also if it is written as on
/// another system.
fn program_name(command: &str) -> &str {
    let name = command.rsplit(['/', '\\']).next().unwrap_or(command);
    name.strip_suffix(".exe").unwrap_or(name)
}

/// Whether a server of the engine is meant that is not on this computer.
fn is_gone(command: &str) -> bool {
    if program_name(command) != PROGRAM || command.contains("${") {
        return false;
    }
    if command.contains(['/', '\\']) {
        return !Path::new(command).is_file();
    }
    // Only a name: the system looks for it.
    let name = format!("{PROGRAM}{}", std::env::consts::EXE_SUFFIX);
    let folders = std::env::var_os("PATH").unwrap_or_default();
    !std::env::split_paths(&folders).any(|folder| folder.join(&name).is_file())
}

impl Engine {
    /// The program next to this editor.
    fn here() -> Self {
        let name = format!("{PROGRAM}{}", std::env::consts::EXE_SUFFIX);
        let editor = std::env::current_exe().ok();
        let server = editor
            .as_ref()
            .and_then(|path| Some(path.parent()?.join(&name)))
            .filter(|path| path.is_file());
        let own_editor =
            editor.filter(|path| server.is_some() && path.file_stem() != Some(EDITOR.as_ref()));
        Self { server, own_editor }
    }

    /// How an assistant starts the MCP server.
    fn entry(&self) -> Value {
        let command = match &self.server {
            Some(path) => path.to_string_lossy().into_owned(),
            // Then it has to be on the PATH.
            None => PROGRAM.into(),
        };
        let mut entry = json!({ "command": command, "args": [] });
        if let Some(editor) = &self.own_editor {
            entry["args"] = json!(["--editor", editor.to_string_lossy()]);
        }
        entry
    }

    /// Lets an entry start this engine's server. One that starts something
    /// else is the user's own. What else it says stays.
    fn renew(&self, entry: &mut Value) {
        let (Some(server), Some(command)) = (
            &self.server,
            entry
                .get("command")
                .and_then(Value::as_str)
                .map(String::from),
        ) else {
            return;
        };
        let has_folder = command.contains(['/', '\\']) && !command.contains("${");
        let is_engine = program_name(&command) == PROGRAM;
        if !is_engine || !(has_folder || is_gone(&command)) {
            return;
        }
        entry["command"] = json!(server.to_string_lossy());
        let old = entry.get("args").and_then(Value::as_array).cloned();
        let mut old = old.unwrap_or_default().into_iter();
        let mut arguments = Vec::new();
        while let Some(argument) = old.next() {
            if !matches!(argument.as_str(), Some("--editor" | "--project")) {
                arguments.push(argument);
                continue;
            }
            // Paths of another computer lead nowhere.
            let replaced = argument == "--editor" && self.own_editor.is_some();
            let path = old.next();
            let there = |path: &Value| path.as_str().is_some_and(|path| Path::new(path).exists());
            if let Some(path) = path.filter(|path| there(path) && !replaced) {
                arguments.extend([argument, path]);
            }
        }
        if let Some(editor) = &self.own_editor {
            arguments.extend([json!("--editor"), json!(editor.to_string_lossy())]);
        }
        entry["args"] = json!(arguments);
    }
}

/// The text of a file, or `None` if there is none.
fn read(folder: &Path, file: &str) -> Result<Option<String>, String> {
    match std::fs::read_to_string(folder.join(file)) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("could not read {file}: {error}")),
    }
}

fn write(folder: &Path, file: &str, text: &str) -> Result<(), String> {
    let path = folder.join(file);
    let made = path.parent().map_or(Ok(()), std::fs::create_dir_all);
    made.and_then(|()| std::fs::write(&path, text))
        .map_err(|error| format!("could not write {file}: {error}"))
}

fn servers_in(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|error| format!("{SERVERS_FILE} is not valid JSON: {error}"))
}

/// The command that starts the engine's server in a project.
fn command_in(folder: &Path) -> Option<String> {
    let servers = servers_in(&read(folder, SERVERS_FILE).ok()??).ok()?;
    let command = servers["mcpServers"][SERVER]["command"].as_str()?;
    Some(command.into())
}

/// Whether an assistant finds what it needs in a project.
pub fn is_set_up(folder: &Path) -> bool {
    let has_server = match command_in(folder) {
        Some(command) => !is_gone(&command),
        // Whatever it is, the user wrote it.
        None => folder.join(SERVERS_FILE).is_file(),
    };
    folder.join(SKILL_FILE).is_file() && has_server
}

/// Writes what is missing, and renews what is the engine's: the skill, its
/// part of `AGENTS.md`, and where the server is. Never changes the user's own
/// notes, and keeps other servers in `.mcp.json`.
pub fn set_up(folder: &Path) -> Result<Written, String> {
    set_up_with(folder, &Engine::here())
}

fn set_up_with(folder: &Path, engine: &Engine) -> Result<Written, String> {
    // Read first, so that nothing is half done if one of them is broken.
    let old_skill = read(folder, SKILL_FILE)?;
    let old_servers = read(folder, SERVERS_FILE)?;
    let old_note = read(folder, NOTE_FILE)?;
    let old_claude = read(folder, CLAUDE_FILE)?;
    let servers = servers_text(old_servers.as_deref(), engine)?;
    let mut written = Written::default();

    if written.add(SKILL_FILE, old_skill.as_deref(), SKILL) {
        write(folder, SKILL_FILE, SKILL)?;
    }
    if written.add(SERVERS_FILE, old_servers.as_deref(), &servers) {
        write(folder, SERVERS_FILE, &servers)?;
    }

    let name = real_runtime::Project::load(folder).map(|project| project.settings.name);
    let name = name.as_deref().unwrap_or("This game");
    let text = as_before(old_note.as_deref(), |old| note(old, name));
    if written.add(NOTE_FILE, old_note.as_deref(), &text) {
        write(folder, NOTE_FILE, &text)?;
    }
    // If one is a link to the other, it is written already.
    let same = old_claude.is_some()
        && real_mcp::same_folder(&folder.join(CLAUDE_FILE), &folder.join(NOTE_FILE));
    let text = as_before(old_claude.as_deref(), |old| match old {
        Some(old) if same || old.contains(NOTE_FILE) => old.into(),
        Some(old) if !old.trim().is_empty() => format!("{}\n\n@{NOTE_FILE}\n", old.trim_end()),
        _ => format!("@{NOTE_FILE}\n"),
    });
    if written.add(CLAUDE_FILE, old_claude.as_deref(), &text) {
        write(folder, CLAUDE_FILE, &text)?;
    }
    Ok(written)
}

/// Changes a text and keeps how its lines end.
fn as_before(old: Option<&str>, change: impl Fn(Option<&str>) -> String) -> String {
    match old {
        Some(old) if old.contains("\r\n") => {
            let text = change(Some(&old.replace("\r\n", "\n")));
            text.replace('\n', "\r\n")
        }
        old => change(old),
    }
}

/// What `.mcp.json` says after a setup.
fn servers_text(old: Option<&str>, engine: &Engine) -> Result<String, String> {
    let before = old.map_or(Ok(json!({})), servers_in)?;
    let mut servers = before.clone();
    if !servers.is_object() {
        return Err(format!("{SERVERS_FILE} is not a list of servers"));
    }
    if !servers["mcpServers"].is_object() {
        servers["mcpServers"] = json!({});
    }
    match servers["mcpServers"].get_mut(SERVER) {
        Some(entry) => engine.renew(entry),
        None => servers["mcpServers"][SERVER] = engine.entry(),
    }
    match old {
        // Also keeps how it is written.
        Some(old) if servers == before => Ok(old.into()),
        _ => serde_json::to_string_pretty(&servers)
            .map(|text| text + "\n")
            .map_err(|error| error.to_string()),
    }
}

/// For a project that comes from another computer, or an engine that was moved:
/// names this engine's server if the one in `.mcp.json` does not exist here.
/// Returns whether it changed something.
pub fn mend(folder: &Path) -> Result<bool, String> {
    mend_with(folder, &Engine::here())
}

fn mend_with(folder: &Path, engine: &Engine) -> Result<bool, String> {
    if !command_in(folder).is_some_and(|command| is_gone(&command)) {
        return Ok(false);
    }
    let old = read(folder, SERVERS_FILE)?;
    let new = servers_text(old.as_deref(), engine)?;
    let changes = old.as_deref() != Some(&*new);
    if changes {
        write(folder, SERVERS_FILE, &new)?;
    }
    Ok(changes)
}

/// Writes down where this editor is, for assistants in projects that name an
/// engine on another computer. See [`NOTE`].
pub fn leave_address(settings: &Path) -> std::io::Result<()> {
    let editor = std::env::current_exe()?;
    // One that belongs to a game is not the engine for all projects.
    if editor.file_stem() != Some(EDITOR.as_ref()) {
        return Ok(());
    }
    let (file, text) = (settings.join(ADDRESS_FILE), editor.to_string_lossy());
    if std::fs::read_to_string(&file).is_ok_and(|old| old == text) {
        return Ok(());
    }
    std::fs::create_dir_all(settings)?;
    std::fs::write(file, &*text)
}

#[cfg(test)]
mod tests;
