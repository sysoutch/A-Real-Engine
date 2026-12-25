//! The kinds of values that wires carry, and reading them from the types that
//! the functions of the engine have in TypeScript.

use real_engine::prelude::{QualityPart, SkyPreset};
use serde::{Deserialize, Serialize};

use crate::core;
use crate::data::Data;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, Default, PartialOrd, Ord, Serialize, Deserialize,
)]
pub enum Kind {
    #[default]
    Any,
    Number,
    Text,
    /// Yes or no.
    Flag,
    /// Three numbers: a place, a direction, a size or a speed.
    Place,
    Object,
    List,
    Table,
}

impl Kind {
    pub const ALL: [Self; 8] = [
        Self::Number,
        Self::Text,
        Self::Flag,
        Self::Place,
        Self::Object,
        Self::List,
        Self::Table,
        Self::Any,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Any => "anything",
            Self::Number => "number",
            Self::Text => "text",
            Self::Flag => "yes or no",
            Self::Place => "place",
            Self::Object => "object",
            Self::List => "list",
            Self::Table => "table",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// Whether a wire may go from a value of this kind to a socket for `to`.
    /// Everything can be written as text, and an object stands for its place.
    pub fn fits(self, to: Self) -> bool {
        self == to
            || self == Self::Any
            || matches!(to, Self::Any | Self::Text)
            || (self, to) == (Self::Object, Self::Place)
    }

    pub fn of(data: &Data) -> Self {
        match data {
            Data::Nil => Self::Any,
            Data::Bool(_) => Self::Flag,
            Data::Number(_) => Self::Number,
            Data::Text(_) => Self::Text,
            Data::Vector(_) => Self::Place,
            Data::Entity(_) => Self::Object,
            Data::List(_) => Self::List,
            Data::Map(_) => Self::Table,
        }
    }
}

/// What the text in a socket names, so that the editor can offer it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Names {
    #[default]
    None,
    /// One of these.
    Choices(Vec<String>),
    Sound,
    Prefab,
    Scene,
    Material,
    Component,
    /// An object of the scene.
    Object,
    Animation,
    Effect,
    Icon,
}

/// A type of TypeScript, as far as nodes need to know it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Type {
    pub kind: Kind,
    pub choices: Vec<String>,
    /// Of a table with known names.
    pub fields: Vec<Parameter>,
    pub is_void: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Parameter {
    pub name: String,
    pub kind: Type,
    pub is_optional: bool,
    /// Only the engine's own nodes have one, written as `= 1`.
    pub usual: Option<String>,
}

/// Reads `(name: type, name?: type = 1): type`.
pub fn read_signature(text: &str) -> Option<(Vec<Parameter>, Type)> {
    let mut reader = Reader { rest: text };
    reader.take("(").then_some(())?;
    let parameters = reader.parameters(")")?;
    reader.take(":").then_some(())?;
    let result = reader.whole_type()?;
    Some((parameters, result))
}

pub fn read_type(text: &str) -> Option<Type> {
    Reader { rest: text }.whole_type()
}

struct Reader<'a> {
    rest: &'a str,
}

impl<'a> Reader<'a> {
    fn take(&mut self, wanted: &str) -> bool {
        self.rest = self.rest.trim_start();
        match self.rest.strip_prefix(wanted) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    fn word(&mut self) -> Option<&'a str> {
        self.rest = self.rest.trim_start();
        let is_part = |c: char| c.is_alphanumeric() || c == '_';
        let end = self.rest.find(|c: char| !is_part(c));
        let (word, rest) = self.rest.split_at(end.unwrap_or(self.rest.len()));
        self.rest = rest;
        (!word.is_empty()).then_some(word)
    }

