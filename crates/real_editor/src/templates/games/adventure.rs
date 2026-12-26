//! Adventure: two rooms, signs to read, gems to find and a slime
//! that finds its way to the player.

use crate::templates::build::{Build, Button, Plan, Rig, FOUR_WAY};
use crate::templates::looks::Look;
use crate::templates::scene::Value;

const WIDTH: f32 = 28.0;
const HEIGHT: f32 = 20.0;
const WALL_HEIGHT: f32 = 2.0;
/// Where the wall between the rooms is, and how wide its door is.
const DIVIDER: f32 = 3.0;
const DOOR: f32 = 4.0;
/// Where the slime sleeps, out of sight of the door.
const SLIME: [f32; 2] = [11.0, -1.5];
const GEMS: [[f32; 2]; 3] = [[9.0, 6.0], [10.0, -6.0], [-9.0, 6.0]];

pub fn build(build: &mut Build) {
    build.lay_out(Plan::Ground);
    build.floor(WIDTH, HEIGHT);
    build.plants(WIDTH, HEIGHT);
    build.hills();
    let (half_width, half_height) = (WIDTH * 0.5, HEIGHT * 0.5);
    // The wall between the rooms has a door in the middle.
    let part = (HEIGHT - DOOR) * 0.5;
    let beside_door = (DOOR + part) * 0.5;
    for (at, size) in [
        ([0.0, half_height], [WIDTH + 1.0, 1.0]),
        ([0.0, -half_height], [WIDTH + 1.0, 1.0]),
        ([half_width, 0.0], [1.0, HEIGHT + 1.0]),
        ([-half_width, 0.0], [1.0, HEIGHT + 1.0]),
        ([DIVIDER, beside_door], [1.0, part]),
        ([DIVIDER, -beside_door], [1.0, part]),
    ] {
        build.solid("Wall", Look::Stone, at, size, WALL_HEIGHT);
    }
    build.sign(
        [-5.0, 3.0],
        "Welcome! Two gems lie behind the wall.\nA slime sleeps there. It finds its way to you.",
    );
    build.sign(
        [7.0, 0.0],
        &format!(
            "Signs talk while you stand close.\nSee {}.",
            build.script_file("sign")
        ),
    );
    for at in GEMS {
        build.pickup("Gem", Look::Gem, at);
    }

    build.slime(SLIME);

    let player = build.player([-8.0, -4.0]);
    build.camera(Rig::Walker, player);

    let done = "All gems found! Press R or tap here to play again";
    let counter: [(&str, Value); 3] = [
        ("count", "Gem".into()),
        ("label", "Gems left".into()),
        ("done", done.into()),
    ];
    let mut buttons: Vec<Button> = FOUR_WAY.into();
    build.help("Move", "WASD or arrows");
    if !build.flat() {
        buttons.push(Button::Jump);
        build.help("Jump", "Space");
    }
    build.status("Gems", "Gems left: 3", Some(("counter", &counter)));
    build.message();
    build.touch(&buttons);
}
