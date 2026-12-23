//! A small 2D game whose whole world is made of letters. WASD, arrow keys or a
//! gamepad to walk. Open `games/glyph_mine` in the editor to change it.
//!
//! `--tour <folder> <size> <fingers>` saves pictures of all menus and levels,
//! such as `--tour shots 390x844 fingers`.

use real_demos::{glyph_mine, launch};

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let arguments: Vec<String> = std::env::args().collect();
        let argument = |index: usize| arguments.get(index).map(String::as_str);
        if argument(1) == Some("--tour") {
            let size = argument(3).and_then(|size| size.split_once('x'));
            let size = size.and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
            let fingers = argument(4) == Some("fingers");
            let folder = argument(2).unwrap_or("shots");
            return glyph_mine::tour::pictures(folder, size.unwrap_or((1600, 900)), fingers);
        }
    }
    launch(
        "A Real Engine: Glyph Mine",
        glyph_mine::game,
        glyph_mine::bot,
        &[
            (0.8, "glyph-start"),
            (4.0, "glyph-middle"),
            (9.0, "glyph-later"),
        ],
    );
}
