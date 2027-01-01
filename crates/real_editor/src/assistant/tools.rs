//! Everything an assistant can do in the editor. To add a tool, write its
//! function and add it to `TOOLS`. The program `real_mcp` asks for the list,
//! so nothing else has to change.
//!
//! Tools answer in plain text that is easy to read for a model. Components,
//! materials and the environment are written as in the project's files, so
//! what a tool shows can be given back to another one.

mod changes;
mod list;
mod play;
mod project;
mod scenes;
mod surfaces;

pub(super) use changes::{apply, set_component};
pub(super) use list::TOOLS;
use list::{OBJECT, SCREEN, SPEC, UNSAVED};
pub(super) use scenes::line_of;
pub(super) use surfaces::written;

use std::fmt::Write;

use real_engine::prelude::*;
use serde_json::{json, Value};

use super::{Outcome, State};
use crate::document::Id;
use crate::editor::Editor;
use crate::workspace::{Dialog, Workspace};

pub(super) type Answer = Result<Outcome, String>;

pub struct Context<'a> {
    pub editor: &'a mut Editor,
    pub state: &'a mut State,
}

pub(super) struct Tool {
    pub(super) name: &'static str,
    pub(super) about: &'static str,
    /// The arguments as the inside of a JSON schema: `"properties"` and
    /// `"required"`.
    input: &'static str,
    run: fn(&mut Context, &Value) -> Answer,
}

/// The tools as an MCP server lists them.
pub fn list() -> Value {
    let tools = TOOLS.iter().map(|tool| {
        let input = tool
            .input
            .replace("OBJECT", OBJECT)
            .replace("SPEC", SPEC)
            .replace("UNSAVED", UNSAVED)
            .replace("THEMES", &json!(real_ui::THEMES).to_string())
            .replace("SCREEN", SCREEN);
        let schema: Value = serde_json::from_str(&format!(r#"{{"type": "object", {input}}}"#))
            .unwrap_or_else(|error| panic!("the arguments of {}: {error}", tool.name));
        json!({ "name": tool.name, "description": tool.about, "inputSchema": schema })
    });
    tools.collect()
}

/// Runs a tool. Everything it changes in the scene is one step of undo.
pub fn call(editor: &mut Editor, state: &mut State, name: &str, arguments: &Value) -> Answer {
    let tool = TOOLS.iter().find(|tool| tool.name == name);
    let tool = tool.ok_or_else(|| format!("There is no tool named `{name}`."))?;
    let mut context = Context { editor, state };
    let answer = (tool.run)(&mut context, arguments);
    if let Some(workspace) = &mut context.editor.workspace {
        workspace.commit();
    }
    answer
}

pub(super) fn done(text: impl Into<String>) -> Answer {
    Ok(Outcome::Done(text.into()))
}

impl Context<'_> {
    pub(super) fn workspace(&mut self) -> Result<&mut Workspace, String> {
        self.editor.workspace.as_mut().ok_or_else(|| {
            "No project is open, the editor shows its hub. Call project_open or project_create."
                .into()
        })
    }

    /// The workspace, if the scene can be changed right now.
    pub(super) fn editing(&mut self) -> Result<&mut Workspace, String> {
        let workspace = self.workspace()?;
        if workspace.play.is_some() {
            return Err("The game is running. Call game_stop before changing the scene.".into());
        }
        if let Some(dialog) = question(workspace) {
            return Err(format!(
                "The editor asks the user something first: {}. Ask them to answer it.",
                dialog_name(dialog)
            ));
        }
        Ok(workspace)
    }

    /// Like [`Self::editing`], for what only a scene has.
    fn in_scene(&mut self) -> Result<&mut Workspace, String> {
        let workspace = self.editing()?;
        if let Some(open) = workspace.prefab() {
            return Err(format!(
                "Only a scene has this, and the prefab {} is being edited. Call prefab_close first.",
                open.name
            ));
        }
        Ok(workspace)
    }
}

/// Refuses to remove, copy or move the object that a prefab is.
fn spare_root(workspace: &Workspace, ids: &[Id]) -> Result<(), String> {
    match ids.iter().find(|&&id| workspace.is_root(id)) {
        Some(&id) => Err(format!(
            "Nothing was changed. {} is the prefab itself, which has to stay one object at the \
             top. Change its components, or the objects inside it.",
            label(workspace, id)
        )),
        None => Ok(()),
    }
}

/// The window that waits for the user. One that only shows how a model grows
/// that the assistant was asked for is in nobody's way.
fn question(workspace: &Workspace) -> Option<&Dialog> {
    let only_shows = |dialog: &&Dialog| {
        matches!(dialog, Dialog::NewModel) && workspace.new_model.asked.is_some()
    };
    workspace
        .dialog
        .as_ref()
        .filter(|dialog| !only_shows(dialog))
}

fn dialog_name(dialog: &Dialog) -> &'static str {
    match dialog {
        Dialog::Unsaved(_) => "whether to save the changes",
        Dialog::NewScene(..) => "the name of a new scene",
        Dialog::NewScript(..) => "the name of a new script",
        Dialog::NewShader(..) => "the name of a new shader",
        Dialog::NewGeometry(..) => "the name of new geometry nodes",
        Dialog::Recover(_) => "whether to bring back unsaved work from the last time",
        Dialog::Export => "what to export the game for",
        Dialog::Exported(_) => "what the export wrote",
        Dialog::Worlds => "the window for worlds made from text",
        Dialog::Tileset(_) => "what the tiles of an image do",
        Dialog::NewModel => "the window for a new model",
        Dialog::Sprite => "the window for sprites made from objects",
        Dialog::FakeScene => "the window that turns the scene into fake 3D",
        Dialog::Texture => "the texture generator",
        Dialog::CleanUp(_) => "how to clean up a model",
    }
}

