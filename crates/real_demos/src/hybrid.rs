//! The project in `games/hybrid`: a course of crates that can be seen in 3D, low
//! poly, 2D, as pixel art, as letters and as pictures in a 3D world, from every side.
//! Its files are built into the program, so it also runs in a browser. They are
//! written by `games/tools/hybrid/build.py`, and so is the list of them here.

use real_engine::prelude::*;

macro_rules! project {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../../games/hybrid/", $name)).as_slice())),*]
    };
}

const FILES: &[(&str, &[u8])] = project![
    "images/barrel.png",
    "images/barrel_normal.png",
    "images/barrel_pixel.png",
    "images/barrel_pixel_normal.png",
    "images/block_above.png",
    "images/block_above_normal.png",
    "images/block_above_pixel.png",
    "images/block_above_pixel_normal.png",
    "images/blossom.png",
    "images/blossom_above.png",
    "images/blossom_above_normal.png",
    "images/blossom_above_pixel.png",
    "images/blossom_above_pixel_normal.png",
    "images/blossom_normal.png",
    "images/blossom_pixel.png",
    "images/blossom_pixel_normal.png",
    "images/brick.png",
    "images/brick_normal.png",
    "images/brick_pixel.png",
    "images/brick_pixel_normal.png",
    "images/bush.png",
    "images/bush_above.png",
    "images/bush_above_normal.png",
    "images/bush_above_pixel.png",
    "images/bush_above_pixel_normal.png",
    "images/bush_normal.png",
    "images/bush_pixel.png",
    "images/bush_pixel_normal.png",
    "images/chest.png",
    "images/chest_normal.png",
    "images/chest_pixel.png",
    "images/chest_pixel_normal.png",
    "images/cloud.png",
    "images/cloud_normal.png",
    "images/cloud_pixel.png",
    "images/cloud_pixel_normal.png",
    "images/coin.png",
    "images/coin_normal.png",
    "images/coin_pixel.png",
    "images/coin_pixel_normal.png",
    "images/fir.png",
    "images/fir_above.png",
    "images/fir_above_normal.png",
    "images/fir_above_pixel.png",
    "images/fir_above_pixel_normal.png",
    "images/fir_normal.png",
    "images/fir_pixel.png",
    "images/fir_pixel_normal.png",
    "images/hero.png",
    "images/hero_normal.png",
    "images/hero_pixel.png",
    "images/hero_pixel_normal.png",
    "images/isle.png",
    "images/isle_normal.png",
    "images/isle_pixel.png",
    "images/isle_pixel_normal.png",
    "images/rock.png",
    "images/rock_normal.png",
    "images/rock_pixel.png",
    "images/rock_pixel_normal.png",
    "images/ruin.png",
    "images/ruin_normal.png",
    "images/ruin_pixel.png",
    "images/ruin_pixel_normal.png",
    "images/tree.png",
    "images/tree_above.png",
    "images/tree_above_normal.png",
    "images/tree_above_pixel.png",
    "images/tree_above_pixel_normal.png",
    "images/tree_normal.png",
    "images/tree_pixel.png",
    "images/tree_pixel_normal.png",
    "images/walker.png",
    "images/walker_normal.png",
    "images/walker_pixel.png",
    "images/walker_pixel_normal.png",
    "levels/above.tilemap.ron",
    "levels/side.tilemap.ron",
    "materials/hill.material.ron",
    "materials/lake.material.ron",
    "materials/land.material.ron",
    "materials/meadow.material.ron",
    "materials/sand.material.ron",
    "project.ron",
    "scenes/main.scene.ron",
    "scripts/controls.lua",
    "scripts/counter.lua",
    "scripts/first_person.lua",
    "scripts/follow.lua",
    "scripts/hybrid.lua",
    "scripts/interface.lua",
    "scripts/orbit.lua",
    "scripts/pause.lua",
    "scripts/pickup.lua",
    "scripts/touch.lua",
    "scripts/walk.lua",
    "sounds/music.ogg",
    "terrain/hybrid.terrain",
    "tiles/haze.png",
    "tiles/island.png",
    "tiles/island.tileset.ron",
    "tiles/island_normal.png",
    "tiles/island_pixel.png",
    "tiles/meadow.png",
    "tiles/meadow.tileset.ron",
    "tiles/meadow_normal.png",
    "tiles/meadow_pixel.png",
];

