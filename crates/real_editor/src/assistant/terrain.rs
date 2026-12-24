//! Tools for ground made of volume: making it, shaping it, and asking what is
//! where. All places are in the world, as in the other tools.

use std::fmt::Write;
use std::sync::Arc;

use real_engine::glam::UVec3;
use real_engine::prelude::*;
use real_terrain::{Brush, Form, Layer, Start, StartShape, Tool, Volume, MOST_BLOCKS, SIDE};
use serde_json::Value;

use super::tools::{
    counted, done, find, label, need, number, place_text, short, text, vector, whole, Answer,
    Context,
};
use crate::document::Id;
use crate::ground::ground_of;
use crate::workspace::Workspace;

/// How many places across the map of `terrain_get` has.
const MAP: usize = 13;

fn shape(name: &str) -> Result<StartShape, String> {
    StartShape::from_name(name).ok_or_else(|| {
        let known: Vec<&str> = StartShape::ALL.iter().map(|shape| shape.name()).collect();
        format!("There is no shape `{name}`. Known: {}.", known.join(", "))
    })
}

fn layer(arguments: &Value) -> Result<Layer, String> {
    let Some(name) = text(arguments, "kind") else {
        return Ok(Layer::Auto);
    };
    Layer::from_name(name).ok_or_else(|| {
        let known: Vec<&str> = Layer::ALL.iter().map(|layer| layer.name()).collect();
        format!("There is no kind `{name}`. Known: {}.", known.join(", "))
    })
}

/// The object with ground that is meant: the one that is named, or the only one.
fn wanted(workspace: &Workspace, arguments: &Value) -> Result<Id, String> {
    if let Some(value) = arguments.get("object").filter(|value| !value.is_null()) {
        let id = find(workspace, value)?;
        return match ground_of(workspace, id) {
            Some(_) => Ok(id),
            None => Err(format!(
                "{} has no ground that can be dug. terrain_make makes some.",
                label(workspace, id)
            )),
        };
    }
    match workspace.grounds().as_slice() {
        [] => Err("There is no ground that can be dug. terrain_make makes some.".into()),
        [(id, _)] => Ok(*id),
        several => {
            let names: Vec<String> = several
                .iter()
                .map(|(id, _)| label(workspace, *id))
                .collect();
            Err(format!("Say which `object`: {}.", names.join(", ")))
        }
    }
}

pub fn make(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let shape = shape(need(arguments, "shape")?)?;
    let usual = Start::default();
    let cell = number(arguments, "cell").unwrap_or(usual.cell);
    if !(0.1..=4.0).contains(&cell) {
        return Err("`cell` must be from 0.1 to 4 meters.".into());
    }
    let block = SIDE as f32 * cell;
    let blocks = |name: &str, usual: u32, most: u32| -> Result<u32, String> {
        let Some(meters) = number(arguments, name) else {
            return Ok(usual);
        };
        let count = (meters / block).ceil();
        match count >= 1.0 && count <= most as f32 {
            true => Ok(count as u32),
            false => Err(format!(
                "`{name}` can be up to {} meters with cells of {} m.",
                short(most as f32 * block),
                short(cell)
            )),
        }
    };
    // The same number of meters is wanted when the cells are smaller.
    let same = |count: u32, most: u32| {
        let count = count as f32 * usual.cell / cell;
        (count.ceil() as u32).clamp(1, most)
    };
    let start = Start {
        shape,
        size: UVec3::new(
            blocks("width", same(usual.size.x, MOST_BLOCKS.x), MOST_BLOCKS.x)?,
            blocks("height", same(usual.size.y, MOST_BLOCKS.y), MOST_BLOCKS.y)?,
            blocks("length", same(usual.size.z, MOST_BLOCKS.z), MOST_BLOCKS.z)?,
        ),
        cell,
        seed: whole(arguments, "seed").unwrap_or(usual.seed),
    };
    let parent = match arguments.get("parent").filter(|value| !value.is_null()) {
        Some(value) => Some(find(workspace, value)?),
        None => None,
    };
    let usual_name = match shape {
        StartShape::Flat => "Flat ground",
        StartShape::Hills => "Hills",
        StartShape::Cliffs => "Cliffs and river",
        StartShape::Arch => "Rock arch and tunnels",
    };
    let name = text(arguments, "name").unwrap_or(usual_name).to_string();
    let id = workspace.make_ground(&start, parent, &name);
    let mut answer = format!("Made {}.\n", label(workspace, id));
    describe(workspace, id, &mut answer)?;
    if shape.has_river() {
        let sights = real_terrain::sights(&start);
        let matrix = workspace.document.world_matrix(id);
        let _ = write!(
            answer,
            "\nThe river is its own object below it, with water at y 0. A good place for a player: {}.",
            place_text(matrix.transform_point3(sights.player))
        );
    }
    done(answer)
}