pub(super) fn text<'a>(arguments: &'a Value, name: &str) -> Option<&'a str> {
    arguments.get(name).and_then(Value::as_str)
}

pub(super) fn need<'a>(arguments: &'a Value, name: &str) -> Result<&'a str, String> {
    text(arguments, name).ok_or_else(|| format!("`{name}` is missing."))
}

pub(super) fn number(arguments: &Value, name: &str) -> Option<f32> {
    arguments
        .get(name)
        .and_then(Value::as_f64)
        .map(|n| n as f32)
}

pub(super) fn whole(arguments: &Value, name: &str) -> Option<u32> {
    arguments
        .get(name)
        .and_then(Value::as_u64)
        .map(|n| n as u32)
}

pub(super) fn vector(arguments: &Value, name: &str) -> Result<Option<Vec3>, String> {
    let Some(value) = arguments.get(name).filter(|value| !value.is_null()) else {
        return Ok(None);
    };
    let numbers: Option<Vec<f32>> = value.as_array().and_then(|list| {
        let numbers = list.iter().map(|n| n.as_f64().map(|n| n as f32));
        numbers.collect()
    });
    match numbers.as_deref() {
        Some([x, y, z]) => Ok(Some(Vec3::new(*x, *y, *z))),
        _ => Err(format!("`{name}` must be three numbers: [x, y, z].")),
    }
}

/// A number without needless digits.
pub(super) fn short(number: f32) -> String {
    let rounded = (number * 100.0).round() / 100.0;
    // Not "-0".
    format!("{}", if rounded == 0.0 { 0.0 } else { rounded })
}

pub(super) fn place_text(place: Vec3) -> String {
    format!(
        "({}, {}, {})",
        short(place.x),
        short(place.y),
        short(place.z)
    )
}

pub(super) fn label(workspace: &Workspace, id: Id) -> String {
    let name = workspace.document.get(id).map(|node| node.name.clone());
    match name.filter(|name| !name.is_empty()) {
        Some(name) => format!("{id} {name}"),
        None => format!("{id} (no name)"),
    }
}

