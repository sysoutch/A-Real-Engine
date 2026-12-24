//! Functions for the values of shader files, which materials name.

use real_engine::prelude::*;

use crate::api::ScriptApi;
use crate::data::{Args, Data};

/// A number, a vector, a list of numbers or a color such as `#c2410c`.
fn to_value(kind: ShaderKind, data: &Data) -> Result<ShaderValue, String> {
    let wanted = match kind {
        ShaderKind::Number => "a number".to_string(),
        ShaderKind::Color => "a color such as `\"#c2410c\"`, or a vector".into(),
        ShaderKind::Vector(count) => format!("a vector or a list of {count} numbers"),
    };
    let value = match data {
        Data::Number(number) => Some((*number as f32).into()),
        Data::Text(text) => kind.read(text),
        Data::Vector(vector) => match kind {
            ShaderKind::Vector(2) => Some(ShaderValue::new(&[vector.x, vector.y])),
            ShaderKind::Color => Some(vector.extend(1.0).into()),
            _ => Some(ShaderValue::new(&vector.to_array())),
        },
        Data::List(list) => {
            let mut numbers = Vec::new();
            for item in list {
                if let Data::Number(number) = item {
                    numbers.push(*number as f32);
                }
            }
            if kind == ShaderKind::Color && numbers.len() == 3 {
                numbers.push(1.0);
            }
            (numbers.len() >= list.len() && !numbers.is_empty()).then(|| ShaderValue::new(&numbers))
        }
        _ => None,
    };
    value
        .filter(|value| value.numbers().len() == kind.count())
        .ok_or_else(|| format!("this value has to be {wanted}, not {}", data.kind()))
}

fn to_data(value: ShaderValue) -> Data {
    match *value.numbers() {
        [x] => x.into(),
        [x, y, z] => Vec3::new(x, y, z).into(),
        ref numbers => numbers.to_vec().into(),
    }
}

fn shader_of(world: &World, material: Handle<Material>) -> Option<&Shader> {
    let material = world.resource::<Assets<Material>>().get(material)?;
    world.resource::<Assets<Shader>>().get(material.shader?)
}

