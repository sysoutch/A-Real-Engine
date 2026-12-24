//! Melting rock with four weapons to free crystals, written in Lua. WASD to
//! walk, the left mouse button to fire, 1 to 4 for the weapons. Open
//! `games/meltdown` in the editor to change it.

use real_demos::{launch, meltdown};

fn main() {
    launch(
        "A Real Engine: meltdown",
        meltdown::game,
        meltdown::bot,
        &[
            (0.8, "1-quarry"),
            (3.5, "2-heat-beam"),
            (6.0, "3-glowing"),
            (8.5, "4-laser"),
            (12.5, "5-plasma"),
            (18.5, "6-thermite"),
            (26.0, "7-later"),
        ],
    );
}
