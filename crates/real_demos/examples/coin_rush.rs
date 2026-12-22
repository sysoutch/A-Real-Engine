//! A small 3D game written in Lua. WASD, arrow keys or a gamepad to walk, Space
//! to jump. Open `games/coin_rush` in the editor to change it.

use real_demos::{coin_rush, launch};

fn main() {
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
