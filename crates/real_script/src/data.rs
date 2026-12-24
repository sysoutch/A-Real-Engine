//! Values that pass between scripts and the engine, the same for every language.

use std::collections::BTreeMap;

use real_engine::prelude::{Entity, Vec3};

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Data {
    #[default]
    Nil,
    Bool(bool),
    Number(f64),
    Text(String),
    Vector(Vec3),
    Entity(Entity),
    List(Vec<Data>),
    Map(BTreeMap<String, Data>),
}

impl Data {
    /// What a script author would call it.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Nil => "nil",
            Self::Bool(_) => "true or false",
            Self::Number(_) => "a number",
            Self::Text(_) => "text",
            Self::Vector(_) => "a vector",
            Self::Entity(_) => "an object",
            Self::List(_) => "a list",
            Self::Map(_) => "a table",
        }
    }
}

macro_rules! from {
    ($($type:ty => |$value:ident| $data:expr),* $(,)?) => {$(
        impl From<$type> for Data {
            fn from($value: $type) -> Self {
                $data
            }
        }
    )*};
}
from!(
    () => |_nothing| Data::Nil,
    bool => |value| Data::Bool(value),
    f32 => |value| Data::Number(value.into()),
    f64 => |value| Data::Number(value),
    &str => |value| Data::Text(value.into()),
    String => |value| Data::Text(value),
    Vec3 => |value| Data::Vector(value),
    Entity => |value| Data::Entity(value),
);

impl<T: Into<Data>> From<Option<T>> for Data {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Nil, Into::into)
    }
}

impl<T: Into<Data>> From<Vec<T>> for Data {
    fn from(values: Vec<T>) -> Self {
        Self::List(values.into_iter().map(Into::into).collect())
    }
}

/// A table with named fields.
pub fn map<const N: usize>(fields: [(&str, Data); N]) -> Data {
    Data::Map(fields.map(|(name, data)| (name.into(), data)).into())
}

/// The arguments of a call, with readable errors.
#[derive(Clone, Copy)]
pub struct Args<'a>(pub &'a [Data]);

macro_rules! arguments {
    ($($name:ident $optional:ident $type:ty, $kind:literal, $pattern:pat => $value:expr;)*) => {$(
        pub fn $name(&self, index: usize) -> Result<$type, String> {
            self.$optional(index)?.ok_or_else(|| self.wrong(index, $kind))
        }

        /// `None` when it was left out.
        pub fn $optional(&self, index: usize) -> Result<Option<$type>, String> {
            match self.get(index) {
                Data::Nil => Ok(None),
                $pattern => Ok(Some($value)),
                _ => Err(self.wrong(index, $kind)),
            }
        }
    )*};
}

impl<'a> Args<'a> {
    pub fn get(&self, index: usize) -> &'a Data {
        self.0.get(index).unwrap_or(&Data::Nil)
    }

    fn wrong(&self, index: usize, wanted: &str) -> String {
        let found = self.get(index).kind();
        format!("argument {} should be {wanted}, not {found}", index + 1)
    }

    arguments! {
        number maybe_number f32, "a number", Data::Number(value) => *value as f32;
        flag maybe_flag bool, "true or false", Data::Bool(value) => *value;
        text maybe_text &'a str, "text", Data::Text(value) => value;
        vector maybe_vector Vec3, "a vector", Data::Vector(value) => *value;
        entity maybe_entity Entity, "an object", Data::Entity(value) => *value;
    }

    /// A table of named options. Empty when it was left out.
    pub fn options(&self, index: usize) -> Result<Options<'a>, String> {
        match self.get(index) {
            Data::Nil => Ok(Options(None)),
            Data::Map(map) => Ok(Options(Some(map))),
            // An empty table could be either.
            Data::List(list) if list.is_empty() => Ok(Options(None)),
            _ => Err(self.wrong(index, "a table of options")),
        }
    }
}

pub struct Options<'a>(Option<&'a BTreeMap<String, Data>>);

impl<'a> Options<'a> {
    fn get(&self, name: &str) -> &'a Data {
        self.0.and_then(|map| map.get(name)).unwrap_or(&Data::Nil)
    }

    pub fn number(&self, name: &str, usual: f32) -> Result<f32, String> {
        match self.get(name) {
            Data::Nil => Ok(usual),
            Data::Number(value) => Ok(*value as f32),
            other => Err(format!("`{name}` should be a number, not {}", other.kind())),
        }
    }

    /// The bits of a number, or all of them. A smaller type would round them.
    pub fn mask(&self, name: &str) -> Result<u32, String> {
        match self.get(name) {
            Data::Nil => Ok(u32::MAX),
            Data::Number(value) => Ok(*value as i64 as u32),
            other => Err(format!("`{name}` should be a number, not {}", other.kind())),
        }
    }

    pub fn entity(&self, name: &str) -> Result<Option<Entity>, String> {
        match self.get(name) {
            Data::Nil => Ok(None),
            Data::Entity(value) => Ok(Some(*value)),
            other => Err(format!(
                "`{name}` should be an object, not {}",
                other.kind()
            )),
        }
    }

    pub fn flag(&self, name: &str, usual: bool) -> Result<bool, String> {
        match self.get(name) {
            Data::Nil => Ok(usual),
            Data::Bool(value) => Ok(*value),
            other => Err(format!(
                "`{name}` should be true or false, not {}",
                other.kind()
            )),
        }
    }

    pub fn text(&self, name: &str) -> Result<Option<&'a str>, String> {
        match self.get(name) {
            Data::Nil => Ok(None),
            Data::Text(value) => Ok(Some(value)),
            other => Err(format!("`{name}` should be text, not {}", other.kind())),
        }
    }

    pub fn vector(&self, name: &str) -> Result<Option<Vec3>, String> {
        match self.get(name) {
            Data::Nil => Ok(None),
            Data::Vector(value) => Ok(Some(*value)),
            other => Err(format!("`{name}` should be a vector, not {}", other.kind())),
        }
    }
}
