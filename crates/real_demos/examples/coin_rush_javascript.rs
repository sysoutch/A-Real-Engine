//! Coin rush with its scripts in JavaScript and TypeScript. WASD, arrow keys or
//! a gamepad to walk, Space to jump. Open `games/coin_rush_javascript` in the
//! editor to change it.

use real_demos::{coin_rush, launch};

fn main() {
    launch(
        "A Real Engine: coin rush in JavaScript",
        coin_rush::game_in_javascript,
        coin_rush::bot,
        &[
            (0.6, "coins-start"),
            (3.0, "coins-middle"),
            (6.5, "coins-later"),
        ],
    );
}
