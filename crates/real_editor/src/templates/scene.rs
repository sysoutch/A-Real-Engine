//! Writes scene and prefab files from a list of objects.

use std::fmt::Write;

use real_engine::prelude::*;

use super::files::{script_file, setting};
use super::options::Language;

/// A setting of a script, as the inspector shows it.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Bool(bool),
    Number(f32),
    Text(String),
    Vector(Vec3),
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<f32> for Value {
    fn from(value: f32) -> Self {
        Self::Number(value)
    }
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Self::Text(value.into())
    }
}

impl From<Vec3> for Value {
    fn from(value: Vec3) -> Self {
        Self::Vector(value)
    }
}

#[derive(Debug, Clone)]
struct Script {
    name: &'static str,
    values: Vec<(&'static str, Value)>,
}

/// One object of a scene.
#[derive(Debug, Clone)]
pub struct Object {
    name: String,
    parent: Option<usize>,
    /// A model or prefab that this object is made from.
    prefab: Option<&'static str>,
    /// Elements of the interface have none.
    transform: Option<Transform>,
    /// Components as in a scene file. Missing fields get their defaults.
    parts: Vec<(&'static str, String)>,
    scripts: Vec<Script>,
}

impl Object {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            parent: None,
            prefab: None,
            transform: Some(Transform::default()),
            parts: Vec::new(),
            scripts: Vec::new(),
        }
    }

    /// A part of what is drawn on top of the game.
    pub fn interface(name: &str, element: &str) -> Self {
        let mut object = Self::new(name).part("UiElement", element);
        object.transform = None;
        object
    }

    fn change(mut self, change: impl FnOnce(&mut Transform)) -> Self {
        change(self.transform.get_or_insert_default());
        self
    }

    pub fn at(self, place: Vec3) -> Self {
        self.change(|transform| transform.translation = place)
    }

    pub fn scale(self, x: f32, y: f32, z: f32) -> Self {
        self.change(|transform| transform.scale = Vec3::new(x, y, z))
    }

    pub fn rotation(self, rotation: Quat) -> Self {
        self.change(|transform| transform.rotation = rotation)
    }

    /// Call after `at`.
    pub fn looking_at(self, target: Vec3) -> Self {
        self.change(|transform| *transform = transform.looking_at(target, Vec3::Y))
    }

    pub fn part(mut self, name: &'static str, text: impl Into<String>) -> Self {
        self.parts.push((name, text.into()));
        self
    }

    /// Makes it from a prefab of the project.
    pub fn made_from(mut self, prefab: &'static str) -> Self {
        self.prefab = Some(prefab);
        self
    }

    /// Adds a component to an object that exists already.
    pub fn add_part(&mut self, name: &'static str, text: impl Into<String>) {
        self.parts.push((name, text.into()));
    }

    /// Whether it is in the game at the start.
    pub fn starting(self, on: bool) -> Self {
        match on {
            true => self,
            false => self.part(real_scene::OFF, "()"),
        }
    }

    /// Makes the picture that it shows as bright as it is, whatever shines on it.
    pub fn unlit(mut self) -> Self {
        let mut parts = self.parts.iter_mut();
        let (_, sprite) = parts
            .find(|(name, _)| *name == "Sprite")
            .expect("it shows a picture");
        sprite.truncate(sprite.len() - 1);
        sprite.push_str(", unlit: true)");
        self
    }

    /// Replaces the settings of a component.
    pub fn set_part(&mut self, name: &'static str, text: impl Into<String>) {
        self.parts.retain(|(known, _)| *known != name);
        self.add_part(name, text);
    }

    /// `name` is the file in `templates/scripts`, without its ending.
    pub fn script(mut self, name: &'static str, values: &[(&'static str, Value)]) -> Self {
        self.add_script(name, values);
        self
    }

    pub fn add_script(&mut self, name: &'static str, values: &[(&'static str, Value)]) {
        self.scripts.push(Script {
            name,
            values: values.to_vec(),
        });
    }

    /// Changes a setting of a script that the object has already.
    pub fn set_value(&mut self, script: &str, name: &'static str, value: Value) {
        let script = self.scripts.iter_mut().find(|known| known.name == script);
        let script = script.expect("the object has this script");
        script.values.retain(|(known, _)| *known != name);
        script.values.push((name, value));
    }

    pub fn inside(mut self, parent: usize) -> Self {
        self.parent = Some(parent);
        self
    }

    /// Puts an object that exists already somewhere else.
    pub fn move_to(&mut self, place: Vec3) {
        self.transform.get_or_insert_default().translation = place;
    }

    pub fn place(&self) -> Vec3 {
        self.transform.unwrap_or_default().translation
    }
}

/// A number as short as it can be written.
pub fn number(value: f32) -> String {
    let rounded = (value * 10_000.0).round() / 10_000.0;
    // No "-0".
    format!("{}", if rounded == 0.0 { 0.0 } else { rounded })
}

