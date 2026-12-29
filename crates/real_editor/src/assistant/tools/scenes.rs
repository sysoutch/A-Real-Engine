//! Scenes, and what is in them.

use super::{degrees, done, find, label, leave, need, place_text, text, Answer, Context};
use crate::document::{Id, Node};
use crate::workspace::{file_label, Next, Workspace};
use real_engine::prelude::*;
use real_runtime::AssetKind;
use serde_json::Value;
use std::fmt::Write;

fn scene_file(workspace: &Workspace, wanted: &str) -> Result<String, String> {
    let scenes = workspace
        .assets
        .iter()
        .filter(|asset| asset.0 == AssetKind::Scene);
    let names: Vec<&String> = scenes.map(|(_, name)| name).collect();
    let fits =
        |name: &&&String| name.as_str() == wanted || file_label(name).eq_ignore_ascii_case(wanted);
    names
        .iter()
        .find(fits)
        .map(|name| name.to_string())
        .ok_or_else(|| {
            let known: Vec<&str> = names.iter().map(|name| name.as_str()).collect();
            format!(
                "There is no scene `{wanted}`. The project has: {}.",
                known.join(", ")
            )
        })
}

pub(super) fn scene_open(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    workspace.refresh();
    let name = scene_file(workspace, need(arguments, "scene")?)?;
    leave(workspace, arguments)?;
    workspace.go_now(Next::Scene(name.clone()));
    if workspace.scene_name != name {
        return Err(format!("{name} could not be read, see console_read."));
    }
    done(format!(
        "Opened {name} with {} objects.",
        workspace.document.ids().len()
    ))
}

pub(super) fn scene_new(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let name = need(arguments, "name")?;
    let simple = |letter: char| letter.is_alphanumeric() || " -_".contains(letter);
    if name.is_empty() || !name.chars().all(simple) {
        return Err("A scene's name can have letters, digits, spaces, - and _.".into());
    }
    let from = match arguments.get("copy_of").and_then(Value::as_str) {
        Some(from) => Some(scene_file(workspace, from)?),
        None => None,
    };
    let before = workspace.scene_name.clone();
    leave(workspace, arguments)?;
    workspace.go_now(Next::NewScene(name.into(), from));
    if workspace.scene_name == before {
        return Err("The scene could not be made, see console_read.".into());
    }
    done(format!("Made and opened {}.", workspace.scene_name))
}

pub(super) fn scene_save(context: &mut Context, _: &Value) -> Answer {
    let workspace = context.workspace()?;
    if workspace.play.is_some() {
        return Err("The game is running. Call game_stop first.".into());
    }
    match workspace.save() {
        true if workspace.prefab().is_some() => done(format!(
            "Saved the prefab {}. It is still open. prefab_close goes back to the scene.",
            workspace.open_name()
        )),
        true => done(format!("Saved {}.", workspace.scene_name)),
        false => Err("Could not save, see console_read.".into()),
    }
}

pub(crate) fn line_of(workspace: &Workspace, id: Id, node: &Node) -> String {
    let mut line = label(workspace, id);
    if let Some(prefab) = &node.prefab {
        let _ = write!(line, "  from {prefab}");
    }
    let parts: Vec<&str> = node
        .components
        .keys()
        .map(String::as_str)
        .filter(|name| *name != "Transform")
        .collect();
    if !parts.is_empty() {
        let _ = write!(line, "  [{}]", parts.join(", "));
    }
    if !crate::interface::is_interface(node) {
        if let Some(transform) = node.transform() {
            let _ = write!(line, "  at {}", place_text(transform.translation));
        }
    }
    line
}

pub(super) fn scene_objects(context: &mut Context, arguments: &Value) -> Answer {
    const MOST: usize = 400;
    let workspace = context.workspace()?;
    let top = match arguments.get("under").filter(|value| !value.is_null()) {
        Some(value) => Some(find(workspace, value)?),
        None => None,
    };
    let filter = text(arguments, "filter").map(str::to_lowercase);
    let document = &workspace.document;
    let tree = document.tree();
    let mut lines = Vec::new();
    let mut open: Vec<(Id, usize)> = match top {
        Some(id) => vec![(id, 0)],
        None => tree
            .get(&None)
            .into_iter()
            .flatten()
            .rev()
            .map(|&id| (id, 0))
            .collect(),
    };
    let mut total = 0;
    while let Some((id, depth)) = open.pop() {
        let Some(node) = document.get(id) else {
            continue;
        };
        let children = tree.get(&Some(id)).into_iter().flatten();
        open.extend(children.rev().map(|&child| (child, depth + 1)));
        if filter
            .as_ref()
            .is_some_and(|filter| !node.name.to_lowercase().contains(filter))
        {
            continue;
        }
        total += 1;
        if lines.len() < MOST {
            let indent = if filter.is_some() { 0 } else { depth };
            lines.push(format!(
                "{}{}",
                "  ".repeat(indent),
                line_of(workspace, id, node)
            ));
        }
    }
    let mut text = format!("{}: {total} objects", workspace.open_name());
    text += match (&filter, top) {
        (Some(_), _) => " with that name\n",
        (None, Some(_)) => " there\n",
        _ => "\n",
    };
    text += &lines.join("\n");
    if total > lines.len() {
        let _ = write!(
            text,
            "\n… and {} more. Use filter or under.",
            total - lines.len()
        );
    }
    done(text)
}

pub(super) fn object_get(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let id = find(workspace, arguments.get("object").unwrap_or(&Value::Null))?;
    let node = workspace.document.get(id).cloned().ok_or("it is gone")?;
    let mut text = label(workspace, id) + "\n";
    match node.parent {
        Some(parent) => {
            let _ = writeln!(text, "Inside: {}", label(workspace, parent));
        }
        None => text += "Inside: nothing, it is at the top level\n",
    }
    if let Some(prefab) = &node.prefab {
        let _ = writeln!(text, "Made from: {prefab}");
    }
    if !crate::interface::is_interface(&node) {
        if let Some(transform) = node.transform() {
            let world = workspace.document.world_matrix(id);
            let _ = writeln!(
                text,
                "Position {}, rotation in degrees {}, scale {}, place in the world {}",
                place_text(transform.translation),
                place_text(degrees(transform.rotation)),
                place_text(transform.scale),
                place_text(world.w_axis.truncate()),
            );
        }
    }
    if let Some(play) = &workspace.play {
        let entity = play.live.entity(id);
        let place = entity.and_then(|entity| play.live.app.world.get::<GlobalTransform>(entity));
        match place {
            Some(place) => {
                let _ = writeln!(
                    text,
                    "In the running game: at {}",
                    place_text(place.translation())
                );
            }
            None => text += "In the running game: it is gone\n",
        }
    }
    text += "Components:\n";
    for (name, value) in &node.components {
        let _ = writeln!(text, "  {name}: {}", value.get_ron());
    }
    if node.components.is_empty() {
        text += "  none\n";
    }
    let inside = workspace
        .document
        .tree()
        .remove(&Some(id))
        .unwrap_or_default();
    if !inside.is_empty() {
        let names: Vec<String> = inside.iter().map(|&id| label(workspace, id)).collect();
        let _ = writeln!(text, "Inside it: {}", names.join(", "));
    }
    done(text)
}
