//! Projects to start from: a small scene, a player and a camera for every game
//! type that the hub offers, or a finished game. The scripts are in `templates/scripts`.

mod airplane;
mod art;
mod build;
mod figure;
mod files;
mod finished;
mod flat;
mod games;
mod garage;
pub mod input;
mod land;
mod looks;
mod options;
mod scene;
mod scenery;
pub mod starters;
#[cfg(test)]
mod tests;
mod theme;
mod things;

use std::borrow::Cow;
use std::path::Path;

use real_runtime::{Project, ProjectSettings};

pub(crate) use art::make as make_art;
pub use finished::Finished;
pub(crate) use games::{flying, kart, platformer};
pub use options::{
    platform_about, platform_label, Angle, Camera, Game, Kind, Language, Platform, Recipe,
    PLATFORMS,
};

/// The settings of a finished game, which a copy takes over.
const SETTINGS: &str = "project.ron";

/// The names of the scripts of a new project.
pub fn scripts(recipe: &Recipe) -> Vec<String> {
    const FOLDER: &str = "scripts/";
    let names: Vec<String> = match (recipe.finished, starters::of(recipe)) {
        (Some(_), Some(starter)) => starter.names().map(String::from).collect(),
        _ => {
            let files = texts(recipe).unwrap_or_default();
            files.into_iter().map(|(name, _)| name).collect()
        }
    };
    names
        .into_iter()
        .filter(|name| name.starts_with(FOLDER))
        .collect()
}

/// All files of a new project that are text, by their name inside its folder. Those of
/// finished games are not here, because they may have to be downloaded.
pub fn texts(recipe: &Recipe) -> Result<Vec<(String, String)>, String> {
    if let Some(problem) = recipe.problem() {
        return Err(problem);
    }
    Ok(make(build::Build::new(recipe)).into_iter().collect())
}

type File = (String, Cow<'static, [u8]>);

/// Everything in a new project, with its settings. Waits for what has to be downloaded.
fn whole(recipe: &Recipe) -> Result<(ProjectSettings, Vec<File>), String> {
    let starter = || match starters::of(recipe) {
        Some(starter) => starter.read(),
        None => Ok(Vec::new()),
    };
    let owned = |(name, bytes): (String, Vec<u8>)| (name, Cow::Owned(bytes));
    if recipe.finished.is_some() {
        let (settings, files): (Vec<_>, Vec<_>) = starter()?
            .into_iter()
            .partition(|(name, _)| name == SETTINGS);
        let (_, text) = settings.first().ok_or("the game has no settings")?;
        let settings: ProjectSettings =
            ron::de::from_bytes(text).map_err(|error| error.to_string())?;
        let settings = ProjectSettings {
            name: recipe.name.clone(),
            platforms: recipe.platforms.clone(),
            ..settings
        };
        return Ok((settings, files.into_iter().map(owned).collect()));
    }
    let texts = texts(recipe)?;
    let settings = settings(recipe, &texts);
    let known = files::tiles(&texts)
        .chain(land::Land::used(&texts))
        .chain(art::Picture::used(&texts))
        .map(|(name, bytes)| (name.to_string(), Cow::Borrowed(bytes)));
    let mut files: Vec<File> = known.collect();
    files.extend(starter()?.into_iter().map(owned));
    let texts = texts.into_iter();
    files.extend(texts.map(|(name, text)| owned((name, text.into_bytes()))));
    Ok((settings, files))
}

fn make(mut build: build::Build) -> std::collections::BTreeMap<String, String> {
    match build.recipe.game {
        Game::Empty => games::empty::build(&mut build),
        Game::Platformer => games::platformer::build(&mut build),
        Game::Shooter => games::shooter::build(&mut build),
        Game::Kart => games::kart::build(&mut build),
        Game::Flying => games::flying::build(&mut build),
        Game::Blocks => games::blocks::build(&mut build),
        Game::Adventure => games::adventure::build(&mut build),
        Game::Puzzle => games::puzzle::build(&mut build),
        Game::Hybrid => games::hybrid::build(&mut build),
        Game::Room => games::room::build(&mut build),
    }
    build.finish()
}

fn settings(recipe: &Recipe, files: &[(String, String)]) -> ProjectSettings {
    let input = files.iter().find(|(name, _)| name == input::FILE);
    ProjectSettings {
        input: input.map_or(String::new(), |(name, _)| name.clone()),
        name: recipe.name.clone(),
        two_d: recipe.two_d(),
        platforms: recipe.platforms.clone(),
        ..Default::default()
    }
}

/// Makes the folder and writes the project into it. Never touches a folder
/// that has something in it.
pub fn create(folder: &Path, recipe: &Recipe) -> Result<(), String> {
    let used = std::fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_some());
    if used {
        return Err(format!("{} is not empty", folder.display()));
    }
    let (settings, files) = whole(recipe)?;
    let project = Project::create(folder, settings)?;
    for (name, bytes) in &files {
        project.write(name, bytes)?;
    }
    // So that an assistant can work in it right away. The game is fine
    // without these files.
    if let Err(problem) = crate::assistant::set_up(folder) {
        log::warn!("{problem}");
    }
    Ok(())
}

/// What a new scene starts with: the scene of an empty project, with only
/// what comes with the engine, because the project it is for has none of an
/// empty project's files.
pub fn starter_scene(two_d: bool) -> Result<real_scene::Scene, String> {
    let kind = if two_d { Kind::TwoD } else { Kind::ThreeD };
    let recipe = Recipe::new("", kind, Game::Empty);
    let files = make(build::Build::plain(&recipe));
    let scene = files
        .iter()
        .find(|(name, _)| name.ends_with(real_runtime::SCENE_END));
    let (_, text) = scene.ok_or("the empty project has no scene")?;
    real_scene::Scene::from_ron(text).map_err(|error| error.to_string())
}