/// The object a tool was given, as a number or a name.
pub(super) fn find(workspace: &Workspace, value: &Value) -> Result<Id, String> {
    let document = &workspace.document;
    let as_number = value
        .as_u64()
        .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()));
    if let Some(id) = as_number {
        if document.get(id).is_some() {
            return Ok(id);
        }
    }
    let Some(name) = value.as_str() else {
        return Err(format!(
            "There is no object {value}. scene_objects lists the objects with their numbers."
        ));
    };
    let named = |id: &&Id| document.get(**id).is_some_and(|node| node.name == name);
    let found: Vec<Id> = document.ids().iter().filter(named).copied().collect();
    match found[..] {
        [id] => Ok(id),
        [] => Err(format!(
            "There is no object named `{name}`. scene_objects lists the objects."
        )),
        _ => Err(format!(
            "{} objects are named `{name}`: {}. Use the number.",
            found.len(),
            found
                .iter()
                .map(Id::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

pub(super) fn find_all(workspace: &Workspace, arguments: &Value) -> Result<Vec<Id>, String> {
    let list = arguments.get("objects").and_then(Value::as_array);
    let list = list.ok_or("`objects` must be a list of numbers or names.")?;
    list.iter().map(|value| find(workspace, value)).collect()
}

fn degrees(rotation: Quat) -> Vec3 {
    let (y, x, z) = rotation.to_euler(EulerRot::YXZ);
    Vec3::new(x.to_degrees(), y.to_degrees(), z.to_degrees())
}

fn from_degrees(angles: Vec3) -> Quat {
    Quat::from_euler(
        EulerRot::YXZ,
        angles.y.to_radians(),
        angles.x.to_radians(),
        angles.z.to_radians(),
    )
}

/// What to do before leaving a scene that has unsaved changes, and the
/// prefabs that are open on top of it.
fn leave(workspace: &mut Workspace, arguments: &Value) -> Result<(), String> {
    if !workspace.is_any_changed() {
        return Ok(());
    }
    if workspace.prefab().is_some() && text(arguments, "unsaved").is_some() {
        let save = text(arguments, "unsaved") == Some("save");
        while workspace.prefab().is_some() {
            if save && workspace.is_changed() && !workspace.save() {
                return Err("The prefab could not be saved, see console_read.".into());
            }
            workspace.close_prefab();
        }
        return leave(workspace, arguments);
    }
    match text(arguments, "unsaved") {
        Some("save") if workspace.save() => Ok(()),
        Some("save") => Err("The scene could not be saved, see console_read.".into()),
        Some("discard") => {
            // Or the next start offers to bring back what was just thrown away.
            workspace.forget_recovery();
            Ok(())
        }
        _ => Err(format!(
            "{} has unsaved changes. Say what to do with them: unsaved \"save\" or \"discard\".",
            workspace.open_names().join(" or ")
        )),
    }
}

/// A number with its word, in the singular where there is one.
pub(super) fn counted(number: usize, word: &str) -> String {
    let many = if number == 1 { "" } else { "s" };
    format!("{number} {word}{many}")
}

/// The tools as a page of the documentation.
pub fn document() -> String {
    let mut text = String::from(
        "# The assistant's tools\n\n\
         What an assistant can do in the open editor, through the `real-engine` MCP \
         server. [Working with an assistant](assistant.md) says how to set it up.\n\n\
         This page is written by `cargo run -p real_editor -- --tools \
         docs/assistant-tools.md`.\n",
    );
    for tool in list().as_array().into_iter().flatten() {
        let name = tool["name"].as_str().unwrap_or_default();
        let about = tool["description"].as_str().unwrap_or_default();
        let _ = write!(text, "\n## {name}\n\n{about}\n");
        let input = &tool["inputSchema"];
        let required: Vec<&str> = input["required"]
            .as_array()
            .map(|names| names.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let Some(properties) = input["properties"]
            .as_object()
            .filter(|all| !all.is_empty())
        else {
            continue;
        };
        text += "\n";
        for (argument, schema) in properties {
            let must = if required.contains(&argument.as_str()) {
                ", needed"
            } else {
                ""
            };
            let choices: Vec<&str> = schema["enum"]
                .as_array()
                .map(|all| all.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            let mut about = schema["description"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            if !choices.is_empty() {
                let space = if about.is_empty() { "" } else { " " };
                let _ = write!(about, "{space}One of: {}.", choices.join(", "));
            }
            let colon = if about.is_empty() { "" } else { ": " };
            let _ = writeln!(text, "- `{argument}`{must}{colon}{about}");
        }
    }
    text
}
