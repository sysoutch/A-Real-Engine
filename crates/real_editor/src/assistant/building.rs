//! The tool that builds models from parts.

use std::fmt::Write;
use std::io::Cursor;
use std::time::Duration;

use image::imageops::{overlay, resize, FilterType};
use image::RgbaImage;
use real_engine::prelude::Vec3;
use real_props::ModelRecipe;
use real_runtime::low_poly_name;
use real_sprites::{Directions, Looks, SpriteRecipe};
use serde_json::{Map, Value};

use super::tools::{counted, need, number, Answer, Context};
use super::Outcome;
use crate::built::{model_file, recipe_file};
use crate::workspace::{file_label, safe_name, Workspace};

/// How long an assistant waits for the pictures.
const LONGEST: Duration = Duration::from_secs(60);
/// How wide and high each of four views is, and a single one.
const VIEW: u32 = 380;
const CLOSE_VIEW: u32 = 900;
/// Seen a little from the side and from above, where most of it shows.
const TURN: f32 = -30.0;
/// The camera of the pictures is at positive Z, and fronts are at negative Z.
const FRONT: f32 = 180.0;
const TILT: f32 = 20.0;
const GROUND: image::Rgba<u8> = image::Rgba([118, 124, 134, 255]);
const GAP: u32 = 8;
/// What of a list of parts can be given as arguments.
const FIELDS: [&str; 5] = ["about", "picture", "seed", "groups", "parts"];

fn flag(arguments: &Value, name: &str) -> bool {
    arguments.get(name).and_then(Value::as_bool) == Some(true)
}

pub(super) fn build(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let wanted = need(arguments, "model")?;
    let name = safe_name(&file_label(wanted), "model");
    if name.ends_with("_low") {
        return Err(
            "Names that end with _low are for low-poly versions, which come by themselves.".into(),
        );
    }
    let file = model_file(&name);
    let before = workspace.read_parts(&file)?;
    let is_there = workspace.project.path(&file).exists();
    let changes = FIELDS.iter().chain(&["colors", "change", "remove"]);
    let is_question = changes
        .into_iter()
        .all(|field| arguments.get(*field).is_none());
    if before.is_none() && is_question {
        return Err(match is_there {
            true => format!("{file} was not built from parts, so there is no list of them."),
            false => format!("There is no {file} yet. Give its `parts`."),
        });
    }
    if before.is_none() && is_there && !flag(arguments, "replace") {
        return Err(format!(
            "{file} is there already and was not built from parts. Use another name, or ask the user and call this with `replace`."
        ));
    }
    let mut said = String::new();
    let recipe = match (is_question, before) {
        (true, Some(recipe)) => {
            let list = serde_json::to_string(&recipe).map_err(|error| error.to_string())?;
            let _ = write!(said, "{}:\n{list}", recipe_file(&file));
            recipe
        }
        (_, before) => {
            let recipe = changed(before.unwrap_or_default(), arguments)?;
            original(workspace, &recipe)?;
            let written = workspace.build_parts(&file, &recipe)?;
            workspace.say(format!("Built {name}"));
            let size = written.high - written.low;
            let [fine, plain] = written.triangles;
            let _ = write!(
                said,
                "Built {} from {}: {:.2} x {:.2} x {:.2} m, {fine} triangles, and {plain} in {}.",
                written.file,
                counted(recipe.parts.len(), "part"),
                size.x,
                size.y,
                size.z,
                written.low_file,
            );
            if written.low.y.abs() > size.y * 0.02 {
                let _ = write!(
                    said,
                    " Its lowest point is at {:.2}, so it does not stand on the ground at 0.",
                    written.low.y
                );
            }
            if !written.groups.is_empty() {
                let _ = write!(
                    said,
                    " Objects of their own: {}.",
                    written.groups.join(", ")
                );
            }
            let _ = write!(
                said,
                "\nThe parts are in {}. Change some with `change` and `remove`. Put it into the scene with objects_create and `prefab`: \"{file}\".",
                recipe_file(&file)
            );
            recipe
        }
    };
    let picture = picture(workspace, &file, &recipe, arguments)?;
    said += match recipe.picture.is_empty() {
        true => "\nThe picture shows it from four sides.",
        false => "\nThe picture shows the original first, then the model from four sides. Compare: outline, proportions, colors, and what is missing.",
    };
    if number(arguments, "turn")
        .or(number(arguments, "tilt"))
        .is_some()
    {
        said.truncate(said.rfind('\n').unwrap_or(said.len()));
    }
    Ok(Outcome::Shown(picture, said))
}

