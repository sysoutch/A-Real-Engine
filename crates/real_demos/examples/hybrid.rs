//! One small course that is 3D, low poly, 2D or pixel art, seen from every side, written
//! in Lua. L changes the look, as every coin does, T makes it of letters, and V changes
//! the camera. Open `games/hybrid` in the editor to change it.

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
            (9.5, "ascii_2d"),
            (11.5, "2d_in_3d"),
            (13.5, "pixel_art_in_3d"),
            (15.5, "ascii_3d"),
            (16.9, "paused"),
            (19.5, "coins"),
            (60.0, "won"),
        ],
    );
}
