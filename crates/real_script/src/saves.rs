//! What scripts keep from one time a game is played to the next.

use std::collections::BTreeMap;

use real_engine::prelude::*;
use real_scene::SaveStore;
use serde::{Deserialize, Serialize};

use crate::data::Data;

/// Where the values of `save.write` go. Without a store they are forgotten when
/// the game ends.
#[derive(Resource, Default)]
pub struct Saves {
    store: Option<SaveStore>,
    /// What was written or read before. Scripts may ask in every frame.
    known: BTreeMap<String, Data>,
}

impl Saves {
    pub fn new(store: Option<SaveStore>) -> Self {
        Self {
            store,
            known: BTreeMap::new(),
        }
    }

    /// Keeps a value, as `save.write` does.
    pub fn write(&mut self, name: &str, value: &Data) -> Result<(), String> {
        if self.known.get(name) == Some(value) {
            return Ok(());
        }
        let saved = Saved::from_data(value)?;
        if let Some(store) = &self.store {
            let done = match saved {
                Saved::Nil => store.remove(name),
                _ => store.save(name, &saved),
            };
            done.map_err(|error| error.to_string())?;
        }
        self.known.insert(name.into(), value.clone());
        Ok(())
    }

    pub(crate) fn read(&mut self, name: &str) -> Result<Data, String> {
        if let Some(known) = self.known.get(name) {
            return Ok(known.clone());
        }
        let saved = match &self.store {
            Some(store) => store
                .load::<Saved>(name)
                .map_err(|error| error.to_string())?,
            None => None,
        };
        let value = saved.map_or(Data::Nil, Saved::into_data);
        self.known.insert(name.into(), value.clone());
        Ok(value)
    }
}

/// A value in a file.
#[derive(Serialize, Deserialize)]
enum Saved {
    Nil,
    Bool(bool),
    Number(f64),
    Text(String),
    Vector(Vec3),
    List(Vec<Saved>),
    Map(BTreeMap<String, Saved>),
}

impl Saved {
    fn from_data(data: &Data) -> Result<Self, String> {
        Ok(match data {
            Data::Nil => Self::Nil,
            Data::Bool(value) => Self::Bool(*value),
            Data::Number(value) => Self::Number(*value),
            Data::Text(value) => Self::Text(value.clone()),
            Data::Vector(value) => Self::Vector(*value),
            Data::Entity(_) => {
                return Err("an object cannot be saved. Save its name or its position".into())
            }
            Data::List(list) => {
                Self::List(list.iter().map(Self::from_data).collect::<Result<_, _>>()?)
            }
            Data::Map(map) => {
                let saved = |(name, value): (&String, &Data)| {
                    Ok::<_, String>((name.clone(), Self::from_data(value)?))
                };
                Self::Map(map.iter().map(saved).collect::<Result<_, _>>()?)
            }
        })
    }

    fn into_data(self) -> Data {
        match self {
            Self::Nil => Data::Nil,
            Self::Bool(value) => Data::Bool(value),
            Self::Number(value) => Data::Number(value),
            Self::Text(value) => Data::Text(value),
            Self::Vector(value) => Data::Vector(value),
            Self::List(list) => Data::List(list.into_iter().map(Self::into_data).collect()),
            Self::Map(map) => {
                let data = |(name, value): (String, Self)| (name, value.into_data());
                Data::Map(map.into_iter().map(data).collect())
            }
        }
    }
}