/// The list of parts with what the arguments change.
fn changed(before: ModelRecipe, arguments: &Value) -> Result<ModelRecipe, String> {
    let mut list = serde_json::to_value(before).map_err(|error| error.to_string())?;
    let fields = list.as_object_mut().ok_or("the list of parts is broken")?;
    for name in FIELDS {
        if let Some(value) = arguments.get(name) {
            fields.insert(name.into(), value.clone());
        }
    }
    if let Some(colors) = arguments.get("colors").and_then(Value::as_object) {
        let known = fields
            .entry("colors")
            .or_insert_with(|| Value::Object(Map::new()));
        if let Some(known) = known.as_object_mut() {
            known.extend(colors.clone());
        }
    }
    let parts = fields
        .entry("parts")
        .or_insert_with(|| Value::Array(Vec::new()));
    let parts = parts.as_array_mut().ok_or("`parts` must be a list")?;
    let list_of = |name: &str| {
        let list = arguments.get(name).and_then(Value::as_array);
        list.cloned().unwrap_or_default()
    };
    for name in list_of("remove") {
        let count = parts.len();
        parts.retain(|part| part.get("name") != Some(&name));
        if parts.len() == count {
            return Err(format!("There is no part {name} to remove."));
        }
    }
    for change in list_of("change") {
        let name = change.get("name").filter(|name| name.is_string());
        let name = name.ok_or("Each of `change` needs the `name` of a part.")?;
        let known = parts
            .iter_mut()
            .filter(|part| part.get("name") == Some(name));
        let mut is_known = false;
        for part in known.filter_map(Value::as_object_mut) {
            is_known = true;
            for (field, value) in change.as_object().into_iter().flatten() {
                match value.is_null() {
                    true => part.remove(field),
                    false => part.insert(field.clone(), value.clone()),
                };
            }
        }
        if !is_known {
            parts.push(change);
        }
    }
    // Each part by itself, as a mistake is easier to find that way.
    for (index, part) in parts.iter().enumerate() {
        if let Err(problem) = serde_json::from_value::<real_props::ModelPart>(part.clone()) {
            let name = part
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("no name");
            return Err(format!("part {} ({name}): {problem}", index + 1));
        }
    }
    serde_json::from_value(list).map_err(|error| error.to_string())
}

/// The picture that a model is built after.
fn original(workspace: &Workspace, recipe: &ModelRecipe) -> Result<Option<RgbaImage>, String> {
    if recipe.picture.is_empty() {
        return Ok(None);
    }
    let bytes = workspace.read_reference(&recipe.picture)?;
    let picture =
        image::load_from_memory(&bytes).map_err(|error| format!("{}: {error}", recipe.picture))?;
    Ok(Some(picture.to_rgba8()))
}