    fn quoted(&mut self) -> Option<&'a str> {
        self.take("\"").then_some(())?;
        let (text, rest) = self.rest.split_once('"')?;
        self.rest = rest;
        Some(text)
    }

    fn parameters(&mut self, end: &str) -> Option<Vec<Parameter>> {
        let mut found = Vec::new();
        while !self.take(end) {
            let name = self.word()?.to_string();
            let is_optional = self.take("?");
            self.take(":").then_some(())?;
            let kind = self.whole_type()?;
            let usual = match self.take("=") {
                true => {
                    let text = self.rest.trim_start();
                    let end = text.find([',', ';', ')', '}']).unwrap_or(text.len());
                    let (value, rest) = text.split_at(end);
                    self.rest = rest;
                    Some(value.trim().trim_matches('"').to_string())
                }
                false => None,
            };
            found.push(Parameter {
                name,
                kind,
                is_optional,
                usual,
            });
            let _ = self.take(",") || self.take(";");
        }
        Some(found)
    }

    /// With all its choices: `"a" | "b" | null`.
    fn whole_type(&mut self) -> Option<Type> {
        self.take("|");
        let mut whole: Option<Type> = None;
        loop {
            let part = self.one_type()?;
            whole = match (whole, part) {
                (before, None) => before,
                (None, part) => part,
                (Some(mut before), Some(part)) => {
                    let texts = before.kind == Kind::Text && part.kind == Kind::Text;
                    if texts {
                        before.choices.extend(part.choices);
                    } else if before.kind == Kind::Text && !part.fields.is_empty() {
                        // A name, or everything written out: the name will do.
                    } else {
                        before = Type::default();
                    }
                    Some(before)
                }
            };
            if !self.take("|") {
                return Some(whole.unwrap_or_default());
            }
        }
    }

    /// `None` inside for `null`.
    fn one_type(&mut self) -> Option<Option<Type>> {
        let mut found = if self.take("(") {
            let inner = self.whole_type()?;
            self.take(")").then_some(())?;
            inner
        } else if self.take("{") {
            Type {
                kind: Kind::Table,
                fields: self.parameters("}")?,
                ..Type::default()
            }
        } else if let Some(choice) = self.quoted() {
            Type {
                kind: Kind::Text,
                choices: vec![choice.into()],
                ..Type::default()
            }
        } else {
            let plain = |kind| Type {
                kind,
                ..Type::default()
            };
            match self.word()? {
                "null" => return Some(None),
                "void" => Type {
                    is_void: true,
                    ..Type::default()
                },
                "number" => plain(Kind::Number),
                "string" => plain(Kind::Text),
                "boolean" => plain(Kind::Flag),
                "Vector" => plain(Kind::Place),
                "Entity" => plain(Kind::Object),
                "Table" => plain(Kind::Table),
                "List" => plain(Kind::List),
                "Record" => {
                    // Its names and values are not told apart.
                    let (_, rest) = self.rest.split_once('>')?;
                    self.rest = rest;
                    plain(Kind::Table)
                }
                name => match choices(name) {
                    Some(choices) => Type {
                        choices,
                        ..plain(Kind::Text)
                    },
                    None => plain(Kind::Any),
                },
            }
        };
        while self.take("[]") {
            found = Type {
                kind: Kind::List,
                ..Type::default()
            };
        }
        if self.take("&") {
            self.one_type()?;
        }
        Some(Some(found))
    }
}

/// The lists of names that types stand for.
fn choices(name: &str) -> Option<Vec<String>> {
    let texts = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
    Some(match name {
        "Key" => texts(core::KEYS),
        "MouseButton" => texts(core::MOUSE_BUTTONS),
        "PadButton" => texts(core::PAD_BUTTONS),
        "PadAxis" => texts(core::PAD_AXES),
        "QualityPart" => texts(&QualityPart::ALL.map(QualityPart::name)),
        "QualityDetail" => texts(&["off", "low", "medium", "high", "ultra"]),
        "Sky" => texts(&SkyPreset::ALL.map(SkyPreset::name)),
        "Ease" => texts(&super::math::EASES),
        _ => return None,
    })
}
