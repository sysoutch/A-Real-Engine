//! A small game written for three.js. WASD to walk, Space to jump, drag to look
//! around. Open `games/three_js` in the editor to change it.

use real_demos::{launch, sky_garden};

fn main() {
    launch(
        "A Real Engine: sky garden",
        sky_garden::game,
        sky_garden::bot,
        &[
            (0.8, "1-islands"),
            (1.75, "2-walking"),
            (2.95, "3-jumping"),
            (4.5, "4-later"),
        ],
    );
}
