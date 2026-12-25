//! Tools for figures that find their way, and for looking at where they can.

use std::fmt::Write;

use real_engine::prelude::*;
use real_nav::Nav;
use serde_json::{Map, Value};

use super::tools::{
    counted, done, find, find_all, label, number, place_text, set_component, short, text, vector,
    Answer, Context,
};
use crate::objects;
use crate::walking;
use crate::workspace::Workspace;

/// The settings that were given, written as in a scene file.
fn settings(arguments: &Value, names: &[&str]) -> Result<String, String> {
    let mut parts = Vec::new();
    for name in names {
        match arguments.get(name) {
            None | Some(Value::Null) => {}
            // Angles are in degrees for whoever writes them.
            Some(Value::Number(value)) if ["turning", "slope"].contains(name) => {
                let radians = value.as_f64().unwrap_or_default().to_radians();
                parts.push(format!("{name}: {radians:?}"));
            }
            Some(value @ (Value::Number(_) | Value::Bool(_) | Value::String(_))) => {
                parts.push(format!("{name}: {value}"));
            }
            Some(value) => return Err(format!("`{name}` cannot be {value}.")),
        }
    }
    Ok(format!("({})", parts.join(", ")))
}

/// Works out the ground of the scene that is shown, and gives the number of
/// the mesh that belongs to `agent` or to the first agent.
fn ground(workspace: &mut Workspace, agent: Option<&Value>) -> Result<usize, String> {
    let agent = agent.filter(|agent| !agent.is_null());
    let agent = agent.map(|agent| find(workspace, agent)).transpose()?;
    let two_d = workspace.camera.two_d;
    let editing = workspace.play.is_none();
    if editing {
        workspace.live.follow(&workspace.document);
    }
    let live = workspace.shown();
    if editing {
        live.app.update_transforms();
    }
    let entity = agent.and_then(|agent| live.entity(agent));
    let world = &mut live.app.world;
    let figure = walking::figure(world, entity, two_d);
    Ok(match editing {
        true => walking::work_out(world, &figure),
        false => {
            let mut nav = world.resource_mut::<Nav>();
            let index = nav.mesh_for(&figure);
            nav.finish();
            index
        }
    })
}

pub fn show(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let on = arguments.get("on").and_then(Value::as_bool);
    workspace.walking.shown = on.unwrap_or(true);
    workspace.walking.way = None;
    if !workspace.walking.shown {
        return done("The scene view does not show any more where figures can walk.");
    }
    let index = ground(workspace, arguments.get("agent"))?;
    let world = &mut workspace.shown().app.world;
    let nav = world.resource::<Nav>();
    let mesh = nav.mesh(index);
    let figure = mesh.figure();
    let mut answer = format!(
        "The scene view shows in blue where a figure can walk that is {} m wide",
        short(figure.radius * 2.0)
    );
    if !figure.flat {
        let _ = write!(answer, " and {} m high", short(figure.height));
    }
    let _ = writeln!(answer, ": {} m\u{b2}.", mesh.ground().round());
    if mesh.is_empty() {
        answer += "That is nowhere. The ground needs a Collider, a MeshCollider or a Terrain.\n";
    }
    let links = nav.links().len();
    if links > 0 {
        let _ = writeln!(answer, "{} lead across gaps.", counted(links, "link"));
    }
    answer += "Pink lines are links, yellow ones are the ways of agents while the game runs. \
               Look at it with view_picture.";
    done(answer)
}

/// A place in the world, or that of an object.
fn place(workspace: &mut Workspace, arguments: &Value, name: &str) -> Result<Vec3, String> {
    match arguments.get(name) {
        None | Some(Value::Null) => Err(format!("`{name}` is missing.")),
        Some(Value::Array(_)) => Ok(vector(arguments, name)?.expect("it is there")),
        Some(object) => {
            let id = find(workspace, object)?;
            let live = workspace.shown();
            let entity = live.entity(id).ok_or("The object is not in the game.")?;
            let place = live.app.world.get::<GlobalTransform>(entity);
            Ok(place.ok_or("The object has no place.")?.translation())
        }
    }
}

pub fn path(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let index = ground(workspace, arguments.get("agent"))?;
    let from = place(workspace, arguments, "from")?;
    let to = place(workspace, arguments, "to")?;
    let world = &mut workspace.shown().app.world;
    let mut nav = world.resource_mut::<Nav>();
    let figure = *nav.mesh(index).figure();
    let reach = figure.height + figure.radius * 4.0;
    for (name, place) in [("from", from), ("to", to)] {
        if nav.nearest(&figure, place, reach).is_none() {
            let far = nav.nearest(&figure, place, 30.0);
            let far = far.map_or(String::new(), |far| {
                format!(" The closest place is {}.", place_text(far))
            });
            return Err(format!(
                "Nobody can stand near `{name}` at {}.{far} nav_show shows where they can.",
                place_text(place)
            ));
        }
    }
    let way = nav.way(&figure, from, to).ok_or("There is no way.")?;
    let corners: Vec<String> = way.corners.iter().map(|at| place_text(*at)).collect();
    let mut answer = match way.complete {
        true => format!("The way is {} m long", short(way.length())),
        false => format!(
            "NO WAY leads there. The closest that a figure gets is {}, after {} m",
            corners.last().cloned().unwrap_or_default(),
            short(way.length())
        ),
    };
    let _ = write!(
        answer,
        ", for a figure {} m wide. Its corners: {}.\nThe scene view shows it in {}.",
        short(figure.radius * 2.0),
        corners.join(", "),
        if way.complete { "yellow" } else { "red" }
    );
    workspace.walking.shown = true;
    workspace.walking.way = Some((way.corners, way.complete));
    done(answer)
}

