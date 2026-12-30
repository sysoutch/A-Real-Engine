//! Events that call functions chosen in the inspector: those of a script, which
//! it fires itself, and what happens to an object, without any script.

use std::collections::BTreeMap;

use real_engine::prelude::*;
use serde::{Deserialize, Serialize};

use super::{links, Call, Property};
use crate::api::{Item, Kind, ScriptApi};
use crate::data::Data;
use crate::nodes::wanted_by;
use crate::{post, speaks, ScriptEvent};

/// Something that happens to objects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    /// The function that scripts have for it, as in Lua.
    pub name: &'static str,
    pub label: &'static str,
    pub about: &'static str,
}

const fn moment(name: &'static str, label: &'static str, about: &'static str) -> Moment {
    Moment { name, label, about }
}

/// What the component [`Events`] can wait for.
pub const MOMENTS: &[Moment] = &[
    moment(
        "on_click",
        "When pressed",
        "A button of the interface was pressed: this object, or one inside of it",
    ),
    moment(
        "on_touch",
        "When touched",
        "Something started touching this object, or entered its sensor",
    ),
    moment(
        "on_leave",
        "When no longer touched",
        "Something stopped touching this object, or left its sensor",
    ),
    moment(
        "on_arrive",
        "When it arrives",
        "The object came to the goal it was walking to",
    ),
    moment(
        "on_animation_end",
        "When an animation ends",
        "An animation that does not repeat is over",
    ),
    moment(
        "on_perform",
        "When an action is used",
        "A player used an action that the component HearsActions names, such as Jump",
    ),
    moment(
        "on_change",
        "When a slider moves",
        "The player moved a slider",
    ),
    moment(
        "on_toggle",
        "When switched",
        "The player turned a switch, a checkbox or a tab on or off",
    ),
    moment(
        "on_choose",
        "When something is chosen",
        "The player chose another option of a list",
    ),
    moment(
        "on_type",
        "When text changes",
        "The player changed the text of a field",
    ),
    moment(
        "on_submit",
        "When text is sent",
        "The player ended writing with Enter",
    ),
    moment("on_close", "When closed", "The player closed a window"),
    moment(
        "on_net",
        "When players come or go",
        "Something happened to a game over the network",
    ),
    moment(
        "on_net_message",
        "When another computer sends something",
        "The same object on another computer sent a message with net_send",
    ),
];

/// Calls functions when something happens to the object, by the names of
/// [`MOMENTS`].
#[derive(Component, Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Events(pub BTreeMap<String, Vec<Call>>);

/// Calls what the component [`Events`] of the objects says.
pub(crate) fn react(world: &mut World, events: &[ScriptEvent]) {
    for event in events {
        let Some(own) = world.get::<Events>(event.target) else {
            continue;
        };
        let Some(calls) = own.0.get(event.name).cloned() else {
            continue;
        };
        if real_scene::is_resting(world, event.target) {
            continue;
        }
        for call in calls {
            let target = match call.object.is_empty() {
                true => Some(event.target),
                false => links::in_world(world, event.target, &call.object),
            };
            let Some(target) = target else {
                let (name, wanted) = (&event.name, &call.object);
                speaks(Some(&Data::Entity(event.target)), || {
                    log::warn!("`{name}`: there is no object `{wanted}`");
                });
                continue;
            };
            let arguments = match &call.value {
                Some(value) => vec![value.data(world, event.target, event.name)],
                None => event.arguments.clone(),
            };
            post(world, None, target, &call.function, &arguments);
        }
    }
}

/// How events name functions of the engine.
const OWN: &str = "object.";

/// Something the engine does with an object, or a value of it to set.
#[derive(Debug, Clone, PartialEq)]
pub struct EngineFunction {
    /// As events use it, such as `object.play`.
    pub name: String,
    pub help: String,
    /// What to begin with for the value that it needs.
    pub takes: Option<Property>,
    /// Whether it sets a value and does nothing else.
    pub sets: bool,
}

/// What events can use without a script.
pub fn engine_functions(api: &ScriptApi) -> Vec<EngineFunction> {
    let help_of = |item: &Item| {
        let mut items = api.items().iter();
        let getter = items.find(|one| one.kind == Kind::Get && one.name == item.name);
        match item.kind {
            Kind::Set => getter.map_or("", |getter| getter.help),
            _ => item.help,
        }
    };
    let items = api.items().iter();
    let mut found: Vec<_> = items
        .filter_map(|item| {
            let mut takes = wanted_by(item)?;
            if item.name == "scale" {
                // Nothing would be left of the object.
                takes = Some(Property::Vector(Vec3::ONE));
            }
            Some(EngineFunction {
                takes,
                name: format!("{OWN}{}", item.name),
                help: help_of(item).into(),
                sets: item.kind == Kind::Set,
            })
        })
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

/// Does what a name such as `object.visible` says. Returns `false` for others.
pub(crate) fn run_own(world: &mut World, target: Entity, name: &str, given: &[Data]) -> bool {
    let Some(name) = name.strip_prefix(OWN) else {
        return false;
    };
    let items = world.resource::<ScriptApi>().items().iter();
    let mut items = items.filter(|item| item.name == name);
    let item = items.find(|item| matches!(item.kind, Kind::Set | Kind::Method));
    let Some((run, takes)) = item.map(|item| {
        let takes = item.kind == Kind::Set || !item.parameters.is_empty();
        (item.run.clone(), takes)
    }) else {
        speaks(Some(&Data::Entity(target)), || {
            log::error!("objects have no `{name}` that an event could call or set");
        });
        return true;
    };
    let mut values = vec![Data::Entity(target)];
    if takes {
        values.extend_from_slice(given);
    }
    if let Err(problem) = run(world, &values) {
        speaks(Some(&Data::Entity(target)), || {
            log::error!("an event could not use `object.{name}`: {problem}");
        });
    }
    true
}
