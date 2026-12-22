//! A 2D platformer. A/D or arrow keys to walk, Space to jump, R to restart.
//! A gamepad works too.

use real_demos::{launch, platformer};

fn main() {
    launch(
        "A Real Engine: platformer",
        platformer::game,
        platformer::bot,
        &[
            (0.5, "start"),
            (2.6, "crate"),
            (4.0, "blocks"),
            (7.5, "platform"),
            (12.0, "end"),
        ],
    );
}
