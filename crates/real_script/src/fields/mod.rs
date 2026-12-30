//! What scripts offer in the inspector: their fields with explanations, and
//! the functions that events can call.

mod about;
mod events;
pub mod links;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use real_engine::prelude::*;
use serde::{Deserialize, Serialize};

pub use self::events::{engine_functions, EngineFunction, Events, MOMENTS};
pub(crate) use self::events::{react, run_own};
use crate::data::{map, Data};
use crate::{speaks, Language, ScriptFiles};

/// The value of a field that a script offers in the editor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Property {
    Bool(bool),
    Number(f64),
    Text(String),
    Vector(Vec3),
    /// Another object, by its name as in [`links`]. Empty for none.
    Object(String),
    /// What to call when the script fires the event.
    Event(Vec<Call>),
}

/// One function that an event calls.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Call {
    /// As in [`links`]. Empty for the object that has the event.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub object: String,
    /// One of the object's scripts, such as `open`, or of the engine:
    /// `object.play`, and `object.visible` to set what objects have.
    pub function: String,
    /// What it gets. Otherwise it gets what the event brings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<Box<Property>>,
}

/// Values that need no world. Objects are found with [`Property::data`].
impl From<Property> for Data {
    fn from(property: Property) -> Self {
        match property {
            Property::Bool(value) => Self::Bool(value),
            Property::Number(value) => Self::Number(value),
            Property::Text(value) => Self::Text(value),
            Property::Vector(value) => Self::Vector(value),
            Property::Object(_) => Self::Nil,
            Property::Event(_) => Self::List(Vec::new()),
        }
    }
}

impl Property {
    /// What a script of `owner` gets. `field` is only for the warning about
    /// objects that are not there.
    pub(crate) fn data(&self, world: &mut World, owner: Entity, field: &str) -> Data {
        match self {
            Self::Object(link) if link.is_empty() => Data::Nil,
            Self::Object(link) => {
                let found = links::in_world(world, owner, link);
                if found.is_none() {
                    let name = world.get::<Name>(owner).map_or("", |name| name.as_str());
                    speaks(Some(&Data::Entity(owner)), || {
                        log::warn!("`{field}` of `{name}`: there is no object `{link}`");
                    });
                }
                found.into()
            }
            Self::Event(calls) => {
                let calls = calls.iter().map(|call| {
                    let object = match call.object.is_empty() {
                        true => Data::Entity(owner),
                        false => Self::Object(call.object.clone()).data(world, owner, field),
                    };
                    let value = call.value.as_ref();
                    let value = value.map(|value| value.data(world, owner, field));
                    map([
                        ("object", object),
                        ("function", call.function.clone().into()),
                        ("has_value", value.is_some().into()),
                        ("value", value.unwrap_or_default()),
                    ])
                });
                Data::List(calls.collect())
            }
            other => other.clone().into(),
        }
    }

    pub fn is_same_kind(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

/// Something that a script offers to change.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub name: String,
    /// What the script itself says.
    pub usual: Property,
    /// The comment at the field, which the editor shows as its tooltip.
    pub about: String,
}

/// Everything a script shows to the editor.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Offer {
    pub fields: Vec<Field>,
    /// What events can call, without those that the engine calls itself.
    pub functions: Vec<String>,
}

pub(crate) type Offered = Result<Offer, String>;

/// Functions that every script may have because the engine calls them.
fn is_called_by_engine(name: &str) -> bool {
    let name = crate::snake_case(name);
    let own = ["start", "update", "fixed_update", "reloaded", "constructor"];
    own.contains(&&*name) || events::MOMENTS.iter().any(|moment| moment.name == name)
}

/// Turns what a language answered into fields and functions. They come in the
/// order in which the file mentions them, because Lua tables have none.
pub(crate) fn offer_from(world: &World, file: &str, answer: Data) -> Offer {
    let Data::List(list) = answer else {
        // An empty table: nothing to change.
        return Offer::default();
    };
    let files = &world.resource::<ScriptFiles>().files;
    let source = files.get(file).map_or("", |file| &*file.text);
    let mut offer = Offer::default();
    for item in list {
        let Data::Map(mut item) = item else {
            continue;
        };
        let Some(Data::Text(name)) = item.remove("name") else {
            continue;
        };
        let kind = match item.remove("kind") {
            Some(Data::Text(kind)) => kind,
            _ => String::new(),
        };
        let usual = match (&*kind, item.remove("value")) {
            ("function", _) => {
                if !name.starts_with('_') && !is_called_by_engine(&name) {
                    offer.functions.push(name);
                }
                continue;
            }
            ("event", _) => Property::Event(Vec::new()),
            ("object", Some(Data::Text(link))) => Property::Object(link),
            ("object", _) => Property::Object(String::new()),
            (_, Some(Data::Bool(value))) => Property::Bool(value),
            (_, Some(Data::Number(value))) => Property::Number(value),
            (_, Some(Data::Text(value))) => Property::Text(value),
            (_, Some(Data::Vector(value))) => Property::Vector(value),
            _ => continue,
        };
        let about = about::of_field(source, Language::of(file), &name).unwrap_or_default();
        offer.fields.push(Field { name, usual, about });
    }
    let mut places = BTreeMap::new();
    let words = source.split(|c: char| !c.is_alphanumeric() && c != '_');
    for word in words {
        let place = word.as_ptr() as usize - source.as_ptr() as usize;
        places.entry(word).or_insert(place);
    }
    let place = |part: Option<&str>| {
        let place = part.and_then(|part| places.get(part));
        place.copied().unwrap_or(usize::MAX)
    };
    let key = |name: &str| {
        // "drops.coins" is a field inside of another one.
        let mut parts = name.split('.');
        let first = place(parts.next());
        (first, place(parts.next_back()), name.to_string())
    };
    offer.fields.sort_by_cached_key(|field| {
        // A comment further up may mention it already.
        let (first, last, name) = key(&field.name);
        let line = about::place_of(source, Language::of(file), &name);
        (line.unwrap_or(first), last, name)
    });
    offer.functions.sort_by_cached_key(|name| key(name));
    offer.functions.dedup();
    offer
}
