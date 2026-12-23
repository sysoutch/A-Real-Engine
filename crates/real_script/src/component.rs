//! Lets scripts read and change any component that scenes can save.

use std::collections::BTreeMap;

use real_engine::prelude::*;
use real_scene::{Choices, RawValue, Registry, Value};

use crate::data::Data;

/// `None` if the object does not have the component.
pub fn get(world: &World, entity: Entity, name: &str) -> Result<Option<Data>, String> {
    let registry = world.resource::<Registry>();
    let Some(text) = registry.read(world, entity, name)? else {
        return Ok(None);
    };
    Ok(Some(to_data(&registry.open(name, &text)?.0)))
}

/// Changes the given fields. Adds the component if it is missing.
pub fn set(world: &mut World, entity: Entity, name: &str, changes: &Data) -> Result<(), String> {
    let registry = world.resource::<Registry>().clone();
    let text = match registry.read(world, entity, name)? {
        Some(text) => text,
        None => registry.close(name, &Value::Default)?,
    };
    let text = merge(&registry, name, text, changes)?;
    registry.insert(world, entity, name, &text)
}

/// A component as in a scene file, with the given fields changed.
pub fn merge(
    registry: &Registry,
    name: &str,
    mut text: Box<RawValue>,
    changes: &Data,
) -> Result<Box<RawValue>, String> {
    // A new list item or enum choice has to be filled in with its usual values
    // before its own fields can be changed, so it takes one more round.
    for _ in 0..8 {
        let (mut value, choices) = registry.open(name, &text)?;
        let again =
            change(&mut value, changes, &choices).map_err(|error| format!("`{name}`: {error}"))?;
        text = registry.close(name, &value)?;
        if !again {
            break;
        }
    }
    Ok(text)
}

fn numbers(values: &[Value]) -> Option<Vec<f32>> {
    let number = |value: &Value| match value {
        Value::Number(number) => Some(*number as f32),
        Value::Integer(number) => Some(*number as f32),
        _ => None,
    };
    values.iter().map(number).collect()
}

fn to_data(value: &Value) -> Data {
    match value {
        Value::Default | Value::Unit | Value::None => Data::Nil,
        Value::Bool(value) => Data::Bool(*value),
        Value::Integer(value) => Data::Number(*value as f64),
        Value::Number(value) => Data::Number(*value),
        Value::Text(value) => Data::Text(value.clone()),
        Value::Some(value) => to_data(value),
        Value::Tuple(_, values) => match numbers(values).as_deref() {
            Some([x, y]) => Data::Vector(Vec3::new(*x, *y, 0.0)),
            Some([x, y, z]) => Data::Vector(Vec3::new(*x, *y, *z)),
            _ => Data::List(values.iter().map(to_data).collect()),
        },
        Value::List(values) => Data::List(values.iter().map(to_data).collect()),
        Value::Struct(_, fields) => {
            let fields = fields.iter();
            Data::Map(fields.map(|(k, v)| (k.to_string(), to_data(v))).collect())
        }
        Value::Map(pairs) => {
            let pairs = pairs.iter().filter_map(|(key, value)| match key {
                Value::Text(key) => Some((key.clone(), to_data(value))),
                _ => None,
            });
            Data::Map(pairs.collect())
        }
        Value::Enum { choice, data, .. } => match to_data(data) {
            Data::Nil => Data::Text(choice.to_string()),
            Data::Map(mut fields) => {
                fields.insert("type".into(), (*choice).into());
                Data::Map(fields)
            }
            other => Data::Map(BTreeMap::from([
                ("type".into(), (*choice).into()),
                ("value".into(), other),
            ])),
        },
    }
}

