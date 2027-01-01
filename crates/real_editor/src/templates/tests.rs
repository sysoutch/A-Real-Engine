//! Makes every project that the hub offers and plays it for a moment.

use std::cell::RefCell;

use real_engine::prelude::*;
use real_engine::remembered::{remember_between_games, Remembered};
use real_vehicles::{Car, CarKind};

use super::options::{Angle, Camera, Game, Kind, Language, Platform, Recipe};
use super::Finished;
use super::{texts, whole};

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
    remember_between_games();
    let (settings, files) = whole(recipe).expect("the recipe is valid");
    let project = ron::to_string(&settings).unwrap();
    let mut files: Vec<(String, Vec<u8>)> = files
        .into_iter()
        .map(|(name, bytes)| (name, bytes.into_owned()))
        .collect();
    files.push(("project.ron".into(), project.into_bytes()));
    let mut app = App::new();
    app.insert_resource(real_audio::Audio::silent());
    real_runtime::add_files(&mut app, files)
        .unwrap_or_else(|error| panic!("{}: {error}", recipe.slug()));
    if recipe.game == Game::Kart {
        // The first car will do.
        run(&mut app, 5);
        hold(&mut app, KeyCode::Enter, 2);
        no_problems(recipe, "while starting");
    }
    app
}

/// Every project that can be chosen for computers, with scripts of this language.
fn all(language: Language) -> Vec<Recipe> {
    let mut recipes = Recipe::all(Platform::Desktop);
    for recipe in &mut recipes {
        if recipe.game != Game::Empty {
            recipe.language = language;
        }
    }
    recipes
}

fn recipe(kind: Kind, game: Game, language: Language) -> Recipe {
    let mut recipe = Recipe::new("Test", kind, game);
    recipe.language = language;
    recipe
}

/// Long tests are split into so many, which run at the same time.
const PARTS: usize = 6;

/// What one part of a long test has to do. Neighbors are alike and take as long, so
/// each part gets some of all.
fn share<T>(all: Vec<T>, part: usize) -> impl Iterator<Item = T> {
    all.into_iter().skip(part).step_by(PARTS)
}

/// C# is only checked where the .NET SDK is.
fn can_check(language: Language) -> bool {
    let can = language != Language::CSharp || real_script::dotnet::can_compile();
    if !can {
        println!("C# is not checked, because the .NET SDK is missing");
    }
    can
}

/// Tests in one language, in a module of their own.
macro_rules! in_language {
    ($module:ident, $language:ident, $($test:ident),*) => {
        mod $module {
            use super::{can_check, Language};

            $(#[test]
            fn $test() {
                if can_check(Language::$language) {
                    super::$test(Language::$language);
                }
            })*
        }
    };
}

/// The same for long tests, each in as many parts as [`PARTS`] says.
macro_rules! in_parts {
    ($module:ident, $language:ident, $($test:ident),* $(,)?) => {
        mod $module {
            $(mod $test {
                use super::super::{can_check, Language, PARTS};

                fn part(part: usize) {
                    const { assert!(PARTS == 6, "there is a test for each part") };
                    if can_check(Language::$language) {
                        super::super::$test(Language::$language, part);
                    }
                }

                #[test]
                fn part_1() {
                    part(0);
                }
                #[test]
                fn part_2() {
                    part(1);
                }
                #[test]
                fn part_3() {
                    part(2);
                }
                #[test]
                fn part_4() {
                    part(3);
                }
                #[test]
                fn part_5() {
                    part(4);
                }
                #[test]
                fn part_6() {
                    part(5);
                }
            })*
        }
    };
}

macro_rules! in_every_language {
    ($($test:ident),* $(,)?) => {
        in_language!(lua, Lua, $($test),*);
        in_language!(javascript, JavaScript, $($test),*);
        in_language!(csharp, CSharp, $($test),*);
    };
}

in_parts!(
    lua_long,
    Lua,
    every_project_runs_and_its_player_can_be_moved,
    every_project_for_phones_runs_too,
    planes_take_off_and_come_back_after_a_crash,
    players_jump_where_there_is_gravity,
);
in_parts!(
    javascript_long,
    JavaScript,
    every_project_runs_and_its_player_can_be_moved,
    every_project_for_phones_runs_too,
    planes_take_off_and_come_back_after_a_crash,
    players_jump_where_there_is_gravity,
    plays_like_lua,
);
in_parts!(
    csharp_long,
    CSharp,
    every_project_runs_and_its_player_can_be_moved,
    every_project_for_phones_runs_too,
    planes_take_off_and_come_back_after_a_crash,
    players_jump_where_there_is_gravity,
    plays_like_lua,
);
in_parts!(
    nodes_long,
    Nodes,
    a_jump_and_run_made_of_nodes_plays_like_the_one_in_lua
);

