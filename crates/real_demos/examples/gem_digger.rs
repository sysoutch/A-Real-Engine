//! Digging for crystals in cliffs by a river, written in Lua. WASD to walk, the
//! left mouse button to dig, the right one to add ground. Open
//! `games/gem_digger` in the editor to change it.

use real_demos::{gem_digger, launch};

fn main() {
    launch(
        "A Real Engine: gem digger",
        gem_digger::game,
        gem_digger::bot,
        &[
            (1.2, "river"),
            (2.6, "wall"),
            (4.0, "digging"),
            (9.0, "tunnel"),
        ],
    );
}
