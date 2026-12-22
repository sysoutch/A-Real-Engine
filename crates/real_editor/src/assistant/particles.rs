//! Tools for particle effects. A `ParticleEmitter` has some forty settings,
//! written in a scene file as one long line. Here each is shown with what it
//! means, and single ones can be changed.

use std::fmt::Write;

use real_engine::prelude::*;
use real_particles::{EmitterSettings, ParticleEmitter};
use serde_json::Value;

use super::ron_text::fields;
use super::tools::{done, find, label, set_component, text, Answer, Context};
use crate::document::Id;
use crate::objects;
use crate::workspace::Workspace;

const COMPONENT: &str = "ParticleEmitter";

/// How a setting is written for an assistant.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Number,
    Whole,
    Flag,
    /// A random value between two numbers.
    Span,
    Vector,
    /// Numbers over a particle's life.
    Curve,
    /// Colors over a particle's life.
    ColorCurve,
    Colors,
    /// As in a scene file.
    Text,
}

impl Kind {
    fn form(self) -> &'static str {
        match self {
            Kind::Number => "a number",
            Kind::Whole => "a whole number",
            Kind::Flag => "true or false",
            Kind::Span => "a number, or [least, most]",
            Kind::Vector => "three numbers: [x, y, z]",
            Kind::Curve => "[[time, value], …] with times from 0 (birth) to 1 (death)",
            Kind::ColorCurve => "[[time, [r, g, b, opacity]], …] with times from 0 to 1",
            Kind::Colors => "a list of colors: [[r, g, b, opacity], …]",
            Kind::Text => "text as in a scene file",
        }
    }
}

/// Every setting of [`EmitterSettings`], in its order, with what it means.
/// A test checks that none is missing.
const SETTINGS: &[(&str, Kind, &str)] = &[
    ("rate", Kind::Number, "particles per second"),
    ("bursts", Kind::Text, "many at once, as [(time: 0.0, count: 30)]: seconds into the cycle, and how many"),
    ("duration", Kind::Number, "seconds of emission per cycle"),
    ("looping", Kind::Flag, "cycles repeat"),
    ("autoplay", Kind::Flag, "starts by itself"),
    ("prewarm", Kind::Number, "seconds worked out in advance, so that it starts complete"),
    ("despawn_when_finished", Kind::Flag, "the object removes itself after the last particle"),
    ("max_particles", Kind::Whole, "no new ones appear while this many are alive"),
    ("seed", Kind::Text, "None, or Some(7) for the same particles every time"),
    ("flat", Kind::Flag, "particles stay in the X/Y plane, for 2D"),
    ("shape", Kind::Text, "where they appear and which way they fly: Point, Circle(radius: 1.0), Sphere(radius: 1.0), Box(size: (1.0, 1.0, 1.0)) or Cone(angle: 0.3, radius: 0.2). Angles are radians. Up is the object's Y axis: turn the object to aim"),
    ("from_edge", Kind::Flag, "only from the rim of a circle or cone, or the surface of a sphere"),
    ("space", Kind::Text, "World: particles stay behind when the object moves. Local: they move with it"),
    ("lifetime", Kind::Span, "seconds each particle lives"),
    ("speed", Kind::Span, "meters per second at birth"),
    ("gravity", Kind::Vector, "pull along x, y, z: [0, -9.8, 0] falls, [0, 1.5, 0] rises like fire"),
    ("drag", Kind::Number, "how strongly the air slows them down, 0 is none"),
    ("wind", Kind::Vector, "speed of the air along x, y, z. Needs drag"),
    ("turbulence", Kind::Number, "strength of random swirling"),
    ("turbulence_size", Kind::Number, "size of the swirls in meters"),
    ("stretch", Kind::Number, "streaks along the movement, as long as the way of this many seconds. 0 draws squares"),
    ("size", Kind::Span, "meters"),
    ("size_curve", Kind::Curve, "multiplies the size over the life"),
    ("color", Kind::ColorCurve, "linear color and opacity over the life"),
    ("tints", Kind::Colors, "every particle picks one and multiplies its color with it"),
    ("brightness", Kind::Span, "multiplies the color, not the opacity"),
    ("rotation", Kind::Span, "angle at birth, in radians"),
    ("spin", Kind::Span, "radians per second"),
    ("flutter", Kind::Span, "turning over like falling paper, in radians per second"),
    ("mirror", Kind::Flag, "turns half of them around, so that a picture repeats less visibly"),
    ("picture", Kind::Text, "Dot, Cloud, Flame, Star or Paper. An image replaces it"),
    ("blend", Kind::Text, "Alpha, or Additive which adds light, for fire and magic"),
    ("soft", Kind::Number, "fades them out over this many meters where they meet solid things. 3D only"),
    ("light", Kind::Curve, "how much the scene's light falls on them over the life: 0 shows their own color, 1 shades them like smoke. 3D only"),
    ("flipbook", Kind::Text, "None, or Some((columns: 4, rows: 4, play: OverLifetime)) for an image with a grid of frames. play is OverLifetime, Loop(12.0) or RandomFrame"),
];

