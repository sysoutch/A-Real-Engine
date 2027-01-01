//! Materials, the sky and the environment.

use super::{done, need, short, text, Answer, Context};
use crate::assistant::ron_text::{merge, unknown};
use crate::workspace::{file_label, Workspace};
use real_engine::prelude::*;
use real_runtime::{DayCycle, MaterialFile, BUILTIN_MATERIALS, MATERIAL_END};
use serde_json::Value;
use std::fmt::Write;
use std::sync::Arc;

fn material_file(workspace: &Workspace, wanted: &str) -> Option<String> {
    let materials = &workspace.document.materials;
    if materials.contains_key(wanted) {
        return Some(wanted.into());
    }
    let named = |name: &&String| file_label(name).eq_ignore_ascii_case(wanted);
    materials.keys().find(named).cloned()
}

/// A material of the project, or one the engine brings.
fn material_like(workspace: &Workspace, name: &str) -> Option<MaterialFile> {
    if let Some(file) = material_file(workspace, name) {
        return workspace
            .document
            .materials
            .get(&file)
            .map(|file| (**file).clone());
    }
    let world = &workspace.live.app.world;
    let materials = world.resource::<Assets<Material>>();
    let material = materials.get(materials.find(name)?)?;
    Some(MaterialFile::describe(
        material,
        world.resource(),
        world.resource(),
    ))
}

/// The numbers that stand for the paths, roads and edges of ground.
fn ground_kinds() -> String {
    let listed = |kinds: Vec<(f32, String)>| {
        let kinds: Vec<String> = kinds
            .into_iter()
            .map(|(number, name)| format!("{} {name}", short(number)))
            .collect();
        kinds.join(", ")
    };
    let shapes = PathShape::ALL.map(|kind| (kind.number(), format!("{kind:?}")));
    let roads = Road::ALL.map(|kind| (kind.number(), format!("{kind:?}")));
    let edges = PathEdge::ALL.map(|kind| (kind.number(), format!("{kind:?}")));
    format!(
        "A path through the square: the 1st number of emissive is its shape (0 none, {}), the 2nd \
         its width as a part of the square.\nThe 4th number of extra is the road ({}), the 2nd \
         its edge (0 soft, {}). Every road goes with every edge.\n",
        listed(shapes.to_vec()),
        listed(roads.to_vec()),
        listed(edges.to_vec()),
    )
}

fn settings_of(file: &MaterialFile) -> String {
    let mut text = String::new();
    let params = MaterialFile::param_names(file.surface);
    let named: Vec<String> = params
        .iter()
        .enumerate()
        .filter(|(_, name)| !name.is_empty())
        .map(|(index, name)| format!("{} = {name}", index + 1))
        .collect();
    if !named.is_empty() {
        let _ = writeln!(text, "The numbers of params mean: {}", named.join(", "));
    }
    let extra = MaterialFile::extra_names(file.surface);
    let named: Vec<String> = extra
        .iter()
        .enumerate()
        .filter(|(_, (name, _))| !name.is_empty())
        .map(|(index, (name, most))| format!("{} = {name} (up to {})", index + 1, short(*most)))
        .collect();
    if !named.is_empty() {
        let _ = writeln!(text, "The numbers of extra mean: {}", named.join(", "));
    }
    if file.surface == Surface::Ground {
        text += &ground_kinds();
    }
    if file.surface == Surface::Toon {
        let kinds = ShadePattern::ALL.map(|kind| format!("{} {kind:?}", short(kind.number())));
        let _ = writeln!(
            text,
            "color2 is what the color is multiplied with in the shade. The 2nd number of extra is \
             what draws the shade: {}. Dots and lines take the place of the steps.",
            kinds.join(", ")
        );
    }
    if file.surface == Surface::Lit && file.shader.is_none() {
        text += "anisotropy (0 to 1) lets light shine along fine strands that go down the texture, as on \
                 hair, silk and brushed metal.\n";
        text += "fur lets hairs grow out of it, for animals, hats and rugs: (length: 0.04) in meters, \
                 density in hairs per centimeter, lay is which way they are combed (x, y, z, up to 1), \
                 thickness, curl, tufts, wind, shade and shine from 0 to 1, and tips is what the color \
                 is multiplied with at the tips and how much of that shows. fur_texture is an image \
                 that says how long they are at each place, from black for none to white. Length 0 \
                 takes the fur away. strands lets hairs of that length in meters lie along the UVs (in meters), \
                 for hair on heads.\n";
    }
    if matches!(
        file.surface,
        Surface::Lit | Surface::Toon | Surface::SnowIce
    ) {
        text +=
            "outline draws a line around the object: red, green, blue, and its width in pixels \
                 of a picture that is 1080 high (0 for none, 3 is usual).\n";
    }
    if let Some(what) = MaterialFile::texture_use(file.surface) {
        let _ = writeln!(text, "Its texture is used as: {what}");
    }
    text
}

