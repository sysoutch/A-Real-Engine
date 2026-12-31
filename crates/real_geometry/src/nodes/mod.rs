//! What each node does. A node is a line in one of the lists: how it is
//! called, its sockets as text, and a function that does the work.

mod change;
mod curves;
mod each;
mod look;
mod math;
mod points;
mod shapes;

use std::sync::Arc;

use real_engine::prelude::*;

use crate::catalogue::Definition;
use crate::curve::Curve;
use crate::field::{column, Column, On};
use crate::points::Points;
use crate::shape::Shape;
use crate::value::Value;

pub type Op = fn(&With) -> Result<Vec<Value>, String>;

pub struct Builtin {
    pub kind: &'static str,
    pub title: &'static str,
    pub group: &'static str,
    /// The sockets as `(name: kind = usual value): kind`. A name that ends with
    /// `_n` stands for any number of them.
    pub signature: &'static str,
    pub help: &'static str,
    pub op: Op,
    pub works: Works,
}

/// How a node treats values that differ for each place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Works {
    /// It runs once, and works them out itself where a socket takes them.
    Once,
    /// It runs for each place if one of its inputs differs.
    Each,
    /// The same, but if its condition is one for everything, it chooses once.
    Choice,
    /// They begin here.
    Source,
}

const fn node(
    (kind, title, group): (&'static str, &'static str, &'static str),
    signature: &'static str,
    help: &'static str,
    op: Op,
) -> Builtin {
    Builtin {
        kind,
        title,
        group,
        signature,
        help,
        op,
        works: Works::Once,
    }
}

/// A node that only calculates.
const fn sum(
    names: (&'static str, &'static str, &'static str),
    signature: &'static str,
    help: &'static str,
    op: Op,
) -> Builtin {
    Builtin {
        works: Works::Each,
        ..node(names, signature, help, op)
    }
}

const fn source(
    names: (&'static str, &'static str, &'static str),
    signature: &'static str,
    help: &'static str,
    op: Op,
) -> Builtin {
    Builtin {
        works: Works::Source,
        ..node(names, signature, help, op)
    }
}

const SHAPES: &str = "Shapes";
const CHANGE: &str = "Change a shape";
const CURVES: &str = "Curves";
const POINTS: &str = "Points and copies";
const EACH: &str = "For each place";
const LOOK: &str = "Look";
const VALUES: &str = "Values";
const LOGIC: &str = "Logic";
const MATHS: &str = "Maths";
const PLACES: &str = "Places";

pub fn all() -> impl Iterator<Item = &'static Builtin> {
    [
        shapes::ALL,
        change::ALL,
        curves::ALL,
        points::ALL,
        each::ALL,
        look::ALL,
        math::ALL,
    ]
    .into_iter()
    .flatten()
}

/// More corners than this no game can draw. It is a typing mistake, and would
/// fill the memory.
pub const MOST_CORNERS: usize = 4_000_000;
/// The same for points, and for the places of a curve.
pub const MOST_POINTS: usize = 100_000;

/// Asked before something large is made.
fn room_for(count: usize, most: usize, what: &str) -> Result<(), String> {
    match count > most {
        true => Err(format!(
            "this would make {count} {what}, and {most} are the most"
        )),
        false => Ok(()),
    }
}

fn one(value: impl Into<Value>) -> Result<Vec<Value>, String> {
    Ok(vec![value.into()])
}

/// A rotation in degrees around X, Y and Z, as everywhere in the editor.
fn turned(degrees: Vec3) -> Quat {
    let [x, y, z] = degrees.to_array().map(f32::to_radians);
    Quat::from_euler(EulerRot::YXZ, y, x, z)
}

/// What goes into a node, by the names of its sockets. The kinds are right:
/// that was checked before.
pub struct With<'a> {
    definition: &'a Definition,
    values: Vec<Option<Value>>,
}

impl<'a> With<'a> {
    pub fn new(definition: &'a Definition, values: Vec<Option<Value>>) -> Self {
        Self { definition, values }
    }

    pub(crate) fn set(&mut self, socket: usize, value: Value) {
        self.values[socket] = Some(value);
    }

    /// A value that may differ for each place, worked out on something.
    pub fn each(&self, name: &str, on: &dyn On) -> Result<Column, String> {
        column(self.get(name), on)
    }

    fn get(&self, name: &str) -> &Value {
        let mut inputs = self.definition.inputs.iter();
        let number = inputs.position(|socket| socket.name == name);
        let value = number.and_then(|number| self.values[number].as_ref());
        value.unwrap_or_else(|| panic!("`{}` has no `{name}`", self.definition.kind))
    }

    pub fn number(&self, name: &str) -> f64 {
        match self.get(name) {
            Value::Number(value) => *value,
            other => self.wrong(name, other),
        }
    }

    pub fn size(&self, name: &str) -> f32 {
        self.number(name) as f32
    }

    /// Rounded, and not below or above these two.
    pub fn whole(&self, name: &str, low: usize, high: usize) -> usize {
        self.number(name).round().clamp(low as f64, high as f64) as usize
    }

    /// The seed for everything that looks random. Negative ones are others.
    pub fn seed(&self) -> u32 {
        self.number("seed").round() as i64 as u32
    }

    pub fn flag(&self, name: &str) -> bool {
        match self.get(name) {
            Value::Flag(value) => *value,
            other => self.wrong(name, other),
        }
    }

    pub fn text(&self, name: &str) -> &str {
        match self.get(name) {
            Value::Text(value) => value,
            other => self.wrong(name, other),
        }
    }

    pub fn place(&self, name: &str) -> Vec3 {
        match self.get(name) {
            Value::Place(value) => *value,
            other => self.wrong(name, other),
        }
    }

    pub fn shape(&self, name: &str) -> &Shape {
        match self.get(name) {
            Value::Shape(value) => value,
            other => self.wrong(name, other),
        }
    }

    pub fn curve(&self, name: &str) -> &Curve {
        match self.get(name) {
            Value::Curve(value) => value,
            other => self.wrong(name, other),
        }
    }

    pub fn points(&self, name: &str) -> &Points {
        match self.get(name) {
            Value::Points(value) => value,
            other => self.wrong(name, other),
        }
    }

    /// As it came, for nodes that only pass something on.
    pub fn any(&self, name: &str) -> Value {
        self.get(name).clone()
    }

    /// Everything that is connected to numbered sockets.
    pub fn many(&self) -> impl Iterator<Item = &Value> {
        let start = self.definition.many.as_ref();
        let start = start.map_or("", |many| many.name.trim_end_matches('n'));
        let sockets = self.definition.inputs.iter().zip(&self.values);
        sockets
            .filter(move |(socket, _)| {
                let number = socket.name.strip_prefix(start);
                number.is_some_and(|number| number.parse::<usize>().is_ok())
            })
            .filter_map(|(_, value)| value.as_ref())
    }

    pub fn many_shapes(&self) -> Vec<Arc<Shape>> {
        let shapes = self.many().filter_map(|value| match value {
            Value::Shape(shape) => Some(shape.clone()),
            _ => None,
        });
        shapes.collect()
    }

    fn wrong(&self, name: &str, found: &Value) -> ! {
        let (kind, found) = (&self.definition.kind, found.kind().name());
        panic!("`{name}` of `{kind}` is not {found}")
    }
}