fn kind_of(name: &str) -> Result<Kind, String> {
    let found = SETTINGS.iter().find(|(known, ..)| *known == name);
    found.map(|(_, kind, _)| *kind).ok_or_else(|| {
        let names: Vec<&str> = SETTINGS.iter().map(|(name, ..)| *name).collect();
        format!(
            "There is no setting `{name}`. The settings are: {}.",
            names.join(", ")
        )
    })
}

/// A number without the noise of small floats.
fn tidy(number: f64) -> String {
    let rounded = (number * 1000.0).round() / 1000.0;
    format!("{}", if rounded == 0.0 { 0.0 } else { rounded })
}

/// A value as an assistant writes it: `[0, 1.5, 0]`.
fn compact(value: &Value) -> String {
    match value {
        Value::Number(number) => tidy(number.as_f64().unwrap_or_default()),
        Value::Array(list) => {
            let parts: Vec<String> = list.iter().map(compact).collect();
            format!("[{}]", parts.join(", "))
        }
        other => other.to_string(),
    }
}

/// The settings as lines of `name: value  (meaning)`. With `only`, just those.
fn rows(settings: &EmitterSettings, only: Option<&[String]>) -> Result<String, String> {
    let json = serde_json::to_value(settings).map_err(|error| error.to_string())?;
    let written = ron::to_string(settings).map_err(|error| error.to_string())?;
    let written = fields(&written).unwrap_or_default();
    let mut text = String::new();
    for (name, kind, about) in SETTINGS {
        if only.is_some_and(|only| !only.iter().any(|wanted| wanted == name)) {
            continue;
        }
        let value = match kind {
            // Spaced as a person would write it.
            Kind::Text => written
                .iter()
                .find(|(known, _)| known == name)
                .map(|(_, value)| value.replace(':', ": ").replace(',', ", "))
                .unwrap_or_default(),
            Kind::Span => {
                let (least, most) = (&json[name]["min"], &json[name]["max"]);
                match least == most {
                    true => compact(least),
                    false => format!("[{}, {}]", compact(least), compact(most)),
                }
            }
            _ => compact(&json[name]),
        };
        let _ = writeln!(text, "  {name}: {value}  ({about})");
    }
    Ok(text)
}

fn float(value: &Value) -> Option<String> {
    value.as_f64().map(|number| format!("{:?}", number as f32))
}

/// `[1, 2, 3]` as `(1.0, 2.0, 3.0)`, if it has `length` numbers.
fn tuple(value: &Value, length: usize) -> Option<String> {
    let list = value.as_array().filter(|list| list.len() == length)?;
    let parts: Option<Vec<String>> = list.iter().map(float).collect();
    Some(format!("({})", parts?.join(", ")))
}

/// A list whose entries are all written by `entry`.
fn list(value: &Value, entry: impl Fn(&Value) -> Option<String>) -> Option<String> {
    let parts: Option<Vec<String>> = value.as_array()?.iter().map(entry).collect();
    Some(format!("[{}]", parts?.join(", ")))
}

