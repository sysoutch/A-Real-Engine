//! The project in `games/coin_rush`, which is made of scenes and Lua scripts
//! only. Its files are built into the program, so it also runs in a browser.

use real_engine::prelude::*;
use real_physics::CharacterState;

macro_rules! project {
    ($folder:literal: $($name:literal),* $(,)?) => {
        [$(($name, include_bytes!(concat!("../../../games/", $folder, "/", $name)).as_slice())),*]
    };
}

const FILES: [(&str, &[u8]); 42] = project!["coin_rush":
    "project.ron",
    "scenes/main.scene.ron",
    "prefabs/coin.prefab.ron",
    "materials/floor.material.ron",
    "materials/grass.material.ron",
    "materials/sand.material.ron",
    "materials/water.material.ron",
    "materials/hill.material.ron",
    "materials/bush.material.ron",
    "materials/shore.material.ron",
    "images/island.png",
    "models/hero.glb",
    "models/hero_low.glb",
    "models/coin.glb",
    "models/coin_low.glb",
    "models/chaser.glb",
    "models/chaser_low.glb",
    "models/chaser_face.glb",
    "models/chaser_face_low.glb",
    "models/block_flat.glb",
    "models/block_flat_low.glb",
    "models/block_tall.glb",
    "models/block_tall_low.glb",
    "models/pine.glb",
    "models/pine_low.glb",
    "models/rock.glb",
    "models/rock_low.glb",
    "models/tree.glb",
    "models/tree_low.glb",
    "models/tree_gold.glb",
    "models/tree_gold_low.glb",
    "models/beach.glb",
    "models/shore.glb",
    "models/jetty.glb",
    "models/jetty_low.glb",
    "fonts/title.ttf",
    "scripts/game.lua",
    "scripts/player.lua",
    "scripts/coin.lua",
    "scripts/camera.lua",
    "scripts/chaser.lua",
    "scripts/interface.lua",
];

/// What is different in the version with JavaScript and TypeScript.
const JAVASCRIPT: [(&str, &[u8]); 9] = project!["coin_rush_javascript":
    "project.ron",
    "scenes/main.scene.ron",
    "prefabs/coin.prefab.ron",
    "scripts/game.js",
    "scripts/player.js",
    "scripts/coin.ts",
    "scripts/camera.js",
    "scripts/chaser.js",
    "scripts/interface.js",
];

/// The same game with its scripts in JavaScript and TypeScript, from
/// `games/coin_rush_javascript`.
pub fn game_in_javascript(app: &mut App) {
    let same = FILES.into_iter().filter(|(name, _)| {
        let other = JAVASCRIPT.iter().any(|(other, _)| other == name);
        !other && !name.ends_with(".lua")
    });
    let files = same.chain(JAVASCRIPT);
    let files = files.map(|(name, bytes)| (name.to_string(), bytes.to_vec()));
    real_runtime::add_files(app, files.collect()).expect("the project is complete");
}

pub fn game(app: &mut App) {
    let files = FILES.map(|(name, bytes)| (name.to_string(), bytes.to_vec()));
    real_runtime::add_files(app, files.into()).expect("the project is complete");
}

fn places(world: &mut World, wanted: &str) -> Vec<Vec3> {
    world
        .query::<(&Name, &Transform)>()
        .iter(world)
        .filter(|(name, _)| name.as_str() == wanted)
        .map(|(_, transform)| transform.translation)
        .collect()
}

/// Walks to the closest coin and jumps where it is needed. In menus, it presses
/// the first button.
pub fn bot(world: &mut World, time: f32) {
    // One press chooses the button, and the next one uses it.
    let enter = time > 1.0 && ((time * 5.0) as u32).is_multiple_of(2);
    world.resource_mut::<Input>().set_key(KeyCode::Enter, enter);
    let Some(&player) = places(world, "Player").first() else {
        return;
    };
    let flat = |place: Vec3| Vec2::new(place.x, place.z);
    let coins = places(world, "Coin");
    let closest = coins.iter().min_by(|a, b| {
        let distance = |coin: &Vec3| flat(*coin).distance(flat(player));
        distance(a).total_cmp(&distance(b))
    });
    let way = closest.map_or(Vec2::ZERO, |coin| flat(*coin) - flat(player));
    let high = closest.is_some_and(|coin| coin.y > player.y + 0.8);
    let grounded = world
        .query::<&CharacterState>()
        .iter(world)
        .any(|state| state.grounded);

    let mut input = world.resource_mut::<Input>();
    let jumping = input.key(KeyCode::Space);
    let jump = if grounded {
        high && way.length() < 3.4 && !jumping
    } else {
        jumping
    };
    input.set_key(KeyCode::Space, jump);
    input.set_key(KeyCode::KeyD, way.x > 0.15);
    input.set_key(KeyCode::KeyA, way.x < -0.15);
    input.set_key(KeyCode::KeyS, way.y > 0.15);
    input.set_key(KeyCode::KeyW, way.y < -0.15);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_coins_can_be_collected_and_the_next_round_starts() {
        can_be_won(game);
    }

    #[test]
    fn the_javascript_version_can_be_won_too() {
        can_be_won(game_in_javascript);
    }

    /// The same game with its scripts in C#.
    #[test]
    fn the_csharp_version_can_be_won_too() {
        if !real_script::dotnet::can_compile() {
            return eprintln!("skipped, because there is no .NET SDK");
        }
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../games/coin_rush_csharp");
        let project = real_runtime::Project::load(folder.as_ref()).unwrap();
        let files = project.assets().into_iter();
        let mut files: Vec<_> = files
            .map(|(_, name)| (name.clone(), project.read(&name).unwrap()))
            .collect();
        files.push(("project.ron".into(), project.read("project.ron").unwrap()));
        can_be_won(|app| real_runtime::add_files(app, files).unwrap());
    }

    /// Adding a function for scripts without its C# version would be easy to
    /// miss.
    #[test]
    fn csharp_knows_all_functions() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(real_runtime::plugin);
        let text = include_str!("../../real_script/csharp/Api.cs");
        for item in app.world.resource::<real_script::ScriptApi>().items() {
            let name = item.name;
            assert!(text.contains(&format!("\"{name}\"")), "{name} is missing");
        }
    }

    /// Functions work in JavaScript without being listed anywhere, but code
    /// editors need their types.
    #[test]
    fn typescript_knows_the_types_of_all_functions() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(real_runtime::plugin);
        let missing = real_script::without_types(app.world.resource());
        assert!(
            missing.is_empty(),
            "add {missing:?} to crates/real_script/src/js/types.rs"
        );
    }

    fn can_be_won(game: impl FnOnce(&mut App)) {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        game(&mut app);
        let mut fewest = usize::MAX;
        let mut lost_track = 0;
        let mut shown = std::collections::BTreeSet::new();
        let again = crate::play(&mut app, bot, 60.0, |app| {
            let left = places(&mut app.world, "Coin").len();
            lost_track += places(&mut app.world, "Player").is_empty() as u32;
            fewest = fewest.min(left);
            let mut heroes = app.world.query::<&real_animation::Playback>();
            let states = heroes.iter(&app.world).filter_map(|hero| hero.current());
            shown.extend(states.map(String::from));
            fewest == 0 && left == 8
        });
        assert!(again, "{fewest} coins could not be reached");
        assert_eq!(lost_track, 0);
        assert!(shown.iter().eq(["Idle", "Jump", "Move"]), "{shown:?}");
    }
}
