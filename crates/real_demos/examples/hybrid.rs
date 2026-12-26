//! One small course that is 3D, low poly, 2D, pixel art or made of letters, seen from
//! every side, written in Lua. L changes the look and V the camera, and so does every
//! coin. Open `games/hybrid` in the editor to change it.

use real_demos::{hybrid, launch};

fn main() {
    launch(
        "A Real Engine: hybrid",
        hybrid::game,
        hybrid::bot,
        &[
            (1.5, "3d"),
            (3.5, "low_poly"),
            (5.5, "2d"),
            (7.5, "pixel_art"),
            (9.5, "ascii"),
            (11.5, "2d_in_3d"),
            (13.5, "pixel_art_in_3d"),
            (14.9, "paused"),
            (17.5, "coins"),
            (60.0, "won"),
        ],
    );
}