pub fn vector(value: Vec3) -> String {
    format!(
        "({}, {}, {})",
        number(value.x),
        number(value.y),
        number(value.z)
    )
}

/// A color in the way files store it. `color` is what a color picker shows.
pub fn color(color: [f32; 3]) -> String {
    let stored = srgb(color[0], color[1], color[2]);
    format!(
        "({}, {}, {}, 1)",
        number(stored.x),
        number(stored.y),
        number(stored.z)
    )
}

/// A color that shines by itself, which has no opacity.
pub fn light(color: [f32; 3]) -> String {
    vector(srgb(color[0], color[1], color[2]).truncate())
}

fn transform_text(transform: &Transform) -> String {
    let mut fields = Vec::new();
    if transform.translation != Vec3::ZERO {
        fields.push(format!("translation: {}", vector(transform.translation)));
    }
    if transform.rotation != Quat::IDENTITY {
        let [x, y, z, w] = transform.rotation.normalize().to_array();
        fields.push(format!("rotation: ({x:.5}, {y:.5}, {z:.5}, {w:.5})"));
    }
    if transform.scale != Vec3::ONE {
        fields.push(format!("scale: {}", vector(transform.scale)));
    }
    format!("({})", fields.join(", "))
}

fn script_text(script: &Script, language: Language) -> String {
    let mut text = format!("(file: {:?}", script_file(script.name, language));
    if !script.values.is_empty() {
        let values = script.values.iter().map(|(name, value)| {
            let value = match value {
                Value::Bool(value) => format!("Bool({value})"),
                Value::Number(value) => format!("Number({})", number(*value)),
                Value::Text(value) => format!("Text({value:?})"),
                Value::Vector(value) => format!("Vector({})", vector(*value)),
            };
            format!("{:?}: {value}", setting(name, language))
        });
        let values: Vec<_> = values.collect();
        write!(text, ", values: {{{}}}", values.join(", ")).ok();
    }
    text + ")"
}

/// The objects of a scene or of a prefab, in the order of the hierarchy.
#[derive(Debug, Clone, Default)]
pub struct Scene {
    /// Sky, fog, shadows and the look of the picture, as in a scene file.
    /// Without it the scene gets the engine's usual ones.
    pub environment: Option<String>,
    objects: Vec<Object>,
}

impl Scene {
    /// Returns the position, for `Object::inside` and `get`.
    pub fn add(&mut self, object: Object) -> usize {
        self.objects.push(object);
        self.objects.len() - 1
    }

    pub fn get(&mut self, index: usize) -> &mut Object {
        &mut self.objects[index]
    }

    /// Puts everything after an object that is inside of nothing into it.
    pub fn adopt(&mut self, parent: usize) {
        for object in &mut self.objects[parent + 1..] {
            object.parent.get_or_insert(parent);
        }
    }

    /// Puts all objects into a new one.
    pub fn gather(&mut self) {
        for object in &mut self.objects {
            object.parent = Some(object.parent.map_or(0, |parent| parent + 1));
        }
        self.objects.insert(0, Object::new("All"));
    }

    /// The names of all scripts that objects use.
    pub fn scripts(&self) -> impl Iterator<Item = &'static str> + '_ {
        let scripts = self.objects.iter().flat_map(|object| &object.scripts);
        scripts.map(|script| script.name)
    }

    /// The file, in the format of `real_scene`. The scripts are those of this
    /// language.
    pub fn text(&self, language: Language) -> String {
        let mut text = format!("(\n    version: {},\n", real_scene::VERSION);
        if let Some(environment) = &self.environment {
            writeln!(text, "    environment: Some({environment}),").ok();
        }
        text += "    entities: [\n";
        for object in &self.objects {
            text += "        (\n";
            writeln!(text, "            name: Some({:?}),", object.name).ok();
            if let Some(parent) = object.parent {
                writeln!(text, "            parent: Some({parent}),").ok();
            }
            if let Some(prefab) = object.prefab {
                writeln!(text, "            prefab: Some({prefab:?}),").ok();
            }
            text += "            components: {\n";
            if let Some(transform) = &object.transform {
                let transform = transform_text(transform);
                writeln!(text, "                \"Transform\": {transform},").ok();
            }
            for (name, part) in &object.parts {
                writeln!(text, "                {name:?}: {part},").ok();
            }
            if !object.scripts.is_empty() {
                let scripts = object.scripts.iter();
                let scripts: Vec<_> = scripts
                    .map(|script| script_text(script, language))
                    .collect();
                let scripts = scripts.join(", ");
                writeln!(text, "                \"Scripts\": [{scripts}],").ok();
            }
            text += "            },\n        ),\n";
        }
        text + "    ],\n)\n"
    }
}
