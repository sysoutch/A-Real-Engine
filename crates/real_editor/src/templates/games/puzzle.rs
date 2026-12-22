//! Puzzle: push every crate onto a mark.

use crate::templates::build::{Build, Plan, FOUR_WAY};
use crate::templates::looks::Look;

/// `#` is a wall, `o` a crate, `x` a mark and `P` the player. Every sign is
/// one square.
const BOARD: [&str; 9] = [
    "#########",
    "#       #",
    "# o   x #",
    "#   #   #",
    "# P o x #",
    "#   #   #",
    "# o   x #",
    "#       #",
    "#########",
];

pub fn build(build: &mut Build) {
    let two_d = build.flat();
    let (columns, rows) = (BOARD[0].len() as f32, BOARD.len() as f32);
    build.lay_out(Plan::Ground);
    build.floor(columns, rows);
    build.plants(columns, rows);
    for (row, line) in BOARD.iter().enumerate() {
        for (column, sign) in line.chars().enumerate() {
            // The middle of the board is the middle of the world.
            let at = [
                column as f32 - (columns - 1.0) * 0.5,
                (rows - 1.0) * 0.5 - row as f32,
            ];
            match sign {
                '#' => {
                    build.solid("Wall", Look::Stone, at, [1.0, 1.0], 1.0);
                }
                'o' => {
                    build.crate_box("Crate", at, [0.8, 0.8], 0.8);
                }
                'x' => {
                    build.mark("Mark", Look::Mark, at, 0.8);
                }
                'P' => {
                    let player = build.stepper(at, 0.7, 0.9);
                    build.add_script(player, "step", &[("two_d", two_d.into())]);
                }
                _ => {}
            }
        }
    }
    build.still_camera([0.0, 0.0], 4.0, 13.0);

    build.help("Move", "WASD or arrows");
    build.help("Start again", "R");
    build.status(
        "Progress",
        "In place: 0 of 3",
        Some(("puzzle", &[("two_d", two_d.into())])),
    );
    build.touch(&FOUR_WAY);
}