pub fn game(app: &mut App) {
    let files = FILES
        .iter()
        .map(|(name, bytes)| (name.to_string(), bytes.to_vec()));
    real_runtime::add_files(app, files.collect()).expect("the project is complete");
}

/// Seconds that each look is shown at first.
const LOOK: f32 = 2.0;
/// How many looks there are.
const LOOKS: f32 = 7.0;

/// Shows the world in every look, makes a pause, and then collects the coins.
pub fn bot(world: &mut World, time: f32) {
    // A short pause in between.
    let after = time - LOOK * LOOKS;
    if after > 1.5 {
        return collect(world, time);
    }
    let mut input = world.resource_mut::<Input>();
    input.set_key(
        KeyCode::KeyL,
        (LOOK..LOOK * LOOKS + 0.1).contains(&time) && time % LOOK < 0.1,
    );
    let turns = [0.3, 1.2].iter().any(|at| (*at..at + 0.1).contains(&after));
    input.set_key(KeyCode::KeyP, turns);
}

/// Jumps from coin to coin, wherever the camera is.
fn collect(world: &mut World, time: f32) {
    let mut places = world.query::<(&Name, &GlobalTransform)>();
    let mut find = |wanted: &str| {
        let mut places = places.iter(world);
        places.find_map(|(name, place)| (name.as_str() == wanted).then_some(place.0))
    };
    let (Some(player), Some(camera)) = (find("Player"), find("Camera")) else {
        return;
    };
    let player = player.w_axis.truncate();
    let coin = places
        .iter(world)
        .filter(|(name, _)| name.as_str() == "Coin")
        .map(|(_, place)| place.0.w_axis.truncate() - player)
        .min_by(|a, b| a.length().total_cmp(&b.length()));
    // To the side and ahead as the camera sees it, the way the player walks.
    let flat = |way: Vec4| (way.truncate() * Vec3::new(1.0, 0.0, 1.0)).normalize_or_zero();
    let mut ahead = -camera.z_axis;
    if ahead.y.abs() > 0.95 {
        ahead = camera.y_axis;
    }
    let way = coin.map_or(Vec3::ZERO, |way| {
        (way * Vec3::new(1.0, 0.0, 1.0)).clamp_length_max(1.0)
    });
    let mut input = world.resource_mut::<Input>();
    input.set_pad_axis(GamepadAxis::LeftStickX, way.dot(flat(camera.x_axis)));
    input.set_pad_axis(GamepadAxis::LeftStickY, way.dot(flat(ahead)));
    input.set_key(KeyCode::Space, coin.is_some() && time.fract() % 0.25 < 0.12);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_coin_shows_another_look_until_the_end() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        game(&mut app);
        let mut seen = std::collections::BTreeSet::new();
        let won = crate::play(&mut app, collect, 90.0, |app| {
            let mut elements = app
                .world
                .query::<(&Name, &real_ui::UiElement, Option<&real_ui::UiText>)>();
            let mut won = false;
            for (name, element, text) in elements.iter(&app.world) {
                match (name.as_str(), text) {
                    ("Chosen", Some(text)) => {
                        let look = text.text.split(',').next().unwrap_or_default();
                        seen.insert(look.to_string());
                    }
                    ("Won", _) => won = element.visible,
                    _ => {}
                }
            }
            won && seen.len() as f32 == LOOKS
        });
        assert!(won, "only saw {seen:?}");
    }
}
