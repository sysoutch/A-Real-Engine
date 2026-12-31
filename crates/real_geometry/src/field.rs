//! Values that differ for every place, face or point.
//!
//! A [`Field`] is a rule, not a list: "the noise at the position, times 2". The
//! node that uses it knows what it is for, and works it out there, on
//! something that is [`On`].

use std::collections::HashMap;
use std::sync::Arc;

use real_engine::prelude::*;

use crate::catalogue::Definition;
use crate::nodes::With;
use crate::points::Points;
use crate::shape::Shape;
use crate::stored::blend;
use crate::value::{Kind, Value};

/// Rules made of more steps than this would fill the stack of a browser.
const MOST_STEPS: usize = 300;

/// What every place knows of itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    Position,
    Normal,
    /// Which one it is, counted from 0.
    Number,
}

impl Source {
    pub const ALL: [Self; 3] = [Self::Position, Self::Normal, Self::Number];

    /// The node that gives it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Position => "position",
            Self::Normal => "normal",
            Self::Number => "place number",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|source| source.name() == name)
    }

    pub fn field(self) -> Field {
        Field {
            kind: match self {
                Self::Position | Self::Normal => Kind::Place,
                Self::Number => Kind::Number,
            },
            rule: Rule::Source(self),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Field {
    pub kind: Kind,
    rule: Rule,
}

#[derive(Debug, Clone)]
enum Rule {
    Source(Source),
    /// What was stored under a name.
    Stored(String),
    /// One of the values that a node calculates.
    Calculated(Arc<Calculation>, usize),
}

/// A node that is worked out for each place.
#[derive(Debug)]
struct Calculation {
    definition: Arc<Definition>,
    inputs: Vec<Option<Value>>,
    steps: usize,
}

/// The same rule, not only one with the same results.
impl PartialEq for Field {
    fn eq(&self, other: &Self) -> bool {
        match (&self.rule, &other.rule) {
            (Rule::Source(a), Rule::Source(b)) => a == b,
            (Rule::Stored(a), Rule::Stored(b)) => (a, self.kind) == (b, other.kind),
            (Rule::Calculated(a, i), Rule::Calculated(b, j)) => Arc::ptr_eq(a, b) && i == j,
            _ => false,
        }
    }
}

impl Field {
    pub fn stored(name: &str, kind: Kind) -> Self {
        Self {
            kind,
            rule: Rule::Stored(name.into()),
        }
    }

    /// What a node gives if at least one of its inputs differs for each place.
    pub fn calculated(
        definition: &Arc<Definition>,
        inputs: Vec<Option<Value>>,
    ) -> Result<Vec<Value>, String> {
        let mut steps = 1;
        for value in inputs.iter().flatten() {
            match value {
                Value::Field(field) => {
                    if let Rule::Calculated(before, _) = &field.rule {
                        steps = steps.max(before.steps + 1);
                    }
                }
                Value::Shape(_) | Value::Curve(_) | Value::Points(_) => {
                    let kind = value.kind().name();
                    return Err(format!(
                        "{kind} cannot be chosen for each place. The condition has to be one yes or no for everything"
                    ));
                }
                _ => {}
            }
        }
        if steps > MOST_STEPS {
            return Err(format!(
                "a value for each place can be calculated in {MOST_STEPS} steps at most. Store it in between"
            ));
        }
        // What `pick` gives is of the kind of what it chooses from.
        let sockets = definition.inputs.iter().zip(&inputs);
        let free = sockets.filter(|(socket, _)| socket.kind == Kind::Any);
        let mut free = free.filter_map(|(_, value)| value.as_ref().map(Value::kind));
        let first = free.next();
        if free.any(|kind| Some(kind) != first) {
            return Err("both values have to be of the same kind".into());
        }
        let calculation = Arc::new(Calculation {
            definition: definition.clone(),
            inputs,
            steps,
        });
        let outputs = definition.outputs.iter().enumerate();
        let fields = outputs.map(|(i, output)| {
            Value::Field(Arc::new(Self {
                kind: match output.kind {
                    Kind::Any => first.unwrap_or(Kind::Any),
                    kind => kind,
                },
                rule: Rule::Calculated(calculation.clone(), i),
            }))
        });
        Ok(fields.collect())
    }
}

/// What rules are worked out on: places, faces, points.
pub trait On {
    /// How it is called in a message.
    fn name(&self) -> &'static str;
    fn count(&self) -> usize;
    fn positions(&self) -> Vec<Vec3>;
    fn normals(&self) -> Vec<Vec3>;
    /// `None` if nothing has this name.
    fn stored(&self, name: &str) -> Option<Vec<Value>>;
}

pub struct OnPlaces<'a>(pub &'a Shape);

impl On for OnPlaces<'_> {
    fn name(&self) -> &'static str {
        "this shape"
    }

    fn count(&self) -> usize {
        self.0.places().len()
    }

    fn positions(&self) -> Vec<Vec3> {
        self.0.places().to_vec()
    }

    fn normals(&self) -> Vec<Vec3> {
        self.0.place_normals()
    }

    fn stored(&self, name: &str) -> Option<Vec<Value>> {
        self.0.stored.get(name).map(<[Value]>::to_vec)
    }
}

pub struct OnFaces<'a>(pub &'a Shape);

