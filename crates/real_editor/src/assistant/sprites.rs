//! Tools for sprites that are made from 3D models.

use std::fmt::Write;
use std::io::Cursor;
use std::time::Duration;

use image::imageops::{overlay, resize, FilterType};
use real_runtime::{AssetKind, SPRITE_END};
use real_sprites::{Pictures, SpriteRecipe};
use serde_json::Value;

use super::ron_text::{merge, unknown};
use super::tools::{counted, done, need, text, Answer, Context};
use super::Outcome;
use crate::sprites::{prefab_of, Finished, State};
use crate::workspace::{file_label, Workspace};

/// How long an assistant waits for the pictures of one sprite.
const LONGEST: Duration = Duration::from_secs(120);
/// Pictures for an assistant are not larger than this.
const WIDEST: u32 = 1400;

/// The file that is meant: the whole name, or only the sprite's.
fn found(workspace: &mut Workspace, kind: AssetKind, wanted: &str) -> Option<String> {
    workspace.refresh();
    let all = workspace.assets.iter().filter(|asset| asset.0 == kind);
    let names: Vec<&String> = all.map(|(_, name)| name).collect();
    let exact = names.iter().find(|name| name.as_str() == wanted);
    let named = |name: &&&String| file_label(name).eq_ignore_ascii_case(wanted);
    let found = exact.or_else(|| names.iter().find(named));
    found.map(|name| name.to_string())
}

fn sprite(workspace: &mut Workspace, wanted: &str) -> Result<String, String> {
    found(workspace, AssetKind::Sprite, wanted).ok_or_else(|| {
        let known: Vec<&str> = workspace
            .known_sprites()
            .keys()
            .map(String::as_str)
            .collect();
        match known.is_empty() {
            true => "The project has no sprites from models yet. sprite_set makes one.".into(),
            false => format!(
                "There is no sprite `{wanted}`. Known: {}.",
                known.join(", ")
            ),
        }
    })
}

fn state(workspace: &Workspace, file: &str) -> String {
    match workspace.sprite_state(file) {
        Some(State::Broken(problem)) => format!("broken: {problem}"),
        Some(State::New) => "its images were not made yet".into(),
        Some(State::Outdated) => "its images are outdated".into(),
        Some(State::Fresh) => "its images are up to date".into(),
        None => "unknown".into(),
    }
}

fn recipe(workspace: &Workspace, file: &str) -> Result<SpriteRecipe, String> {
    let known = workspace.known_sprites().get(file);
    let known = known.ok_or_else(|| format!("There is no sprite `{file}`."))?;
    known.recipe.clone().map_err(|problem| {
        format!("{file} cannot be read: {problem}. Correct the file or delete it.")
    })
}

pub(super) fn get(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let Some(wanted) = text(arguments, "sprite") else {
        workspace.refresh();
        let mut text = String::from("Sprites from models:\n");
        for file in workspace.known_sprites().keys() {
            let _ = writeln!(text, "  {file}: {}", state(workspace, file));
        }
        if workspace.known_sprites().is_empty() {
            text = "The project has no sprites from models yet. sprite_set makes one.".into();
        }
        return done(text);
    };
    let file = sprite(workspace, wanted)?;
    let mut recipe = recipe(workspace, &file)?;
    let made = recipe.made.take();
    let mut text = format!(
        "{file}, {}\n{}\n",
        state(workspace, &file),
        recipe.to_ron()?
    );
    if let Some(made) = made {
        let files: Vec<&str> = made.files.iter().map(|(name, _)| name.as_str()).collect();
        let _ = writeln!(text, "Files: {}, {}", files.join(", "), prefab_of(&file));
    }
    let animations = workspace.animations_of(&recipe.model);
    let animations: Vec<String> = animations
        .iter()
        .map(|(name, seconds)| format!("{name} ({seconds:.2} s)"))
        .collect();
    let _ = match animations.is_empty() {
        true => write!(text, "The model has no animations."),
        false => write!(text, "Animations of the model: {}", animations.join(", ")),
    };
    done(text)
}

