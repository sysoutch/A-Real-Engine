//! What shader files of a project can do: a liquid that shows a number, glass that
//! bends what is behind it, bullet holes, and cloth in the wind. Open
//! `games/custom_shaders` in the editor to change them while the game runs.

use real_demos::{custom_shaders, launch};

fn main() {
    launch(
        "A Real Engine: Custom shaders",
        custom_shaders::game,
        custom_shaders::bot,
        &[
            (0.3, "shaders-start"),
            (2.5, "shaders-holes"),
            (3.9, "shaders-drink"),
            (6.0, "shaders-later"),
        ],
    );
}