/// One change, with places in the ground's own space.
fn step(volume: &mut Volume, matrix: Mat4, step: &Value) -> Result<f32, String> {
    let inverse = matrix.inverse();
    let kind = need(step, "do")?;
    let radius = number(step, "radius").unwrap_or(2.0);
    if !(0.1..=60.0).contains(&radius) {
        return Err("`radius` must be from 0.1 to 60 meters.".into());
    }
    let place = |name: &str| -> Result<Vec3, String> {
        let place = step.get(name).and_then(Value::as_array);
        let place = place.ok_or(format!("`{name}` is missing."))?;
        // Two numbers are a place on the surface, seen from above.
        if let [x, z] = place.as_slice() {
            let (Some(x), Some(z)) = (x.as_f64(), z.as_f64()) else {
                return Err(format!("`{name}` must be [x, y, z] or [x, z]."));
            };
            let above = Vec3::new(x as f32, 100_000.0, z as f32);
            let above = inverse.transform_point3(above);
            return volume
                .floor_below(above)
                .map(|y| above.with_y(y))
                .ok_or_else(|| format!("There is no ground at x {x} and z {z}."));
        }
        let place = vector(step, name)?.unwrap_or_default();
        Ok(inverse.transform_point3(place))
    };
    let form = |usual: Form| -> Result<Form, String> {
        let end = step.get("to").is_some_and(|to| !to.is_null());
        Ok(match (usual, vector(step, "size")?) {
            (Form::Ball { at, .. }, Some(size)) => Form::Box { at, size },
            (Form::Ball { at, radius }, None) if end => Form::Tunnel {
                from: at,
                to: place("to")?,
                radius,
            },
            (usual, _) => usual,
        })
    };
    let at = place("at")?;
    let rough = number(step, "rough").unwrap_or(0.5).clamp(0.0, 1.0);
    let change = match kind {
        "dig" => volume.dig(&form(Form::Ball { at, radius })?, rough),
        "add" => {
            let form = form(Form::Ball { at, radius })?;
            volume.fill(&form, rough, layer(step)?)
        }
        "paint" => {
            let layer = layer(step)?;
            let ends = (at, form(Form::Ball { at, radius })?);
            let to = match ends.1 {
                Form::Tunnel { to, .. } => to,
                _ => at,
            };
            let count = (at.distance(to) / (radius * 0.5)).ceil().clamp(1.0, 400.0);
            let mut painted = false;
            for part in 0..=count as u32 {
                let at = at.lerp(to, part as f32 / count);
                painted |= volume.paint(at, radius, layer).is_some();
            }
            return match painted {
                true => Ok(0.0),
                false => Err(nothing(kind)),
            };
        }
        "smooth" | "flatten" => {
            let level = match number(step, "level") {
                Some(level) => inverse.transform_point3(Vec3::Y * level).y,
                None => at.y,
            };
            let brush = Brush {
                tool: if kind == "smooth" {
                    Tool::Smooth
                } else {
                    Tool::Flatten
                },
                at,
                radius,
                strength: number(step, "strength").unwrap_or(1.0),
                layer: Layer::Auto,
                level,
            };
            let mut changed = false;
            for _ in 0..12 {
                changed |= volume.brush(&brush, 0.05).is_some();
            }
            return match changed {
                true => Ok(0.0),
                false => Err(nothing(kind)),
            };
        }
        other => {
            return Err(format!(
                "`{other}` is no change. Known: dig, add, paint, smooth, flatten."
            ))
        }
    };
    match change {
        Some(change) if kind == "dig" => Ok(-change.amount),
        Some(change) => Ok(change.amount),
        None => Err(nothing(kind)),
    }
}

fn nothing(kind: &str) -> String {
    let why = match kind {
        "dig" => "there is only air",
        "add" => "all of it is ground already, or it is outside of its borders",
        "paint" => "no surface is within the radius, or it is of that kind already",
        _ => "no surface is within the radius",
    };
    format!("this changes nothing: {why}")
}

