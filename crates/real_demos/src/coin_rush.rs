//! The project in `games/coin_rush`, which is made of scenes and Lua scripts
//! only. Its files are built into the program, so it also runs in a browser.

use real_engine::prelude::*;
use real_physics::CharacterState;

macro_rules! project {
    ($($name:literal),* $(,)?) => {
        [$(($name, include_bytes!(concat!("../../../games/coin_rush/", $name)).as_slice())),*]
    };
}

const FILES: [(&str, &[u8]); 15] = project![
    "project.ron",
    "scenes/main.scene.ron",
    "prefabs/coin.prefab.ron",
    "materials/gold.material.ron",
    "materials/chaser.material.ron",
    "materials/floor.material.ron",
    "materials/stone.material.ron",
    "models/hero.glb",
    "models/tree.glb",
    "scripts/game.lua",
    "scripts/player.lua",
    "scripts/coin.lua",
    "scripts/camera.lua",
    "scripts/chaser.lua",
    "scripts/interface.lua",
];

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
