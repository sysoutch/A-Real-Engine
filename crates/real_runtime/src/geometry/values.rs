//! What scripts read and change of geometry nodes.

use real_geometry::{Curve, Kind, Property, Variable};
use real_script::{Data, ScriptApi};

use super::*;

pub(super) fn register(api: &mut ScriptApi) {
    api.method(
        "set_geometry",
        "name, [value]",
        "Changes a variable of the object's geometry nodes, only for this object: `object:set_geometry(\"height\", 2)`. Takes a number, text, true or false, a vector, or for a curve a list of vectors. Without a value it is as in the file again. The model is built in the background and shows a moment later",
        |world, entity, args| {
            let name = args.text(0)?;
            let (variable, now) = look_up(world, entity, name)?;
            let value = match args.get(1) {
                Data::Nil => None,
                data => Some(
                    to_property(&variable, &now, data).map_err(|error| format!("`{name}`: {error}"))?,
                ),
            };
            let mut nodes = world
                .get_mut::<GeometryNodes>(entity)
                .expect("it was just found");
            if nodes.settings.get(name) != value.as_ref() {
                match value {
                    Some(value) => nodes.settings.insert(name.into(), value),
                    None => nodes.settings.remove(name),
                };
            }
            Ok(())
        },
    )
    .method(
        "get_geometry",
        "name",
        "A variable of the object's geometry nodes: its own value, or else that of the file. A curve is a list of vectors",
        |world, entity, args| {
            let (_, now) = look_up(world, entity, args.text(0)?)?;
            Ok(to_data(now))
        },
    );
}

/// A variable of the graph that an object shows, and what it is now.
fn look_up(world: &World, entity: Entity, name: &str) -> Result<(Variable, Property), String> {
    let nodes = world
        .get::<GeometryNodes>(entity)
        .ok_or("this object has no Geometry nodes")?;
    let graphs = world.resource::<Assets<Graph>>();
    let graph = graphs
        .find(&nodes.file)
        .and_then(|graph| graphs.get(graph))
        .ok_or_else(|| format!("there is no file `{}` with geometry nodes", nodes.file))?;
    let Some(variable) = graph.variable(name) else {
        let names = graph.variables.iter().map(|one| format!("`{}`", one.name));
        let names = names.collect::<Vec<_>>().join(", ");
        return Err(match names.is_empty() {
            true => format!("`{}` has no variables", nodes.file),
            false => format!("there is no variable `{name}`, only {names}"),
        });
    };
    let own = nodes.settings.get(name);
    let now = own
        .filter(|own| own.kind() == variable.kind)
        .or(variable.usual.as_ref())
        .cloned()
        .or_else(|| Property::usual_of(variable.kind))
        .ok_or_else(|| format!("the variable `{name}` has no value"))?;
    Ok((variable.clone(), now))
}

fn to_property(variable: &Variable, now: &Property, data: &Data) -> Result<Property, String> {
    let property = match (variable.kind, data) {
        (Kind::Number, Data::Number(value)) if value.is_finite() => Some(Property::Number(*value)),
        (Kind::Text, Data::Text(text)) => Some(Property::Text(text.clone())),
        (Kind::Flag, Data::Bool(value)) => Some(Property::Bool(*value)),
        (Kind::Place, Data::Vector(place)) if place.is_finite() => Some(Property::Vector(*place)),
        (Kind::Curve, Data::List(list)) => {
            let points = list.iter().map(|one| match one {
                Data::Vector(place) if place.is_finite() => Some(*place),
                _ => None,
            });
            // Whether it is closed is drawn in the file, a list cannot say it.
            let closed = matches!(now, Property::Curve(curve) if curve.closed);
            let points: Option<Vec<_>> = points.collect();
            points.map(|points| Property::Curve(Curve::new(points, closed)))
        }
        _ => None,
    };
    let wanted = match variable.kind {
        Kind::Number => "a number",
        Kind::Text => "text",
        Kind::Flag => "true or false",
        Kind::Place => "a vector",
        Kind::Curve => "a list of vectors",
        Kind::Shape | Kind::Points | Kind::Any => "left alone, because only nodes make it",
    };
    property.ok_or_else(|| format!("this value has to be {wanted}, not {}", in_words(data)))
}

fn in_words(data: &Data) -> &'static str {
    match data {
        Data::Number(value) if !value.is_finite() => "a number without an end",
        Data::Vector(place) if !place.is_finite() => "a vector without an end",
        Data::List(_) => "a list with something else in it",
        other => other.kind(),
    }
}

fn to_data(property: Property) -> Data {
    match property {
        Property::Bool(value) => value.into(),
        Property::Number(value) => value.into(),
        Property::Text(text) => text.into(),
        Property::Vector(place) => place.into(),
        Property::Curve(curve) => curve.points.into(),
    }
}
