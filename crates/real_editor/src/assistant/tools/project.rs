//! The editor, projects, their files and their settings.

use super::surfaces::written;
use super::{dialog_name, done, label, leave, need, question, text, Answer, Context};
use crate::assistant::ron_text::{merge, unknown};
use crate::assistant::Outcome;
use crate::editor::Editor;
use crate::export::Target;
use crate::objects::{self, TEMPLATES};
use crate::templates::{
    platform_label, starters, Angle, Camera, Finished, Game, Kind, Language, Recipe, PLATFORMS,
};
use crate::workspace::Workspace;
use real_engine::prelude::*;
use real_runtime::AssetKind;
use real_scene::Value as Tree;
use serde_json::Value;
use std::fmt::Write;
use std::path::Path;
use std::time::{Duration, Instant};

pub(super) fn status(context: &mut Context, _: &Value) -> Answer {
    let version = env!("CARGO_PKG_VERSION");
    let Some(workspace) = &mut context.editor.workspace else {
        let mut text =
            format!("A Real Engine {version}. No project is open, the editor shows its hub.");
        if let Some(problem) = &context.editor.hub.problem {
            let _ = write!(text, "\nThe hub says: {problem}");
        }
        if let Some(entry) = &context.editor.hub.kept_entry {
            let _ = write!(
                text,
                "\nThe user came from a link to `{entry}` of the library. It is shown when a project is open."
            );
        }
        if let Some(news) = context.editor.hub.updates.borrow().for_assistant() {
            let _ = write!(text, "\n{news}");
        }
        text += "\nCall project_open with a folder, or project_create to make a new project.";
        return done(text);
    };
    let settings = &workspace.project.settings;
    let mut text = format!("A Real Engine {version}\n");
    let _ = writeln!(
        text,
        "Project: {} in {}",
        settings.name,
        workspace.project.folder.display()
    );
    let _ = writeln!(
        text,
        "Made for: {}",
        if settings.two_d { "2D" } else { "3D" }
    );
    let changed = if workspace.is_changed() {
        ", with unsaved changes"
    } else {
        ""
    };
    let count = workspace.document.ids().len();
    match workspace.prefab() {
        Some(open) => {
            let mut waiting = workspace.open_names();
            waiting.pop();
            let _ = writeln!(
                text,
                "Editing the prefab {} with {count} objects{changed}. prefab_close goes back. \
                 Waiting below it: {}",
                open.name,
                waiting.join(", ")
            );
        }
        None => {
            let name = &workspace.scene_name;
            let _ = writeln!(text, "Scene: {name} with {count} objects{changed}");
        }
    }
    let game = match &workspace.play {
        Some(play) if play.paused => "paused",
        Some(_) => "running",
        None => "not running",
    };
    let _ = writeln!(text, "Game: {game}");
    if let Some(news) = workspace.updates.borrow().for_assistant() {
        let _ = writeln!(text, "{news}");
    }
    let selection: Vec<String> = workspace
        .selection
        .iter()
        .map(|&id| label(workspace, id))
        .collect();
    if !selection.is_empty() {
        let _ = writeln!(text, "Selected: {}", selection.join(", "));
    }
    if let Some(material) = &workspace.material {
        let _ = writeln!(text, "The inspector shows the material {material}");
    }
    if let Some(dialog) = question(workspace) {
        let _ = writeln!(text, "The editor asks the user: {}", dialog_name(dialog));
    }
    if let Some(speed) = crate::assistant::frames_per_second() {
        let _ = writeln!(text, "Drawing: {} pictures a second", speed.round());
    }
    done(text)
}

pub(super) fn editor_close(context: &mut Context, arguments: &Value) -> Answer {
    if let Some(workspace) = &mut context.editor.workspace {
        leave(workspace, arguments)?;
        workspace.stop();
    }
    context.editor.quit = true;
    done("The editor closes.")
}

pub(super) fn project_open(context: &mut Context, arguments: &Value) -> Answer {
    let folder = Path::new(need(arguments, "folder")?).to_path_buf();
    if let Some(workspace) = &mut context.editor.workspace {
        leave(workspace, arguments)?;
    }
    context.editor.open(&folder);
    opened(context, &folder)
}

/// Says what was opened, or why not.
pub(super) fn opened(context: &mut Context, folder: &Path) -> Answer {
    shown(context.editor, folder).map(Outcome::Done)
}

fn shown(editor: &Editor, folder: &Path) -> Result<String, String> {
    let is_it = |workspace: &&Workspace| real_mcp::same_folder(&workspace.project.folder, folder);
    let Some(workspace) = editor.workspace.as_ref().filter(is_it) else {
        let problem = editor.hub.problem.clone();
        return Err(problem.unwrap_or_else(|| "The project could not be opened.".into()));
    };
    let count = workspace.document.ids().len();
    Ok(format!(
        "Opened {} with the scene {} and {count} objects.",
        workspace.project.settings.name, workspace.scene_name
    ))
}