/// A setting as it is written in a scene file.
fn as_written(name: &str, kind: Kind, value: &Value) -> Result<String, String> {
    let written = match (kind, value) {
        // Whoever knows how a scene file writes it may do so.
        (_, Value::String(text)) => Some(text.clone()),
        (Kind::Number, value) => float(value),
        (Kind::Whole, value) => value.as_u64().map(|number| number.to_string()),
        (Kind::Flag, Value::Bool(flag)) => Some(flag.to_string()),
        (Kind::Span, Value::Number(_)) => {
            float(value).map(|number| format!("(min: {number}, max: {number})"))
        }
        (Kind::Span, Value::Array(pair)) if pair.len() == 2 => float(&pair[0])
            .zip(float(&pair[1]))
            .map(|(least, most)| format!("(min: {least}, max: {most})")),
        (Kind::Vector, value) => tuple(value, 3),
        (Kind::Curve, value) => list(value, |key| tuple(key, 2)),
        (Kind::ColorCurve, value) => list(value, |key| {
            let key = key.as_array().filter(|key| key.len() == 2)?;
            Some(format!("({}, {})", float(&key[0])?, tuple(&key[1], 4)?))
        }),
        (Kind::Colors, value) => list(value, |color| tuple(color, 4)),
        _ => None,
    };
    written.ok_or_else(|| format!("`{name}` must be {}.", kind.form()))
}

/// The emitter of an object as the editor shows it right now.
fn shown(workspace: &mut Workspace, id: Id) -> Result<(Entity, &ParticleEmitter), String> {
    if workspace.play.is_none() {
        workspace.live.follow(&workspace.document);
    }
    let name = label(workspace, id);
    let live = workspace.shown();
    let entity = live.entity(id).ok_or("the object is not in the world")?;
    let emitter = live.app.world.get::<ParticleEmitter>(entity);
    let emitter = emitter.ok_or_else(|| {
        format!(
            "{name} has no particle effect. particles_set with `effect` gives it one, and \
             objects_create with `effect` makes a new object with one."
        )
    })?;
    Ok((entity, emitter))
}

pub(super) fn get(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let id = find(workspace, arguments.get("object").unwrap_or(&Value::Null))?;
    let mut text = format!("The particle effect of {}\n", label(workspace, id));
    let (_, emitter) = shown(workspace, id)?;
    let (image, alive) = (emitter.image, emitter.particle_count());
    let playing = emitter.is_playing();
    text += &rows(&emitter.settings, None)?;
    let images = workspace.shown().app.world.resource::<Assets<Image>>();
    match image.and_then(|image| images.name(image)) {
        Some(image) => {
            let _ = writeln!(text, "  image: {image}  (replaces the picture)");
        }
        None => text += "  image: none  (an image of the project to show instead of the picture)\n",
    }
    let _ = write!(
        text,
        "Right now {alive} particles are alive{}. Colors are linear, not sRGB. Change \
         settings with particles_set.",
        match (playing, alive) {
            (true, _) => "",
            (false, 0) => ": it has ended, or the editor has not drawn it yet",
            (false, _) => ", and no new ones appear",
        }
    );
    done(text)
}

