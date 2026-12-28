//! What shader files of a project can do: shade like in a comic, a planet, a portal, a
//! hologram, a statue that burns away, foil, a shield, a liquid that shows a number, glass
//! that bends what is behind it, bullet holes, and cloth in the wind. Open
//! `games/custom_shaders` in the editor to change them while the game runs.

use real_demos::{custom_shaders, launch};

fn main() {
    launch(
        "A Real Engine: Custom shaders",
        custom_shaders::game,
        custom_shaders::bot,
        &[
            (0.95, "shaders-shapes"),
            (3.2, "shaders-burnt"),
            (5.6, "shaders-turned"),
            (11.9, "shaders-drink"),
            (14.0, "shaders-later"),
        ],
    );
}
