//! Game scripts for Real Engine.
//!
//! Objects with a [`Scripts`] component run the script files named in it. The
//! functions that scripts can call are in [`ScriptApi`], which is the same for
//! every language. Games can add their own to it. Files ending with `.lua`,
//! `.js`, `.ts`, `.cs` and `.nodes.ron` can be mixed in one game.

mod api;
mod component;
mod core;
#[cfg(any(
    windows,
    target_os = "linux",
    target_os = "macos",
    target_arch = "wasm32"
))]
mod csharp;
#[cfg(not(any(
    windows,
    target_os = "linux",
    target_os = "macos",
    target_arch = "wasm32"
)))]
#[path = "csharp_missing.rs"]
mod csharp;
mod data;
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
pub mod dotnet;
mod js;
mod lua;
pub mod nodes;
mod saves;
mod shading;

use std::collections::BTreeMap;
use std::sync::Arc;

use real_engine::prelude::*;
use real_scene::Registry;
use serde::{Deserialize, Serialize};

pub use crate::api::{Item, Kind, ScriptApi};
pub use crate::component::merge;
pub use crate::core::{camera_ray, from_degrees, is_two_d, key_named, world_matrix};
pub use crate::data::{map, Args, Data, Options};
pub use crate::js::{signatures, type_definitions, without_types, PageFonts};
pub use crate::saves::Saves;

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

type Settings = Result<Vec<(String, Property)>, String>;

/// Turns what a language answered into settings. They come in the order in
/// which the file mentions them, because Lua tables have none.
fn settings_from(world: &World, file: &str, answer: Data) -> Vec<(String, Property)> {
    let Data::List(list) = answer else {
        // An empty table: nothing to change.
        return Vec::new();
    };
    let property = |data| {
        let Data::Map(mut fields) = data else {
            return None;
        };
        let value = match fields.remove("value")? {
            Data::Bool(value) => Property::Bool(value),
            Data::Number(value) => Property::Number(value),
            Data::Text(value) => Property::Text(value),
            Data::Vector(value) => Property::Vector(value),
            _ => return None,
        };
        match fields.remove("name")? {
            Data::Text(name) => Some((name, value)),
            _ => None,
        }
    };
    let files = &world.resource::<ScriptFiles>().files;
    let source = files.get(file).map_or("", |file| &*file.text);
    let mut settings: Vec<_> = list.into_iter().filter_map(property).collect();
    let words: Vec<&str> = source
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .collect();
    settings.sort_by_cached_key(|(name, _)| {
        // "drops.coins" is a field inside of another one.
        let place = |part: Option<&str>| {
            let place = words.iter().position(|word| Some(*word) == part);
            place.unwrap_or(usize::MAX)
        };
        let mut parts = name.split('.');
        (place(parts.next()), place(parts.next_back()), name.clone())
    });
    settings
}

/// The settings that a script offers, with their usual values. For editors.
pub fn properties(world: &mut World, file: &str) -> Settings {
    if !world.resource::<ScriptFiles>().files.contains_key(file) {
        return Err("This file does not exist.".into());
    }
    let settings = match Language::of(file) {
        Language::Lua => lua::properties(world, file),
        Language::CSharp => csharp::properties(world, file),
        Language::JavaScript => js::properties(world, file),
        Language::Nodes => nodes::properties(world, file),
    };
    // A script could have asked for something while it was loaded.
    *world.resource_mut::<core::Later>() = core::Later::default();
    settings
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Language {
    Lua,
    CSharp,
    /// And TypeScript.
    JavaScript,
    /// Connected in the editor instead of written.
    Nodes,
}

impl Language {
    const ALL: [Self; 4] = [Self::Lua, Self::CSharp, Self::JavaScript, Self::Nodes];

    fn of(file: &str) -> Self {
        if is_nodes(file) {
            return Self::Nodes;
        }
        let ending = file.rsplit('.').next().unwrap_or_default();
        match ending.to_ascii_lowercase().as_str() {
            "cs" => Self::CSharp,
            "js" | "ts" => Self::JavaScript,
            _ => Self::Lua,
        }
    }
}

#[cfg(any(
    windows,
    target_os = "linux",
    target_os = "macos",
    target_arch = "wasm32"
))]
fn is_csharp(file: &str) -> bool {
    Language::of(file) == Language::CSharp
}

/// Whether a script is made of nodes, by the name of its file.
pub fn is_nodes(file: &str) -> bool {
    let end = nodes::NODES_END.len();
    let start = file.len().wrapping_sub(end);
    let found = file.get(start..);
    found.is_some_and(|found| found.eq_ignore_ascii_case(nodes::NODES_END))
}

