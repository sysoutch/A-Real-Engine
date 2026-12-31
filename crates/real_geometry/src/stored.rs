//! Values with a name that a shape carries along for each of its places, or
//! points for each of them.

use std::collections::{BTreeMap, BTreeSet};

use real_engine::prelude::Vec3;

use crate::color;
use crate::value::{Kind, Value};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Stored(BTreeMap<String, Vec<Value>>);

/// What stands where nothing was stored.
fn usual(kind: Kind) -> Value {
    match kind {
        Kind::Flag => Value::Flag(false),
        Kind::Place => Value::Place(Vec3::ZERO),
        Kind::Text => Value::Text(color::WHITE.into()),
        _ => Value::Number(0.0),
    }
}

/// What lies between values of the same kind, each with its share.
pub fn blend(values: &[(&Value, f32)]) -> Value {
    let Some((first, _)) = values.first() else {
        return usual(Kind::Number);
    };
    if values.iter().all(|(value, _)| value == first) {
        return (*first).clone();
    }
    let sum = |part: &dyn Fn(&Value) -> f64| -> f64 {
        let all = values.iter();
        all.map(|(value, share)| part(value) * *share as f64).sum()
    };
    let places = |part: &dyn Fn(&Value) -> Vec3| -> Vec3 {
        let all = values.iter();
        all.map(|(value, share)| part(value) * *share).sum()
    };
    match first {
        Value::Flag(_) => {
            Value::Flag(sum(&|one| matches!(one, Value::Flag(true)) as u8 as f64) >= 0.5)
        }
        Value::Place(_) => Value::Place(places(&|one| match one {
            Value::Place(place) => *place,
            _ => Vec3::ZERO,
        })),
        Value::Text(_) => Value::Text(color::written(places(&|one| match one {
            Value::Text(text) => color::light(text).unwrap_or(Vec3::ONE),
            _ => Vec3::ONE,
        }))),
        _ => Value::Number(sum(&|one| match one {
            Value::Number(value) => *value,
            _ => 0.0,
        })),
    }
}

impl Stored {
    pub fn get(&self, name: &str) -> Option<&[Value]> {
        self.0.get(name).map(Vec::as_slice)
    }

    /// `values` has one for each place.
    pub fn set(&mut self, name: &str, values: Vec<Value>) {
        self.0.insert(name.into(), values);
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// For other places, each of which takes the value of one that was there.
    pub fn picked(&self, from: &[u32]) -> Self {
        self.each(|values| from.iter().map(|i| values[*i as usize].clone()).collect())
    }

    /// The same names with other values.
    pub fn each(&self, change: impl Fn(&[Value]) -> Vec<Value>) -> Self {
        let all = self.0.iter();
        Self(
            all.map(|(name, values)| (name.clone(), change(values)))
                .collect(),
        )
    }

    /// One place for each `(which, count)`: a value that a point has, for all
    /// places of its copy.
    pub fn repeated(&self, i: usize, count: usize) -> Self {
        self.each(|values| vec![values[i].clone(); count])
    }

    /// Takes over names that are not there yet.
    pub fn or(mut self, other: Self) -> Self {
        for (name, values) in other.0 {
            self.0.entry(name).or_insert(values);
        }
        self
    }

    /// Adds the values of `more` further places. Where one of both does not
    /// have a name, or has another kind under it, the usual value stands.
    pub fn append(&mut self, count: usize, other: &Self, more: usize) {
        if self.is_empty() && other.is_empty() {
            return;
        }
        let names: BTreeSet<&String> = self.0.keys().chain(other.0.keys()).collect();
        let names: Vec<String> = names.into_iter().cloned().collect();
        for name in names {
            let theirs = other.0.get(&name);
            let own = self.0.entry(name).or_default();
            let kind = own.first().or(theirs.and_then(|values| values.first()));
            let kind = kind.map_or(Kind::Number, Value::kind);
            own.resize(count, usual(kind));
            match theirs {
                Some(values) if values.first().is_none_or(|one| one.kind() == kind) => {
                    own.extend_from_slice(values);
                }
                _ => own.resize(count + more, usual(kind)),
            }
        }
    }

    pub fn bytes(&self) -> usize {
        self.0.values().flatten().map(Value::bytes).sum()
    }
}