/// The model from four sides, or from the one that was asked for, beside the
/// picture that it was built after.
fn picture(
    workspace: &mut Workspace,
    file: &str,
    recipe: &ModelRecipe,
    arguments: &Value,
) -> Result<Vec<u8>, String> {
    let shown = match flag(arguments, "low_poly") {
        true => low_poly_name(file).unwrap_or_else(|| file.into()),
        false => file.to_string(),
    };
    let (turn, tilt) = (number(arguments, "turn"), number(arguments, "tilt"));
    let is_close = turn.or(tilt).is_some();
    let built = recipe.build(false)?;
    let size: Vec3 = built.high - built.low;
    let view = if is_close { CLOSE_VIEW } else { VIEW };
    let around = Vec3::new(size.x, 0.0, size.z)
        .length()
        .max(size.y)
        .max(1e-3);
    let sprite = SpriteRecipe {
        model: shown,
        turn: FRONT + turn.unwrap_or(TURN),
        tilt: tilt.unwrap_or(TILT).clamp(-89.0, 89.0),
        directions: match is_close {
            true => Directions::One,
            false => Directions::Four,
        },
        looks: Looks::Smooth,
        // As if it was a meter large, so that a ring shows as well as a house.
        height: size.y / around,
        pixels_per_meter: view,
        ..Default::default()
    };
    let made = workspace.photograph(file, sprite, LONGEST)?;
    let pictures = &made.pictures;
    let sheet = pictures.smooth.as_ref().ok_or("there is no picture")?;
    let (wide, high) = (
        sheet.colors.width() / pictures.columns.max(1),
        sheet.colors.height() / pictures.rows.max(1),
    );
    let mut views: Vec<RgbaImage> = original(workspace, recipe)?.into_iter().collect();
    for index in 0..pictures.count {
        let (x, y) = (
            index % pictures.columns * wide,
            index / pictures.columns * high,
        );
        views.push(image::imageops::crop_imm(&sheet.colors, x, y, wide, high).to_image());
    }
    beside(&views, view)
}

