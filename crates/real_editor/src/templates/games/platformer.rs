//! Jump and run: platforms in a row, coins above them.

use real_engine::glam::{Vec2, Vec3};

use crate::templates::build::{Build, Button, Plan, Rig, FOUR_WAY, TWO_WAY};
use crate::templates::flat::{paint, Patch};
use crate::templates::land::{hill, inside, shore, usual, Land};
use crate::templates::looks::Look;
use crate::templates::options::{Angle, Camera};
use crate::templates::things::Air;
use crate::tiles::{first_map, MEADOW};

/// Two islands with cliffs between them, and the sea around both.
pub const LAND: Land = Land {
    file: "terrain/islands.terrain",
    middle: [12.0, -6.0],
    blocks: [5, 4],
    cell: 0.5,
    height,
    paint: usual,
};
/// From where to where the water between the islands is.
const GAP: [f32; 2] = [10.2, 20.8];

fn height(at: Vec2) -> f32 {
    let first = inside(at, [-1.0, -5.0], [16.0, 13.5], 6.0);
    let second = inside(at, [31.0, -5.0], [14.0, 13.0], 6.0);
    let mut high = shore(first.max(second));
    high += hill(at, [-7.0, -14.5], 8.5, 5.5) + hill(at, [3.0, -16.0], 6.0, 2.8);
    high += hill(at, [30.0, -14.0], 9.0, 6.5) + hill(at, [39.0, -10.0], 6.0, 3.0);
    // Steep on both sides of the water in the middle, so that one has to jump.
    let into = (at.x - GAP[0]).min(GAP[1] - at.x) + (at.y * 0.9).sin() * 0.25;
    let cut = (into / 0.9).clamp(0.0, 1.0);
    high + (-4.4 - high) * cut * cut * (3.0 - 2.0 * cut)
}

/// The pillars of the platforms stand on the bottom of the sea.
const PILLAR_FOOT: f32 = -4.2;
/// Middle, height of the top, and width.
const PLATFORMS: [(f32, f32, f32); 3] = [(6.0, 1.6, 3.0), (11.5, 3.0, 3.0), (17.0, 2.2, 4.0)];
const COIN_ABOVE: f32 = 1.2;
/// A lower jump than in 3D, because a 2D player is smaller on the screen.
const JUMP_2D: f32 = 9.0;

/// Ground and platforms in 3D.
fn solid(build: &mut Build) {
    build.floor(0.0, 0.0);
    for (middle, top, width) in PLATFORMS {
        let foot = if middle < GAP[0] { -0.3 } else { PILLAR_FOOT };
        let at = [middle, (top + foot) * 0.5];
        build.solid("Platform", Look::Stone, at, [width, top - foot], 0.0);
        build.pickup("Coin", Look::Gold, [middle, top + COIN_ABOVE]);
    }
    build.pickup("Coin", Look::Gold, [28.0, COIN_ABOVE]);
    around(build);
}