in_every_language![
    phones_are_played_with_several_fingers,
    karts_roll_and_steer,
    players_choose_their_car,
    shooters_remove_targets,
    crates_are_pushed_until_something_is_in_the_way,
    coins_are_collected,
    a_hybrid_changes_everything_while_it_is_played,
    the_level_of_tiles_can_be_finished,
    a_slime_finds_the_player_behind_a_wall,
];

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

/// Every kind has every game, and nothing is offered twice.
#[test]
fn every_project_is_offered_once() {
    let without_scripts = 2;
    assert_eq!(all(Language::Lua).len(), 56 + without_scripts);
}

fn every_project_runs_and_its_player_can_be_moved(language: Language, part: usize) {
    can_be_played(share(all(language), part));
}

fn every_project_for_phones_runs_too(language: Language, part: usize) {
    can_be_played(share(all(language), part).map(with_touch));
}

#[test]
fn every_finished_game_can_be_copied_and_runs() {
    watch_problems();
    for finished in Finished::ALL {
        let mut recipe = Recipe::of_finished("My copy", finished);
        recipe.platforms = vec![Platform::Web];
        assert_eq!(recipe.problem(), None);
        let (made, _) = whole(&recipe).unwrap();
        assert_eq!(made.name, "My copy");
        assert_eq!(made.platforms, [Platform::Web]);
        assert_eq!(made.two_d, recipe.two_d(), "{}", recipe.slug());
        let mut app = game(&recipe);
        run(&mut app, 60);
        no_problems(&recipe, "after a second");
    }
}

/// The scripts in JavaScript are those in TypeScript without the types, which a test in
/// `real_script` compares. So one project of each game is enough here.
#[test]
fn every_game_runs_in_typescript() {
    let mut recipes = all(Language::TypeScript);
    recipes.dedup_by_key(|recipe| (recipe.kind, recipe.game));
    can_be_played(recipes);
}