impl On for OnFaces<'_> {
    fn name(&self) -> &'static str {
        "this shape"
    }

    fn count(&self) -> usize {
        self.0.faces().len()
    }

    fn positions(&self) -> Vec<Vec3> {
        let faces = self.0.faces();
        faces.map(|(_, corners)| self.0.middle(corners)).collect()
    }

    fn normals(&self) -> Vec<Vec3> {
        let faces = self.0.faces();
        faces.map(|(_, corners)| self.0.normal(corners)).collect()
    }

    fn stored(&self, name: &str) -> Option<Vec<Value>> {
        let values = self.0.stored.get(name)?;
        let faces = self.0.faces().map(|(_, corners)| {
            let part = 1.0 / corners.len() as f32;
            let all = corners.iter();
            let all: Vec<_> = all.map(|one| (&values[one.place as usize], part)).collect();
            blend(&all)
        });
        Some(faces.collect())
    }
}

pub struct OnPoints<'a>(pub &'a Points);

impl On for OnPoints<'_> {
    fn name(&self) -> &'static str {
        "these points"
    }

    fn count(&self) -> usize {
        self.0.len()
    }

    fn positions(&self) -> Vec<Vec3> {
        self.0.iter().map(|point| point.at).collect()
    }

    fn normals(&self) -> Vec<Vec3> {
        self.0.iter().map(|point| point.turn * Vec3::Y).collect()
    }

    fn stored(&self, name: &str) -> Option<Vec<Value>> {
        self.0.stored.get(name).map(<[Value]>::to_vec)
    }
}

/// One value for everything, or one for each.
pub enum Column {
    Same(Value),
    Each(Arc<Vec<Value>>),
}

impl Column {
    pub fn at(&self, i: usize) -> &Value {
        match self {
            Self::Same(value) => value,
            Self::Each(values) => &values[i],
        }
    }

    pub fn number(&self, i: usize) -> f64 {
        match self.at(i) {
            Value::Number(value) => *value,
            other => unreachable!("{} instead of a number", other.kind().name()),
        }
    }

    pub fn size(&self, i: usize) -> f32 {
        self.number(i) as f32
    }

    pub fn flag(&self, i: usize) -> bool {
        match self.at(i) {
            Value::Flag(value) => *value,
            other => unreachable!("{} instead of yes or no", other.kind().name()),
        }
    }

    pub fn place(&self, i: usize) -> Vec3 {
        match self.at(i) {
            Value::Place(value) => *value,
            other => unreachable!("{} instead of a place", other.kind().name()),
        }
    }

    pub fn text(&self, i: usize) -> &str {
        match self.at(i) {
            Value::Text(value) => value,
            other => unreachable!("{} instead of a text", other.kind().name()),
        }
    }
}

/// Works out a value that may differ for each place.
pub fn column(value: &Value, on: &dyn On) -> Result<Column, String> {
    match value {
        Value::Field(field) => {
            let mut worker = Worker {
                on,
                known: HashMap::new(),
            };
            let values = worker.field(field)?;
            match values.iter().all(Value::is_finite) {
                true => Ok(Column::Each(values)),
                false => Err("a value for one of the places is too large, or not a number".into()),
            }
        }
        value => Ok(Column::Same(value.clone())),
    }
}

/// All values of a node, by its outputs.
type Outputs = Arc<Vec<Arc<Vec<Value>>>>;

struct Worker<'a> {
    on: &'a dyn On,
    /// What several steps need is worked out once.
    known: HashMap<*const Calculation, Outputs>,
}

impl Worker<'_> {
    fn field(&mut self, field: &Field) -> Result<Arc<Vec<Value>>, String> {
        let places = |all: Vec<Vec3>| all.into_iter().map(Value::Place).collect();
        Ok(match &field.rule {
            Rule::Source(Source::Position) => Arc::new(places(self.on.positions())),
            Rule::Source(Source::Normal) => Arc::new(places(self.on.normals())),
            Rule::Source(Source::Number) => {
                let numbers = 0..self.on.count();
                Arc::new(numbers.map(|i| Value::Number(i as f64)).collect())
            }
            Rule::Stored(name) => {
                let on = self.on.name();
                let values = self.on.stored(name);
                let values =
                    values.ok_or_else(|| format!("nothing named `{name}` is stored in {on}"))?;
                if let Some(other) = values.first().filter(|one| one.kind() != field.kind) {
                    let (have, want) = (other.kind().name(), field.kind.name());
                    return Err(format!("`{name}` was stored as {have}, not as {want}"));
                }
                Arc::new(values)
            }
            Rule::Calculated(calculation, output) => self.calculate(calculation)?[*output].clone(),
        })
    }

    fn calculate(&mut self, calculation: &Arc<Calculation>) -> Result<Outputs, String> {
        if let Some(known) = self.known.get(&Arc::as_ptr(calculation)) {
            return Ok(known.clone());
        }
        let definition = &calculation.definition;
        let mut each: Vec<(usize, Arc<Vec<Value>>)> = Vec::new();
        for (i, input) in calculation.inputs.iter().enumerate() {
            if let Some(Value::Field(field)) = input {
                each.push((i, self.field(field)?));
            }
        }
        let count = self.on.count();
        let mut outputs = vec![Vec::with_capacity(count); definition.outputs.len()];
        let mut with = With::new(definition, calculation.inputs.clone());
        for place in 0..count {
            for (i, values) in &each {
                with.set(*i, values[place].clone());
            }
            let values = (definition.op)(&with).map_err(|text| {
                format!("\"{}\", for one of the places: {text}", definition.title)
            })?;
            for (output, value) in outputs.iter_mut().zip(values) {
                output.push(value);
            }
        }
        let outputs: Outputs = Arc::new(outputs.into_iter().map(Arc::new).collect());
        self.known.insert(Arc::as_ptr(calculation), outputs.clone());
        Ok(outputs)
    }
}
