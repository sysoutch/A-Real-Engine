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
#[cfg(test)]
mod tests;
mod theme;
mod things;

use std::path::Path;

use real_runtime::{Project, ProjectSettings};

pub(crate) use art::make as make_art;
pub use finished::Finished;
pub(crate) use games::{flying, kart, platformer};
pub use options::{
    platform_about, platform_label, Angle, Camera, Game, Kind, Language, Platform, Recipe,
    PLATFORMS,
};

/// All files of a new project, by their name inside its folder.
pub fn files(recipe: &Recipe) -> Result<Vec<(String, String)>, String> {
    if let Some(problem) = recipe.problem() {
        return Err(problem);
    }
    if let Some(finished) = recipe.finished {
        return Ok(finished.texts());
    }
    Ok(make(build::Build::new(recipe)).into_iter().collect())
}

/// What the files of a project use that is no text: tiles and ground.
fn binary_files(recipe: &Recipe, files: &[(String, String)]) -> Vec<(&'static str, &'static [u8])> {
    if let Some(finished) = recipe.finished {
        return finished.others().to_vec();
    }
    files::tiles(files)
        .chain(land::Land::used(files))
        .chain(art::Picture::used(files))
        .chain(games::room::used(files))
        .collect()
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
    if let Some(finished) = recipe.finished {
        return finished.settings(recipe);
    }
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
    let files = files(recipe)?;
    let used = std::fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_some());
    if used {
        return Err(format!("{} is not empty", folder.display()));
    }
    let project = Project::create(folder, settings(recipe, &files))?;
    for (name, text) in &files {
        project.write(name, text)?;
    }
    for (name, bytes) in binary_files(recipe, &files) {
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
