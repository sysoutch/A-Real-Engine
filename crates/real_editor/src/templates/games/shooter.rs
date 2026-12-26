//! Shooter: an arena with targets that disappear when they are hit.

use real_engine::prelude::*;

use crate::templates::build::{Build, Button, Plan, Rig, FOUR_WAY, TWO_WAY};
use crate::templates::flat::{island, paint, sprinkle, Patch};
use crate::templates::land::{hill, inside, shore, usual, Land};
use crate::templates::looks::Look;
use crate::templates::options::{Angle, Game};
use crate::templates::scene::Value;
use crate::templates::things::Air;
use crate::tiles::{first_map, MEADOW};

/// Old walls on an island in autumn.
pub const LAND: Land = Land {
    file: "terrain/arena.terrain",
    middle: [0.0, 0.0],
    blocks: [5, 5],
    cell: 0.5,
    height,
    paint: usual,
};

fn height(at: Vec2) -> f32 {
    shore(inside(at, [0.0, 0.0], [27.0, 27.0], 11.0))
        + hill(at, [-21.5, -21.5], 9.0, 5.5)
        + hill(at, [23.5, -18.0], 7.5, 3.6)
        + hill(at, [24.0, 14.0], 6.5, 2.2)
}

const ARENA: f32 = 28.0;
const WALL_HEIGHT: f32 = 2.4;
/// The towers in the corners.
const TOWER: [f32; 2] = [2.6, 3.6];
const TARGETS: [[f32; 2]; 6] = [
    [-8.0, 8.0],
    [0.0, 10.0],
    [8.0, 8.0],
    [-9.0, -3.0],
    [9.0, -2.0],
    [4.0, 3.0],
];
/// Something to hide behind.
const COVER: [[f32; 2]; 3] = [[-4.0, 2.0], [5.0, -4.0], [-2.0, -4.0]];
/// The game from the side: old walls between two cliffs.
const SIDE: &[Patch] = &[
    ("Ground", "grass", [-40, -20], [40, -1]),
    ("Ground", "grass", [-40, 0], [-18, 5]),
    ("Ground", "grass", [19, 0], [40, 5]),
    ("Ground", "stone", [-40, -20], [40, -6]),
    ("Ground", "stone", [-40, -5], [-22, 2]),
    ("Ground", "stone", [23, -5], [40, 2]),
    ("Ground", "stone", [-9, -5], [-4, -4]),
    ("Ground", "stone", [5, -5], [9, -3]),
    ("Behind", "wall", [-40, -20], [40, -2]),
    ("Behind", "wall", [-13, 0], [-6, 4]),
    ("Behind", "wall", [6, 0], [13, 5]),
    ("Behind", "", [-11, 0], [-10, 2]),
    ("Behind", "", [9, 0], [10, 2]),
    ("Behind", "", [-7, 4], [-6, 4]),
    ("Behind", "", [6, 5], [7, 5]),
    // A target stands on each.
    ("Ground", "planks", [-10, 1], [-8, 1]),
    ("Ground", "brick", [-5, 3], [-2, 3]),
    ("Ground", "planks", [2, 2], [4, 2]),
    ("Ground", "brick", [9, 3], [11, 3]),
    ("Ground", "crate", [-15, 0], [-15, 0]),
    ("Ground", "crate", [6, 0], [7, 0]),
    ("Ground", "crate", [7, 1], [7, 1]),
    ("Behind", "tuft", [-4, 0], [-3, 0]),
    ("Behind", "mushroom", [-5, 0], [-5, 0]),
    ("Behind", "fence", [2, 0], [4, 0]),
    ("Behind", "rock", [15, 0], [15, 0]),
    ("Behind", "vine", [-5, 2], [-5, 2]),
    ("Behind", "vine", [11, 2], [11, 2]),
    ("In front", "tuft", [-8, 0], [-7, 0]),
    ("In front", "tuft", [12, 0], [12, 0]),
];
const SIDE_TARGETS: [[f32; 2]; 6] = [
    [-8.5, 2.0],
    [-3.0, 4.0],
    [3.5, 3.0],
    [10.5, 4.0],
    [-12.5, 0.0],
    [14.5, 0.0],
];

pub fn build(build: &mut Build) {
    let done = "All targets hit! Press R or tap here to play again";
    let counter: [(&str, Value); 3] = [
        ("count", "Target".into()),
        ("label", "Targets left".into()),
        ("done", done.into()),
    ];
    let from_the_side = build.recipe.angle == Some(Angle::Side);
    let player = match from_the_side {
        true => side(build),
        false => arena(build),
    };
    build.bullet_prefab();
    build.add_script(player, if build.flat() { "shoot_2d" } else { "shoot" }, &[]);
    build.camera(Rig::Aimer, player);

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
        buttons.push(Button::Shoot);
    }
    build.help("Shoot", "Left mouse button");
    build.crosshair();
    build.status("Targets", "Targets left: 6", Some(("counter", &counter)));
    build.touch(&buttons);
}