pub fn shape_it(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let id = wanted(workspace, arguments)?;
    let steps = arguments.get("steps").and_then(Value::as_array);
    let steps = steps
        .filter(|steps| !steps.is_empty())
        .ok_or("`steps` must be a list of changes.")?;
    let matrix = workspace.document.world_matrix(id);
    let ground = ground_of(workspace, id).and_then(|name| workspace.volume(&name));
    let mut volume = (*ground.ok_or("Its ground is missing.")?).clone();
    let mut amounts = (0.0, 0.0);
    for (index, change) in steps.iter().enumerate() {
        let amount = step(&mut volume, matrix, change)
            .map_err(|problem| format!("Nothing was changed. Step {}: {problem}", index + 1))?;
        amounts.0 += amount.max(0.0);
        amounts.1 -= amount.min(0.0);
    }
    let name = workspace
        .own_ground(id)
        .ok_or("Its ground cannot be changed.")?;
    workspace.document.grounds.insert(name, Arc::new(volume));
    let mut answer = format!(
        "{} on {}: {} m³ added, {} m³ dug out.",
        counted(steps.len(), "change"),
        label(workspace, id),
        amounts.0.round(),
        amounts.1.round()
    );
    answer += " Look with view_picture; edit_undo takes all of it back.";
    done(answer)
}

fn describe(workspace: &Workspace, id: Id, answer: &mut String) -> Result<Arc<Volume>, String> {
    let name = ground_of(workspace, id).ok_or("It has no ground.")?;
    let volume = workspace
        .volume(&name)
        .ok_or_else(|| format!("The ground {name} is missing."))?;
    let matrix = workspace.document.world_matrix(id);
    let _ = write!(
        answer,
        "{} from {} to {}, cells of {} m.",
        name,
        place_text(matrix.transform_point3(volume.low())),
        place_text(matrix.transform_point3(volume.high())),
        short(volume.cell())
    );
    Ok(volume)
}

pub fn get(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let id = wanted(workspace, arguments)?;
    let mut answer = format!("{}: ", label(workspace, id));
    let volume = describe(workspace, id, &mut answer)?;
    let matrix = workspace.document.world_matrix(id);
    let inverse = matrix.inverse();
    if let Some(place) = vector(arguments, "at")? {
        let own = inverse.transform_point3(place);
        let _ = match volume.is_solid(own) {
            true => write!(answer, "\n{} is inside of the ground.", place_text(place)),
            false => write!(answer, "\n{} is in the air.", place_text(place)),
        };
        let mut floors = Vec::new();
        let mut from = own.with_y(volume.high().y + 1.0);
        while let Some(floor) = volume.floor_below(from) {
            let on = from.with_y(floor);
            let height = matrix.transform_point3(on).y;
            floors.push(format!(
                "{} ({})",
                short(height),
                volume.layer_at(on).name()
            ));
            from = on - Vec3::Y * volume.cell();
        }
        let _ = match floors.is_empty() {
            true => write!(answer, " There is no floor above or below it."),
            false => write!(
                answer,
                "\nFloors at this x and z, from the top, by height: {}.",
                floors.join(", ")
            ),
        };
        return done(answer);
    }
    let low = volume.low();
    let size = volume.high() - low;
    answer += "\nHeights seen from above, in meters. A * has air below it: a cave, a tunnel or an overhang.\n   z \\ x";
    let at = |column: usize| low + size * ((column as f32 + 0.5) / MAP as f32);
    let shown = |place: Vec3| matrix.transform_point3(place);
    for column in 0..MAP {
        let _ = write!(answer, "{:>7}", short(shown(at(column)).x.round()));
    }
    for row in 0..MAP {
        let z = at(row).z;
        let _ = write!(
            answer,
            "\n{:>7}",
            short(shown(Vec3::ZERO.with_z(z)).z.round())
        );
        for column in 0..MAP {
            let above = Vec3::new(at(column).x, low.y + size.y + 1.0, z);
            let text = match volume.floor_below(above) {
                Some(floor) => {
                    let on = above.with_y(floor);
                    let below = volume.floor_below(on - Vec3::Y * volume.cell());
                    let mark = if below.is_some() { "*" } else { "" };
                    format!("{:.1}{mark}", shown(on).y)
                }
                None => "-".into(),
            };
            let _ = write!(answer, "{text:>7}");
        }
    }
    done(answer)
}
