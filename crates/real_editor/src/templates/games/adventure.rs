//! Adventure: two courtyards, signs to read, gems to find, a slime that finds its way to
//! the player, and in 3D a horse to ride outside of the walls.

use real_engine::prelude::*;

use crate::templates::build::{Build, Button, Plan, Rig, FOUR_WAY};
use crate::templates::flat::{island, paint, sprinkle};
use crate::templates::land::{hill, inside, shore, usual, Land};
use crate::templates::looks::Look;
use crate::templates::options::Game;
use crate::templates::scene::{Object, Value};
use crate::templates::things::Air;

/// A castle at night, with a meadow and a lake in front.
pub const LAND: Land = Land {
    file: "terrain/castle.terrain",
    middle: [0.0, 6.0],
    blocks: [5, 5],
    cell: 0.5,
    height,
    paint: usual,
};

fn height(at: Vec2) -> f32 {
    shore(inside(at, [0.0, 6.0], [27.0, 28.0], 11.0))
        + hill(at, [-17.0, -15.0], 8.0, 4.5)
        + hill(at, [8.0, -18.0], 8.0, 4.0)
        + hill(at, [23.0, 6.0], 6.0, 2.6)
        // The lake.
        + hill(at, [10.0, 21.0], 9.0, -4.6)
}

const WIDTH: f32 = 28.0;
const HEIGHT: f32 = 20.0;
const WALL_HEIGHT: f32 = 2.4;
/// Where the wall between the rooms is, and how wide its door is.
const DIVIDER: f32 = 3.0;
const DOOR: f32 = 4.0;
/// The gate to the outside in 3D: its middle and how wide it is.
const GATE: [f32; 2] = [-8.0, 4.0];
/// Pillars beside doors and in corners: how wide and how high.
const PILLAR: [f32; 2] = [1.5, 3.4];
/// Where the slime sleeps, out of sight of the door.
const SLIME: [f32; 2] = [11.0, -1.5];
const GEMS: [[f32; 2]; 3] = [[9.0, 6.0], [10.0, -6.0], [-9.0, 6.0]];

const NIGHT_2D: &str = "(kind: Surroundings, color: (0.34, 0.50, 0.95), intensity: 0.52)";

/// A horse with a saddle, as "Horse to ride" in the menu Create.
const HORSE: [(&str, &str); 6] = [
    (
        "Figure",
        "(kind: Horse, height: 2.3, color: (0.34, 0.13, 0.045), accent: (0.84, 0.80, 0.72), \
         hair_color: (0.04, 0.02, 0.014), vest: true, vest_color: (0.26, 0.095, 0.035), \
         scarf_color: (0.085, 0.13, 0.36))",
    ),
    ("AnimationPlayer", "(model: \"Horse\")"),
    (
        "AnimationStates",
        "(states: [(name: \"Idle\"), (name: \"Move\", clips: [(clip: \"Walk\", at: 1.3), (clip: \"Trot\", at: 4), \
         (clip: \"Gallop\", at: 9)]), (name: \"Jump\", looping: false)], transitions: [(from: \"\", to: \"Jump\", \
         when: [(value: \"grounded\", is: Below(0.5))], fade: 0.12), (from: \"Jump\", to: \"Move\", \
         when: [(value: \"grounded\", is: Above(0.5))], fade: 0.15), (from: \"Idle\", to: \"Move\", \
         when: [(value: \"speed\", is: Above(0.2))], fade: 0.25), (from: \"Move\", to: \"Idle\", \
         when: [(value: \"speed\", is: Below(0.2))], fade: 0.3)])",
    ),
    ("Mount", "()"),
    ("CharacterController", "()"),
    ("Collider", "(shape: Capsule(radius: 0.5, height: 1.9), offset: (0, 0.95, 0))"),
];

/// The outer walls and the one between the rooms in 3D: middle and size.
fn walls() -> Vec<([f32; 2], [f32; 2])> {
    let (half_width, half_height) = (WIDTH * 0.5, HEIGHT * 0.5);
    // The wall between the rooms has a door in the middle.
    let part = (HEIGHT - DOOR) * 0.5;
    let beside_door = (DOOR + part) * 0.5;
    // They end at each other instead of lying in each other.
    let inner = part - 0.5;
    let shift = (part - inner) * 0.5;
    let mut walls = vec![
        ([0.0, half_height], [WIDTH + 1.0, 1.0]),
        ([half_width, 0.0], [1.0, HEIGHT - 1.0]),
        ([-half_width, 0.0], [1.0, HEIGHT - 1.0]),
        ([DIVIDER, beside_door - shift], [1.0, inner]),
        ([DIVIDER, shift - beside_door], [1.0, inner]),
    ];
    let ends = [-half_width - 0.5, half_width + 0.5];
    let gate = [GATE[0] - GATE[1] * 0.5, GATE[0] + GATE[1] * 0.5];
    for (from, to) in [(ends[0], gate[0]), (gate[1], ends[1])] {
        walls.push(([(from + to) * 0.5, -half_height], [to - from, 1.0]));
    }
    walls
}

