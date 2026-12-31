//! The values that wires carry.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use real_engine::prelude::Vec3;
use serde::{Deserialize, Serialize};

use crate::curve::Curve;
use crate::field::Field;
use crate::points::Points;
use crate::shape::Shape;

/// The simple ones are called as in scripts made of nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kind {
    Any,
    Number,
    Text,
    /// Yes or no.
    Flag,
    /// Three numbers: a place, a direction or a size.
    Place,
    /// A surface made of faces.
    Shape,
    /// A line through places.
    Curve,
    /// Places where copies can stand.
    Points,
}

impl Kind {
    pub const ALL: [Self; 8] = [
        Self::Number,
        Self::Text,
        Self::Flag,
        Self::Place,
        Self::Shape,
        Self::Curve,
        Self::Points,
        Self::Any,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Any => "anything",
            Self::Number => "number",
            Self::Text => "text",
            Self::Flag => "yes or no",
            Self::Place => "place",
            Self::Shape => "shape",
            Self::Curve => "curve",
            Self::Points => "points",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// Whether a wire may go from a value of this kind to a socket for `to`.
    pub fn fits(self, to: Self) -> bool {
        self == to || self == Self::Any || to == Self::Any
    }
}

/// A value that can be written into a file: what a variable has at first, or
/// what an object of a scene sets it to. The simple ones look as in scripts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Property {
    Bool(bool),
    Number(f64),
    Text(String),
    Vector(Vec3),
    Curve(Curve),
}

impl Property {
    /// What a new variable of a kind holds. Shapes and points only come from
    /// nodes.
    pub fn usual_of(kind: Kind) -> Option<Self> {
        Some(match kind {
            Kind::Number => Self::Number(0.0),
            Kind::Text => Self::Text(String::new()),
            Kind::Flag => Self::Bool(false),
            Kind::Place => Self::Vector(Vec3::ZERO),
            Kind::Curve => Self::Curve(Curve::default()),
            Kind::Shape | Kind::Points | Kind::Any => return None,
        })
    }

    pub fn kind(&self) -> Kind {
        match self {
            Self::Bool(_) => Kind::Flag,
            Self::Number(_) => Kind::Number,
            Self::Text(_) => Kind::Text,
            Self::Vector(_) => Kind::Place,
            Self::Curve(_) => Kind::Curve,
        }
    }

    pub fn value(&self) -> Value {
        match self {
            Self::Bool(value) => Value::Flag(*value),
            Self::Number(value) => Value::Number(*value),
            Self::Text(value) => Value::Text(value.clone()),
            Self::Vector(value) => Value::Place(*value),
            Self::Curve(value) => Value::Curve(Arc::new(value.clone())),
        }
    }
}

/// Large ones are shared, so handing them on costs nothing.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Number(f64),
    Text(String),
    Flag(bool),
    Place(Vec3),
    Shape(Arc<Shape>),
    Curve(Arc<Curve>),
    Points(Arc<Points>),
    /// A simple value that differs for each place.
    Field(Arc<Field>),
}

impl From<f64> for Value {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Self::Flag(value)
    }
}

impl From<Vec3> for Value {
    fn from(value: Vec3) -> Self {
        Self::Place(value)
    }
}

impl From<Shape> for Value {
    fn from(value: Shape) -> Self {
        Self::Shape(Arc::new(value))
    }
}

impl From<Curve> for Value {
    fn from(value: Curve) -> Self {
        Self::Curve(Arc::new(value))
    }
}

impl From<Points> for Value {
    fn from(value: Points) -> Self {
        Self::Points(Arc::new(value))
    }
}

impl From<Field> for Value {
    fn from(value: Field) -> Self {
        Self::Field(Arc::new(value))
    }
}

impl Value {
    pub fn kind(&self) -> Kind {
        match self {
            Self::Number(_) => Kind::Number,
            Self::Text(_) => Kind::Text,
            Self::Flag(_) => Kind::Flag,
            Self::Place(_) => Kind::Place,
            Self::Shape(_) => Kind::Shape,
            Self::Curve(_) => Kind::Curve,
            Self::Points(_) => Kind::Points,
            Self::Field(field) => field.kind,
        }
    }

    /// Whether all its numbers can be drawn.
    pub(crate) fn is_finite(&self) -> bool {
        match self {
            Self::Number(value) => value.is_finite(),
            Self::Place(value) => value.is_finite(),
            // Rules are looked at where they are worked out.
            Self::Text(_) | Self::Flag(_) | Self::Field(_) => true,
            Self::Shape(shape) => shape.places().iter().all(|place| place.is_finite()),
            Self::Curve(curve) => curve.points.iter().all(|place| place.is_finite()),
            Self::Points(points) => points.iter().all(|point| point.is_finite()),
        }
    }

    /// Roughly how much memory it takes.
    pub(crate) fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + match self {
                Self::Number(_) | Self::Flag(_) | Self::Place(_) => 0,
                Self::Field(field) => std::mem::size_of_val(&**field),
                Self::Text(text) => text.len(),
                Self::Shape(shape) => shape.bytes(),
                Self::Curve(curve) => std::mem::size_of_val(curve.points.as_slice()),
                Self::Points(points) => std::mem::size_of_val(&***points) + points.stored.bytes(),
            }
    }

    /// Hashes what it is. `false` for large values and rules, which are told apart by the
    /// node that made them instead.
    pub(crate) fn hash_small(&self, state: &mut impl Hasher) -> bool {
        // One value and a rule of the same kind are not the same.
        matches!(self, Self::Field(_)).hash(state);
        self.kind().hash(state);
        // Zero has two ways to be written, which are the same number.
        let whole = |place: Vec3| (place + Vec3::ZERO).to_array().map(f32::to_bits);
        match self {
            Self::Number(value) => (value + 0.0).to_bits().hash(state),
            Self::Text(text) => text.hash(state),
            Self::Flag(value) => value.hash(state),
            Self::Place(place) => whole(*place).hash(state),
            // Drawn by hand, so it is short.
            Self::Curve(curve) => {
                curve.closed.hash(state);
                curve.points.len().hash(state);
                for point in &curve.points {
                    whole(*point).hash(state);
                }
            }
            Self::Shape(_) | Self::Points(_) | Self::Field(_) => return false,
        }
        true
    }
}