/// What the shader file of a material offers, and what is wrong with it.
fn shader_of(workspace: &mut Workspace, file: &MaterialFile) -> String {
    let Some(name) = &file.shader else {
        return String::new();
    };
    // It may have been written just now.
    workspace.refresh();
    let mut text = String::new();
    if !file.surface.takes_shader() {
        let _ = writeln!(text, "Only the surfaces Lit and Toon use a shader file.");
    }
    let Some(shader) = workspace.shader(name) else {
        let _ = writeln!(text, "There is no file {name} in the project.");
        return text;
    };
    if let Some(problem) = &shader.problem {
        let _ = writeln!(text, "MISTAKE in {name}: {problem}");
    }
    for field in &shader.fields {
        let _ = write!(text, "Value {}: ", field.name);
        let numbers = field.usual.numbers().iter().map(|number| short(*number));
        let numbers = numbers.collect::<Vec<_>>().join(", ");
        let _ = match field.kind {
            ShaderKind::Number => write!(text, "a number, usually {numbers}"),
            ShaderKind::Vector(count) => write!(text, "{count} numbers, usually ({numbers})"),
            ShaderKind::Color => write!(text, "a linear color with alpha, usually ({numbers})"),
        };
        if let Some((low, high)) = field.range {
            let _ = write!(text, ", from {} to {}", short(low), short(high));
        }
        let _ = match field.help.is_empty() {
            true => writeln!(text),
            false => writeln!(text, ". {}", field.help),
        };
    }
    for image in &shader.images {
        let kind = if image.data { "numbers" } else { "colors" };
        let _ = writeln!(text, "Image {}: {kind}. {}", image.name, image.help);
    }
    let offered = |name: &String| {
        shader.field(name).is_some() || shader.images.iter().any(|image| image.name == *name)
    };
    let names = file.values.keys().chain(file.images.keys());
    let unknown: Vec<&str> = names.filter(|name| !offered(name)).map(|s| &**s).collect();
    if !unknown.is_empty() && shader.problem.is_none() {
        let _ = writeln!(
            text,
            "The file has no value or image {}.",
            unknown.join(", ")
        );
    }
    text
}

pub(crate) fn written<T: serde::Serialize>(value: &T) -> Result<String, String> {
    ron::ser::to_string_pretty(value, Default::default()).map_err(|error| error.to_string())
}

pub(super) fn material_get(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let Some(name) = text(arguments, "material") else {
        let mut text = String::from("Materials of the project:\n");
        for (name, file) in &workspace.document.materials {
            let _ = writeln!(text, "  {name}  ({:?})", file.surface);
        }
        if workspace.document.materials.is_empty() {
            text += "  none yet\n";
        }
        let _ = writeln!(text, "Built in: {}", BUILTIN_MATERIALS.join(", "));
        return done(text);
    };
    let file = material_like(workspace, name).ok_or_else(|| {
        format!("There is no material `{name}`. material_get without a name lists them.")
    })?;
    let shown = material_file(workspace, name);
    let mut text = match &shown {
        Some(file) => format!("{file}\n"),
        None => format!("{name}, which is built in and cannot be changed. Copy it with material_set and `from`.\n"),
    };
    text += &written(&file)?;
    text += "\n";
    text += &settings_of(&file);
    text += &shader_of(workspace, &file);
    if let Some(shown) = shown {
        workspace.material = Some(shown);
    }
    done(text)
}

pub(super) fn material_set(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.editing()?;
    let wanted = need(arguments, "material")?;
    let existing = material_file(workspace, wanted);
    let name = match &existing {
        Some(name) => name.clone(),
        None if BUILTIN_MATERIALS.contains(&wanted) => {
            return Err(format!(
                "`{wanted}` is built in and cannot be changed. Make a copy: material_set with \
                 material \"my {wanted}\" and from \"{wanted}\"."
            ));
        }
        None if wanted.ends_with(MATERIAL_END) => wanted.to_string(),
        None => {
            let simple = |letter: char| letter.is_alphanumeric() || " -_".contains(letter);
            if wanted.is_empty() || !wanted.chars().all(simple) {
                return Err("A material's name can have letters, digits, spaces, - and _.".into());
            }
            format!("materials/{wanted}{MATERIAL_END}")
        }
    };
    let mut file = match (&existing, text(arguments, "from")) {
        (Some(name), _) => (*workspace.document.materials[name]).clone(),
        (None, Some(from)) => material_like(workspace, from)
            .ok_or_else(|| format!("There is no material `{from}` to copy."))?,
        (None, None) => MaterialFile::default(),
    };
    if let Some(change) = text(arguments, "change") {
        let old = ron::to_string(&file).map_err(|error| error.to_string())?;
        let mut new: MaterialFile = ron::from_str(&merge(&old, change))
            .map_err(|error| format!("The change could not be read: {error}"))?;
        let missing = unknown(change, &written(&new)?);
        // What is not set is left out of the file.
        let optional = |name: &String| {
            name.ends_with("texture")
                || matches!(
                    &**name,
                    "shader" | "values" | "images" | "fur" | "anisotropy"
                )
        };
        let missing: Vec<String> = missing.into_iter().filter(|name| !optional(name)).collect();
        if !missing.is_empty() {
            return Err(format!(
                "A material has no field `{}`. It is written like this:\n{}",
                missing.join("`, `"),
                written(&new)?
            ));
        }
        for (name, value) in std::mem::take(&mut file.values) {
            new.values.entry(name).or_insert(value);
        }
        for (name, image) in std::mem::take(&mut file.images) {
            new.images.entry(name).or_insert(image);
        }
        file = new;
    }
    let of_shader = shader_of(workspace, &file);
    let text = format!(
        "{} {name}\n{}\n{}{of_shader}",
        if existing.is_some() {
            "Changed"
        } else {
            "Made"
        },
        written(&file)?,
        settings_of(&file)
    );
    workspace
        .document
        .materials
        .insert(name.clone(), Arc::new(file));
    workspace.material = Some(name);
    done(text)
}

