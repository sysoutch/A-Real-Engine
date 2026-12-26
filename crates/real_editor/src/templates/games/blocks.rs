//! Blocks: a world on a grid of one meter, to build in.

use real_engine::prelude::*;

use crate::templates::build::{Brick, Build, Button, Plan, Rig, FOUR_WAY, TWO_WAY};
use crate::templates::flat::{island, paint, sprinkle, Patch};
use crate::templates::land::{hill, inside, shore, usual, Land};
use crate::templates::options::{Angle, Game};
use crate::templates::things::Air;
use crate::tiles::{first_map, MEADOW};

/// A meadow with room to build, and hills behind it.
pub const LAND: Land = Land {
    file: "terrain/meadow.terrain",
    middle: [0.0, 0.0],
    blocks: [4, 4],
    cell: 0.5,
    height,
    paint: usual,
};

fn height(at: Vec2) -> f32 {
    shore(inside(at, [0.0, 0.0], [23.0, 22.0], 10.0))
        + hill(at, [-15.0, -14.0], 8.5, 5.0)
        + hill(at, [14.5, -15.5], 7.5, 3.4)
        + hill(at, [12.5, 9.0], 5.0, -3.4)
}

const FIELD: f32 = 30.0;
/// A corner of a wall to start with in 2D, on whole numbers like every block.
const WALL: [[f32; 2]; 6] = [
    [-2.0, 3.0],
    [-1.0, 3.0],
    [0.0, 3.0],
    [1.0, 3.0],
    [2.0, 3.0],
    [2.0, 2.0],
];
/// A small house to go on with in 3D, from the ground up. The first line is what is
/// furthest away, and its lower left corner stands at `HOUSE`. `b` are bricks, `w` wood,
/// `r` the roof and `g` grass.
const FLOORS: [[&str; 6]; 5] = [
    ["wbbbw ", "b   b ", "b   b ", "b   b ", "wb bw ", "g   gg"],
    ["wb bw ", "b   b ", "    b ", "b   b ", "wb bw ", "     g"],
    ["wbbbw ", "b   b ", "b   b ", "b   b ", "wbwbw ", "      "],
    ["rrrrr ", "r   r ", "r   r ", "r   r ", "rrrrr ", "      "],
    ["      ", " rrr  ", " rrr  ", " rrr  ", "      ", "      "],
];
const HOUSE: [f32; 2] = [-2.0, 2.0];

fn house(build: &mut Build) {
    for (level, floor) in FLOORS.iter().enumerate() {
        for (row, line) in floor.iter().enumerate() {
            for (column, sign) in line.chars().enumerate() {
                let brick = match sign {
                    'w' => Brick::Wood,
                    'b' => Brick::Bricks,
                    'r' => Brick::Roof,
                    'g' => Brick::Turf,
                    _ => continue,
                };
                let at = [
                    HOUSE[0] + column as f32,
                    HOUSE[1] + (floor.len() - 1 - row) as f32,
                ];
                build.block_of(brick, at, level as f32);
            }
        }
    }
}

/// Trees, a pond and hills, in 3D.
fn around(build: &mut Build) {
    build.path(
        "Path",
        &[
            [0.0, -2.0],
            [0.4, 1.0],
            [-0.4, 5.0],
            [-3.0, 9.0],
            [-3.6, 13.5],
        ],
        1.5,
        "sides: Stones",
    );
    build.trees(&[
        [-8.6, -4.0, 5.0],
        [-11.4, 2.6, 5.8],
        [7.6, -8.8, 5.6],
        [11.8, -4.0, 5.0],
        [-5.4, -12.6, 5.4],
        [2.6, -13.8, 6.0],
        [-14.6, -12.8, 5.0],
        [14.0, -14.6, 4.6],
        [-13.0, 10.4, 5.2],
        [17.6, 3.0, 5.0],
    ]);
    build.bushes(&[
        [-4.6, -6.6, 0.8],
        [5.4, -6.4, 0.9],
        [-7.4, 6.6, 1.0],
        [8.4, 5.4, 0.8],
        [9.6, 13.0, 0.9],
    ]);
    build.rocks(&[
        [8.6, 8.2, 1.0],
        [15.6, 12.0, 1.4],
        [-9.8, -8.4, 1.6],
        [-17.0, 0.6, 1.8],
    ]);
    build.stands("Crate", "(kind: Crate)", [4.4, -1.2], 20.0);
    build.stands("Barrel", "(kind: Barrel, filled: true)", [-3.4, -1.0], 0.0);
    build.far_islands(&[
        [-52.0, -76.0, 26.0, 60.0],
        [40.0, -88.0, 30.0, 200.0],
        [94.0, -14.0, 24.0, 330.0],
        [-96.0, -4.0, 26.0, 130.0],
    ]);
    build.air(Air::Pollen, [0.0, 0.0], [34.0, 34.0]);
}

/// The same seen from the side: stairs.
const STAIRS: [[f32; 2]; 6] = [
    [3.0, 0.0],
    [4.0, 0.0],
    [5.0, 0.0],
    [4.0, 1.0],
    [5.0, 1.0],
    [5.0, 2.0],
];

