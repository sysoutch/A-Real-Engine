//! A 2D platformer. A/D or arrow keys to walk, Space to jump, R to restart,
//! M for the music. A gamepad works too.

use real_demos::{launch, platformer};

fn main() {
    launch(
        "A Real Engine: platformer",
        platformer::game,
        platformer::bot,
        &[
            (0.5, "start"),
            (1.4, "hut"),
            (2.6, "crate"),
            (3.4, "ruins"),
            (4.0, "blocks"),
            (7.5, "platform"),
            (12.0, "raft"),
            (17.0, "end"),
        ],
    );
}