/// Pictures next to each other, each as large as fits into a square.
fn beside(views: &[RgbaImage], square: u32) -> Result<Vec<u8>, String> {
    let count = views.len() as u32;
    let mut whole = RgbaImage::from_pixel(count * (square + GAP) - GAP, square, GROUND);
    for (index, view) in views.iter().enumerate() {
        let scale = square as f32 / view.width().max(view.height()).max(1) as f32;
        let [wide, high] = [view.width(), view.height()]
            .map(|side| ((side as f32 * scale).round() as u32).clamp(1, square));
        let view = resize(view, wide, high, FilterType::Triangle);
        let left = index as u32 * (square + GAP) + (square - wide) / 2;
        overlay(&mut whole, &view, left as i64, ((square - high) / 2) as i64);
    }
    let mut png = Vec::new();
    whole
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(png)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::assistant::{call, Outcome};
    use crate::pictures::Robot;
    use crate::templates::{Game, Kind, Recipe};

    /// Set `BUILD_LOOK` to a folder with arguments as `.json` files, and their
    /// pictures are written next to them.
    #[test]
    fn an_assistant_builds_a_model_and_changes_it() {
        let folder = std::env::temp_dir().join(format!("real_built_{}", std::process::id()));
        let mut robot = Robot::new(|_| {}, None);
        let recipe = Recipe::new("Built", Kind::ThreeD, Game::Empty);
        robot.editor.create(&folder, &recipe);
        robot.wait(2);
        let mut build = |arguments: serde_json::Value| {
            let state = &mut Default::default();
            match call(&mut robot.editor, state, "model_build", &arguments)? {
                Outcome::Shown(png, text) => Ok((png, text)),
                _ => Err("no picture".to_string()),
            }
        };
        if let Ok(look) = std::env::var("BUILD_LOOK") {
            for entry in std::fs::read_dir(look).unwrap().flatten() {
                if entry.path().extension().is_some_and(|end| end == "json") {
                    let text = std::fs::read_to_string(entry.path()).unwrap();
                    let started = std::time::Instant::now();
                    let made = build(serde_json::from_str(&text).unwrap());
                    println!("{:?} {:?}", entry.file_name(), started.elapsed());
                    match made {
                        Ok((png, text)) => {
                            println!("{text}");
                            std::fs::write(entry.path().with_extension("png"), png).unwrap();
                        }
                        Err(problem) => println!("{problem}"),
                    }
                }
            }
        }
        let picture = |side: u32| {
            let mut png = std::io::Cursor::new(Vec::new());
            let picture = image::RgbaImage::from_pixel(side, side, image::Rgba([200, 90, 40, 255]));
            picture.write_to(&mut png, image::ImageFormat::Png).unwrap();
            png.into_inner()
        };
        std::fs::create_dir_all(folder.join(".references")).unwrap();
        std::fs::write(folder.join(".references/stool.png"), picture(64)).unwrap();
        let stool = json!({
            "model": "stool", "picture": ".references/stool.png", "colors": { "wood": "#8a5a2b" },
            "groups": [{ "name": "Seat", "at": [0, 0.5, 0] }],
            "parts": [
                { "name": "Seat", "shape": "round", "height": 0.06, "radius": 0.2, "at": [0, 0.5, 0],
                  "color": "wood", "skin": "wood", "group": "Seat" },
                { "name": "Leg", "shape": "box", "size": [0.05, 0.48, 0.05], "at": [0.12, 0.24, 0.12],
                  "color": "wood", "skin": "wood", "mirror": ["x", "z"] }
            ]
        });
        let (png, said) = build(stool.clone()).unwrap();
        let wide = image::load_from_memory(&png).unwrap().width();
        assert_eq!(
            wide,
            5 * super::VIEW + 4 * super::GAP,
            "the original and four sides"
        );
        assert!(
            said.contains("models/stool.glb") && said.contains("Objects of their own: Seat"),
            "{said}"
        );
        for file in ["stool.glb", "stool_low.glb", "stool.parts.json"] {
            assert!(folder.join("models").join(file).is_file(), "{file}");
        }
        // One part changes, one comes and one goes.
        let change = json!({
            "model": "models/stool.glb", "turn": 0, "remove": ["Leg"], "colors": { "red": "#c33" },
            "change": [{ "name": "Seat", "radius": 0.3, "skin": null },
                       { "name": "Foot", "shape": "round", "height": 0.5, "radius": 0.1, "at": [0, 0.25, 0], "color": "red" }]
        });
        let (_, said) = build(change).unwrap();
        assert!(said.contains("0.60 x 0.53 x 0.60 m"), "{said}");
        let (_, said) = build(json!({ "model": "stool" })).unwrap();
        assert!(
            said.contains(r#""name":"Foot""#) && !said.contains("Leg"),
            "{said}"
        );
        // A mistake changes nothing.
        for (wrong, words) in [
            (
                json!({ "model": "stool", "remove": ["Arm"] }),
                "no part \"Arm\"",
            ),
            (
                json!({ "model": "stool", "change": [{ "name": "Foot", "wide": 3 }] }),
                "part 2 (Foot): unknown field `wide`",
            ),
            (
                json!({ "model": "stool", "change": [{ "name": "Foot", "color": "pink" }] }),
                "`pink` is no color",
            ),
            (
                json!({ "model": "stool", "picture": "../secret.png" }),
                "inside of the project",
            ),
            (json!({ "model": "table" }), "Give its `parts`"),
        ] {
            let problem = build(wrong).unwrap_err();
            assert!(problem.contains(words), "{problem}");
        }
        let (_, said) = build(json!({ "model": "stool", "low_poly": true })).unwrap();
        assert!(said.contains("#c33") && !said.contains("secret"), "{said}");
        // The example that assistants learn from.
        let skill = crate::assistant::files::SKILL;
        let example = skill
            .split("```json")
            .find(|text| text.contains("\"shape\""));
        let example = example.and_then(|text| text.split("```").next()).unwrap();
        let mut example: serde_json::Value = serde_json::from_str(example).unwrap();
        example["model"] = "example".into();
        build(example).unwrap();
        // Models from elsewhere are not replaced by the way.
        std::fs::copy(
            folder.join("models/stool.glb"),
            folder.join("models/chair.glb"),
        )
        .unwrap();
        let mut chair = stool;
        chair["model"] = "chair".into();
        assert!(build(chair)
            .unwrap_err()
            .contains("was not built from parts"));
        drop(robot);
        std::fs::remove_dir_all(folder).ok();
    }
}
