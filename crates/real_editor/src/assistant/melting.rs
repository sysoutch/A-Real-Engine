//! Tools for things that melt, and for the weapons that do it.

use std::fmt::Write;

use serde_json::{Map, Value};

use super::tools::{
    counted, done, find, find_all, label, need, set_component, text, Answer, Context,
};
use crate::document::Id;
use crate::objects;
use crate::workspace::Workspace;

/// The settings that were given, written as in a scene file.
fn settings(arguments: &Value, names: &[&str]) -> Result<String, String> {
    let mut parts = Vec::new();
    for name in names {
        match arguments.get(name) {
            None | Some(Value::Null) => {}
            Some(Value::Array(values)) if (3..=4).contains(&values.len()) => {
                let mut values: Vec<String> = values.iter().map(Value::to_string).collect();
                values.resize(4, "1.0".into());
                parts.push(format!("{name}: ({})", values.join(", ")));
            }
            Some(value @ (Value::Number(_) | Value::Bool(_))) => {
                parts.push(format!("{name}: {value}"));
            }
            Some(value) => return Err(format!("`{name}` cannot be {value}.")),
        }
    }
    Ok(format!("({})", parts.join(", ")))
}

/// Whether an object or one inside of it has such a component.
fn has_below(workspace: &Workspace, id: Id, names: &[&str]) -> bool {
    let document = &workspace.document;
    let has = |id: Id| {
        let node = document.get(id);
        // Models and prefabs bring meshes that are not listed here.
        node.is_some_and(|node| names.iter().any(|name| node.components.contains_key(*name)))
    };
    let mut ids = document.ids().iter().copied();
    ids.any(|other| document.is_within(other, &[id]) && has(other))
}

pub fn melt_make(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let names = [
        "detail",
        "hardness",
        "cooling",
        "spreading",
        "dripping",
        "inside",
        "glow",
        "solid",
    ];
    let change = settings(arguments, &names)?;
    let ids = find_all(workspace, arguments)?;
    let before = workspace.document.clone();
    let mut answer = format!("{} can melt now.\n", counted(ids.len(), "object"));
    for id in ids {
        let node = workspace.document.get(id).ok_or("the object is gone")?;
        let is_model = node.prefab.is_some();
        let is_moving = node.components.contains_key("RigidBody");
        let name = label(workspace, id);
        if !is_model && !has_below(workspace, id, &["MeshRenderer", "Plant", "Prop", "Figure"]) {
            workspace.document = before;
            return Err(format!(
                "Nothing was changed. {name} shows no mesh, so there is nothing to melt."
            ));
        }
        if let Err(problem) = set_component(workspace, id, "Meltable", &change) {
            workspace.document = before;
            return Err(format!("Nothing was changed. {problem}"));
        }
        let _ = write!(answer, "  {name}");
        if !has_below(workspace, id, &["Collider", "MeshCollider"]) {
            set_component(workspace, id, "MeshCollider", "()")?;
            answer += ", which also got a MeshCollider, so that it is solid";
        }
        if is_moving {
            answer += ". It has a RigidBody: if that is dynamic, what is solid of it does not \
                       follow its holes";
        }
        answer.push('\n');
    }
    done(answer)
}

pub fn melt_weapon(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let name = match need(arguments, "kind")? {
        "heat_beam" => "Heat beam",
        "laser" => "Cutting laser",
        "plasma" => "Plasma cannon",
        "thermite" => "Thermite launcher",
        other => return Err(format!("There is no weapon `{other}`.")),
    };
    let aim = match text(arguments, "aim") {
        None => None,
        Some("view") => Some("View"),
        Some("mouse") => Some("Mouse"),
        Some("forward") => Some("Forward"),
        Some(other) => return Err(format!("`aim` cannot be {other}.")),
    };
    let mut change = settings(
        arguments,
        &["power", "size", "range", "color", "volume", "on_click"],
    )?;
    // An empty Option is written in another way than a value.
    if let Some(start) = change.find("color: (") {
        let end = start + change[start..].find(')').unwrap_or_default();
        change.replace_range(end..=end, "))");
        change.replace_range(start..start + 8, "color: Some((");
    }
    if let Some(aim) = aim {
        let comma = if change == "()" { "" } else { ", " };
        change.insert_str(1, &format!("aim: {aim}{comma}"));
    }
    let parent = match arguments.get("parent").filter(|value| !value.is_null()) {
        Some(value) => find(workspace, value)?,
        None => workspace.eyes().ok_or(
            "There is no 3D camera to hold the weapon. Add one, or say which object is its `parent`.",
        )?,
    };
    let before = workspace.document.clone();
    let node = objects::find(name).node(&workspace.registry());
    let id = workspace.place(node, Some(parent));
    let more = Map::from_iter(
        ["name", "position", "rotation", "scale"]
            .iter()
            .filter_map(|key| Some((key.to_string(), arguments.get(key)?.clone()))),
    );
    let made = set_component(workspace, id, "MeltWeapon", &change)
        .and_then(|()| super::tools::apply(workspace, id, &Value::Object(more)));
    if let Err(problem) = made {
        workspace.document = before;
        workspace.selection.clear();
        return Err(format!("Nothing was added. {problem}"));
    }
    let mut answer = format!(
        "Added {}, held by {}.\n",
        label(workspace, id),
        label(workspace, parent)
    );
    let mut ids = workspace.document.ids().iter();
    if !ids.any(|id| {
        let node = workspace.document.get(*id);
        node.is_some_and(|node| node.components.contains_key("Meltable"))
    }) {
        answer += "Nothing in this scene can melt yet: melt_make changes that.\n";
    }
    answer += "It fires with the left mouse button and the right trigger. Fingers need a button \
               whose script calls melt.hold(weapon, button.held).";
    done(answer)
}
