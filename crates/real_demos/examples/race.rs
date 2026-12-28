//! A race against others in which every car, tree and rock is a sprite with pictures from
//! all around. L changes between those, the looks of old games, and the models that the
//! pictures were taken from. Open `games/race` in the editor to change it.

use real_demos::{launch, race};

fn main() {
    launch(
        "A Real Engine: race",
        race::game,
        race::bot,
        &[
            (1.5, "start"),
            (6.0, "smooth"),
            (10.0, "bend"),
            (14.0, "old_games"),
            (17.0, "old_games_bend"),
            (20.0, "models"),
            (26.0, "smooth_again"),
            (30.8, "paused"),
            (70.0, "later"),
            (170.0, "result"),
        ],
    );
}
