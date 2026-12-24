//! A small 3D game written in Lua. WASD, arrow keys or a gamepad to walk, Space
//! to jump. Open `games/coin_rush` in the editor to change it.
//!
//! `--tour <folder> <size> <style> <fingers>` saves pictures of all menus and
//! levels, such as `--tour shots 844x390 "low poly" fingers`, and
//! `--cards <folder> <size> <degrees>` those of the levels alone. `--steps <folder> <style>` looks
//! at the prints and dust the hero leaves behind.

use real_demos::{coin_rush, launch};

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let arguments: Vec<String> = std::env::args().collect();
        let argument = |index: usize| arguments.get(index).map(String::as_str);
        let folder = argument(2).unwrap_or("shots");
        let size = argument(3).and_then(|size| size.split_once('x'));
        let size = size.and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
        match argument(1) {
            Some("--tour") => {
                let style = argument(4).and_then(real_engine::prelude::ArtStyle::from_name);
                let fingers = argument(5) == Some("fingers");
                let style = style.unwrap_or_default();
                coin_rush::tour::pictures(folder, size.unwrap_or((1600, 900)), style, fingers);
                return;
            }
            Some("--cards") => {
                let aside = argument(4).and_then(|degrees| degrees.parse().ok());
                return coin_rush::tour::cards(folder, size.unwrap_or((1280, 720)), aside);
            }
            Some("--steps") => {
                let style = argument(3).and_then(real_engine::prelude::ArtStyle::from_name);
                return coin_rush::tour::steps(folder, style.unwrap_or_default());
            }
            _ => {}
        }
    }
    launch(
        "A Real Engine: coin rush",
        coin_rush::game,
        coin_rush::bot,
        &[
            (0.6, "coins-start"),
            (3.0, "coins-middle"),
            (6.5, "coins-later"),
        ],
    );
}