/// Seen from above, or in 3D.
fn arena(build: &mut Build) -> usize {
    build.lay_out(Plan::Ground);
    if build.flat() {
        return arena_2d(build);
    }
    build.floor(ARENA, ARENA);
    let half = ARENA * 0.5;
    // Between the towers.
    let long = ARENA - TOWER[0];
    for (at, size) in [
        ([0.0, half], [long, 1.0]),
        ([0.0, -half], [long, 1.0]),
        ([half, 0.0], [1.0, long]),
        ([-half, 0.0], [1.0, long]),
    ] {
        build.solid("Wall", Look::Stone, at, size, WALL_HEIGHT);
    }
    around(build);
    for at in COVER {
        build.crate_box("Cover", at, [2.0, 2.0], 1.4);
    }
    for at in TARGETS {
        build.target(at, [1.2, 1.2], 1.6);
    }
    build.player([0.0, -6.0])
}

/// Towers, ruins and trees, in 3D.
fn around(build: &mut Build) {
    let half = ARENA * 0.5;
    let [wide, tall] = TOWER;
    for (x, z) in [(-half, -half), (half, -half), (-half, half), (half, half)] {
        build.stone_block(
            "Tower",
            Vec3::new(x, 0.0, z),
            Vec3::new(wide, tall, wide),
            true,
        );
        build.fire(Vec3::new(x, tall, z));
    }
    // Trodden ground that crosses in the middle.
    build.path(
        "Path",
        &[
            [0.4, 12.6],
            [-0.5, 6.0],
            [0.3, 0.0],
            [-0.4, -6.0],
            [0.2, -12.6],
        ],
        2.6,
        "surface: Cobblestones, color: (0.20, 0.13, 0.07), uneven: 1.6",
    );
    build.path(
        "Path",
        &[
            [-12.6, 0.4],
            [-6.0, -0.5],
            [0.0, 0.2],
            [6.0, 0.5],
            [12.6, -0.3],
        ],
        2.2,
        "uneven: 1.8, seed: 3, layer: -1",
    );
    // What is left of an old hall.
    for (at, turn, seed) in [
        ([-10.6, -10.4], 30.0, 1),
        ([-6.6, -11.2], 95.0, 2),
        ([10.8, -10.2], 200.0, 3),
        ([11.0, 9.6], 310.0, 4),
        ([-11.2, 10.4], 150.0, 5),
    ] {
        let ruin = format!("(kind: Ruin, seed: {seed}, broken: {})", 0.1 * seed as f32);
        build.stands("Ruin", &ruin, at, turn);
    }
    for (kind, at, turn) in [
        ("Barrel", [-5.7, -2.4], 0.0),
        ("Barrel", [-5.8, -1.3], 40.0),
        ("Drum", [6.9, 4.4], 0.0),
        ("Barrel", [6.8, 3.3], 70.0),
        ("Crate", [-0.4, 4.2], 30.0),
        ("Barrel", [-12.3, 3.4], 10.0),
        ("Barrel", [-12.4, 4.6], 80.0),
        ("Crate", [12.2, -4.6], 12.0),
        ("Drum", [12.4, -6.0], 0.0),
    ] {
        build.stands(kind, &format!("(kind: {kind}, metal: true)"), at, turn);
    }
    build.bushes(&[
        [-12.4, -6.4, 0.8],
        [12.4, 5.4, 0.9],
        [4.8, -12.4, 0.8],
        [-4.0, 12.3, 0.8],
        [-18.0, 4.0, 1.2],
        [17.6, -6.0, 1.1],
    ]);
    build.trees(&[
        [-17.8, -10.0, 6.6],
        [-19.6, -2.0, 5.8],
        [-18.4, 8.0, 6.4],
        [-10.0, -18.4, 6.8],
        [-1.6, -19.0, 6.0],
        [7.0, -18.0, 7.0],
        [17.6, -11.4, 6.2],
        [19.6, -1.0, 6.8],
        [18.2, 9.0, 5.8],
        [9.4, 18.6, 6.2],
        [-8.2, 19.4, 5.6],
        [-21.0, -20.0, 5.8],
        [24.0, -17.6, 5.4],
    ]);
    build.rocks(&[
        [-16.8, 14.0, 1.8],
        [16.4, 15.4, 1.4],
        [15.8, -16.0, 2.0],
        [-24.0, 6.0, 2.6],
        [3.6, 23.4, 2.2],
    ]);
    build.far_islands(&[
        [-60.0, -78.0, 26.0, 30.0],
        [34.0, -96.0, 32.0, 200.0],
        [96.0, -30.0, 24.0, 90.0],
        [-98.0, 20.0, 24.0, 300.0],
    ]);
    build.air(Air::Leaves, [0.0, 0.0], [40.0, 40.0]);
}

