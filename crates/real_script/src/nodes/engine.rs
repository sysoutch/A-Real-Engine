//! What the engine's own nodes do with the world.

use real_engine::prelude::*;

use super::math::{step_towards, write_number};
use crate::component;
use crate::core::world_matrix;
use crate::data::{Args, Data};
use crate::speaks;

type Answer = Result<Vec<Data>, String>;

/// A value as text, for texts of the interface and the console.
pub fn write(world: &World, data: &Data) -> String {
    let all = |items: &[Data]| -> String {
        let items: Vec<String> = items.iter().map(|item| write(world, item)).collect();
        items.join(", ")
    };
    match data {
        Data::Nil => "nothing".into(),
        Data::Bool(true) => "yes".into(),
        Data::Bool(false) => "no".into(),
        Data::Number(value) => write_number(*value),
        Data::Text(text) => text.clone(),
        Data::Vector(place) => {
            let parts = place.to_array().map(|part| write_number(part.into()));
            format!("({})", parts.join(", "))
        }
        Data::Entity(entity) => match world.get_entity(*entity) {
            Ok(object) => object.get::<Name>().map_or("", |name| name.as_str()).into(),
            Err(_) => "(removed object)".into(),
        },
        Data::List(items) => format!("[{}]", all(items)),
        Data::Map(fields) => {
            let fields = fields.iter();
            let fields: Vec<String> = fields
                .map(|(name, value)| format!("{name}: {}", write(world, value)))
                .collect();
            format!("{{{}}}", fields.join(", "))
        }
    }
}

pub fn place_of(world: &World, entity: Entity) -> Vec3 {
    world_matrix(world, entity).w_axis.truncate()
}

fn object(world: &World, args: &[Data]) -> Result<Entity, String> {
    let entity = Args(args).entity(0)?;
    match world.get_entity(entity) {
        Ok(_) => Ok(entity),
        Err(_) => Err("this object no longer exists".into()),
    }
}

pub fn exists(world: &mut World, _: Entity, args: &[Data]) -> Answer {
    Ok(vec![Data::Bool(match args.first() {
        None | Some(Data::Nil) => false,
        Some(Data::Entity(entity)) => world.get_entity(*entity).is_ok(),
        Some(_) => true,
    })])
}

pub fn move_by(world: &mut World, _: Entity, args: &[Data]) -> Answer {
    let entity = object(world, args)?;
    let by = Args(args).vector(1)?;
    let mut place = world
        .get_mut::<Transform>(entity)
        .ok_or("this object has no place in the world")?;
    place.translation += by;
    Ok(vec![])
}

pub fn move_towards(world: &mut World, _: Entity, args: &[Data]) -> Answer {
    let entity = object(world, args)?;
    let args = Args(args);
    let now = place_of(world, entity);
    let next = step_towards(now, args.vector(1)?, args.number(2)?);
    let parent = world.get::<ChildOf>(entity).map(ChildOf::parent);
    let parent = parent.map_or(Mat4::IDENTITY, |parent| world_matrix(world, parent));
    let next = parent.inverse().transform_point3(next);
    if next.is_finite() {
        if let Some(mut place) = world.get_mut::<Transform>(entity) {
            place.translation = next;
        }
    }
    Ok(vec![])
}

pub fn print(world: &mut World, entity: Entity, args: &[Data]) -> Answer {
    let text = write(world, args.first().unwrap_or(&Data::Nil));
    speaks(Some(&Data::Entity(entity)), || log::info!("{text}"));
    Ok(vec![])
}

pub fn component_value(world: &mut World, _: Entity, args: &[Data]) -> Answer {
    let entity = object(world, args)?;
    let args = Args(args);
    let name = args.text(1)?;
    let mut value = component::get(world, entity, name)?
        .ok_or_else(|| format!("the object has no component `{name}`"))?;
    for part in args.text(2)?.split('.').filter(|part| !part.is_empty()) {
        value = match value {
            Data::Map(mut fields) => match fields.remove(part) {
                Some(value) => value,
                None => {
                    let known: Vec<&str> = fields.keys().map(String::as_str).collect();
                    let known = known.join(", ");
                    return Err(format!("`{name}` has no setting `{part}`, only {known}"));
                }
            },
            _ => return Err(format!("`{part}` has nothing inside")),
        };
    }
    Ok(vec![value])
}

pub fn set_component_value(world: &mut World, _: Entity, args: &[Data]) -> Answer {
    let entity = object(world, args)?;
    let args = Args(args);
    let mut value = args.get(3).clone();
    for part in args.text(2)?.rsplit('.').filter(|part| !part.is_empty()) {
        value = Data::Map([(part.to_string(), value)].into());
    }
    component::set(world, entity, args.text(1)?, &value)?;
    Ok(vec![])
}