pub(super) fn environment_get(context: &mut Context, _: &Value) -> Answer {
    let workspace = context.workspace()?;
    done(written(&*workspace.document.environment)?)
}

pub(super) fn sky_set(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.in_scene()?;
    let name = need(arguments, "sky")?;
    let sky = SkyPreset::from_name(name).ok_or_else(|| {
        let names = SkyPreset::ALL.map(SkyPreset::name).join(", ");
        format!("There is no sky {name}. There are: {names}.")
    })?;
    let sun = workspace.document.set_sky(sky);
    done(format!(
        "The sky is now {}. {}",
        sky.name(),
        if sun {
            "The sun of the scene was turned and colored to suit."
        } else {
            "The scene has no object with a DirectionalLight, so there is no sunlight."
        }
    ))
}

pub(super) fn time_set(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.in_scene()?;
    if arguments["off"].as_bool() == Some(true) {
        workspace.document.set_day(None);
        return done("The scene has no time of the day any more, and shows its own sky.");
    }
    let mut day = workspace.document.day().unwrap_or_else(DayCycle::now);
    if let Some(name) = arguments["season"].as_str() {
        let season = Season::ALL
            .into_iter()
            .find(|season| format!("{season:?}").eq_ignore_ascii_case(name));
        day.season = season.ok_or("The seasons are Spring, Summer, Autumn and Winter.")?;
    }
    if let Some(name) = arguments["weather"].as_str() {
        let mut all = Weather::ALL.into_iter();
        let weather = all.find(|weather| weather.name().eq_ignore_ascii_case(name));
        day.weather = weather.ok_or_else(|| {
            let names = Weather::ALL.map(Weather::name).join(", ");
            format!("There is no weather {name}. There are: {names}.")
        })?;
    }
    let time = &arguments["time"];
    if !time.is_null() {
        let named = time.as_str().and_then(|name| {
            let mut all = DayTime::ALL.into_iter();
            all.find(|time| time.name().eq_ignore_ascii_case(name))
        });
        let hour = time.as_f64().or_else(|| time.as_str()?.parse().ok());
        day.hour = match (named, hour) {
            (Some(time), _) => time.hour(day.season),
            (None, Some(hour)) if (0.0..=24.0).contains(&hour) => hour as f32,
            _ => {
                return Err(
                    "`time` is Morning, Day, Evening, Night or an hour from 0 to 24.".into(),
                )
            }
        };
        day.real_time = false;
    }
    for (name, field) in [
        ("minutes", &mut day.minutes),
        ("season_days", &mut day.season_days),
        ("weather_hours", &mut day.weather_hours),
    ] {
        if let Some(value) = arguments[name].as_f64() {
            *field = value.max(0.0) as f32;
        }
    }
    if let Some(on) = arguments["real_time"].as_bool() {
        day.real_time = on;
    }
    workspace.document.set_day(Some(day));
    done(format!(
        "It is {:.2} o'clock in {:?}, with the weather {}.",
        day.hour,
        day.season,
        day.weather.name()
    ))
}

pub(super) fn environment_set(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.in_scene()?;
    let change = need(arguments, "change")?;
    let old =
        ron::to_string(&*workspace.document.environment).map_err(|error| error.to_string())?;
    let new: Environment = ron::from_str(&merge(&old, change))
        .map_err(|error| format!("The change could not be read: {error}"))?;
    let text = written(&new)?;
    let missing = unknown(change, &text);
    if !missing.is_empty() {
        return Err(format!(
            "The environment has no field `{}`. It is written like this:\n{text}",
            missing.join("`, `")
        ));
    }
    workspace.document.environment = Arc::new(new);
    done(format!("The environment is now:\n{text}"))
}
