//! Game scripts for Real Engine.
//!
//! Objects with a [`Scripts`] component run the script files named in it. The
//! functions that scripts can call are in [`ScriptApi`], which is the same for
//! every language. Games can add their own to it. Lua is the first language.

mod api;
mod component;
mod core;
mod data;
mod lua;

use std::collections::BTreeMap;
use std::sync::Arc;

use real_engine::prelude::*;
use real_scene::Registry;
use serde::{Deserialize, Serialize};

pub use crate::api::{Item, Kind, ScriptApi};
pub use crate::core::{is_two_d, world_matrix};
pub use crate::data::{map, Args, Data, Options};
pub use crate::lua::properties;

/// A setting that a script offers in the editor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Property {
    Bool(bool),
    Number(f64),
    Text(String),
    Vector(Vec3),
}

impl From<Property> for Data {
    fn from(property: Property) -> Self {
        match property {
            Property::Bool(value) => Self::Bool(value),
            Property::Number(value) => Self::Number(value),
            Property::Text(value) => Self::Text(value),
            Property::Vector(value) => Self::Vector(value),
        }
    }
}

/// The scripts that an object runs.
#[derive(Component, Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Scripts(pub Vec<Script>);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Script {
    /// The name in [`ScriptFiles`].
    pub file: String,
    pub enabled: bool,
    /// Properties that differ from what the script says.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, Property>,
}

impl Default for Script {
    fn default() -> Self {
        Self {
            file: String::new(),
            enabled: true,
            values: BTreeMap::new(),
        }
    }
}

impl Script {
    pub fn new(file: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone)]
struct File {
    text: Arc<str>,
    version: u64,
}

/// The text of all scripts, by file name. Changing one while the game runs
/// replaces the script everywhere and keeps the state of the objects.
#[derive(Resource, Debug, Clone, Default)]
pub struct ScriptFiles {
    files: BTreeMap<String, File>,
    version: u64,
}

impl ScriptFiles {
    pub fn set(&mut self, name: impl Into<String>, text: impl Into<Arc<str>>) {
        let (name, text) = (name.into(), text.into());
        if self.files.get(&name).is_some_and(|file| file.text == text) {
            return;
        }
        self.version += 1;
        let version = self.version;
        self.files.insert(name, File { text, version });
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }
}

/// Something that happened to an object. Its scripts are told before their next
/// `update`, by calling the function with this name.
#[derive(Debug, Clone)]
pub struct ScriptEvent {
    pub target: Entity,
    pub name: &'static str,
    pub arguments: Vec<Data>,
}

#[derive(Resource, Debug, Default)]
pub struct ScriptEvents(pub Vec<ScriptEvent>);

/// When scripts run, in `FixedUpdate` and in `Update`. Add events before it.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RunScripts;

pub fn plugin(app: &mut App) {
    let mut api = ScriptApi::default();
    core::register(&mut api);
    app.insert_resource(api)
        .insert_resource(ScriptFiles::default())
        .insert_resource(ScriptEvents::default())
        .insert_resource(core::Later::default());
    app.world
        .resource_mut::<Registry>()
        .register::<Scripts>("Scripts");
    app.add_systems(Stage::FixedUpdate, lua::fixed_update.in_set(RunScripts))
        .add_systems(Stage::Update, lua::update.in_set(RunScripts));
}

#[cfg(test)]
mod tests;