/// What there is to see and to find beside the way.
fn around(build: &mut Build) {
    build.path(
        "Path",
        &[[-9.0, 0.6], [-5.0, 0.0], [0.0, 0.3], [4.0, 0.0]],
        1.7,
        "sides: Stones",
    );
    let far_side = [
        [21.6, 0.0],
        [25.0, 0.2],
        [29.0, 0.0],
        [33.0, -1.2],
        [36.0, -4.0],
    ];
    build.path("Path", &far_side, 1.7, "sides: Stones, seed: 2");
    build.trees(&[
        [-10.8, -6.6, 5.2],
        [-3.2, -8.2, 4.6],
        [1.8, -6.6, 5.6],
        [7.6, -5.4, 4.4],
        [-7.0, -13.0, 5.4],
        [-3.2, -12.5, 4.2],
        [3.4, -14.8, 5.0],
        [23.5, -5.6, 4.8],
        [27.6, -8.0, 5.8],
        [36.5, -7.6, 5.0],
        [31.0, -12.8, 5.2],
        [40.5, -3.0, 4.4],
    ]);
    build.bushes(&[
        [-8.6, -2.6, 1.0],
        [-1.0, -3.0, 0.8],
        [9.0, -3.4, 0.9],
        [22.4, -3.0, 0.9],
        [31.2, -4.0, 1.1],
        [-6.4, 4.4, 0.7],
        [26.0, 4.2, 0.7],
    ]);
    build.rocks(&[
        [-11.6, 1.8, 1.5],
        [2.6, 5.4, 1.1],
        [9.2, 3.4, 1.2],
        [22.0, 3.0, 1.4],
        [34.5, 3.6, 1.7],
        [12.6, -9.0, 2.6],
        [18.4, -12.0, 3.2],
    ]);
    build.stands("Ruin", "(kind: Ruin)", [-6.6, -4.8], 25.0);
    build.stands(
        "Ruin",
        "(kind: Ruin, seed: 3, broken: 0.5)",
        [-4.9, -7.4],
        70.0,
    );
    // Down to the water, and out on it.
    let jetty = Vec3::new(-2.0, -2.2, 11.5);
    build.thing("Jetty", "(kind: Jetty)", jetty, 90.0);
    build.thing("Raft", "(kind: Raft)", Vec3::new(4.2, -1.25, 14.0), 24.0);
    build.stands("Barrel", "(kind: Barrel)", [-4.6, 5.0], 0.0);
    build.stands("Crate", "(kind: Crate)", [-5.7, 5.3], 18.0);
    // A tower that one can climb, with something on top.
    let tower = Vec3::new(4.4, -0.3, -9.6);
    let size = Vec3::new(3.4, 5.2, 3.4);
    let climbed = build.stone_block("Tower", tower, size, true);
    build.scene.get(climbed).add_part("Climbable", "()");
    let up = tower + Vec3::Y * size.y;
    build.thing("Chest", "(kind: Chest, open: 0.8)", up, 0.0);
    // Someone is glad to see you.
    build.someone(
        "Friend",
        "(height: 1.4, head: 1.2, hair: Curly, hat: None, shirt: (0.86, 0.52, 0.035), scarf: true)",
        "Wave",
        [32.6, -2.6],
        -70.0,
    );
    build.fire(build.on_land(34.6, -4.6));
    build.far_islands(&[
        [-34.0, -74.0, 20.0, 20.0],
        [20.0, -92.0, 30.0, 140.0],
        [74.0, -60.0, 24.0, 250.0],
        [104.0, 4.0, 26.0, 80.0],
    ]);
    build.air(Air::Pollen, [12.0, -4.0], [50.0, 22.0]);
}

/// The level in 2D. It is painted with tiles, so that it can be painted on. Row 0 is the
/// first one above the ground.
const PATCHES: &[Patch] = &[
    // Ground with a lake in the middle, and a cliff at both ends.
    ("Ground", "grass", [-26, -20], [9, -1]),
    ("Ground", "grass", [21, -20], [54, -1]),
    ("Ground", "grass", [-26, 0], [-10, 5]),
    ("Ground", "grass", [38, 0], [54, 6]),
    ("In front", "water", [10, -4], [20, -4]),
    ("In front", "deep water", [10, -20], [20, -5]),
    // Rock in the earth.
    ("Ground", "stone", [-26, -20], [-8, -5]),
    ("Ground", "stone", [-16, -4], [-11, -3]),
    ("Ground", "stone", [2, -20], [7, -6]),
    ("Ground", "stone", [26, -20], [36, -5]),
    ("Ground", "stone", [43, -4], [54, 2]),
    // Behind the ground, for the corners of the rock and the cave.
    ("Behind", "wall", [-26, -20], [8, -2]),
    ("Behind", "wall", [22, -20], [54, -2]),
    ("Behind", "wall", [39, -1], [54, 5]),
    // A cave with crystals.
    ("Ground", "", [-4, -4], [1, -3]),
    ("Ground", "crystal", [-3, -4], [-3, -4]),
    ("Ground", "crystal", [0, -4], [0, -4]),
    // One jumps up through planks. The island is solid.
    ("Ground", "planks", [5, 1], [7, 1]),
    ("Ground", "grass", [11, 2], [13, 2]),
    ("Behind", "vine", [11, 1], [11, 1]),
    ("Behind", "vine", [13, 1], [13, 1]),
    ("Ground", "planks", [16, 1], [19, 1]),
    // A hill.
    ("Ground", "slope", [24, 0], [24, 0]),
    ("Ground", "grass", [25, 0], [31, 0]),
    ("Ground", "slope, mirrored", [32, 0], [32, 0]),
    ("Ground", "brick", [35, 0], [37, 0]),
    ("Ground", "crate", [36, 1], [37, 1]),
    // Plants and signs.
    ("Behind", "sign", [-6, 0], [-6, 0]),
    ("Behind", "bush", [-9, 0], [-9, 0]),
    ("Behind", "flower", [-8, 0], [-8, 0]),
    ("Behind", "tuft", [-3, 0], [-2, 0]),
    ("Behind", "mushroom", [0, 0], [0, 0]),
    ("Behind", "flower", [2, 0], [2, 0]),
    ("Behind", "fence", [7, 0], [9, 0]),
    ("Behind", "flower", [12, 3], [12, 3]),
    ("Behind", "tuft", [13, 3], [13, 3]),
    ("Behind", "tuft", [21, 0], [21, 0]),
    ("Behind", "rock", [22, 0], [22, 0]),
    ("Behind", "bush", [26, 1], [26, 1]),
    ("Behind", "flower", [27, 1], [27, 1]),
    ("Behind", "mushroom", [30, 1], [30, 1]),
    ("Behind", "fence", [33, 0], [34, 0]),
    ("Behind", "bush", [-13, 6], [-13, 6]),
    ("Behind", "tuft", [-11, 6], [-10, 6]),
    ("Behind", "bush", [40, 7], [40, 7]),
    ("In front", "tuft", [-7, 0], [-7, 0]),
    ("In front", "tuft", [4, 0], [4, 0]),
    ("In front", "tuft", [29, 1], [29, 1]),
    ("In front", "tuft", [23, 0], [23, 0]),
];
/// Above both kinds of platforms and on the hill.
const COINS: [[f32; 2]; 4] = [[6.5, 2.0], [12.5, 3.0], [18.0, 2.0], [28.5, 1.0]];