/// The scripts of an object in one language, as scripts are told about them.
fn describe(scripts: &Scripts, language: Language) -> Data {
    let wanted = |script: &&Script| script.enabled && Language::of(&script.file) == language;
    let describe = |script: &Script| {
        let values = script.values.clone().into_iter();
        let values = values.map(|(name, value)| (name, value.into()));
        map([
            ("file", script.file.clone().into()),
            ("values", Data::Map(values.collect())),
        ])
    };
    Data::List(scripts.0.iter().filter(wanted).map(describe).collect())
}

/// Which objects are not active, so that their scripts do nothing. `None` if
/// that is as `before`.
fn new_resting<'a>(
    world: &World,
    known: impl IntoIterator<Item = &'a Entity>,
    before: &mut Vec<Entity>,
) -> Option<Vec<Entity>> {
    let known = known.into_iter().copied();
    let mut resting: Vec<Entity> = known
        .filter(|one| real_scene::is_resting(world, *one))
        .collect();
    resting.sort_unstable();
    if resting == *before {
        return None;
    }
    before.clone_from(&resting);
    Some(resting)
}

/// A call from a script in one language to those in another. They cannot run
/// inside of each other, so it arrives when the other language is next.
#[derive(Debug, Clone)]
struct Letter {
    to: Language,
    target: Entity,
    name: String,
    arguments: Vec<Data>,
}

#[derive(Resource, Default)]
struct Letters(Vec<Letter>);

impl Letter {
    /// Only if the object has scripts in that language.
    fn post(self, world: &mut World) {
        let scripts = world.get::<Scripts>(self.target);
        let found = scripts.is_some_and(|scripts| scripts.use_language(self.to));
        if found {
            world.resource_mut::<Letters>().0.push(self);
        }
    }
}

/// Tells the scripts of an object in all other languages. Names have the form
/// `on_touch`, which each language turns into its own.
fn post(world: &mut World, from: Language, target: Entity, name: &str, arguments: &[Data]) {
    for to in Language::ALL {
        if to != from {
            let letter = Letter {
                to,
                target,
                name: snake_case(name),
                arguments: arguments.to_vec(),
            };
            letter.post(world);
        }
    }
}

/// "OnTouch" and "onTouch" become "on_touch", as Lua scripts call it.
fn snake_case(name: &str) -> String {
    let mut result = String::new();
    for letter in name.chars() {
        if letter.is_uppercase() && !result.is_empty() && !result.ends_with('_') {
            result.push('_');
        }
        result.extend(letter.to_lowercase());
    }
    result
}

impl Letters {
    fn take(world: &mut World, language: Language) -> Vec<Letter> {
        let mut letters = world.resource_mut::<Self>();
        if letters.0.is_empty() {
            return Vec::new();
        }
        let all = std::mem::take(&mut letters.0);
        let (own, others) = all.into_iter().partition(|letter| letter.to == language);
        letters.0 = others;
        own
    }
}

/// The scripts that an object runs.
#[derive(Component, Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Scripts(pub Vec<Script>);

impl Scripts {
    fn use_language(&self, language: Language) -> bool {
        let mut files = self.0.iter().map(|script| &script.file);
        files.any(|file| Language::of(file) == language)
    }
}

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

    /// For files that were deleted or have another name now.
    pub fn remove(&mut self, name: &str) {
        if self.files.remove(name).is_some() {
            self.version += 1;
        }
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    pub fn text(&self, name: &str) -> Option<&Arc<str>> {
        self.files.get(name).map(|file| &file.text)
    }

    /// Becomes higher whenever any of them changes.
    pub fn version(&self) -> u64 {
        self.version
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
    shading::register(&mut api);
    nodes::register(&mut api);
    app.insert_resource(api)
        .insert_resource(ScriptFiles::default())
        .insert_resource(ScriptEvents::default())
        .insert_resource(core::Later::default())
        .insert_resource(Saves::default())
        .insert_resource(Letters::default())
        .insert_resource(nodes::NodeWatch::default())
        .insert_resource(csharp::Slot::default());
    app.world
        .resource_mut::<Registry>()
        .register::<Scripts>("Scripts");
    app.add_systems(Stage::FixedUpdate, fixed_update.in_set(RunScripts))
        .add_systems(Stage::Update, update.in_set(RunScripts));
}

fn fixed_update(world: &mut World) {
    let delta = world.resource::<Time>().fixed_delta;
    run(world, "fixed_update", delta, &[]);
}

fn update(world: &mut World) {
    let delta = world.resource::<Time>().delta;
    let events = std::mem::take(&mut world.resource_mut::<ScriptEvents>().0);
    run(world, "update", delta, &events);
}

fn run(world: &mut World, method: &str, delta: f32, events: &[ScriptEvent]) {
    lua::run(world, method, delta, events);
    csharp::run(world, method, delta, events);
    js::run(world, method, delta, events);
    nodes::run(world, method, delta, events);
    // Objects are removed and scenes changed when nobody is using them.
    core::finish(world);
}

#[cfg(test)]
mod tests;