/// Applies what was asked for, and says which settings were named.
fn change(workspace: &mut Workspace, id: Id, arguments: &Value) -> Result<Vec<String>, String> {
    let registry = workspace.registry();
    let set = arguments.get("set").filter(|value| !value.is_null());
    let set = match set {
        Some(set) => Some(
            set.as_object()
                .ok_or("`set` must map the names of settings to values, such as {\"rate\": 60}.")?,
        ),
        None => None,
    };
    let effect = text(arguments, "effect");
    let image = text(arguments, "image");
    if set.is_none_or(|set| set.is_empty()) && effect.is_none() && image.is_none() {
        return Err("Say what to change: `set`, `effect` or `image`.".into());
    }
    // What the change is put over.
    let own = |workspace: &Workspace| {
        let node = workspace.document.get(id);
        node.is_some_and(|node| node.components.contains_key(COMPONENT))
    };
    if let Some(effect) = effect {
        let two_d = workspace.camera.two_d;
        let node = objects::effect(&registry, effect, two_d).ok_or_else(|| {
            let names: Vec<&str> = real_particles::presets::ALL
                .iter()
                .map(|(name, _)| *name)
                .collect();
            format!(
                "There is no particle effect `{effect}`. The effects are: {}.",
                names.join(", ")
            )
        })?;
        if let Some(part) = node.components.get(COMPONENT).cloned() {
            workspace.document.edit(id, |node| {
                node.components.insert(COMPONENT.into(), part);
            });
        }
    } else if !own(workspace) {
        // It comes from the prefab the object is made from. The object gets
        // its own copy, which the change then applies to.
        let (entity, _) = shown(workspace, id)?;
        let world = &workspace.shown().app.world;
        let part = registry.read(world, entity, COMPONENT)?;
        let part = part.ok_or("its particle effect could not be read")?;
        workspace.document.edit(id, |node| {
            node.components.insert(COMPONENT.into(), part);
        });
    }
    let mut named = Vec::new();
    let mut parts = Vec::new();
    for (name, value) in set.into_iter().flatten() {
        let kind = kind_of(name)?;
        parts.push(format!("{name}: {}", as_written(name, kind, value)?));
        named.push(name.clone());
    }
    let mut changes = Vec::new();
    if !parts.is_empty() {
        changes.push(format!("settings: ({})", parts.join(", ")));
    }
    match image {
        Some(none) if none.eq_ignore_ascii_case("none") => changes.push("image: None".into()),
        Some(image) => {
            workspace.collect_names();
            if !workspace.names.images.iter().any(|known| known == image) {
                workspace.refresh();
                workspace.collect_names();
            }
            if !workspace.names.images.iter().any(|known| known == image) {
                return Err(format!(
                    "There is no image `{image}`. project_files with kind \"image\" lists them."
                ));
            }
            changes.push(format!("image: Some({image:?})"));
        }
        None => {}
    }
    if !changes.is_empty() {
        let change = format!("({})", changes.join(", "));
        set_component(workspace, id, COMPONENT, &change).map_err(|problem| {
            // That points to the component as a scene file writes it.
            let problem = problem.replace(" component_describe shows its fields.", "");
            format!("{problem} particles_get shows every setting with how it is written.")
        })?;
    }
    Ok(named)
}

pub(super) fn set(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let id = find(workspace, arguments.get("object").unwrap_or(&Value::Null))?;
    let before = workspace.document.clone();
    let named = match change(workspace, id, arguments) {
        Ok(named) => named,
        Err(problem) => {
            workspace.document = before;
            return Err(format!("Nothing was changed. {problem}"));
        }
    };
    workspace.select(id, false);
    let mut answer = String::new();
    if let Some(effect) = text(arguments, "effect") {
        let _ = writeln!(answer, "{} is now {effect}.", label(workspace, id));
    }
    if let Some(image) = text(arguments, "image") {
        let _ = writeln!(answer, "Its particles show the image {image}.");
    }
    if !named.is_empty() {
        let _ = writeln!(answer, "Changed on {}:", label(workspace, id));
        let (_, emitter) = shown(workspace, id)?;
        answer += &rows(&emitter.settings, Some(&named))?;
    }
    answer += "It plays in the scene view: view_picture shows it.";
    done(answer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_is_known_and_can_be_written_back() {
        let settings = real_particles::presets::fire();
        let written = ron::to_string(&settings).unwrap();
        let names: Vec<String> = fields(&written)
            .unwrap()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        let known: Vec<&str> = SETTINGS.iter().map(|(name, ..)| *name).collect();
        assert_eq!(names, known, "SETTINGS must list what EmitterSettings has");

        // What is shown can be given back, and makes the same settings.
        let json = serde_json::to_value(&settings).unwrap();
        let mut parts = Vec::new();
        for (name, kind, _) in SETTINGS {
            let value = match kind {
                Kind::Text => continue,
                Kind::Span => serde_json::json!([json[name]["min"], json[name]["max"]]),
                _ => json[name].clone(),
            };
            parts.push(format!(
                "{name}: {}",
                as_written(name, *kind, &value).unwrap()
            ));
        }
        let merged = super::super::ron_text::merge(&written, &format!("({})", parts.join(", ")));
        let again: EmitterSettings = ron::from_str(&merged).unwrap();
        assert_eq!(again, settings);
        assert!(as_written("rate", Kind::Number, &serde_json::json!([1])).is_err());
        assert!(kind_of("colour").unwrap_err().contains("color"));
    }
}
