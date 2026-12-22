//! Walk around in 3D and throw balls at things. WASD to walk, Space to jump,
//! mouse to look, left click to throw, R to rebuild, K for the low-poly style. Red barrels explode.

use real_demos::{knockdown, launch};

fn main() {
    launch(
        "A Real Engine: knockdown",
        knockdown::game,
        knockdown::bot,
        &[
            (0.9, "start"),
            (1.75, "first_hits"),
            (3.6, "explosion"),
            (6.0, "aftermath"),
        ],
    );
}
