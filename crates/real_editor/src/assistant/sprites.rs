//! Tools for sprites that are made from 3D objects.

use std::fmt::Write;
use std::io::Cursor;
use std::path::PathBuf;
use std::time::Duration;

use image::imageops::{overlay, resize, FilterType};
use real_runtime::{AssetKind, SPRITE_END};
use real_sprites::{Palette, Pictures, SpriteRecipe, PALETTES, PALETTE_END, READY};
use serde_json::Value;

use super::ron_text::{merge, unknown};
use super::tools::{counted, done, find, need, text, Answer, Context};
use super::Outcome;
use crate::sprites::{copy_of, prefab_of, Finished, State};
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
            true => "The project has no sprites from 3D objects yet. sprite_set makes one.".into(),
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
        let mut text = String::from("Sprites from 3D objects:\n");
        for file in workspace.known_sprites().keys() {
            let _ = writeln!(text, "  {file}: {}", state(workspace, file));
        }
        if workspace.known_sprites().is_empty() {
            text = "The project has no sprites from 3D objects yet. sprite_set makes one.".into();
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
        true => write!(text, "It has no animations."),
        false => write!(text, "Its animations: {}", animations.join(", ")),
    };
    done(text)
}

/// A model or a prefab, by its file or its label.
fn source(workspace: &mut Workspace, wanted: &str) -> Result<String, String> {
    let kinds = [AssetKind::Model, AssetKind::Prefab];
    let mut kinds = kinds.into_iter();
    let found = kinds.find_map(|kind| found(workspace, kind, wanted));
    found.ok_or_else(|| {
        format!("The project has no model and no prefab `{wanted}`. project_files lists them.")
    })
}

/// The colors that are meant: a ready-made palette, one of the project, or a
/// file from anywhere, which becomes one of the project.
fn palette(workspace: &mut Workspace, wanted: &str) -> Result<Palette, String> {
    if wanted.eq_ignore_ascii_case("automatic") {
        return Ok(Palette::Automatic);
    }
    let mut ready = READY.iter().map(|(name, _)| *name);
    if let Some(name) = ready.find(|name| name.eq_ignore_ascii_case(wanted)) {
        return Ok(Palette::Ready(name.into()));
    }
    let own = [
        wanted.to_string(),
        format!("{PALETTES}{wanted}{PALETTE_END}"),
    ];
    let is_own = |name: &&String| {
        name.starts_with(PALETTES) && !name.contains("..") && workspace.project.path(name).is_file()
    };
    if let Some(name) = own.iter().find(is_own) {
        return Ok(Palette::File(name.clone()));
    }
    let inside = workspace.project.path(wanted);
    let path = match inside.is_file() {
        true => inside,
        false => PathBuf::from(wanted),
    };
    if !path.is_file() {
        let ready: Vec<&str> = READY.iter().map(|(name, _)| *name).collect();
        return Err(format!(
            "There is no palette `{wanted}`. Ready-made: {}. Or name a picture or a file with \
             colors.",
            ready.join(", ")
        ));
    }
    Ok(Palette::File(workspace.import_palette(&path)?))
}

/// The recipe with the wanted changes.
fn changed(
    workspace: &mut Workspace,
    mut recipe: SpriteRecipe,
    arguments: &Value,
) -> Result<SpriteRecipe, String> {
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
    if let Some(wanted) = text(arguments, "palette") {
        recipe.pixel_art.palette = palette(workspace, wanted)?;
    }
    recipe.check()?;
    Ok(recipe)
}

pub(super) fn set(context: &mut Context, arguments: &Value) -> Answer {
    let object = match arguments.get("object") {
        Some(object) => Some(find(context.editing()?, object)?),
        None => None,
    };
    let workspace = context.workspace()?;
    let wanted = need(arguments, "sprite")?;
    let is_true = |name: &str| arguments.get(name).and_then(Value::as_bool) == Some(true);
    let make = arguments.get("make").and_then(Value::as_bool) != Some(false);
    let in_place = is_true("in_its_place");
    if in_place && (object.is_none() || !make) {
        return Err("`in_its_place` needs the `object` it replaces, and pictures.".into());
    }
    let model = match (text(arguments, "model"), object) {
        (Some(_), Some(_)) => {
            return Err("Say either `model` or `object`, not both.".into());
        }
        (Some(model), None) => Some(source(workspace, model)?),
        _ => None,
    };
    // What is typed in the window comes first.
    workspace.keep_sprite();
    let existing = sprite(workspace, wanted).ok();
    let is_new = existing.is_none();
    let name = file_label(wanted.strip_suffix(SPRITE_END).unwrap_or(wanted));
    let file = match (existing, &model, object) {
        (Some(file), ..) => file,
        (None, Some(model), _) => workspace.new_sprite(model, Some(&name))?,
        (None, None, Some(id)) => workspace.sprite_of_object(id, Some(&name))?,
        (None, None, None) => {
            return Err(format!(
                "There is no sprite `{wanted}` yet. Say which `object` of the scene or which \
                 `model` or prefab it is made from."
            ))
        }
    };
    let mut before = recipe(workspace, &file)?;
    if let Some(model) = model {
        before.model = model;
    }
    if let (Some(_), false) = (object, is_new) {
        before.model = copy_of(&file);
    }
    let recipe = match changed(workspace, before, arguments) {
        Ok(recipe) => recipe,
        Err(problem) => {
            if is_new {
                // Nothing is left of one that never was.
                for name in [copy_of(&file), file] {
                    std::fs::remove_file(workspace.project.path(&name)).ok();
                }
                workspace.refresh();
            }
            return Err(problem);
        }
    };
    if let (Some(id), false) = (object, is_new) {
        workspace.copy_again(&file, id)?;
    }
    workspace.project.write(&file, recipe.to_ron()?)?;
    workspace.refresh();
    let from = match recipe.model == copy_of(&file) {
        true => format!(
            "\nIt is made from a copy of the object, {}. After changes to the object in the \
             scene, call this again with `object`.",
            recipe.model
        ),
        false => format!("\nIt is made from {}.", recipe.model),
    };
    if !make {
        return done(format!(
            "Changed {file}, {}.{from}",
            state(workspace, &file)
        ));
    }
    let (made, said) = photographed(workspace, &file, arguments)?;
    let mut text = format!("{file}: {said}\n{}{from}", described(&file, &made.pictures));
    if let (Some(id), true) = (object, in_place) {
        let put = workspace.put_sprite_in_place(&file, id, &made.pictures)?;
        let _ = write!(text, "\n{put}");
    }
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
        "{} of {:.2} x {:.2} m. The object itself is {:.2} m tall.",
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
