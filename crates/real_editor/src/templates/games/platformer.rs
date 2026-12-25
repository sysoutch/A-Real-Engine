//! Jump and run: platforms in a row, coins above them.

use real_engine::glam::{IVec2, Vec3};

use crate::templates::build::{Build, Button, Plan, Rig, FOUR_WAY, TWO_WAY};
use crate::templates::looks::Look;
use crate::templates::options::{Angle, Camera};
use crate::tiles::{first_map, MEADOW};

const THICKNESS: f32 = 0.5;
/// Middle, height of the top, and width.
const PLATFORMS: [(f32, f32, f32); 3] = [(6.0, 1.6, 3.0), (11.5, 3.0, 3.0), (17.0, 2.2, 4.0)];
/// Middle and width of the two stretches of ground, with a gap between them.
const GROUND: [(f32, f32); 2] = [(1.0, 18.0), (26.0, 10.0)];
const COIN_ABOVE: f32 = 1.2;
/// A lower jump than in 3D, because a 2D player is smaller on the screen.
const JUMP_2D: f32 = 9.0;

/// Ground and platforms in 3D.
fn solid(build: &mut Build) {
    for (middle, width) in GROUND {
        build.solid("Ground", Look::Ground, [middle, -0.5], [width, 1.0], 0.0);
        build.verge(middle - width * 0.5, middle + width * 0.5);
    }
    build.hills();
    for (middle, top, width) in PLATFORMS {
        let at = [middle, top - THICKNESS * 0.5];
        build.solid("Platform", Look::Stone, at, [width, THICKNESS], 0.0);
        build.pickup("Coin", Look::Gold, [middle, top + COIN_ABOVE]);
    }
    build.pickup("Coin", Look::Gold, [28.0, COIN_ABOVE]);
}

/// The layer, the tile, and the columns and rows it goes from and to. Row 0 is
/// the first one above the ground.
type Patch = (&'static str, &'static str, [i32; 2], [i32; 2]);

/// The level in 2D. It is painted with tiles, so that it can be painted on.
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

fn painted(build: &mut Build) {
    let mut map = first_map(MEADOW);
    for (layer, tile, from, to) in PATCHES {
        let cell = map.cell_from(tile).expect("the name is fine");
        let layer = map.layer(layer).expect("every new map has it");
        map.fill(
            layer,
            IVec2::from_array(*from),
            IVec2::from_array(*to),
            cell,
        );
    }
    build.level(&map);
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
    build.help(
        "Move",
        if sideways {
            "A and D, or arrows"
        } else {
            "WASD or arrows"
        },
    );
    build.help("Jump", "Space");
    build.status("Coins", "Coins left: 4", Some(("counter", &[])));
    build.touch(&buttons);
}