fn choice<T: Copy>(wanted: &str, all: &[T], name: fn(T) -> &'static str) -> Result<T, String> {
    let same = |one: &&T| name(**one).eq_ignore_ascii_case(wanted);
    all.iter().find(same).copied().ok_or_else(|| {
        let names: Vec<&str> = all.iter().map(|one| name(*one)).collect();
        format!("`{wanted}` is not one of: {}.", names.join(", "))
    })
}

pub(super) fn project_create(context: &mut Context, arguments: &Value) -> Answer {
    let folder = Path::new(need(arguments, "folder")?).to_path_buf();
    let folder_name = folder
        .file_name()
        .map(|name| name.to_string_lossy().into_owned());
    let name = text(arguments, "name").map(String::from).or(folder_name);
    let name = name.unwrap_or_else(|| "My game".into());
    let mut recipe = match text(arguments, "finished_game") {
        Some(wanted) => finished_recipe(&name, wanted, arguments)?,
        None => preset_recipe(&name, arguments)?,
    };
    if let Some(platforms) = arguments.get("platforms").and_then(Value::as_array) {
        recipe.platforms.clear();
        for platform in platforms {
            let wanted = platform.as_str().unwrap_or_default();
            recipe
                .platforms
                .push(choice(wanted, &PLATFORMS, platform_label)?);
        }
    }
    if let Some(problem) = recipe.problem() {
        return Err(format!("Not possible: {problem}."));
    }
    let download = starters::of(&recipe).filter(|starter| !starter.is_here());
    if let Some(workspace) = &mut context.editor.workspace {
        leave(workspace, arguments)?;
    }
    let make = move |editor: &mut Editor| {
        editor.create(&folder, &recipe);
        let text = shown(editor, &folder)?;
        Ok(format!(
            "Made the project in {}. {text} Call game_start to play it.",
            folder.display()
        ))
    };
    let Some(starter) = download else {
        return make(context.editor).map(Outcome::Done);
    };
    let job = starter.fetch();
    Ok(Outcome::When(Box::new(move |editor| {
        let result = job.result()?;
        Some(match result {
            Ok(()) => make(editor),
            Err(problem) => Err(starters::in_words(&problem)),
        })
    })))
}

/// A copy of a finished game, which has nothing else to choose.
fn finished_recipe(name: &str, wanted: &str, arguments: &Value) -> Result<Recipe, String> {
    let finished = choice(wanted, &Finished::ALL, Finished::label)?;
    let presets_only = ["game", "camera", "default_camera", "angle", "scripts"];
    if let Some(other) = presets_only
        .into_iter()
        .find(|other| text(arguments, other).is_some())
    {
        return Err(format!(
            "A finished game comes as it is. Leave out {other}, or leave out finished_game to start from a preset."
        ));
    }
    Ok(Recipe::of_finished(name, finished))
}

fn preset_recipe(name: &str, arguments: &Value) -> Result<Recipe, String> {
    let kind = choice(need(arguments, "kind")?, &Kind::ALL, Kind::label)?;
    let game = choice(need(arguments, "game")?, &Game::ALL, Game::label)?;
    let mut recipe = Recipe::new(name, kind, game);
    if let Some(camera) = text(arguments, "camera") {
        recipe.camera = Some(choice(camera, &Camera::ALL, Camera::label)?);
    }
    // First person has no angle, and what the game starts with follows the rest.
    recipe.default_camera = None;
    if recipe.camera == Some(Camera::FirstPerson) {
        recipe.angle = None;
    }
    if let Some(camera) = text(arguments, "default_camera") {
        if recipe.camera != Some(Camera::Both) {
            return Err("Only a game with both cameras has a default_camera.".into());
        }
        recipe.default_camera = Some(choice(camera, &Camera::ONES, Camera::label)?);
    }
    if let Some(angle) = text(arguments, "angle") {
        recipe.angle = Some(choice(angle, &Angle::ALL, Angle::label)?);
    }
    if let Some(language) = text(arguments, "scripts") {
        recipe.language = choice(language, &Language::ALL, Language::label)?;
    }
    if let Some(problem) = recipe.language_problem(recipe.language) {
        // Lua is what nobody asked for, and an empty project just has none.
        if text(arguments, "scripts").is_some() {
            return Err(problem.into());
        }
    }
    recipe.settle_default();
    if recipe.problem().is_some() {
        let cameras: Vec<&str> = recipe.cameras().into_iter().map(Camera::label).collect();
        let mut fitting = recipe.clone();
        fitting.camera = fitting
            .camera
            .filter(|camera| recipe.cameras().contains(camera));
        fitting.settle();
        let angles: Vec<&str> = fitting.angles().into_iter().map(Angle::label).collect();
        let list = |names: Vec<&str>| match names.is_empty() {
            true => "none to choose".to_string(),
            false => names.join(", "),
        };
        return Err(format!(
            "This camera and angle do not fit a {} {} game. Cameras: {}. Angles: {}.",
            kind.label(),
            game.label(),
            list(cameras),
            list(angles)
        ));
    }
    Ok(recipe)
}