/// The two courtyards in 2D, with fires in the night.
fn courtyards_2d(build: &mut Build) {
    let mut map = island(Game::Adventure, [20.0, 16.0], 8.0);
    paint(
        &mut map,
        &[
            ("Paths", "path", [-10, -5], [-7, -3]),
            ("Paths", "path", [-8, -3], [-6, 1]),
            ("Paths", "path", [-8, 0], [6, 1]),
            ("Paths", "slabs", [5, -4], [12, 4]),
            ("Walls", "wall", [-14, 10], [14, 10]),
            ("Walls", "wall", [-14, -10], [14, -10]),
            ("Walls", "wall", [-14, -10], [-14, 10]),
            ("Walls", "wall", [14, -10], [14, 10]),
            ("Walls", "wall", [3, 2], [3, 10]),
            ("Walls", "wall", [3, -10], [3, -2]),
        ],
    );
    sprinkle(
        &mut map,
        &["tuft", "blossoms", "tuft", "pebbles", "flowers"],
        5,
    );
    build.ground_2d(&map);
    // Moonlight. The fires and the gems do the rest.
    let night = Object::new("Night").part("Light2d", NIGHT_2D);
    build.decorate(night);
    for at in [
        [-12.4, 8.2],
        [-12.4, -8.6],
        [1.4, 3.2],
        [4.7, -3.2],
        [12.4, 8.2],
        [12.4, -8.6],
    ] {
        build.fire_2d(at, true);
    }
    for at in GEMS {
        build.lamp_2d(build.spot(at), [0.30, 0.95, 1.0], 1.3, 3.6);
    }
    for (name, at, size, foot) in [
        ("ruin", [-11.8, 2.4], 1.0, [1.3, 0.8]),
        ("ruin", [7.0, 7.4], 1.0, [1.3, 0.8]),
        ("chest", [12.0, 5.6], 1.0, [1.1, 0.7]),
        ("barrel", [0.9, -8.4], 1.0, [0.7, 0.5]),
        ("barrel", [1.8, -7.9], 1.0, [0.7, 0.5]),
        ("crate", [-0.4, -8.6], 1.0, [0.9, 0.6]),
        ("barrel", [5.0, 8.6], 1.0, [0.7, 0.5]),
        ("rock", [-3.6, -6.8], 1.0, [1.2, 0.7]),
        ("rock", [8.0, -7.6], 0.9, [1.0, 0.6]),
    ] {
        build.stands_2d(name, at, size, Some(foot));
    }
    build.stands_2d("tree_above", [-3.0, 7.0], 0.95, Some([0.7, 0.5]));
    build.all_stand_2d(
        "bush_above",
        &[
            [-12.4, -2.6, 0.9],
            [-4.6, -8.4, 0.9],
            [1.4, 8.4, 0.8],
            [12.4, 1.8, 0.8],
        ],
    );
    build.all_stand_2d(
        "tree_above",
        &[
            [-17.0, 6.0, 1.1],
            [-17.4, -5.0, 1.0],
            [-6.0, 12.4, 1.0],
            [6.0, 12.6, 1.1],
            [17.4, 7.4, 1.0],
            [17.0, -6.4, 1.1],
            [-2.0, -14.6, 1.0],
        ],
    );
    build.all_stand_2d(
        "fir_above",
        &[
            [-17.8, 1.0, 1.0],
            [-11.0, 12.2, 1.0],
            [0.4, 12.2, 1.0],
            [11.4, 12.4, 0.9],
            [17.8, 0.8, 1.0],
            [-9.0, -14.6, 1.0],
            [6.4, -14.6, 1.0],
        ],
    );
    build.air_2d(Air::Fireflies, [0.0, 0.0], [34.0, 26.0]);
}

