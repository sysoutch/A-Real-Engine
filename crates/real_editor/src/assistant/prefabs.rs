//! Tools for prefabs: things that are saved once and used many times. Models
//! are used the same way, so the tools take both.

use std::fmt::Write;

use real_engine::prelude::*;
use real_runtime::AssetKind;
use real_scene::Prefabs;
use serde_json::Value;

use super::tools::{counted, done, find, label, line_of, need, place_text, text, Answer, Context};
use crate::document::Id;
use crate::workspace::{file_label, Workspace};

/// How many lines a list has at most.
const MOST: usize = 60;

fn is_prefab(asset: &(AssetKind, String)) -> bool {
    matches!(asset.0, AssetKind::Prefab | AssetKind::Model)
}

/// The prefab or model that is meant: its file name, or just its name if only
/// one has it.
fn file(workspace: &mut Workspace, wanted: &str) -> Result<String, String> {
    let search = |workspace: &Workspace| {
        let all: Vec<&String> = workspace
            .assets
            .iter()
            .filter(|asset| is_prefab(asset))
            .map(|(_, name)| name)
            .collect();
        if let Some(exact) = all.iter().find(|name| name.as_str() == wanted) {
            return Ok(exact.to_string());
        }
        let named: Vec<&&String> = all
            .iter()
            .filter(|name| file_label(name).eq_ignore_ascii_case(wanted))
            .collect();
        match named[..] {
            [one] => Ok(one.to_string()),
            [] => Err(format!(
                "There is no prefab or model `{wanted}`. The project has: {}.",
                listed(all.iter().map(|name| name.as_str()))
            )),
            _ => Err(format!(
                "`{wanted}` could be {}. Use the whole file name.",
                listed(named.iter().map(|name| name.as_str()))
            )),
        }
    };
    // A file that was just written is not known yet.
    search(workspace).or_else(|_| {
        workspace.refresh();
        search(workspace)
    })
}

fn listed<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<&str> = names.collect();
    if names.is_empty() {
        return "none yet".into();
    }
    let mut text = names[..names.len().min(MOST)].join(", ");
    if names.len() > MOST {
        let _ = write!(text, " and {} more", names.len() - MOST);
    }
    text
}

fn uses(workspace: &Workspace, prefab: &str) -> usize {
    let document = &workspace.document;
    let made_from = |id: &&Id| {
        let node = document.get(**id);
        node.is_some_and(|node| node.prefab.as_deref() == Some(prefab))
    };
    document.ids().iter().filter(made_from).count()
}

pub(super) fn get(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    workspace.refresh();
    let Some(wanted) = text(arguments, "prefab") else {
        let mut text = String::from("Prefabs and models of the project:\n");
        let all: Vec<String> = workspace
            .assets
            .iter()
            .filter(|asset| is_prefab(asset))
            .map(|(_, name)| name.clone())
            .collect();
        for name in &all {
            let _ = write!(text, "  {name}");
            match uses(workspace, name) {
                0 => {}
                count => {
                    let _ = write!(
                        text,
                        "  made into {} of this scene",
                        counted(count, "object")
                    );
                }
            }
            if let Some((low, true)) = workspace.partner(name) {
                let _ = write!(text, "  low-poly version: {low}");
            }
            text += "\n";
        }
        if all.is_empty() {
            text += "  none yet\n";
        }
        text +=
            "Place one with objects_create and `prefab`. prefab_get with a name shows its parts.";
        return done(text);
    };
    let name = file(workspace, wanted)?;
    let prefabs = &workspace.live.app.world.resource::<Prefabs>().0;
    let scene = prefabs
        .get(&name)
        .ok_or_else(|| format!("{name} could not be read, see console_read."))?;
    let mut text = format!(
        "{name}: {}, made into {} of this scene\n",
        counted(scene.entities.len(), "part"),
        counted(uses(workspace, &name), "object")
    );
    for (index, part) in scene.entities.iter().enumerate().take(MOST) {
        // Parts come after what they are inside of.
        let mut depth = 0;
        let mut parent = part.parent;
        while let Some(above) = parent.filter(|above| *above < index && depth < 32) {
            depth += 1;
            parent = scene.entities[above].parent;
        }
        let _ = write!(
            text,
            "{}{}",
            "  ".repeat(depth),
            part.name.as_deref().unwrap_or("(no name)")
        );
        if let Some(inner) = &part.prefab {
            let _ = write!(text, "  from {inner}");
        }
        let parts: Vec<&str> = part
            .components
            .keys()
            .map(String::as_str)
            .filter(|name| *name != "Transform")
            .collect();
        if !parts.is_empty() {
            let _ = write!(text, "  [{}]", parts.join(", "));
        }
        let place = part.components.get("Transform");
        let place = place.and_then(|place| place.into_rust::<Transform>().ok());
        if let Some(place) = place.filter(|_| index > 0) {
            let _ = write!(text, "  at {}", place_text(place.translation));
        }
        text += "\n";
    }
    if scene.entities.len() > MOST {
        let _ = writeln!(text, "… and {} more", scene.entities.len() - MOST);
    }
    let clips = super::animation::clips_of(&workspace.live.app.world, &name);
    if !clips.is_empty() {
        let names: Vec<&str> = clips.iter().map(|(name, _)| name.as_str()).collect();
        let _ = writeln!(text, "Animations: {}", names.join(", "));
    }
    text += "To change single parts, place it and call prefab_unpack on the object.";
    done(text)
}

