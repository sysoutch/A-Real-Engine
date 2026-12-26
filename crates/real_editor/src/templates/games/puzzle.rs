//! Puzzle: push every crate onto a mark.

use real_engine::glam::IVec2;
use real_engine::prelude::*;

use crate::templates::build::{Build, Plan, FOUR_WAY};
use crate::templates::flat::{island, paint, sprinkle};
use crate::templates::land::{hill, inside, shore, usual, Land};
use crate::templates::looks::Look;
use crate::templates::options::Game;
use crate::templates::things::Air;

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

/// Snow around a small temple.
pub const LAND: Land = Land {
    file: "terrain/snow.terrain",
    middle: [0.0, 0.0],
    blocks: [3, 3],
    cell: 0.5,
    height,
    paint: usual,
};

fn height(at: Vec2) -> f32 {
    let high = shore(inside(at, [0.0, 0.0], [15.5, 14.0], 8.0))
        + hill(at, [-10.0, -9.0], 5.5, 2.4)
        + hill(at, [10.5, -8.0], 4.5, 1.8);
    // The floor of the temple lies in it.
    let floor = (4.9 - at.abs().max_element()).clamp(0.0, 0.5) * 2.0;
    high - 0.4 * floor
}

/// Walls in one piece in 3D: middle and size.
const WALLS: [([f32; 2], [f32; 2]); 6] = [
    ([0.0, 4.0], [9.0, 1.0]),
    ([0.0, -4.0], [9.0, 1.0]),
    ([4.0, 0.0], [1.0, 7.0]),
    ([-4.0, 0.0], [1.0, 7.0]),
    ([0.0, 1.0], [1.0, 1.0]),
    ([0.0, -1.0], [1.0, 1.0]),
];

/// The temple and the forest, in 3D.
fn around(build: &mut Build) {
    for (at, size) in WALLS {
        build.solid("Wall", Look::Stone, at, size, 1.0);
    }
    let floor = "(kind: Block, size: (7.2, 0.5, 7.2), top: Slabs, thick: 0.1, hang: 0, tufts: 0, moss: 0.2, \
         color: (0.21, 0.27, 0.40), top_color: (0.40, 0.47, 0.60))";
    build.thing("Floor", floor, Vec3::NEG_Y * 0.5, 0.0);
    for (x, z) in [(-5.6, -5.0), (5.6, -5.0), (-5.6, 5.0), (5.6, 5.0)] {
        build.fire(build.on_land(x, z));
    }
    build.trees(&[
        [-8.6, -5.6, 5.2],
        [-10.4, -10.0, 5.8],
        [-4.4, -8.6, 4.6],
        [1.0, -9.6, 5.4],
        [5.4, -8.4, 4.4],
        [10.6, -8.4, 5.6],
        [9.0, -3.6, 4.2],
        [-9.6, 1.0, 4.0],
        [10.2, 2.4, 4.4],
        [-9.0, 6.4, 3.6],
        [9.2, 7.2, 3.4],
    ]);
    build.bushes(&[[-6.8, 2.6, 0.8], [7.0, 0.4, 0.9], [-2.4, 7.6, 0.8]]);
    build.rocks(&[
        [7.4, 5.4, 1.2],
        [-7.6, -2.2, 1.1],
        [3.4, 8.0, 0.9],
        [-12.6, 4.6, 1.6],
    ]);
    build.air(Air::Snow, [0.0, 0.0], [30.0, 30.0]);
}

/// The same in 2D. The walls are those of the board.
fn temple_2d(build: &mut Build) {
    let mut map = island(Game::Puzzle, [17.0, 11.0], 6.0);
    paint(&mut map, &[("Paths", "slabs", [-4, -4], [4, 4])]);
    let wall = map.cell_from("snowy wall").expect("the name is fine");
    let walls = map.layer("Walls").expect("the map has it");
    for (row, line) in BOARD.iter().enumerate() {
        for (column, _) in line.match_indices('#') {
            map.layers[walls].set(IVec2::new(column as i32 - 4, 4 - row as i32), wall);
        }
    }
    sprinkle(&mut map, &["pebbles"], 23);
    build.ground_2d(&map);
    for at in [[-6.0, 3.6], [6.0, 3.6], [-6.0, -4.6], [6.0, -4.6]] {
        build.fire_2d(at, false);
    }
    build.all_stand_2d(
        "snowy_fir",
        &[
            [-8.6, 3.0, 0.9],
            [-10.6, 0.4, 1.0],
            [-8.2, -2.0, 0.85],
            [-11.4, -4.4, 1.0],
            [-8.4, -6.0, 0.8],
            [8.4, 2.6, 0.95],
            [10.8, -0.4, 1.0],
            [8.2, -2.4, 0.8],
            [11.2, -4.8, 0.95],
            [8.6, -6.2, 0.85],
            [11.6, 3.8, 0.9],
            [-12.0, 3.6, 0.85],
        ],
    );
    build.all_stand_2d(
        "snowy_bush",
        &[[-6.6, 0.6, 0.8], [6.6, 0.0, 0.8], [2.6, -6.4, 0.8]],
    );
    build.all_stand_2d(
        "snowy_rock",
        &[[6.8, -2.2, 0.9], [-3.0, -6.3, 0.9], [-6.8, -2.4, 0.7]],
    );
    build.air_2d(Air::Snow, [0.0, 0.0], [30.0, 17.0]);
}

pub fn build(build: &mut Build) {
    let two_d = build.flat();
    let (columns, rows) = (BOARD[0].len() as f32, BOARD.len() as f32);
    build.lay_out(Plan::Ground);
    if two_d {
        temple_2d(build);
    } else {
        build.floor(columns, rows);
        around(build);
    }
    for (row, line) in BOARD.iter().enumerate() {
        for (column, sign) in line.chars().enumerate() {
            // The middle of the board is the middle of the world.
            let at = [
                column as f32 - (columns - 1.0) * 0.5,
                (rows - 1.0) * 0.5 - row as f32,
            ];
            match sign {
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
    build.still_camera([0.0, 0.0], 4.6, 9.6);

    build.help("Move", "WASD or arrows");
    build.help("Start again", "R");
    build.status(
        "Progress",
        "In place: 0 of 3",
        Some(("puzzle", &[("two_d", two_d.into())])),
    );
    build.touch(&FOUR_WAY);
}
