//! Blocks: a world on a grid of one meter, to build in.

use crate::templates::build::{Build, Button, Plan, Rig, FOUR_WAY, TWO_WAY};
use crate::templates::looks::Look;
use crate::templates::options::Angle;

const FIELD: f32 = 30.0;
/// A corner of a wall to start with, on whole numbers like every block.
const WALL: [[f32; 2]; 6] = [
    [-2.0, 3.0],
    [-1.0, 3.0],
    [0.0, 3.0],
    [1.0, 3.0],
    [2.0, 3.0],
    [2.0, 2.0],
];
/// What lies on that wall in 3D, with the number of blocks below.
const ON_THE_WALL: [([f32; 2], f32); 4] = [
    ([2.0, 3.0], 1.0),
    ([2.0, 2.0], 1.0),
    ([1.0, 3.0], 1.0),
    ([2.0, 3.0], 2.0),
];
/// The same seen from the side: stairs.
const STAIRS: [[f32; 2]; 6] = [
    [3.0, 0.0],
    [4.0, 0.0],
    [5.0, 0.0],
    [4.0, 1.0],
    [5.0, 1.0],
    [5.0, 2.0],
];

pub fn build(build: &mut Build) {
    let from_the_side = build.recipe.angle == Some(Angle::Side);
    let player = if from_the_side {
        build.lay_out(Plan::Side);
        // Its top is half a block below zero, where the first row begins.
        build.solid("Ground", Look::Ground, [0.0, -1.0], [FIELD, 1.0], 0.0);
        for at in STAIRS {
            build.block(at, 0.0);
        }
        build.player([-3.0, -0.5])
    } else {
        build.lay_out(Plan::Ground);
        build.floor(FIELD, FIELD);
        build.plants(FIELD, FIELD);
        build.hills();
        for at in WALL {
            build.block(at, 0.0);
        }
        if !build.flat() {
            for (at, level) in ON_THE_WALL {
                build.block(at, level);
            }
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
