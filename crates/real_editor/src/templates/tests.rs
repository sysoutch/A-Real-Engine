//! Makes every project that the hub offers and plays it for a moment.

use std::cell::RefCell;

use real_engine::prelude::*;

use super::options::{Angle, Camera, Game, Kind, Platform, Recipe};
use super::{files, settings};

const STEP: f32 = 1.0 / 60.0;

thread_local! {
    /// What went wrong in the test that runs on this thread.
    static PROBLEMS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Scripts report mistakes to the log and go on, so the log is what a test
/// has to read.
struct Problems;

impl log::Log for Problems {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Warn && metadata.target().starts_with("real_")
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            PROBLEMS.with_borrow_mut(|problems| problems.push(record.args().to_string()));
        }
    }

    fn flush(&self) {}
}

fn watch_problems() {
    static LOGGER: Problems = Problems;
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(log::LevelFilter::Warn);
    }
    PROBLEMS.with_borrow_mut(Vec::clear);
}

fn no_problems(recipe: &Recipe, when: &str) {
    let problems = PROBLEMS.with_borrow_mut(std::mem::take);
    assert!(
        problems.is_empty(),
        "{} {when}: {problems:#?}",
        recipe.slug()
    );
}

/// The game of a recipe, ready to run without a window or sound.
fn game(recipe: &Recipe) -> App {
    let texts = files(recipe).expect("the recipe is valid");
    let mut files: Vec<(String, Vec<u8>)> = super::files::models(&texts)
        .map(|(name, bytes)| (name.into(), bytes.into()))
        .collect();
    files.extend(
        texts
            .into_iter()
            .map(|(name, text)| (name, text.into_bytes())),
    );
    let project = ron::to_string(&settings(recipe)).unwrap();
    files.push(("project.ron".into(), project.into_bytes()));
    let mut app = App::new();
    app.insert_resource(real_audio::Audio::silent());
    real_runtime::add_files(&mut app, files)
        .unwrap_or_else(|error| panic!("{}: {error}", recipe.slug()));
    app
}

fn run(app: &mut App, frames: u32) {
    for _ in 0..frames {
        app.tick(STEP);
    }
}

fn places(app: &mut App, wanted: &str) -> Vec<Vec3> {
    let world = &mut app.world;
    world
        .query::<(&Name, &Transform)>()
        .iter(world)
        .filter(|(name, _)| name.as_str() == wanted)
        .map(|(_, transform)| transform.translation)
        .collect()
}

fn player(app: &mut App) -> Vec3 {
    places(app, "Player")[0]
}

fn hold(app: &mut App, key: KeyCode, frames: u32) {
    app.world.resource_mut::<Input>().set_key(key, true);
    run(app, frames);
    app.world.resource_mut::<Input>().set_key(key, false);
    run(app, 2);
}

fn with_touch(mut recipe: Recipe) -> Recipe {
    recipe.platforms = vec![Platform::Mobile];
    recipe
}

#[test]
fn every_project_runs_and_its_player_can_be_moved() {
    watch_problems();
    let recipes = Recipe::all(Platform::Desktop);
    // Every kind has every game, and nothing is offered twice.
    assert_eq!(recipes.len(), 46);
    for recipe in recipes
        .iter()
        .cloned()
        .chain(recipes.iter().cloned().map(with_touch))
    {
        let mut app = game(&recipe);
        run(&mut app, 90);
        no_problems(&recipe, "while standing still");
        if recipe.game == Game::Empty {
            continue;
        }
        let before = player(&mut app);
        // A kart only turns, and a sidescroller does not go into the picture.
        let key = match (recipe.game, recipe.angle) {
            (Game::Kart, _) => KeyCode::KeyW,
            _ => KeyCode::KeyD,
        };
        hold(&mut app, key, 45);
        let moved = player(&mut app).distance(before);
        assert!(moved > 0.9, "{}: moved {moved}", recipe.slug());

        // Everything else a player can press.
        for key in [
            KeyCode::Space,
            KeyCode::KeyV,
            KeyCode::KeyA,
            KeyCode::KeyS,
            KeyCode::KeyV,
        ] {
            hold(&mut app, key, 12);
        }
        for button in [MouseButton::Left, MouseButton::Right] {
            app.world.resource_mut::<Input>().set_mouse(button, true);
            run(&mut app, 20);
            app.world.resource_mut::<Input>().set_mouse(button, false);
            run(&mut app, 20);
        }
        no_problems(&recipe, "while playing");
    }
}

#[test]
fn players_jump_where_there_is_gravity() {
    watch_problems();
    for recipe in Recipe::all(Platform::Desktop) {
        let jumps = match recipe.game {
            Game::Platformer => true,
            Game::Shooter | Game::Blocks => !recipe.two_d() || recipe.angle == Some(Angle::Side),
            Game::Adventure => !recipe.two_d(),
            _ => false,
        };
        if !jumps {
            continue;
        }
        let mut app = game(&recipe);
        run(&mut app, 60);
        let ground = player(&mut app).y;
        app.world
            .resource_mut::<Input>()
            .set_key(KeyCode::Space, true);
        run(&mut app, 2);
        app.world
            .resource_mut::<Input>()
            .set_key(KeyCode::Space, false);
        run(&mut app, 18);
        let height = player(&mut app).y - ground;
        assert!(height > 1.0, "{}: jumped {height}", recipe.slug());
        no_problems(&recipe, "while jumping");
    }
}