/// What to say when nobody knows a value.
fn unknown<'a>(name: &str, shaders: impl Iterator<Item = &'a Shader>) -> String {
    let mut names: Vec<&str> = shaders
        .flat_map(|shader| shader.fields.iter().map(|field| field.name.as_str()))
        .collect();
    names.sort_unstable();
    names.dedup();
    match names.is_empty() {
        true => format!("there is no shader file with the value `{name}` here"),
        false => format!(
            "there is no value `{name}`, only {}",
            names
                .iter()
                .map(|name| format!("`{name}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// The object and everything inside, with the materials they are drawn with.
fn drawn(world: &World, entity: Entity) -> Vec<(Entity, Handle<Material>)> {
    let mut found = Vec::new();
    let mut open = vec![entity];
    while let Some(entity) = open.pop() {
        let full = world.get::<MeshRenderer>(entity).map(|r| r.material);
        let light = world.get::<LowPoly>(entity).map(|low| low.material);
        found.extend(full.into_iter().chain(light).map(|m| (entity, m)));
        if let Some(children) = world.get::<Children>(entity) {
            open.extend(children.iter());
        }
    }
    found
}

fn set_on_object(world: &mut World, entity: Entity, args: Args) -> Result<(), String> {
    let name = args.text(0)?;
    let drawn = drawn(world, entity);
    let mut changes: Vec<(Entity, Option<ShaderValue>)> = Vec::new();
    for (part, material) in &drawn {
        let field = shader_of(world, *material).and_then(|shader| shader.field(name));
        let Some(field) = field else {
            continue;
        };
        let value = match args.get(1) {
            Data::Nil => None,
            data => Some(to_value(field.kind, data).map_err(|error| format!("`{name}`: {error}"))?),
        };
        changes.push((*part, value));
    }
    if changes.is_empty() {
        let shaders = drawn.iter().filter_map(|(_, m)| shader_of(world, *m));
        // A file with a mistake may not know its values. That was told already.
        if shaders.clone().any(|shader| shader.problem.is_some()) {
            return Ok(());
        }
        return Err(unknown(name, shaders));
    }
    for (part, value) in changes {
        let mut part = world.entity_mut(part);
        let mut values = part.take::<ShaderValues>().unwrap_or_default();
        match value {
            Some(value) => values.0.insert(name.into(), value),
            None => values.0.remove(name),
        };
        if !values.0.is_empty() {
            part.insert(values);
        }
    }
    Ok(())
}

fn get_from_object(world: &World, entity: Entity, name: &str) -> Result<Data, String> {
    let drawn = drawn(world, entity);
    for (part, handle) in &drawn {
        let field = shader_of(world, *handle).and_then(|shader| shader.field(name));
        if let Some(field) = field {
            let own = world.get::<ShaderValues>(*part);
            let own = own.and_then(|values| values.0.get(name)).copied();
            return Ok(to_data(
                own.unwrap_or_else(|| of_material(world, *handle, field)),
            ));
        }
    }
    let shaders = drawn.iter().filter_map(|(_, m)| shader_of(world, *m));
    match shaders.clone().any(|shader| shader.problem.is_some()) {
        true => Ok(Data::Nil),
        false => Err(unknown(name, shaders)),
    }
}

fn of_material(world: &World, material: Handle<Material>, field: &ShaderField) -> ShaderValue {
    let material = world.resource::<Assets<Material>>().get(material);
    let value = material.and_then(|material| material.values.get(&field.name));
    let fits = value.filter(|value| value.numbers().len() == field.kind.count());
    fits.copied().unwrap_or(field.usual)
}

/// A material by its name, and what its shader file says about a value. None if
/// the file has a mistake.
fn material_field(
    world: &World,
    material: &str,
    name: &str,
) -> Result<Option<(Handle<Material>, ShaderField)>, String> {
    let materials = world.resource::<Assets<Material>>();
    let known = real_scene::match_name(materials.names().into_iter(), material)
        .and_then(|name| materials.find(name))
        .ok_or_else(|| format!("there is no material named `{material}`"))?;
    let shader = shader_of(world, known)
        .ok_or_else(|| format!("the material `{material}` has no shader file"))?;
    match shader.field(name) {
        Some(field) => Ok(Some((known, field.clone()))),
        None if shader.problem.is_some() => Ok(None),
        None => Err(unknown(name, std::iter::once(shader))),
    }
}

pub(crate) fn register(api: &mut ScriptApi) {
    api.method("set_shader", "name, [value]", "Changes a value of the shader file that the object's material names, only for this object and everything inside it: `object:set_shader(\"fill\", 0.5)`. Takes a number, a vector, a list of numbers, or for colors also `\"#c2410c\"`. Without a value it is as the material says again", |world, entity, args| {
        set_on_object(world, entity, args)
    })
    .method("get_shader", "name", "A value of the shader file that the object's material names", |world, entity, args| {
        get_from_object(world, entity, args.text(0)?)
    })
    .function("material.set", "material, name, [value]", "Changes a value of a material's shader file for everything that has the material, until the game ends: `material.set(\"glass\", \"tint\", \"#c2410c\")`. Without a value it is as the shader file says", |world, args| {
        let name = args.text(1)?;
        let Some((handle, field)) = material_field(world, args.text(0)?, name)? else {
            return Ok(());
        };
        let value = match args.get(2) {
            Data::Nil => None,
            data => Some(to_value(field.kind, data).map_err(|error| format!("`{name}`: {error}"))?),
        };
        let mut materials = world.resource_mut::<Assets<Material>>();
        // A change is sent to the graphics card, even if nothing is new.
        let now = materials.get(handle).and_then(|material| material.values.get(name));
        if now.copied() == value {
            return Ok(());
        }
        if let Some(material) = materials.get_mut(handle) {
            match value {
                Some(value) => material.values.insert(name.into(), value),
                None => material.values.remove(name),
            };
        }
        Ok(())
    })
    .function("material.get", "material, name", "A value of a material's shader file", |world, args| {
        let found = material_field(world, args.text(0)?, args.text(1)?)?;
        Ok(found.map(|(handle, field)| to_data(of_material(world, handle, &field))))
    });
}
