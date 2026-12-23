//! Shooter: an arena with targets that disappear when they are hit.

use crate::templates::build::{Build, Button, Plan, Rig, FOUR_WAY, TWO_WAY};
use crate::templates::looks::Look;
use crate::templates::options::Angle;
use crate::templates::scene::Value;

const ARENA: f32 = 28.0;
const WALL_HEIGHT: f32 = 2.0;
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
/// For the game from the side: middle, top and width of the platforms. A
/// target stands on each.
const PLATFORMS: [(f32, f32, f32); 4] = [
    (-9.0, 2.0, 3.0),
    (-3.0, 3.6, 3.0),
    (4.0, 2.4, 3.0),
    (10.0, 4.0, 3.0),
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
    build.floor(ARENA, ARENA);
    build.plants(ARENA, ARENA);
    build.hills();
    let half = ARENA * 0.5;
    for (at, size) in [
        ([0.0, half], [ARENA + 1.0, 1.0]),
        ([0.0, -half], [ARENA + 1.0, 1.0]),
        ([half, 0.0], [1.0, ARENA + 1.0]),
        ([-half, 0.0], [1.0, ARENA + 1.0]),
    ] {
        build.solid("Wall", Look::Stone, at, size, WALL_HEIGHT);
    }
    for at in COVER {
        build.crate_box("Cover", at, [2.0, 2.0], 1.4);
    }
    for at in TARGETS {
        build.target(at, [1.2, 1.2], 1.6);
    }
    build.player([0.0, -6.0])
}

/// A 2D game seen from the side.
fn side(build: &mut Build) -> usize {
    build.lay_out(Plan::Side);
    build.solid("Ground", Look::Ground, [0.0, -0.5], [32.0, 1.0], 0.0);
    for (middle, top, width) in PLATFORMS {
        build.solid(
            "Platform",
            Look::Stone,
            [middle, top - 0.25],
            [width, 0.5],
            0.0,
        );
        build.target([middle, top + 0.5], [1.0, 1.0], 0.0);
    }
    for middle in [-13.0, 14.0] {
        build.target([middle, 0.5], [1.0, 1.0], 0.0);
    }
    build.player([0.0, 0.0])
}