const AGENT: &[&str] = &[
    "speed",
    "acceleration",
    "turning",
    "stop_distance",
    "follow",
    "avoid",
    "radius",
    "height",
    "step",
    "slope",
];

pub fn agent(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let change = settings(arguments, AGENT)?;
    let ids = find_all(workspace, arguments)?;
    if let Some(follow) = text(arguments, "follow").filter(|follow| !follow.is_empty()) {
        find(workspace, &Value::String(follow.into()))?;
    }
    let before = workspace.document.clone();
    let mut answer = format!("{} can find their way now.\n", counted(ids.len(), "object"));
    for id in ids {
        let node = workspace.document.get(id).ok_or("the object is gone")?;
        let has = |name: &str| node.components.contains_key(name);
        let flat = has("Dimension") || has("Sprite");
        let is_new = !has("NavAgent");
        let is_loose = !has("RigidBody") && !has("CharacterController");
        let is_solid = has("Collider");
        let mut own = change.clone();
        if flat && is_new && arguments.get("turning").is_none() {
            // Pictures do not turn to where they walk.
            let comma = if own == "()" { "" } else { ", " };
            own.insert_str(1, &format!("turning: 0.0{comma}"));
        }
        if let Err(problem) = set_component(workspace, id, "NavAgent", &own) {
            workspace.document = before;
            return Err(format!("Nothing was changed. {problem}"));
        }
        let _ = write!(answer, "  {}", label(workspace, id));
        if !is_solid {
            answer += ". It has no Collider: it walks, but nothing bumps into it";
        } else if is_loose {
            answer += ". It has no body, so it is placed without physics. For one that falls and \
                       pushes, add a CharacterController, in 2D a RigidBody without gravity";
        }
        answer.push('\n');
    }
    if text(arguments, "follow").is_none() {
        answer += "They go where a script sends them with entity:walk_to(target), or give them \
                   `follow`. ";
    }
    answer += "nav_show shows where they can walk.";
    done(answer)
}

pub fn link(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let (name, kind) = match text(arguments, "kind").unwrap_or("jump") {
        "jump" => ("Jump", "Jump"),
        "climb" => ("Ladder", "Climb"),
        "walk" => ("Jump", "Walk"),
        other => return Err(format!("There is no kind `{other}`.")),
    };
    let from = vector(arguments, "from")?.ok_or("`from` is missing.")?;
    let to = vector(arguments, "to")?.ok_or("`to` is missing.")?;
    let way = to - from;
    let mut change = format!("(kind: {kind}, to: ({:?}, {:?}, {:?})", way.x, way.y, way.z);
    for name in ["height", "cost"] {
        if let Some(value) = number(arguments, name) {
            let _ = write!(change, ", {name}: {value:?}");
        }
    }
    if let Some(both) = arguments.get("both_ways").and_then(Value::as_bool) {
        let _ = write!(change, ", both_ways: {both}");
    }
    change.push(')');
    let before = workspace.document.clone();
    let node = objects::find(name).node(&workspace.registry());
    let id = workspace.place(node, None);
    let mut more = Map::new();
    more.insert("position".into(), arguments["from"].clone());
    if let Some(name) = text(arguments, "name") {
        more.insert("name".into(), name.into());
    }
    let made = set_component(workspace, id, "NavLink", &change)
        .and_then(|()| super::tools::apply(workspace, id, &Value::Object(more)));
    if let Err(problem) = made {
        workspace.document = before;
        workspace.selection.clear();
        return Err(format!("Nothing was added. {problem}"));
    }
    let answer = format!("Added {}.", label(workspace, id));
    let index = ground(workspace, None)?;
    let mut nav = workspace.shown().app.world.resource_mut::<Nav>();
    let figure = *nav.mesh(index).figure();
    let ends = [("from", from), ("to", to)];
    let loose = ends.into_iter().filter(|(_, end)| {
        let near = nav.nearest(&figure, *end, figure.radius * 4.0);
        near.is_none()
    });
    let loose: Vec<&str> = loose.map(|(name, _)| name).collect();
    done(match loose.is_empty() {
        true => answer + " Agents take it by themselves.",
        false => format!(
            "{answer} But nobody can stand at its end `{}`, so agents will not use it. Put it on \
             the ground, further from the edge.",
            loose.join("` and `")
        ),
    })
}