/// The ground of that.
const SIDE: &[Patch] = &[
    ("Ground", "grass", [-40, -20], [40, -1]),
    ("Ground", "stone", [-40, -20], [40, -6]),
    ("Ground", "grass", [-40, 0], [-13, 2]),
    ("Ground", "grass", [12, 0], [40, 2]),
    ("Ground", "stone", [-40, -5], [-17, 0]),
    ("Ground", "stone", [-8, -5], [-3, -4]),
    ("Ground", "stone", [6, -5], [10, -3]),
    ("Behind", "wall", [-40, -20], [40, -2]),
    ("Behind", "tuft", [-4, 0], [-3, 0]),
    ("Behind", "flower", [-1, 0], [-1, 0]),
    ("Behind", "flower", [8, 0], [8, 0]),
    ("Behind", "rock", [-9, 0], [-9, 0]),
    ("Behind", "mushroom", [9, 0], [9, 0]),
    ("In front", "tuft", [-6, 0], [-6, 0]),
    ("In front", "tuft", [10, 0], [10, 0]),
];

/// From above in 2D: a clearing with a path and a pond.
fn meadow(build: &mut Build) {
    let mut map = island(Game::Blocks, [21.0, 19.0], 9.0);
    paint(
        &mut map,
        &[
            ("Paths", "path", [0, -9], [1, 1]),
            ("Paths", "path", [-9, -9], [1, -8]),
            ("Paths", "path", [-9, -14], [-8, -8]),
            ("Grass", "", [7, -8], [14, -4]),
            ("Grass", "", [8, -9], [13, -3]),
            ("Sand", "", [9, -7], [12, -5]),
            ("Sand", "", [10, -8], [11, -4]),
        ],
    );
    sprinkle(
        &mut map,
        &["flowers", "tuft", "blossoms", "tuft", "pebbles"],
        5,
    );
    build.ground_2d(&map);
    build.all_stand_2d(
        "blossom_above",
        &[
            [-9.0, 7.0, 1.0],
            [8.6, 8.0, 1.1],
            [-14.0, -3.0, 1.0],
            [15.6, 2.0, 1.0],
            [3.0, -13.0, 1.0],
        ],
    );
    build.all_stand_2d(
        "tree_above",
        &[
            [-13.6, 4.0, 1.05],
            [12.6, 5.4, 1.0],
            [-5.6, 11.4, 1.0],
            [4.0, 12.4, 0.95],
            [-14.6, -11.0, 1.0],
            [15.0, -11.6, 1.1],
        ],
    );
    build.all_stand_2d(
        "fir_above",
        &[
            [-10.0, 11.0, 1.0],
            [0.0, 13.0, 1.0],
            [12.0, 12.4, 0.9],
            [-4.0, -13.4, 0.9],
        ],
    );
    build.all_stand_2d(
        "bush_above",
        &[
            [-6.6, 4.4, 0.9],
            [6.8, 5.0, 0.8],
            [-5.0, -4.6, 0.9],
            [6.0, -6.4, 0.8],
        ],
    );
    build.all_stand_2d("rock", &[[7.4, -2.2, 1.0], [-11.0, 0.4, 0.9]]);
    build.air_2d(Air::Pollen, [0.0, 0.0], [34.0, 30.0]);
    for at in WALL {
        build.block(at, 0.0);
    }
}

pub fn build(build: &mut Build) {
    let from_the_side = build.recipe.angle == Some(Angle::Side);
    let player = if from_the_side {
        build.lay_out(Plan::Side);
        let mut map = first_map(MEADOW);
        paint(&mut map, SIDE);
        // Blocks are at whole meters, so tiles lie around those too.
        build.level(&map, Vec2::splat(-0.5));
        let ground = -0.5;
        build.all_stand_2d(
            "blossom",
            &[[-7.6, ground, 1.0], [10.0, ground, 0.9], [-15.0, 2.5, 0.9]],
        );
        build.all_stand_2d(
            "tree",
            &[[-10.4, ground, 0.95], [13.0, 2.5, 1.0], [1.0, ground, 0.9]],
        );
        build.all_stand_2d("fir", &[[-18.0, 2.5, 1.0], [16.6, 2.5, 0.9]]);
        build.all_stand_2d("bush", &[[-5.0, ground, 0.8], [7.6, ground, 0.9]]);
        build.air_2d(Air::Pollen, [0.0, 3.0], [36.0, 10.0]);
        for at in STAIRS {
            build.block(at, 0.0);
        }
        build.player([-3.0, -0.5])
    } else {
        build.lay_out(Plan::Ground);
        if build.flat() {
            meadow(build);
        } else {
            build.floor(FIELD, FIELD);
            house(build);
            around(build);
        }
        build.player([0.0, -3.5])
    };
    build.block_prefab();
    build.add_script(
        player,
        if build.flat() { "blocks_2d" } else { "blocks" },
        &[],
    );
    build.camera(Rig::Walker, player);

    let jumps = from_the_side || !build.flat();
    let mut buttons: Vec<Button> = match from_the_side {
        true => TWO_WAY.into(),
        false => FOUR_WAY.into(),
    };
    build.help(
        "Move",
        if from_the_side {
            "A and D, or arrows"
        } else {
            "WASD or arrows"
        },
    );
    if jumps {
        buttons.push(Button::Jump);
        build.help("Jump", "Space");
    }
    if build.looks_around() {
        buttons.push(Button::Build);
    }
    buttons.push(Button::Take);
    build.help("Build", "Left mouse button");
    build.help("Take away", "Right mouse button");
    build.crosshair();
    build.touch(&buttons);
}