pub(super) fn set(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let wanted = need(arguments, "sprite")?;
    let model = match text(arguments, "model") {
        Some(model) => Some(found(workspace, AssetKind::Model, model).ok_or_else(|| {
            format!("The project has no model `{model}`. project_files lists the models.")
        })?),
        None => None,
    };
    // What is typed in the window comes first.
    workspace.keep_sprite();
    let existing = sprite(workspace, wanted).ok();
    let mut recipe = match (&existing, &model) {
        (Some(file), _) => recipe(workspace, file)?,
        (None, Some(model)) => workspace.first_recipe(model)?,
        (None, None) => {
            return Err(format!(
                "There is no sprite `{wanted}` yet. Say which `model` it is made from."
            ))
        }
    };
    if let Some(model) = model {
        recipe.model = model;
    }
    if let Some(change) = text(arguments, "change") {
        let made = recipe.made.take();
        let new = SpriteRecipe::from_ron(&merge(&recipe.to_ron()?, change))
            .map_err(|problem| format!("The change could not be read: {problem}"))?;
        let written = new.to_ron()?;
        let missing = unknown(change, &written);
        if !missing.is_empty() {
            return Err(format!(
                "A sprite has no field `{}`. It is written like this:\n{written}",
                missing.join("`, `")
            ));
        }
        recipe = SpriteRecipe { made, ..new };
    }
    recipe.check()?;
    let file = match existing {
        Some(file) => file,
        None => {
            let name = file_label(wanted.strip_suffix(SPRITE_END).unwrap_or(wanted));
            workspace.new_sprite(&recipe.model, Some(&name))?
        }
    };
    workspace.project.write(&file, recipe.to_ron()?)?;
    workspace.refresh();
    if arguments.get("make").and_then(Value::as_bool) == Some(false) {
        return done(format!("Changed {file}, {}.", state(workspace, &file)));
    }
    let (made, said) = photographed(workspace, &file, arguments)?;
    let text = format!("{file}: {said}\n{}", described(&file, &made.pictures));
    Ok(Outcome::Shown(contact_sheet(&made.pictures)?, text))
}

pub(super) fn make(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    workspace.keep_sprite();
    if let Some(wanted) = text(arguments, "sprite") {
        let file = sprite(workspace, wanted)?;
        let (made, said) = photographed(workspace, &file, arguments)?;
        let text = format!("{file}: {said}\n{}", described(&file, &made.pictures));
        return Ok(Outcome::Shown(contact_sheet(&made.pictures)?, text));
    }
    workspace.refresh();
    let due = workspace.known_sprites().iter();
    let due = due.filter(|(_, known)| matches!(known.state, State::New | State::Outdated));
    let due: Vec<String> = due.map(|(file, _)| file.clone()).collect();
    if due.is_empty() {
        return done("The images of all sprites are up to date.");
    }
    let mut text = format!("Made {}:\n", counted(due.len(), "sprite"));
    for file in due {
        let _ = match photographed(workspace, &file, arguments) {
            Ok((_, said)) => writeln!(text, "  {file}: {said}"),
            Err(problem) => writeln!(text, "  {file} failed: {problem}"),
        };
    }
    done(text)
}

fn photographed(
    workspace: &mut Workspace,
    file: &str,
    arguments: &Value,
) -> Result<(Box<Finished>, String), String> {
    let force = arguments.get("replace").and_then(Value::as_bool) == Some(true);
    workspace
        .make_sprite(file, force, LONGEST)
        .map_err(|problem| match problem.contains("would be replaced") {
            true => {
                format!("{problem} Ask the user, then call it with `replace`, or use another name.")
            }
            false => problem,
        })
}

fn described(file: &str, made: &Pictures) -> String {
    let mut text = format!(
        "{} of {:.2} x {:.2} m. The model itself is {:.2} m tall.",
        counted(made.count as usize, "picture"),
        made.size.x,
        made.size.y,
        made.own_height
    );
    if !made.clips.is_empty() {
        let clips = made.clips.iter();
        let clips: Vec<String> = clips
            .map(|clip| format!("{} ({})", clip.name, clip.count))
            .collect();
        let _ = write!(text, " Animations: {}.", clips.join(", "));
    }
    let _ = write!(text, "\nThe prefab for the scene: {}", prefab_of(file));
    text
}

/// The smooth pictures, and those in pixel art below, on gray.
fn contact_sheet(made: &Pictures) -> Result<Vec<u8>, String> {
    let sheets = [&made.smooth, &made.pixel_art];
    let sheets: Vec<&image::RgbaImage> = sheets.into_iter().flatten().map(|l| &l.colors).collect();
    let widest = sheets.iter().map(|sheet| sheet.width()).max().unwrap_or(1);
    let wide = widest.clamp(1, WIDEST);
    let sheets: Vec<image::RgbaImage> = sheets
        .into_iter()
        .map(|sheet| {
            let high = (sheet.height() as u64 * wide as u64 / sheet.width().max(1) as u64).max(1);
            let filter = match sheet.width() < wide {
                true => FilterType::Nearest,
                false => FilterType::Triangle,
            };
            resize(sheet, wide, high as u32, filter)
        })
        .collect();
    let high = sheets
        .iter()
        .map(|sheet| sheet.height())
        .sum::<u32>()
        .max(1);
    let gray = image::Rgba([72, 76, 84, 255]);
    let mut whole = image::RgbaImage::from_pixel(wide, high, gray);
    let mut top = 0;
    for sheet in &sheets {
        overlay(&mut whole, sheet, 0, top);
        top += sheet.height() as i64;
    }
    let mut png = Vec::new();
    whole
        .write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(png)
}