fn kind_name(kind: AssetKind) -> &'static str {
    match kind {
        AssetKind::Scene => "scene",
        AssetKind::Prefab => "prefab",
        AssetKind::Material => "material",
        AssetKind::Image => "image",
        AssetKind::Model => "model",
        AssetKind::Sound => "sound",
        AssetKind::Script => "script",
        AssetKind::Shader => "shader",
        AssetKind::Font => "font",
        AssetKind::Geometry => "geometry",
        AssetKind::Terrain => "ground",
        AssetKind::Light => "light",
        AssetKind::Tilemap => "tilemap",
        AssetKind::Tileset => "tileset",
        AssetKind::Sprite => "sprite",
        AssetKind::Texture => "texture",
        AssetKind::Input => "input",
    }
}

pub(super) fn project_files(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    workspace.refresh();
    workspace.collect_names();
    let wanted = text(arguments, "kind");
    let mut text = String::new();
    let mut last = None;
    for (kind, name) in &workspace.assets {
        if wanted.is_some_and(|wanted| wanted != kind_name(*kind)) {
            continue;
        }
        if last != Some(*kind) {
            let _ = writeln!(text, "{}s:", kind_name(*kind));
            last = Some(*kind);
        }
        let _ = writeln!(text, "  {name}");
    }
    if text.is_empty() {
        text = "The project has no such files yet.".into();
    }
    done(text)
}

pub(super) fn project_export(context: &mut Context, arguments: &Value) -> Answer {
    let folder = Path::new(need(arguments, "folder")?);
    let target = match text(arguments, "target") {
        Some(name) => Target::from_name(name)
            .ok_or_else(|| format!("There is no target {name}. Use windows, linux or web."))?,
        None => Target::HERE,
    };
    let mut export = context.workspace()?.export_aside(target, folder);
    Ok(Outcome::When(Box::new(move |_| {
        let result = export.result()?;
        Some(result.map(|export| export.summary()))
    })))
}

/// How long the editor waits for a world before it answers anyway.
const WORLD_WAIT: Duration = Duration::from_secs(30);

pub(super) fn world_build(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.in_scene()?;
    let name = need(arguments, "name")?;
    if !crate::via::is_installed() {
        return Err(
            "Via is not installed. Ask the user to install it: File, Worlds, Download and install."
                .into(),
        );
    }
    let busy = workspace.worlds.work().is_some();
    if !busy {
        let text = text(arguments, "text");
        if text.is_some() || !workspace.world_file(name).exists() {
            workspace.write_world(name, text)?;
        }
        workspace.build_world(name)?;
    }
    let start = Instant::now();
    Ok(Outcome::When(Box::new(move |editor| {
        let Some(workspace) = &mut editor.workspace else {
            return Some(Err("The project was closed.".into()));
        };
        workspace.follow_worlds();
        if workspace.worlds.work().is_some() {
            let text = "The world is still being built. Call world_build again in a while to see how it ended.";
            return (start.elapsed() > WORLD_WAIT).then(|| Ok(text.into()));
        }
        let news = workspace.worlds.news.clone();
        Some(news.unwrap_or_else(|| Ok("Nothing was built.".into())))
    })))
}

pub(super) fn project_setup(context: &mut Context, _: &Value) -> Answer {
    let workspace = context.workspace()?;
    let written = crate::assistant::set_up(&workspace.project.folder)?;
    done(written.summary())
}