/// Fires, pillars and what lies outside, in 3D.
fn around(build: &mut Build) {
    let (half_width, half_height) = (WIDTH * 0.5, HEIGHT * 0.5);
    let [wide, tall] = PILLAR;
    let pillar = Vec3::new(wide, tall, wide);
    for (x, z) in [
        (-half_width, -half_height),
        (half_width, -half_height),
        (-half_width, half_height),
        (half_width, half_height),
        (DIVIDER, -half_height),
        (DIVIDER, half_height),
    ] {
        build.stone_block("Tower", Vec3::new(x, 0.0, z), pillar, true);
    }
    // Torches beside the door and the gate.
    for z in [-1.0, 1.0] {
        let at = DOOR * 0.5 + 0.7;
        build.torch(Vec3::new(DIVIDER - 0.5, 1.2, z * at), -90.0);
        build.torch(Vec3::new(DIVIDER + 0.5, 1.2, z * at), 90.0);
    }
    for side in [-1.0, 1.0] {
        let x = GATE[0] + side * (GATE[1] * 0.5 + 0.6);
        build.torch(Vec3::new(x, 1.2, half_height + 0.5), 0.0);
    }
    build.fire(build.on_land(-12.4, -8.4));
    build.fire(build.on_land(12.4, 8.4));
    build.fire(build.on_land(1.2, -8.4));
    let [gate, _] = GATE;
    build.path(
        "Path",
        &[
            [-8.0, -4.0],
            [-7.6, 3.0],
            [gate, 10.0],
            [-6.0, 15.0],
            [-0.6, 19.0],
            [2.4, 22.0],
        ],
        2.0,
        "surface: Cobblestones, uneven: 1.4",
    );
    build.path(
        "Path",
        &[
            [-7.6, 2.0],
            [-2.0, 0.4],
            [3.0, 0.0],
            [8.0, -0.4],
            [10.6, 1.0],
        ],
        1.8,
        "surface: Cobblestones, uneven: 1.4, seed: 2, layer: -1",
    );
    build.stands("Ruin", "(kind: Ruin)", [-12.2, -3.0], 80.0);
    build.stands(
        "Ruin",
        "(kind: Ruin, seed: 2, broken: 0.4)",
        [6.4, -7.8],
        20.0,
    );
    build.stands("Chest", "(kind: Chest, open: 0.7)", [12.2, -8.0], -40.0);
    for (kind, at, turn) in [
        ("Barrel", [1.8, 8.3], 0.0),
        ("Barrel", [0.7, 8.6], 50.0),
        ("Crate", [-0.6, 8.4], 14.0),
        ("Barrel", [5.0, 8.4], 20.0),
    ] {
        build.stands(kind, &format!("(kind: {kind}, metal: true)"), at, turn);
    }
    build.bushes(&[
        [-12.6, 1.6, 0.8],
        [-4.0, -8.6, 0.9],
        [12.6, 4.6, 0.8],
        [6.2, 8.2, 0.7],
        [-14.6, 14.0, 1.1],
    ]);
    build.trees(&[
        [-11.8, 7.4, 3.8],
        [-18.2, -6.0, 6.2],
        [-19.0, 3.0, 6.8],
        [-17.4, 12.0, 6.0],
        [-15.0, -14.6, 5.8],
        [-7.0, -14.6, 6.6],
        [1.0, -14.0, 6.0],
        [8.0, -17.4, 5.6],
        [15.6, -14.0, 6.4],
        [18.6, -4.0, 6.0],
        [22.6, 6.4, 5.4],
        [18.6, 14.0, 5.6],
        [-12.0, 24.0, 5.2],
    ]);
    build.rocks(&[
        [1.6, 24.8, 1.5],
        [17.6, 20.0, 1.8],
        [-20.0, 18.0, 2.0],
        [4.4, 14.2, 1.1],
    ]);
    // Out on the lake, and a cliff that one can climb.
    build.thing("Jetty", "(kind: Jetty)", Vec3::new(5.0, -2.3, 21.6), 0.0);
    let rock = Vec3::new(-14.5, -0.3, 21.0);
    let size = Vec3::new(4.2, 5.0, 3.6);
    let climbed = build.stone_block("Lookout", rock, size, true);
    build.scene.get(climbed).add_part("Climbable", "()");
    build.fire(rock + Vec3::Y * size.y);
    build.far_islands(&[
        [-60.0, -74.0, 26.0, 50.0],
        [38.0, -90.0, 30.0, 210.0],
        [92.0, 20.0, 24.0, 10.0],
    ]);
    build.air(Air::Fireflies, [0.0, 6.0], [40.0, 40.0]);
    // It waits beside the gate.
    let horse = Object::new("Horse")
        .at(build.on_land(-4.4, 14.6))
        .rotation(Quat::from_rotation_y(0.9));
    let horse = HORSE
        .iter()
        .fold(horse, |horse, (name, part)| horse.part(name, *part));
    build.scene.add(horse);
}

pub fn build(build: &mut Build) {
    let flat = build.flat();
    build.lay_out(Plan::Ground);
    if flat {
        courtyards_2d(build);
    } else {
        build.floor(WIDTH, HEIGHT);
        for (at, size) in walls() {
            build.solid("Wall", Look::Stone, at, size, WALL_HEIGHT);
        }
        around(build);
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
    if !flat {
        build.add_script(player, "rider", &[]);
    }
    build.camera(Rig::Walker, player);

    let done = "All gems found! Press R or tap here to play again";
    let counter: [(&str, Value); 3] = [
        ("count", "Gem".into()),
        ("label", "Gems left".into()),
        ("done", done.into()),
    ];
    let mut buttons: Vec<Button> = FOUR_WAY.into();
    build.help("Move", "WASD or arrows");
    if !flat {
        buttons.extend([Button::Jump, Button::Dive, Button::Ride]);
        build.help("Jump", "Space");
        build.help("Dive", "C, in the water");
        build.help("Ride", "E, next to the horse outside of the gate");
    }
    build.status("Gems", "Gems left: 3", Some(("counter", &counter)));
    build.message();
    build.touch(&buttons);
}
