//! The project in `games/three_js`: islands in the sky, written for three.js.
//! Its files are built into the program, so it also runs in a browser.

use real_engine::prelude::*;

macro_rules! project {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../../games/three_js/", $name)).as_slice())),*]
    };
}

const FILES: &[(&str, &[u8])] = project![
    "project.ron",
    "fonts/title.ttf",
    "models/coin.glb",
    "models/hero.glb",
    "scenes/main.scene.ron",
    "scripts/controls.js",
    "scripts/garden.js",
    "scripts/islands.js",
];

pub fn game(app: &mut App) {
    let files = FILES
        .iter()
        .map(|(name, bytes)| (name.to_string(), bytes.to_vec()));
    real_runtime::add_files(app, files.collect()).expect("the project is complete");
}

/// Walks around, jumps, and looks to the side.
pub fn bot(world: &mut World, time: f32) {
    let mut input = world.resource_mut::<Input>();
    input.set_key(KeyCode::KeyW, (1.0..1.45).contains(&time));
    input.set_key(KeyCode::KeyD, (1.4..2.05).contains(&time));
    // Back to the coin on the other side, with a jump.
    input.set_key(KeyCode::KeyA, (2.3..3.6).contains(&time));
    input.set_key(KeyCode::Space, (2.6..2.7).contains(&time));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_for_three_js_can_be_played() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        game(&mut app);
        let coins = |app: &mut App| {
            let mut labels = app.world.query::<(&Name, &real_ui::UiText)>();
            let found = labels
                .iter(&app.world)
                .find(|(name, _)| name.as_str() == "Coins");
            found.expect("the scene has a label").1.text.clone()
        };
        crate::play(&mut app, |_, _| {}, 1.0, |_| false);
        assert_eq!(coins(&mut app), "0 / 12");
        let mut shown = app.world.query::<&MeshRenderer>();
        assert!(shown.iter(&app.world).count() > 40);
        assert!(crate::play(&mut app, bot, 5.0, |app| coins(app) == "2 / 12"));
    }
}