/// What someone who gets all coins of the level in 2D presses at a place: to
/// the right, and jump. For tests and pictures.
pub(crate) fn keys_at(x: f32, coins: &[Vec3]) -> (bool, bool) {
    let next = coins.iter().map(|coin| coin.x).reduce(f32::min);
    let edges = [3.0, 7.6, 13.6, 19.6];
    let jumps = edges
        .iter()
        .any(|edge| (edge - 0.3..edge + 0.2).contains(&x));
    // Lets itself fall onto the next coin.
    (next.is_some_and(|next| x < next), jumps)
}

/// Trees behind the level in 2D: across, up and how large.
const TREES: [(&str, &[[f32; 3]]); 4] = [
    (
        "blossom",
        &[
            [-5.0, 0.0, 1.0],
            [8.6, 0.0, 0.85],
            [28.4, 1.0, 0.9],
            [41.5, 7.0, 0.9],
        ],
    ),
    (
        "tree",
        &[
            [-14.4, 6.0, 1.0],
            [1.6, 0.0, 1.05],
            [23.2, 0.0, 0.95],
            [34.2, 0.0, 1.0],
        ],
    ),
    (
        "fir",
        &[
            [-11.2, 6.0, 0.9],
            [-8.4, 0.0, 1.0],
            [4.4, 0.0, 0.8],
            [30.6, 1.0, 0.95],
            [45.0, 7.0, 1.0],
        ],
    ),
    ("bush", &[[-2.6, 0.0, 0.8], [25.8, 1.0, 0.8]]),
];

fn painted(build: &mut Build) {
    let mut map = first_map(MEADOW);
    paint(&mut map, PATCHES);
    build.level(&map, Vec2::ZERO);
    for (name, places) in TREES {
        build.all_stand_2d(name, places);
    }
    for [x, ground] in COINS {
        build.pickup("Coin", Look::Gold, [x, ground + COIN_ABOVE]);
    }
}

pub fn build(build: &mut Build) {
    build.lay_out(Plan::Side);
    match build.flat() {
        true => painted(build),
        false => solid(build),
    }

    let player = build.player([-4.0, 0.0]);
    if build.flat() {
        build
            .scene
            .get(player)
            .set_value("run", "jump", JUMP_2D.into());
    }
    build.camera(Rig::Walker, player);

    let recipe = build.recipe;
    let sideways = build.flat()
        || (recipe.camera == Some(Camera::ThirdPerson) && recipe.angle == Some(Angle::Side));
    let mut buttons: Vec<Button> = match sideways {
        true => TWO_WAY.into(),
        false => FOUR_WAY.into(),
    };
    buttons.push(Button::Jump);
    if !build.flat() {
        buttons.push(Button::Dive);
    }
    build.help(
        "Move",
        if sideways {
            "A and D, or arrows"
        } else {
            "WASD or arrows"
        },
    );
    build.help("Jump", "Space");
    if !build.flat() {
        build.help("Dive", "C, in the water");
    }
    build.status("Coins", "Coins left: 4", Some(("counter", &[])));
    build.touch(&buttons);
}