/// The same arena in 2D: tiles, and trees outside of the walls.
fn arena_2d(build: &mut Build) -> usize {
    let mut map = island(Game::Shooter, [20.0, 20.0], 8.0);
    paint(
        &mut map,
        &[
            ("Paths", "path", [-13, -1], [13, 1]),
            ("Paths", "path", [-1, -13], [1, 13]),
            ("Paths", "slabs", [-3, -3], [3, 3]),
            ("Walls", "wall", [-14, -14], [14, -14]),
            ("Walls", "wall", [-14, 14], [14, 14]),
            ("Walls", "wall", [-14, -14], [-14, 14]),
            ("Walls", "wall", [14, -14], [14, 14]),
            // The towers.
            ("Walls", "wall", [-15, -15], [-13, -13]),
            ("Walls", "wall", [13, -15], [15, -13]),
            ("Walls", "wall", [-15, 13], [-13, 15]),
            ("Walls", "wall", [13, 13], [15, 15]),
        ],
    );
    sprinkle(&mut map, &["tuft", "tuft", "pebbles", "blossoms"], 6);
    build.ground_2d(&map);
    for x in [-14.0, 14.0] {
        for y in [-13.8, 14.2] {
            build.fire_2d([x, y], false);
        }
    }
    for at in COVER {
        build.crate_box("Cover", at, [2.0, 1.3], 1.4);
    }
    for (name, at, size, foot) in [
        ("ruin", [-10.6, 10.4], 1.0, [1.3, 0.8]),
        ("ruin", [10.8, -10.6], 1.0, [1.3, 0.8]),
        ("rock", [-11.0, -9.6], 1.1, [1.2, 0.7]),
        ("rock", [11.4, 9.4], 0.9, [1.0, 0.6]),
        ("barrel", [-5.9, 2.4], 0.9, [0.7, 0.5]),
        ("barrel", [-6.0, 1.5], 0.9, [0.7, 0.5]),
        ("drum", [7.0, -4.6], 1.0, [0.6, 0.5]),
        ("crate", [0.2, -4.4], 1.0, [0.9, 0.6]),
        ("barrel", [12.2, 4.0], 1.0, [0.7, 0.5]),
        ("crate", [-12.2, 4.4], 1.0, [0.9, 0.6]),
    ] {
        build.stands_2d(name, at, size, Some(foot));
    }
    build.all_stand_2d(
        "orange_tree",
        &[
            [-17.4, 9.0, 1.1],
            [-7.0, 17.0, 1.0],
            [6.4, 17.2, 1.15],
            [17.6, 3.0, 1.0],
            [17.0, -9.6, 1.1],
            [-3.4, -18.6, 1.0],
        ],
    );
    build.all_stand_2d(
        "yellow_tree",
        &[
            [-17.8, -3.6, 1.05],
            [-17.0, -10.6, 0.95],
            [0.6, 17.4, 0.95],
            [17.8, 10.4, 1.05],
            [8.0, -18.8, 1.05],
            [-10.4, -18.4, 1.1],
        ],
    );
    build.all_stand_2d(
        "fir_above",
        &[
            [-18.6, 3.0, 1.0],
            [12.4, 17.6, 0.95],
            [18.6, -3.4, 1.0],
            [3.0, -18.2, 0.9],
        ],
    );
    for at in TARGETS {
        build.target(at, [1.2, 1.2], 1.6);
    }
    build.air_2d(Air::Leaves, [0.0, 0.0], [38.0, 38.0]);
    build.player([0.0, -6.0])
}

/// A 2D game seen from the side.
fn side(build: &mut Build) -> usize {
    build.lay_out(Plan::Side);
    let mut map = first_map(MEADOW);
    paint(&mut map, SIDE);
    build.level(&map, Vec2::ZERO);
    build.all_stand_2d(
        "tree",
        &[
            [-20.6, 6.0, 1.0],
            [21.4, 6.0, 0.9],
            [-17.0, 0.0, 1.0],
            [17.0, 0.0, 0.9],
        ],
    );
    build.all_stand_2d(
        "fir",
        &[
            [-23.8, 6.0, 1.0],
            [-15.8, 0.0, 0.9],
            [25.0, 6.0, 1.0],
            [5.6, 0.0, 0.85],
        ],
    );
    build.all_stand_2d("bush", &[[-1.8, 0.0, 0.9], [13.4, 0.0, 0.8]]);
    for [x, ground] in SIDE_TARGETS {
        build.target([x, ground + 0.5], [1.0, 1.0], 0.0);
    }
    build.air_2d(Air::Leaves, [0.0, 4.0], [44.0, 12.0]);
    build.player([0.0, 0.0])
}