#[test]
fn shooters_remove_targets() {
    watch_problems();
    // The mouse is in the corner of the picture, so only some views aim at a
    // target. All of them must make bullets.
    for recipe in Recipe::all(Platform::Desktop) {
        if recipe.game != Game::Shooter {
            continue;
        }
        let mut app = game(&recipe);
        run(&mut app, 30);
        app.world
            .resource_mut::<Input>()
            .set_mouse(MouseButton::Left, true);
        let mut bullets = 0;
        for _ in 0..40 {
            run(&mut app, 1);
            bullets = bullets.max(places(&mut app, "Bullet").len());
        }
        // Some hit the cover next to the player at once, so one is enough.
        assert!(bullets > 0, "{}: no bullets", recipe.slug());
        no_problems(&recipe, "while shooting");
    }
    // First person looks straight at a target from the start.
    let mut recipe = Recipe::new("Test", Kind::ThreeD, Game::Shooter);
    recipe.camera = Some(Camera::FirstPerson);
    recipe.angle = None;
    let mut app = game(&recipe);
    run(&mut app, 30);
    let targets = places(&mut app, "Target").len();
    app.world
        .resource_mut::<Input>()
        .set_mouse(MouseButton::Left, true);
    run(&mut app, 90);
    assert_eq!(places(&mut app, "Target").len(), targets - 1);
    no_problems(&recipe, "while hitting");
}

#[test]
fn crates_are_pushed_until_something_is_in_the_way() {
    watch_problems();
    for kind in Kind::ALL {
        let recipe = Recipe::new("Test", kind, Game::Puzzle);
        let mut app = game(&recipe);
        run(&mut app, 10);
        let crates = places(&mut app, "Crate");
        let start = player(&mut app);
        hold(&mut app, KeyCode::KeyD, 240);
        // The crate in the player's row went to the wall, the player behind it.
        let moved: Vec<f32> = places(&mut app, "Crate")
            .iter()
            .zip(&crates)
            .map(|(now, before)| now.x - before.x)
            .collect();
        assert_eq!(
            moved.iter().filter(|by| **by == 0.0).count(),
            2,
            "{moved:?}"
        );
        assert!(moved.iter().any(|by| (by - 3.0).abs() < 0.01), "{moved:?}");
        assert!((player(&mut app).x - start.x - 4.0).abs() < 0.01);
        no_problems(&recipe, "while pushing");
    }
}

#[test]
fn coins_are_collected() {
    watch_problems();
    let recipe = Recipe::new("Test", Kind::TwoD, Game::Platformer);
    let mut app = game(&recipe);
    run(&mut app, 30);
    assert_eq!(places(&mut app, "Coin").len(), 4);
    // Running to the right and jumping all the time gets at least one.
    app.world
        .resource_mut::<Input>()
        .set_key(KeyCode::KeyD, true);
    for frame in 0..400 {
        let jump = frame % 20 < 10;
        app.world
            .resource_mut::<Input>()
            .set_key(KeyCode::Space, jump);
        run(&mut app, 1);
    }
    assert!(places(&mut app, "Coin").len() < 4);
    no_problems(&recipe, "while collecting");
}

#[test]
fn every_script_belongs_to_a_project() {
    let mut used = std::collections::BTreeSet::new();
    for recipe in Recipe::all(Platform::Mobile) {
        for (name, _) in files(&recipe).unwrap() {
            used.insert(name);
        }
    }
    for script in super::files::all_scripts() {
        assert!(used.contains(&format!("scripts/{script}.lua")), "{script}");
    }
}

#[test]
fn a_new_scene_needs_no_files_of_the_project() {
    for two_d in [false, true] {
        let scene = super::starter_scene(two_d).unwrap();
        let text = scene.to_ron().unwrap();
        assert!(!text.contains("materials/"), "{text}");
        assert!(!text.contains("scripts/"), "{text}");
    }
}

#[test]
fn choices_that_do_not_fit_are_refused_and_settled() {
    let mut recipe = Recipe::new("Test", Kind::ThreeD, Game::Kart);
    recipe.angle = Some(Angle::Side);
    assert!(files(&recipe).is_err());
    recipe.settle();
    assert_eq!(recipe.angle, Some(Angle::Free));
    assert!(files(&recipe).is_ok());

    // First person has no angle, and going back to third person gets one.
    recipe.camera = Some(Camera::FirstPerson);
    recipe.settle();
    assert_eq!(recipe.angle, None);
    recipe.camera = Some(Camera::Both);
    recipe.settle();
    assert_eq!(recipe.angle, Some(Angle::Free));

    recipe.kind = Kind::TwoD;
    recipe.settle();
    assert_eq!((recipe.camera, recipe.angle), (None, Some(Angle::TopDown)));
}