fn can_be_played(recipes: impl IntoIterator<Item = Recipe>) {
    watch_problems();
    for recipe in recipes {
        let mut app = game(&recipe);
        run(&mut app, 90);
        no_problems(&recipe, "while standing still");
        if recipe.game == Game::Empty {
            continue;
        }
        let before = player(&mut app);
        // A kart only turns, and a sidescroller does not go into the picture.
        let key = match (recipe.game, recipe.angle) {
            (Game::Kart | Game::Flying, _) => KeyCode::KeyW,
            _ => KeyCode::KeyD,
        };
        // A plane needs a moment to get going.
        hold(
            &mut app,
            key,
            if recipe.game == Game::Flying { 90 } else { 45 },
        );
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

/// Every object with its place, and every text, after pressing a bit of everything.
fn seen_while_playing(recipe: &Recipe) -> Vec<String> {
    let mut app = game(recipe);
    run(&mut app, 30);
    let mut seen = Vec::new();
    for key in [
        KeyCode::KeyD,
        KeyCode::Space,
        KeyCode::KeyV,
        KeyCode::KeyL,
        KeyCode::KeyW,
        KeyCode::KeyC,
        KeyCode::Enter,
        KeyCode::KeyR,
    ] {
        hold(&mut app, key, 14);
        for button in [MouseButton::Left, MouseButton::Right] {
            app.world.resource_mut::<Input>().set_mouse(button, true);
            run(&mut app, 2);
            app.world.resource_mut::<Input>().set_mouse(button, false);
            run(&mut app, 1);
        }
        let world = &mut app.world;
        let mut all = world.query::<(&Name, &Transform, Option<&real_ui::UiText>)>();
        let mut now: Vec<String> = all
            .iter(world)
            .map(|(name, at, text)| {
                // Not all languages count with the same accuracy.
                let place = (at.translation * 10.0).round() / 10.0 + Vec3::ZERO;
                let text = text.map(|text| text.text.as_str()).unwrap_or_default();
                format!("{key:?} {} {place} {text}", name.as_str())
            })
            .collect();
        now.sort();
        seen.extend(now);
    }
    no_problems(recipe, "while comparing");
    seen
}

fn plays_like_lua(language: Language, part: usize) {
    /// What the projects in Lua show, for all languages that are compared with it.
    static LUA: Remembered<String, Vec<String>> = Remembered::new();
    watch_problems();
    remember_between_games();
    for other in share(all(language), part) {
        let mut lua = other.clone();
        lua.language = Language::Lua;
        let wanted = LUA.get(lua.slug(), || seen_while_playing(&lua));
        let found = seen_while_playing(&other);
        let differ: Vec<_> = wanted.iter().zip(&found).filter(|(a, b)| a != b).collect();
        assert!(
            differ.is_empty() && wanted.len() == found.len(),
            "{}: {} of {} differ, such as {:#?}",
            other.slug(),
            differ.len(),
            wanted.len(),
            &differ[..differ.len().min(6)]
        );
    }
}

fn a_jump_and_run_made_of_nodes_plays_like_the_one_in_lua(language: Language, part: usize) {
    watch_problems();
    let mut recipes = Recipe::all(Platform::Desktop);
    recipes.retain(|recipe| Language::Nodes.problem(recipe.game).is_none());
    // From the side in 2D, first person, from three angles, and those with both.
    assert_eq!(recipes.len(), 8);
    let phones = recipes.clone().into_iter().map(with_touch);
    recipes.extend(phones);
    for lua in share(recipes, part) {
        let mut nodes = lua.clone();
        nodes.language = language;
        for (name, _) in texts(&nodes).unwrap() {
            assert!(!name.ends_with(".lua"), "{name}");
        }
        let play = |recipe: &Recipe| {
            let mut app = game(recipe);
            run(&mut app, 60);
            let mut seen = vec![player(&mut app), places(&mut app, "Camera")[0]];
            hold(&mut app, KeyCode::KeyD, 40);
            seen.push(player(&mut app));
            hold(&mut app, KeyCode::Space, 14);
            seen.extend([player(&mut app), places(&mut app, "Camera")[0]]);
            // To the other camera and back, where there are two.
            for _ in 0..2 {
                hold(&mut app, KeyCode::KeyV, 2);
                // Cameras catch up in their own time.
                run(&mut app, 150);
                seen.push(places(&mut app, "Camera")[0]);
                seen.push(places(&mut app, "Body").first().map_or(Vec3::ZERO, |_| {
                    let world = &mut app.world;
                    let mut all = world.query::<(&Name, &Transform)>();
                    let mut all = all.iter(world);
                    all.find(|(name, _)| name.as_str() == "Body")
                        .unwrap()
                        .1
                        .scale
                }));
            }
            run(&mut app, 60);
            // One coin is right where the player is.
            let coin = places(&mut app, "Coin")[0];
            let world = &mut app.world;
            let mut all = world.query::<(&Name, &mut Transform)>();
            let mut all = all.iter_mut(world);
            let (_, mut at) = all.find(|(name, _)| name.as_str() == "Player").unwrap();
            at.translation = coin;
            run(&mut app, 30);
            assert_eq!(places(&mut app, "Coin").len(), 3, "{}", recipe.slug());
            // Off the edge and back to the start.
            let world = &mut app.world;
            let mut all = world.query::<(&Name, &mut Transform)>();
            let mut all = all.iter_mut(world);
            let (_, mut at) = all.find(|(name, _)| name.as_str() == "Player").unwrap();
            at.translation.y = -30.0;
            run(&mut app, 90);
            seen.push(player(&mut app));
            no_problems(recipe, "while playing");
            seen
        };
        let (first, second) = (play(&lua), play(&nodes));
        for (step, (a, b)) in first.iter().zip(&second).enumerate() {
            let slug = lua.slug();
            assert!(
                a.distance(*b) < 0.05,
                "{slug}, {step}: {a} in Lua, {b} with nodes"
            );
        }
    }
}

/// At the bottom of the pond between the bends of the karts' road.
const POND: Vec3 = Vec3::new(-7.0, -1.9, -4.0);
/// As high as a car stands at its shore, with its roof above the water.
const SHALLOW: Vec3 = Vec3::new(-5.0, -1.3, -3.0);
/// Where its nose hangs on the shore, with only its tail under water.
const SHORE: Vec3 = Vec3::new(-2.7, -0.7, -7.2);

fn karts_roll_and_steer(language: Language) {
    watch_problems();
    let turned = |app: &mut App, wanted: &str| {
        let world = &mut app.world;
        // Parked cars have the same parts.
        let players = |mut part: Entity| {
            while let Some(parent) = world.get::<ChildOf>(part) {
                part = parent.parent();
            }
            world
                .get::<Name>(part)
                .is_some_and(|name| name.as_str() == "Player")
        };
        let mut named = world.try_query::<(Entity, &Name, &Transform)>().unwrap();
        let (.., part) = named
            .iter(world)
            .find(|(part, name, _)| name.as_str() == wanted && players(*part))
            .unwrap_or_else(|| panic!("no {wanted}"));
        part.rotation
    };
    let parts = [
        "Front left wheel",
        "Front right wheel",
        "Back left wheel",
        "Back right wheel",
        "Steering wheel",
    ];
    for recipe in all(language) {
        if recipe.game != Game::Kart {
            continue;
        }
        let slug = recipe.slug();
        let mut app = game(&recipe);
        run(&mut app, 60);
        let still = parts.map(|part| turned(&mut app, part));
        app.world
            .resource_mut::<Input>()
            .set_key(KeyCode::KeyW, true);
        run(&mut app, 7);
        for (part, still) in parts.into_iter().zip(still).take(4) {
            let by = turned(&mut app, part).angle_between(still);
            assert!(by > 0.05, "{slug}: {part} rolled {by}");
        }
        app.world
            .resource_mut::<Input>()
            .set_key(KeyCode::KeyA, true);
        run(&mut app, 40);
        // Both keys at once count 0.7 each, like every slanted direction.
        let hands = turned(&mut app, "Steering wheel").angle_between(still[4]);
        assert!(hands > 0.2, "{slug}: the steering wheel turned {hands}");
        // Where the axles look, seen from above: only those in front turn left.
        for (part, still) in parts.into_iter().zip(still).take(4) {
            let axle = (turned(&mut app, part) * Vec3::X).angle_between(still * Vec3::X);
            let front = part.starts_with("Front");
            assert_eq!(axle > 0.08, front, "{slug}: {part} steers {axle}");
        }
        if recipe.kind == Kind::ThreeD {
            // A car in the pond is back on land soon, near where it was.
            for (water, up) in [(POND, 0.0), (SHALLOW, 0.0), (SHORE, 0.7)] {
                let mut app = game(&recipe);
                run(&mut app, 120);
                let land = player(&mut app);
                let put = |app: &mut App| {
                    let mut all = app.world.query::<(&Name, &mut Transform)>();
                    let mut all = all.iter_mut(&mut app.world);
                    let (_, mut at) = all.find(|(name, _)| name.as_str() == "Player").unwrap();
                    at.translation = water;
                    at.rotation = Quat::from_rotation_x(up);
                };
                put(&mut app);
                // Held there, as a car on the slope of the shore stands.
                for _ in 0..150 {
                    run(&mut app, 1);
                    if player(&mut app).distance(water) < 2.0 {
                        put(&mut app);
                    }
                }
                let back = player(&mut app);
                assert!(back.distance(land) < 1.0, "{slug}: {back}, not {land}");
            }
        }
        no_problems(&recipe, "while steering");
    }
}

fn planes_take_off_and_come_back_after_a_crash(language: Language, part: usize) {
    watch_problems();
    let mut recipes = all(language);
    recipes.retain(|recipe| recipe.game == Game::Flying);
    let flights = recipes
        .iter()
        .flat_map(|recipe| (0..4).map(move |changes| (recipe, changes)));
    for (recipe, changes) in share(flights.collect(), part) {
        let slug = recipe.slug();
        let mut app = game(recipe);
        run(&mut app, 30);
        for _ in 0..changes {
            hold(&mut app, KeyCode::KeyC, 2);
            run(&mut app, 60);
        }
        let start = player(&mut app);
        let key = |app: &mut App, key, on| app.world.resource_mut::<Input>().set_key(key, on);
        key(&mut app, KeyCode::KeyW, true);
        run(&mut app, 170);
        assert!(player(&mut app).y - start.y < 1.5, "{slug}: flies alone");
        key(&mut app, KeyCode::ArrowUp, true);
        run(&mut app, 130);
        let up = player(&mut app).y - start.y;
        assert!(up > 8.0, "{slug} {changes}: only {up} m high");
        // Straight down into the sea or the ground, and home again.
        key(&mut app, KeyCode::ArrowUp, false);
        key(&mut app, KeyCode::KeyW, false);
        key(&mut app, KeyCode::ArrowDown, true);
        run(&mut app, 420);
        // A loop may come first, when it is held for so long in 2D.
        for _ in 0..60 {
            if player(&mut app).distance(start) > 3.0 {
                run(&mut app, 20);
            }
        }
        key(&mut app, KeyCode::ArrowDown, false);
        no_problems(recipe, "while crashing");
        let far = player(&mut app).distance(start);
        assert!(far < 3.0, "{slug} {changes}: {far} m from home");
        no_problems(recipe, "while flying");
    }
}

fn players_choose_their_car(language: Language) {
    use real_engine::input::TouchPhase;
    use real_ui::UiState;
    watch_problems();
    let find = |app: &mut App, name: &str| {
        let world = &mut app.world;
        let mut named = world.query::<(Entity, &Name)>();
        let found = named.iter(world).find(|(_, it)| it.as_str() == name);
        found.unwrap_or_else(|| panic!("no {name}")).0
    };
    for recipe in all(language) {
        if recipe.game != Game::Kart {
            continue;
        }
        let slug = recipe.slug();
        let mut app = game(&recipe);
        let mut far = Vec::new();
        for (kind, choice) in [(CarKind::Sports, "Sports"), (CarKind::Van, "Van")] {
            hold(&mut app, KeyCode::KeyC, 2);
            // It comes to a stop first.
            run(&mut app, 100);
            let before = player(&mut app);
            hold(&mut app, KeyCode::KeyW, 20);
            let moved = player(&mut app).distance(before);
            assert!(moved < 0.3, "{slug}: drives while choosing, {moved}");
            for button in [choice, "Color 6", "Drive"] {
                let button = find(&mut app, button);
                let at = app.world.resource::<UiState>().area(button);
                let at = at.expect("the button is shown").center();
                for phase in [TouchPhase::Started, TouchPhase::Ended] {
                    let mut input = app.world.resource_mut::<Input>();
                    input.set_touch(1, phase, at);
                    run(&mut app, 1);
                }
            }
            let car = find(&mut app, "Car");
            let car = *app.world.get::<Car>(car).unwrap();
            assert_eq!((car.kind, car.length), (kind, Car::of(kind).length));
            assert!(car.color.z > car.color.x * 4.0, "{slug}: not blue");
            let before = player(&mut app);
            hold(&mut app, KeyCode::KeyW, 40);
            far.push(player(&mut app).distance(before));
        }
        assert!(far[0] > far[1] * 1.1, "{slug}: all are as fast, {far:?}");
        no_problems(&recipe, "while choosing a car");
    }
}

/// Steers with one finger on a button while others look, shoot and jump.
fn phones_are_played_with_several_fingers(language: Language) {
    use real_engine::input::TouchPhase;
    use real_ui::UiState;
    watch_problems();
    let put = |app: &mut App, finger: u64, phase: TouchPhase, at: Vec2| {
        app.world
            .resource_mut::<Input>()
            .set_touch(finger, phase, at);
    };
    let button = |app: &mut App, name: &str| -> Option<Vec2> {
        let world = &mut app.world;
        let mut named = world.query::<(Entity, &Name)>();
        let found = named.iter(world).find(|(_, other)| other.as_str() == name);
        let entity = found?.0;
        Some(world.resource::<UiState>().area(entity)?.center())
    };
    let turned = |app: &mut App| {
        let world = &mut app.world;
        let mut cameras = world.query_filtered::<&Transform, With<real_engine::prelude::Camera>>();
        cameras.single(world).unwrap().rotation
    };
    for recipe in all(language) {
        if !matches!(recipe.game, Game::Shooter | Game::Blocks) {
            continue;
        }
        let mut recipe = recipe;
        recipe.platforms = vec![Platform::Desktop, Platform::Web, Platform::Mobile];
        let slug = recipe.slug();
        let mut app = game(&recipe);
        run(&mut app, 30);
        assert_eq!(button(&mut app, "Right"), None, "{slug}: hidden with keys");
        // The first touch brings the buttons.
        put(&mut app, 1, TouchPhase::Started, Vec2::new(700.0, 200.0));
        run(&mut app, 1);
        put(&mut app, 1, TouchPhase::Ended, Vec2::new(700.0, 200.0));
        run(&mut app, 40);
        assert_eq!(button(&mut app, "Help"), None, "{slug}: keys are not shown");

        let before = player(&mut app);
        let right = button(&mut app, "Right").expect("there is a button");
        put(&mut app, 2, TouchPhase::Started, right);
        run(&mut app, 30);
        let looks = button(&mut app, "Crosshair").is_some();
        let rotation = turned(&mut app);
        let made = ["Bullet", "Block"].map(|name| places(&mut app, name).len());
        let start = Vec2::new(760.0, 260.0);
        put(&mut app, 3, TouchPhase::Started, start);
        run(&mut app, 1);
        // Some bullets hit the cover next to the player at once.
        let mut bullets = places(&mut app, "Bullet").len();
        for step in 1..=10 {
            let at = start + Vec2::new(6.0, 3.0) * step as f32;
            put(&mut app, 3, TouchPhase::Moved, at);
            run(&mut app, 1);
            bullets = bullets.max(places(&mut app, "Bullet").len());
        }
        assert!(player(&mut app).distance(before) > 0.9, "{slug}: stands");
        if looks {
            let by = turned(&mut app).angle_between(rotation);
            assert!(by > 0.1, "{slug}: turned {by}");
            // Dragging alone shoots nothing and builds nothing.
            let now = ["Bullet", "Block"].map(|name| places(&mut app, name).len());
            assert_eq!(now, made, "{slug}");
            assert_eq!(bullets, 0, "{slug}");
            let name = match recipe.game {
                Game::Shooter => "Shoot",
                _ => "Build",
            };
            if recipe.first_camera() == Some(Camera::FirstPerson) {
                // Through the eyes: down, where there is ground within reach.
                let at = start + Vec2::new(60.0, 160.0);
                put(&mut app, 3, TouchPhase::Moved, at);
            }
            let place = button(&mut app, name).expect("there is a button");
            put(&mut app, 4, TouchPhase::Started, place);
            run(&mut app, 3);
        }
        let now = ["Bullet", "Block"].map(|name| places(&mut app, name).len());
        if recipe.game == Game::Shooter || looks {
            assert!(now != made || bullets > 0, "{slug}: nothing happened");
        }
        if let Some(view) = button(&mut app, "View") {
            put(&mut app, 5, TouchPhase::Started, view);
            run(&mut app, 3);
            let changed = button(&mut app, "Crosshair").is_some() != looks;
            // From the eyes to behind the player, both views turn.
            assert!(changed || recipe.angle == Some(Angle::Free), "{slug}");
        }
        no_problems(&recipe, "with fingers");
    }
}

fn players_jump_where_there_is_gravity(language: Language, part: usize) {
    watch_problems();
    for recipe in share(all(language), part) {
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

fn shooters_remove_targets(language: Language) {
    watch_problems();
    // The mouse is in the corner of the picture, so only some views aim at a
    // target. All of them must make bullets.
    for recipe in all(language) {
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
    let mut recipe = recipe(Kind::ThreeD, Game::Shooter, language);
    recipe.camera = Some(Camera::FirstPerson);
    recipe.settle();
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

fn crates_are_pushed_until_something_is_in_the_way(language: Language) {
    watch_problems();
    for kind in Kind::ALL {
        let recipe = recipe(kind, Game::Puzzle, language);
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

fn coins_are_collected(language: Language) {
    watch_problems();
    let recipe = recipe(Kind::TwoD, Game::Platformer, language);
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

/// Goes through every look and camera, stands on the same ground in all of them, and
/// runs over all crates.
fn a_hybrid_changes_everything_while_it_is_played(language: Language) {
    watch_problems();
    let chosen = |app: &mut App| {
        let world = &mut app.world;
        let mut texts = world.query::<(&Name, &real_ui::UiText)>();
        let mut texts = texts.iter(world);
        let found = texts.find(|(name, _)| name.as_str() == "Chosen");
        found.unwrap().1.text.clone()
    };
    for kind in Kind::ALL {
        let recipe = recipe(kind, Game::Hybrid, language);
        let mut app = game(&recipe);
        run(&mut app, 60);
        let ground = player(&mut app).y;
        let first = chosen(&mut app);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..6 {
            let before = chosen(&mut app);
            for _ in 0..5 {
                seen.insert(chosen(&mut app));
                hold(&mut app, KeyCode::KeyV, 2);
                run(&mut app, 20);
                let now = player(&mut app).y;
                assert!((now - ground).abs() < 0.15, "{}: {now}", chosen(&mut app));
            }
            hold(&mut app, KeyCode::KeyL, 2);
            assert_ne!(chosen(&mut app), before);
        }
        // Four worlds with five cameras and two flat ones with two.
        assert_eq!(seen.len(), 24, "{seen:?}");
        assert_eq!(chosen(&mut app).split(',').next(), first.split(',').next());

        // Letters belong to all worlds with depth, or to all flat ones.
        let in_letters = |app: &mut App| {
            let on = app.world.resource::<Ascii>().0;
            assert_eq!(chosen(app).contains(", ASCII, "), on, "{}", chosen(app));
            on
        };
        assert!(!in_letters(&mut app));
        hold(&mut app, KeyCode::KeyT, 2);
        assert!(in_letters(&mut app));
        for flat_too in [false, true] {
            for _ in 0..6 {
                hold(&mut app, KeyCode::KeyL, 2);
                let flat = ["2D, ", "Pixel art, "]
                    .iter()
                    .any(|look| chosen(&mut app).starts_with(look));
                let expected = flat_too || flat == (kind == Kind::TwoD);
                assert_eq!(in_letters(&mut app), expected, "{}", chosen(&mut app));
            }
            // Now in the other kind of world.
            if !flat_too {
                let wanted = if kind == Kind::TwoD { "3D, " } else { "2D, " };
                while !chosen(&mut app).starts_with(wanted) {
                    hold(&mut app, KeyCode::KeyL, 2);
                }
                hold(&mut app, KeyCode::KeyT, 2);
            }
        }
        // The button says it too.
        let button = |app: &mut App| {
            let mut all = app.world.query::<(&Name, &real_ui::UiToggle)>();
            let mut all = all.iter(&app.world);
            all.find(|(name, _)| name.as_str() == "ASCII").unwrap().1.on
        };
        assert!(button(&mut app));
        hold(&mut app, KeyCode::KeyT, 2);
        assert!(!button(&mut app) && !in_letters(&mut app));

        // From the side in a flat world: back from the water, which has no bottom there.
        while !chosen(&mut app).starts_with("2D, ") {
            hold(&mut app, KeyCode::KeyL, 2);
        }
        while !chosen(&mut app).ends_with("Side") {
            hold(&mut app, KeyCode::KeyV, 2);
        }
        let world = &mut app.world;
        let mut all = world.query::<(&Name, &mut Transform)>();
        let mut all = all.iter_mut(world);
        let (_, mut at) = all.find(|(name, _)| name.as_str() == "Player").unwrap();
        at.translation = Vec3::new(10.6, 0.0, 3.0);
        run(&mut app, 150);
        let now = player(&mut app);
        assert!(now.x < 0.0 && now.y > 0.0, "stays in the water at {now}");
        // Over all the crates, in a flat world and in the other one.
        if kind == Kind::ThreeD {
            hold(&mut app, KeyCode::KeyL, 2);
            hold(&mut app, KeyCode::KeyL, 2);
        }
        app.world
            .resource_mut::<Input>()
            .set_key(KeyCode::KeyD, true);
        let mut farthest = 0.0_f32;
        for frame in 0..700 {
            let jump = frame % 20 < 10;
            app.world
                .resource_mut::<Input>()
                .set_key(KeyCode::Space, jump);
            run(&mut app, 1);
            farthest = farthest.max(player(&mut app).x);
        }
        assert!(farthest > 38.0, "comes only to {farthest}");
        assert!(places(&mut app, "Coin").len() < 6);
        no_problems(&recipe, "while changing");
    }
}

/// Runs through the whole level of tiles, without getting stuck anywhere.
fn the_level_of_tiles_can_be_finished(language: Language) {
    watch_problems();
    let recipe = recipe(Kind::TwoD, Game::Platformer, language);
    let mut app = game(&recipe);
    run(&mut app, 30);
    let mut frames = 0;
    loop {
        let coins = places(&mut app, "Coin");
        if coins.is_empty() {
            break;
        }
        let at = player(&mut app);
        let (right, jumps) = super::games::platformer::keys_at(at.x, &coins);
        let mut input = app.world.resource_mut::<Input>();
        input.set_key(KeyCode::KeyD, right);
        input.set_key(KeyCode::Space, jumps);
        run(&mut app, 1);
        frames += 1;
        assert!(frames < 900, "stuck at {at}");
        assert!(at.y > -1.0, "fell at {at}");
    }
    no_problems(&recipe, "while running through");
}

fn a_slime_finds_the_player_behind_a_wall(language: Language) {
    for kind in Kind::ALL {
        let recipe = recipe(kind, Game::Adventure, language);
        let mut app = game(&recipe);
        // The test is faster than any game, so it waits for the ground.
        let run = |app: &mut App, frames: u32| {
            for _ in 0..frames {
                run(app, 1);
                app.world.resource_mut::<real_nav::Nav>().finish();
            }
        };
        run(&mut app, 30);
        let flat = kind == Kind::TwoD;
        let on_floor = |x: f32, away: f32| match flat {
            true => Vec3::new(x, away, 0.5),
            false => Vec3::new(x, 1.0, -away),
        };
        let slime = |app: &mut App| places(app, "Slime")[0];
        let (home, beginning) = (slime(&mut app), player(&mut app));
        let put = |app: &mut App, place: Vec3| {
            let mut all = app.world.query::<(Entity, &Name)>();
            let found = all.iter(&app.world);
            let found = found.filter(|(_, name)| name.as_str() == "Player");
            let entity = found.map(|(entity, _)| entity).next().unwrap();
            app.world.get_mut::<Transform>(entity).unwrap().translation = place;
        };
        // It sees someone, who then hides behind the wall beside the door.
        put(&mut app, on_floor(8.0, -1.0));
        run(&mut app, 10);
        put(&mut app, on_floor(0.0, 6.0));
        run(&mut app, 330);
        let caught = player(&mut app);
        assert!(caught.distance(beginning) < 0.5, "{kind:?}: {caught}");
        // Then it goes home and sleeps.
        run(&mut app, 400);
        let slept = slime(&mut app);
        assert!(slept.distance(home) < 0.8, "{kind:?}: {slept}");
        no_problems(&recipe, "with a slime");
    }
}

#[test]
fn every_script_belongs_to_a_project() {
    let mut used = std::collections::BTreeSet::new();
    for recipe in Recipe::all(Platform::Mobile) {
        for (name, _) in texts(&recipe).unwrap() {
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
    assert!(texts(&recipe).is_err());
    recipe.settle();
    assert_eq!(recipe.angle, Some(Angle::Free));
    assert!(texts(&recipe).is_ok());

    // First person has no angle, and going back to third person gets one.
    recipe.camera = Some(Camera::FirstPerson);
    recipe.settle();
    assert_eq!(recipe.angle, None);
    recipe.camera = Some(Camera::Both);
    recipe.settle();
    assert_eq!(recipe.angle, Some(Angle::Free));
    assert_eq!(recipe.first_camera(), Some(Camera::ThirdPerson));

    recipe.kind = Kind::TwoD;
    recipe.settle();
    assert_eq!((recipe.camera, recipe.angle), (None, Some(Angle::TopDown)));

    // The room is only there in 3D.
    let mut room = Recipe::new("Test", Kind::ThreeD, Game::Room);
    assert!(texts(&room).is_ok());
    room.kind = Kind::TwoD;
    assert!(texts(&room).is_err());
    room.settle();
    assert_eq!(room.game, Game::Platformer);
    assert!(texts(&room).is_ok());
}

/// Games with both cameras start with the one that was chosen, and V changes to the
/// other one and back.
#[test]
fn games_with_both_cameras_start_with_the_chosen_one() {
    watch_problems();
    for language in [Language::Lua, Language::JavaScript, Language::Nodes] {
        for camera in Camera::ONES {
            let mut recipe = recipe(Kind::ThreeD, Game::Platformer, language);
            assert_eq!(recipe.camera, Some(Camera::Both));
            recipe.default_camera = Some(camera);
            let mut app = game(&recipe);
            let far = |app: &mut App| places(app, "Camera")[0].distance(player(app));
            let mut seen = Vec::new();
            for _ in 0..3 {
                run(&mut app, 40);
                seen.push(far(&mut app) < 1.0);
                hold(&mut app, KeyCode::KeyV, 1);
            }
            let first = camera == Camera::FirstPerson;
            assert_eq!(seen, [first, !first, first], "{language:?} {camera:?}");
            no_problems(&recipe, "while changing the camera");
        }
    }
}

/// New projects bring exactly the actions that their scripts ask for, with keys that never
/// do two things at once.
#[test]
fn the_actions_of_every_project_are_fine() {
    use real_input::{Actions, InputConfig};
    let languages = [Language::Lua, Language::TypeScript, Language::CSharp];
    let mut seen = std::collections::BTreeSet::new();
    for recipe in languages.into_iter().flat_map(all) {
        let slug = recipe.slug();
        let files = texts(&recipe).unwrap();
        let Some((_, text)) = files.iter().find(|(name, _)| name == super::input::FILE) else {
            assert_eq!(recipe.game, Game::Empty, "{slug} has no actions");
            continue;
        };
        let config = InputConfig::read(text).unwrap();
        assert_eq!(config.conflicts(), [], "{slug}");
        let actions = Actions::new(config.clone());
        assert!(
            actions.problems().is_empty(),
            "{slug}: {:?}",
            actions.problems()
        );
        let all = config.maps.iter().flat_map(|map| &map.actions);
        seen.extend(all.map(|action| action.name.clone()));
    }
    for name in [
        "Move", "Look", "Dive", "Ride", "Take", "Steer", "Yaw", "ASCII", "Submit",
    ] {
        assert!(seen.contains(name), "nobody has {name}");
    }
}