pub(super) fn catalog(context: &mut Context, _: &Value) -> Answer {
    let workspace = context.workspace()?;
    workspace.collect_names();
    let mut text = String::from("Kinds of objects, for objects_create:\n");
    let mut groups: Vec<(&str, Vec<&str>)> = Vec::new();
    for template in TEMPLATES {
        match groups
            .iter_mut()
            .find(|(group, _)| *group == template.group)
        {
            Some((_, names)) => names.push(template.name),
            None => groups.push((template.group, vec![template.name])),
        }
    }
    for (group, names) in groups {
        let group = match group {
            "" => "Other",
            objects::GROUND => "Ground, made with terrain_make",
            "2D" => "2D (the Tilemap with tilemap_make)",
            objects::WALKING => "Figures that find their way (also nav_agent and nav_link)",
            objects::MELTING => "Melting (a gun for it: library_add with the entry melt-gun)",
            group => group,
        };
        let _ = writeln!(text, "  {group}: {}", names.join(", "));
    }
    text += "Interface parts, for objects_create as `part`:\n";
    for group in crate::parts::groups() {
        let own = real_runtime::parts().iter();
        let names = own.filter(|part| part.group == group);
        let names: Vec<String> = names
            .map(|part| format!("{} ({})", part.name, part.about))
            .collect();
        let _ = writeln!(text, "  {group}: {}", names.join("; "));
    }
    let effects: Vec<&str> = real_particles::presets::ALL
        .iter()
        .map(|(name, _)| *name)
        .collect();
    let _ = writeln!(text, "Particle effects: {}", effects.join(", "));
    let names = &workspace.names;
    let _ = writeln!(text, "Meshes: {}", names.meshes.join(", "));
    let _ = writeln!(text, "Materials: {}", names.materials.join(", "));
    let registry = workspace.registry();
    let components: Vec<&str> = registry.names().collect();
    let _ = writeln!(text, "Components: {}", components.join(", "));
    text += "component_describe shows the fields of a component.";
    done(text)
}

pub(super) fn component_describe(context: &mut Context, arguments: &Value) -> Answer {
    let name = need(arguments, "name")?;
    let registry = context.workspace()?.registry();
    let usual = registry.close(name, &Tree::Default)?;
    let mut text = format!("{name}: {}\n", usual.get_ron());
    if let Ok((_, choices)) = registry.open(name, &usual) {
        for (kind, all) in choices {
            let _ = writeln!(text, "Choices of {kind}: {}", all.join(", "));
        }
    }
    done(text)
}

pub(super) fn project_settings(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let old = written(&workspace.project.settings)?;
    let Some(change) = arguments.get("change").and_then(Value::as_str) else {
        return done(old);
    };
    let new: real_runtime::ProjectSettings = ron::from_str(&merge(&old, change))
        .map_err(|error| format!("The change could not be read: {error}"))?;
    let text = written(&new)?;
    let missing = unknown(change, &text);
    if !missing.is_empty() {
        return Err(format!(
            "The settings have no field `{}`. They are written like this:\n{text}",
            missing.join("`, `")
        ));
    }
    if new.platforms.is_empty() {
        return Err("A game needs at least one platform.".into());
    }
    if !workspace.project.path(&new.main_scene).is_file() {
        return Err(format!("There is no scene {}.", new.main_scene));
    }
    let start = &new.made_with.image;
    if !start.is_empty() && !workspace.project.path(start).is_file() {
        return Err(format!("There is no image {start}."));
    }
    let before = std::mem::replace(&mut workspace.project.settings, new);
    if let Err(error) = workspace.project.save() {
        workspace.project.settings = before;
        return Err(error);
    }
    workspace.show_theme();
    workspace.show_image_settings();
    done(format!("The settings are now:\n{text}"))
}

pub(super) fn image_exact(context: &mut Context, arguments: &Value) -> Answer {
    let workspace = context.workspace()?;
    let mut answer = String::new();
    if let Some(file) = arguments.get("file").and_then(Value::as_str) {
        let kind = AssetKind::of(file);
        let is_known = workspace.assets.iter().any(|(_, name)| name == file);
        if !is_known || !matches!(kind, Some(AssetKind::Image | AssetKind::Model)) {
            return Err(format!(
                "There is no image or model {file}. project_files lists them."
            ));
        }
        let exact = arguments.get("exact").and_then(Value::as_bool);
        let exact = exact.unwrap_or(true);
        workspace.keep_image_exact(file, exact)?;
        answer = match exact {
            true => format!("{file} stays exactly as it is.\n"),
            false => format!("{file} may be compressed.\n"),
        };
    }
    let settings = &workspace.project.settings;
    if !settings.compress_images {
        answer += "The project's settings compress no image at all (`compress_images`).\n";
    }
    answer += &match &settings.exact_images[..] {
        [] => "No file is kept exact.".to_string(),
        files => format!("Kept exact: {}.", files.join(", ")),
    };
    if let Some(stats) = workspace.live.app.world.get_resource::<FrameStats>() {
        answer += &format!(
            "\nThe images in the view took {:.1} MB in the last picture, {:.1} MB less than uncompressed.",
            stats.image_memory as f64 / 1e6,
            stats.image_memory_saved as f64 / 1e6
        );
    }
    done(answer)
}