/// Returns whether to do it again, once new parts have their usual values.
fn change(value: &mut Value, data: &Data, choices: &Choices) -> Result<bool, String> {
    let wrong = |wanted: &str| Err(format!("expected {wanted}, not {}", data.kind()));
    match value {
        Value::Bool(value) => match data {
            Data::Bool(new) => *value = *new,
            _ => return wrong("true or false"),
        },
        Value::Integer(value) => match data {
            Data::Number(new) => *value = *new as i128,
            _ => return wrong("a number"),
        },
        Value::Number(value) => match data {
            Data::Number(new) => *value = *new,
            _ => return wrong("a number"),
        },
        Value::Text(value) => match data {
            Data::Text(new) => value.clone_from(new),
            _ => return wrong("text"),
        },
        Value::None | Value::Some(_) if *data == Data::Nil => *value = Value::None,
        Value::Some(value) => return change(value, data, choices),
        Value::None => {
            *value = Value::Some(Box::new(Value::Default));
            return Ok(true);
        }
        Value::Tuple(_, values) => match data {
            Data::Vector(new) => {
                for (value, new) in values.iter_mut().zip(new.to_array()) {
                    change(value, &new.into(), choices)?;
                }
            }
            Data::List(new) if new.len() <= values.len() => {
                return change_all(values, new, choices)
            }
            _ => return wrong("a vector or a list of numbers"),
        },
        Value::List(values) => match data {
            Data::List(new) => {
                let same = values.len() == new.len();
                values.resize(new.len(), Value::Default);
                return Ok(!same || change_all(values, new, choices)?);
            }
            Data::Map(new) if new.is_empty() => values.clear(),
            _ => return wrong("a list"),
        },
        Value::Struct(_, fields) => {
            let new = match data {
                Data::Map(new) => new,
                Data::List(new) if new.is_empty() => return Ok(false),
                _ => return wrong("a table with fields"),
            };
            let mut again = false;
            for (name, data) in new {
                let Some((_, value)) = fields.iter_mut().find(|(known, _)| known == name) else {
                    let known: Vec<&str> = fields.iter().map(|(name, _)| *name).collect();
                    return Err(format!(
                        "there is no field `{name}`, only {}",
                        known.join(", ")
                    ));
                };
                again |=
                    change(value, data, choices).map_err(|error| format!("`{name}`: {error}"))?;
            }
            return Ok(again);
        }
        Value::Map(_) => return Err("this kind of field cannot be changed by scripts".into()),
        Value::Enum {
            name,
            choice,
            data: inner,
        } => {
            let (wanted, fields) = match data {
                Data::Text(wanted) => (Some(wanted), None),
                Data::Map(fields) => match fields.get("type") {
                    Some(Data::Text(wanted)) => (Some(wanted), Some(fields)),
                    _ => (None, Some(fields)),
                },
                _ => return wrong("the name of a choice"),
            };
            if let Some(wanted) = wanted {
                let known = choices.get(name).copied().unwrap_or_default();
                let found = known
                    .iter()
                    .find(|known| known.eq_ignore_ascii_case(wanted));
                let Some(found) = found else {
                    let known = known.join(", ");
                    return Err(format!("`{wanted}` is not one of {known}"));
                };
                if found != choice {
                    *choice = found;
                    **inner = Value::Default;
                    return Ok(true);
                }
            }
            if let Some(fields) = fields {
                let mut fields = fields.clone();
                fields.remove("type");
                return match (&**inner, fields.remove("value")) {
                    (Value::Struct(..), None) => change(inner, &Data::Map(fields), choices),
                    (Value::Unit, None) if fields.is_empty() => Ok(false),
                    (_, Some(data)) => change(inner, &data, choices),
                    _ => Err(format!("`{choice}` has no such fields")),
                };
            }
        }
        Value::Default | Value::Unit => return Err("this field cannot be changed".into()),
    }
    Ok(false)
}

fn change_all(values: &mut [Value], new: &[Data], choices: &Choices) -> Result<bool, String> {
    let mut again = false;
    for (value, new) in values.iter_mut().zip(new) {
        again |= change(value, new, choices)?;
    }
    Ok(again)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::map;

    #[test]
    fn components_can_be_read_and_changed() {
        let mut app = App::new();
        app.add_plugin(real_scene::plugin);
        let world = &mut app.world;
        let entity = world.spawn(Transform::default()).id();
        assert_eq!(get(world, entity, "Camera"), Ok(None));

        let flat = map([("type", "orthographic".into()), ("height", 7.0.into())]);
        let color = Data::List(vec![1.0.into(), 0.5.into(), 0.0.into(), 1.0.into()]);
        let changes = map([("projection", flat), ("clear", color)]);
        set(world, entity, "Camera", &changes).unwrap();
        let camera = world.get::<Camera>(entity).unwrap();
        assert_eq!(camera.clear, Some(Vec4::new(1.0, 0.5, 0.0, 1.0)));
        assert!(
            matches!(camera.projection, Projection::Orthographic { height, .. } if height == 7.0)
        );

        let error = set(world, entity, "Camera", &map([("zoom", 2.0.into())])).unwrap_err();
        assert!(error.contains("there is no field `zoom`"), "{error}");
    }
}