pub(super) fn make(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let id = find(workspace, arguments.get("object").unwrap_or(&Value::Null))?;
    let node = workspace.document.get(id).cloned().ok_or("it is gone")?;
    if let Some(prefab) = &node.prefab {
        return Err(format!(
            "{} is made from {prefab} already. Place more of it with objects_create and \
             `prefab`, or call prefab_unpack first to make a new prefab out of its parts.",
            label(workspace, id)
        ));
    }
    let named = text(arguments, "name");
    let simple = |letter: char| letter.is_alphanumeric() || " -_".contains(letter);
    if named.is_some_and(|name| name.trim().is_empty() || !name.chars().all(simple)) {
        return Err("A prefab's name can have letters, digits, spaces, - and _.".into());
    }
    let inside = workspace.document.ids().len();
    let name = workspace
        .make_prefab(id, named)
        .map_err(|problem| format!("Nothing was changed. The prefab was not saved: {problem}"))?;
    let inside = inside - workspace.document.ids().len();
    workspace.select(id, false);
    done(format!(
        "Saved {name} with {}. {} is now made from it. Place more with objects_create and \
         prefab \"{name}\". The file stays if this is undone.",
        counted(inside + 1, "object"),
        label(workspace, id)
    ))
}

pub(super) fn unpack(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let id = find(workspace, arguments.get("object").unwrap_or(&Value::Null))?;
    let node = workspace.document.get(id).cloned().ok_or("it is gone")?;
    let Some(prefab) = &node.prefab else {
        return Err(format!(
            "{} is not made from a prefab or model, so there is nothing to unpack. \
             scene_objects shows `from …` behind those that are.",
            label(workspace, id)
        ));
    };
    let before: Vec<Id> = workspace.document.ids().to_vec();
    workspace.run(crate::workspace::Action::Unpack(id));
    let new: Vec<Id> = workspace
        .document
        .ids()
        .iter()
        .copied()
        .filter(|id| !before.contains(id))
        .collect();
    let now = workspace.document.get(id).ok_or("it is gone")?;
    if new.is_empty() && now.prefab == node.prefab {
        return Err(format!(
            "Nothing was changed. {prefab} could not be read, see console_read."
        ));
    }
    workspace.select(id, false);
    let mut text = format!(
        "{} is no longer made from {prefab}. Inside it {} now:\n",
        label(workspace, id),
        match new.len() {
            1 => "is its 1 part as an object".to_string(),
            count => format!("are its {count} parts as objects"),
        }
    );
    for &part in new.iter().take(MOST) {
        if let Some(node) = workspace.document.get(part) {
            let _ = writeln!(text, "  {}", line_of(workspace, part, node));
        }
    }
    if new.len() > MOST {
        let _ = writeln!(text, "  … and {} more", new.len() - MOST);
    }
    done(text)
}

pub(super) fn replace(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let list = arguments.get("objects").and_then(Value::as_array);
    let list = list.ok_or("`objects` must be a list of numbers or names.")?;
    let all = arguments.get("all_alike").and_then(Value::as_bool) == Some(true);
    let mut ids: Vec<Id> = Vec::new();
    for value in list {
        let id = find(workspace, value)?;
        let node = workspace.document.get(id).ok_or("it is gone")?;
        if node.prefab.is_none() {
            return Err(format!(
                "Nothing was changed. {} is not made from a prefab or model. scene_objects \
                 shows `from …` behind those that are.",
                label(workspace, id)
            ));
        }
        let alike = if all { workspace.alike(id) } else { vec![id] };
        for id in alike {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    let with = file(workspace, need(arguments, "with")?)?;
    let prefabs = &workspace.live.app.world.resource::<Prefabs>().0;
    if !prefabs.contains_key(&with) {
        return Err(format!(
            "Nothing was changed. {with} could not be read, see console_read."
        ));
    }
    match workspace.replace(&ids, &with) {
        Some(summary) => {
            workspace.selection = ids;
            workspace.material = None;
            done(format!("{summary}. edit_undo takes it back."))
        }
        None => done(format!("Nothing to do: they are made from {with} already.")),
    }
}
