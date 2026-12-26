//! Hybrid: one course of crates and coins that looks 3D, low poly, 2D or like pixel art,
//! seen from every side, and each of them can be made of letters. Whoever plays changes
//! all of it at any time.
//!
//! Figures move in the same 3D world all the time. What they stand on is apart from
//! what is seen, and `hybrid.lua` switches the groups inside "World" on and off.

use real_engine::glam::{IVec2, Quat, Vec2, Vec3};
use real_tiles::{Layer, TileMap};

use crate::templates::art::Picture;
use crate::templates::build::{
    Brick, Build, Button, Plan, Start, BRICK, FOUR_WAY, ISOMETRIC_SIDE_OFFSET, PLAYER_HEIGHT,
    SIDE_OFFSET,
};
use crate::templates::flat::{paint, shadow, sprinkle, Patch};
use crate::templates::land::{inside, shore, usual, Land};
use crate::templates::options::{Angle, Camera, Kind};
use crate::templates::scene::{vector, Object};
use crate::templates::things::Air;
use crate::tiles::{first_map, ISLAND, MEADOW};

/// Two level islands with water between them, so that all looks agree about the ground.
pub const LAND: Land = Land {
    file: "terrain/hybrid.terrain",
    middle: [15.0, -1.0],
    blocks: [5, 3],
    cell: 0.5,
    height,
    paint: usual,
};
/// From where to where the water between the islands is.
const GAP: [f32; 2] = [10.0, 21.0];

fn height(at: Vec2) -> f32 {
    let first = inside(at, [-2.5, -1.0], [16.5, 13.0], 6.0);
    let second = inside(at, [33.0, -1.0], [16.5, 13.0], 6.0);
    let high = shore(first.max(second));
    // Steep on both sides of the water.
    let into = (at.x - GAP[0]).min(GAP[1] - at.x) + (at.y * 0.9).sin() * 0.3;
    let cut = (into / 0.6).clamp(0.0, 1.0);
    high + (-4.4 - high) * cut * cut * (3.0 - 2.0 * cut)
}

/// Where one can walk in flat worlds: from the left to the right, and from far to near.
const ACROSS: [f32; 2] = [-14.0, 44.0];
const DEEP: [f32; 2] = [-8.0, 6.0];
const WALL: f32 = 8.0;

/// Crates: the first and the last column, and the first and the last layer.
type Pile = ([i32; 2], [i32; 2]);
const PILES: [Pile; 7] = [
    ([-12, -10], [0, 1]),
    ([5, 7], [0, 0]),
    // These float over the water.
    ([11, 13], [1, 1]),
    ([16, 19], [0, 0]),
    ([26, 28], [0, 0]),
    ([29, 31], [0, 1]),
    ([38, 39], [0, 1]),
];
/// Rows of crates, from far to near.
const ROWS: [i32; 3] = [-1, 0, 1];
/// Across, and how high the ground below is.
const COINS: [[f32; 2]; 6] = [
    [-10.5, 2.0],
    [6.5, 1.0],
    [12.5, 2.0],
    [18.0, 1.0],
    [30.5, 2.0],
    [39.0, 2.0],
];
const COIN_ABOVE: f32 = 1.2;
const COIN_SIZE: f32 = 0.7;

/// What the settings of a plant are in 3D, and its pictures from the side and from above.
struct Sort {
    plant: &'static str,
    side: &'static str,
    above: &'static str,
}

const TREE: Sort = Sort {
    plant: "kind: Leafy",
    side: "tree",
    above: "tree_above",
};
const FIR: Sort = Sort {
    plant: "kind: Fir",
    side: "fir",
    above: "fir_above",
};
const BLOSSOM: Sort = Sort {
    plant: "kind: Leafy, leaf_color: (0.86, 0.36, 0.46), blossoms: 0.6",
    side: "blossom",
    above: "blossom_above",
};
const BUSH: Sort = Sort {
    plant: "kind: Bush",
    side: "bush",
    above: "bush_above",
};

/// Across, away from the way of the player towards positive, and how tall.
const PLANTS: [(Sort, &[[f32; 3]]); 4] = [
    (
        TREE,
        &[
            [-7.5, -6.0, 5.0],
            [3.0, -7.0, 5.4],
            [23.8, -6.0, 4.8],
            [35.5, -7.2, 5.4],
            [-12.0, 5.6, 4.0],
        ],
    ),
    (
        FIR,
        &[
            [-11.0, -7.4, 5.6],
            [8.0, -7.6, 5.0],
            [32.0, -8.2, 5.8],
            [42.0, -5.4, 5.2],
        ],
    ),
    (
        BLOSSOM,
        &[[-3.0, -5.2, 4.6], [28.0, -6.4, 5.0], [39.0, -7.6, 4.6]],
    ),
    (
        BUSH,
        &[
            [-9.2, -4.2, 1.2],
            [0.4, -4.0, 1.0],
            [7.6, 4.8, 0.9],
            [22.8, -3.6, 1.1],
            [33.6, 4.6, 1.0],
            [37.4, -4.4, 1.2],
        ],
    ),
];
/// The settings of a `Prop`, its picture, across, towards the player, and its turn.
const THINGS: [(&str, &str, f32, f32, f32); 6] = [
    ("(kind: Chest)", "chest", 1.8, -3.4, 0.0),
    ("(kind: Barrel)", "barrel", -6.0, -3.2, 0.0),
    ("(kind: Barrel)", "barrel", -5.0, -3.6, 40.0),
    ("(kind: Rock)", "rock", 8.6, -4.0, 20.0),
    ("(kind: Rock, seed: 3)", "rock", 24.4, 4.4, 80.0),
    ("(kind: Ruin)", "ruin", 35.0, -4.2, 25.0),
];

/// The flat world from the side. Row 0 is the first one above the ground.
const PATCHES: &[Patch] = &[
    ("Ground", "grass", [-34, -20], [9, -1]),
    ("Ground", "grass", [21, -20], [64, -1]),
    ("Ground", "grass", [-34, 0], [-15, 4]),
    ("Ground", "grass", [44, 0], [64, 5]),
    ("In front", "water", [10, -2], [20, -2]),
    ("In front", "deep water", [10, -20], [20, -3]),
    ("Ground", "stone", [-34, -20], [-10, -5]),
    ("Ground", "stone", [0, -20], [7, -4]),
    ("Ground", "stone", [26, -20], [38, -5]),
    ("Behind", "wall", [-34, -20], [8, -2]),
    ("Behind", "wall", [22, -20], [64, -2]),
    ("Behind", "tuft", [-7, 0], [-6, 0]),
    ("Behind", "flower", [-2, 0], [-2, 0]),
    ("Behind", "mushroom", [2, 0], [2, 0]),
    ("Behind", "fence", [8, 0], [9, 0]),
    ("Behind", "tuft", [21, 0], [21, 0]),
    ("Behind", "flower", [24, 0], [24, 0]),
    ("Behind", "rock", [33, 0], [33, 0]),
    ("Behind", "flower", [36, 0], [36, 0]),
    ("Behind", "tuft", [41, 0], [42, 0]),
    ("In front", "tuft", [-4, 0], [-4, 0]),
    ("In front", "tuft", [3, 0], [3, 0]),
    ("In front", "tuft", [34, 0], [34, 0]),
];

/// How much larger pictures of people are, to be as tall as those in 3D.
const PERSON: f32 = 1.5;
/// Flat worlds seen from above are looked at as steeply as their pictures were taken.
const STEEP: Vec3 = Vec3::new(0.0, 17.32, 10.0);
/// Lower than right above, so that pictures and faces are seen too.
const ABOVE: Vec3 = Vec3::new(0.0, 16.0, 8.0);
const FACING: Vec3 = Vec3::new(0.0, 0.0, 20.0);

/// Leans back to the camera, for worlds that are flat.
const LEANING: &str = "(lean: 1)";

pub fn build(build: &mut Build) {
    build.lay_out_dry(Plan::Side);
    let flat = build.recipe.kind == Kind::TwoD;
    let above = build.recipe.angle == Some(Angle::TopDown);

    let world = build.scene.add(Object::new("World"));
    build.group("Crates", world, true, solids);
    build.group("Flat ground", world, flat, flat_ground);
    build.group("World 3D", world, !flat, world_3d);
    build.group("Models", world, !flat, models);
    build.group("Cutouts", world, false, |build| {
        standing(build, |sort| sort.side, "()", false)
    });
    build.group("Flat side", world, flat && !above, flat_side);
    build.group("Flat above", world, flat && above, flat_above);
    for [x, ground] in COINS {
        coin(build, Vec3::new(x, ground + COIN_ABOVE, 0.0), flat);
    }

    let player = build.player([-4.0, 0.0]);
    let first = build.recipe.first_camera() == Some(Camera::FirstPerson);
    pictures_of_player(build, player, flat.then_some(above));
    let start = match build.recipe.angle {
        _ if first => Start::Eyes,
        Some(Angle::Side) if flat => Start::Offset(FACING),
        Some(Angle::TopDown) if flat => Start::Offset(STEEP),
        Some(Angle::Side) => Start::Offset(SIDE_OFFSET),
        Some(Angle::TopDown) => Start::Offset(ABOVE),
        Some(Angle::Isometric) => Start::Offset(ISOMETRIC_SIDE_OFFSET),
        Some(Angle::Free) | None => Start::Behind,
    };
    let plan = if above { Plan::Ground } else { Plan::Side };
    build.every_camera(player, start, flat, build.sky_of(plan));

    let view = match build.recipe.angle {
        _ if first => "First person",
        Some(Angle::Side) => "Side",
        Some(Angle::TopDown) => "From above",
        Some(Angle::Isometric) => "Isometric",
        Some(Angle::Free) | None => "Third person",
    };
    choices(build, if flat { "2D" } else { "3D" }, view);

    build.help("Move", "WASD or arrows");
    build.help("Jump", "Space");
    build.help("Look of the world", "L");
    build.help("ASCII", "T");
    build.help("Camera", "V");
    let left = format!("Coins left: {}", COINS.len());
    let below = "(anchor: Top, position: (0, 172))";
    build.status_at(below, "Coins", &left, Some(("counter", &[])));
    let mut buttons = FOUR_WAY.to_vec();
    buttons.push(Button::Jump);
    build.touch(&buttons);
}

/// The middle of every crate.
fn crates() -> impl Iterator<Item = Vec3> {
    PILES.iter().flat_map(|([left, right], [low, high])| {
        (*left..=*right).flat_map(move |x| {
            (*low..=*high).flat_map(move |y| {
                ROWS.map(|z| Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32))
            })
        })
    })
}

/// A box that nobody sees and everybody bumps into.
fn block(build: &mut Build, name: &str, from: Vec3, to: Vec3) {
    let size = to - from;
    let shape = format!("(shape: Box(size: {}))", vector(size));
    let block = Object::new(name)
        .at((from + to) * 0.5)
        .part("Collider", shape);
    build.scene.add(block);
}

/// The crates as all looks have them.
fn solids(build: &mut Build) {
    for ([left, right], [low, high]) in PILES {
        let from = Vec3::new(left as f32, low as f32, -1.5);
        let to = Vec3::new(right as f32 + 1.0, high as f32 + 1.0, 1.5);
        block(build, "Crates", from, to);
    }
}

/// Without the ground of the 3D world there are floors, and walls around them.
fn flat_ground(build: &mut Build) {
    let ([left, right], [far, near]) = (ACROSS, DEEP);
    for [from, to] in [[left, GAP[0]], [GAP[1], right]] {
        let (from, to) = (Vec3::new(from, -1.0, far), Vec3::new(to, 0.0, near));
        block(build, "Floor", from, to);
    }
    for [x, z, to_x, to_z] in [
        [left - 1.0, far, left, near],
        [right, far, right + 1.0, near],
        [left, far - 1.0, right, far],
        [left, near, right, near + 1.0],
    ] {
        block(
            build,
            "Wall",
            Vec3::new(x, -1.0, z),
            Vec3::new(to_x, WALL, to_z),
        );
    }
}

fn world_3d(build: &mut Build) {
    build.floor(0.0, 0.0);
    build.water();
    for at in crates() {
        let shown = Object::new("Crate")
            .at(at - Vec3::Y * BRICK * 0.5)
            .part("Prop", Brick::Wood.prop())
            .part("EdgeBlend", "(amount: 0)");
        build.scene.add(shown);
    }
    let ways: [&[[f32; 2]]; 2] = [
        &[[-13.0, 0.4], [-8.0, 0.0], [-2.0, 0.3], [4.4, 0.0]],
        &[[21.6, 0.0], [23.5, 0.2], [25.4, 0.0]],
    ];
    for way in ways {
        build.path("Path", way, 1.7, "sides: Stones");
    }
    build.far_islands(&[
        [-34.0, -74.0, 20.0, 20.0],
        [20.0, -92.0, 30.0, 140.0],
        [74.0, -60.0, 24.0, 250.0],
        [104.0, 4.0, 26.0, 80.0],
    ]);
    build.air(Air::Pollen, [15.0, -2.0], [50.0, 16.0]);
}

/// What stands beside the way in 3D.
fn models(build: &mut Build) {
    for (sort, places) in &PLANTS {
        for (index, [x, z, tall]) in places.iter().copied().enumerate() {
            let at = build.on_land(x, z);
            let plant = Object::new(if tall > 2.0 { "Tree" } else { "Bush" })
                .rotation(Quat::from_rotation_y(index as f32 * 2.1));
            let plant = match tall > 2.0 {
                false => plant
                    .at(at)
                    .scale(tall, tall, tall)
                    .part("Plant", format!("({}, seed: {})", sort.plant, index + 1)),
                true => {
                    let wide = tall * if sort.side == "fir" { 0.62 } else { 0.88 };
                    let trunk = tall * 0.045;
                    let size = format!("height: {tall}, width: {wide}, trunk: {trunk}");
                    plant
                        .at(at - Vec3::Y * 0.08)
                        .part("Plant", format!("({}, {size})", sort.plant))
                }
            };
            build.decorate(plant);
        }
    }
    for (prop, name, x, z, turn) in THINGS {
        build.stands(&title(name), prop, [x, z], turn);
    }
}

fn title(name: &str) -> String {
    name[..1].to_uppercase() + &name[1..]
}

/// How many times as large a picture is for something so tall.
fn times(name: &str, tall: f32) -> f32 {
    match tall > 2.0 {
        true => tall / Picture::of(name).size[1],
        false => tall,
    }
}

/// The same beside the way as pictures that stand in the world.
fn standing(build: &mut Build, picture: fn(&Sort) -> &'static str, how: &'static str, flat: bool) {
    let mut stand = |name: &str, x: f32, z: f32, times: f32| {
        let ground = if flat { 0.0 } else { build.on_land(x, z).y };
        let mut object = Object::new(&title(name.trim_end_matches("_above")))
            .at(Vec3::new(x, ground, z))
            .shows(name, times);
        if flat {
            object = lifted(object, name, times);
        }
        build.decorate(object.part("Standing", how));
    };
    for (sort, places) in &PLANTS {
        for [x, z, tall] in places.iter().copied() {
            let name = picture(sort);
            stand(name, x, z, times(name, tall));
        }
    }
    for (_, name, x, z, _) in THINGS {
        stand(name, x, z, 1.0);
    }
}

/// The lower edge of a picture stands on flat ground, which would hide what is below.
fn lifted(object: Object, name: &str, times: f32) -> Object {
    let picture = Picture::of(name);
    let below = (picture.size[1] * 0.5 + picture.origin[1]) * times;
    let place = object.place() + Vec3::new(0.0, below, below);
    object.at(place).unlit()
}

fn flat_side(build: &mut Build) {
    build.backdrop();
    let mut map = first_map(MEADOW);
    paint(&mut map, PATCHES);
    for layer in &mut map.layers {
        layer.solid = false;
    }
    const FILE: &str = "levels/side.tilemap.ron";
    build.file(FILE, map.to_ron());
    let level = Object::new("Level")
        .at(Vec3::NEG_Z * 0.5)
        .part("Tilemap", format!("(map: {FILE:?}, solid: false)"));
    build.scene.add(level);
    for at in crates().filter(|at| at.z == 0.0) {
        let shown = Object::new("Crate")
            .at(at.with_z(-0.4))
            .pictured("brick", 1.0);
        build.scene.add(shown);
    }
    for (sort, places) in &PLANTS {
        for [x, z, tall] in places.iter().copied().filter(|place| place[1] < 0.0) {
            let tree = Object::new(&title(sort.side))
                .at(Vec3::new(x, 0.0, -0.9 + z * 0.01))
                .shows(sort.side, times(sort.side, tall));
            build.decorate(tree);
        }
    }
}

fn flat_above(build: &mut Build) {
    let mut map = TileMap::new(ISLAND, 1.0);
    // They lie on each other like sheets of paper.
    let names = ["Water", "Sand", "Grass", "Paths", "Plants"];
    let sheets = names.iter().enumerate();
    map.layers = sheets
        .map(|(index, name)| Layer::new(*name, index as f32 * 0.01 - 0.05).only_picture())
        .collect();
    paint(&mut map, &[("Water", "water", [-40, -26], [70, 26])]);
    for (layer, tile, above) in [("Sand", "sand", -1.1), ("Grass", "grass", -0.16)] {
        let cell = map.cell_from(tile).expect("the name is fine");
        let layer = map.layer(layer).expect("it was just made");
        for x in -30..60 {
            for y in -20..20 {
                // The middle of the tile, which lies turned.
                if height(Vec2::new(x as f32 + 0.5, -y as f32 - 0.5)) > above {
                    map.layers[layer].set(IVec2::new(x, y), cell);
                }
            }
        }
    }
    paint(
        &mut map,
        &[
            ("Paths", "path", [-13, -1], [4, 0]),
            ("Paths", "path", [22, -1], [25, 0]),
        ],
    );
    sprinkle(&mut map, &["tuft", "flowers", "pebbles", "tuft"], 9);
    const FILE: &str = "levels/above.tilemap.ron";
    build.file(FILE, map.to_ron());
    let level = Object::new("Level")
        .rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
        .part("Tilemap", format!("(map: {FILE:?}, solid: false)"));
    build.scene.add(level);
    let tall = Picture::of("block_above").size[1];
    for at in crates() {
        // Its picture begins at the lower edge in front.
        let from = at + Vec3::new(0.0, tall * 0.5 - 0.5, BRICK * 0.5);
        let shown = Object::new("Crate")
            .at(from)
            .pictured("block_above", 1.0)
            .unlit()
            .part("Standing", LEANING);
        build.scene.add(shown);
    }
    standing(build, |sort| sort.above, LEANING, true);
}

/// A coin with its model and its picture inside.
fn coin(build: &mut Build, at: Vec3, flat: bool) {
    let shape = format!(
        "(shape: Box(size: {}), sensor: true)",
        vector(Vec3::splat(COIN_SIZE))
    );
    let coin = Object::new("Coin")
        .at(at)
        .part("Collider", shape)
        .script("pickup", &[]);
    let coin = build.scene.add(coin);
    let model = Object::new("Model")
        .at(Vec3::NEG_Y * 0.45)
        .part("Prop", "(kind: Coin)");
    let picture = Object::new("Picture")
        .pictured("coin", 1.2)
        .unlit()
        .part("Standing", LEANING);
    for (object, on) in [(model, !flat), (picture, flat)] {
        build.scene.add(object.inside(coin).starting(on));
    }
}

/// Someone from the side and from all around, next to the body in 3D. `flat` is whether
/// a flat world is seen from above, if it is flat at the start.
fn pictures_of_player(build: &mut Build, player: usize, flat: Option<bool>) {
    for (label, name, on) in [
        ("Side picture", "hero", flat == Some(false)),
        ("Picture", "walker", flat == Some(true)),
    ] {
        let mut shown = Object::new(label)
            .at(Vec3::NEG_Y * (PLAYER_HEIGHT - 0.02))
            .shows(name, PERSON)
            .part("SpriteMoves", "()")
            .part("Standing", "()");
        if flat.is_some() {
            shown = shown.unlit();
        }
        build.scene.add(shown.inside(player).starting(on));
    }
    // Shows where a jump ends, seen from above.
    let shadow = shadow(Vec3::NEG_Y * (PLAYER_HEIGHT - 0.03), 1.5)
        .rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
        .unlit();
    let above = flat == Some(true);
    build.scene.add(shadow.inside(player).starting(above));
}

/// The name of a look or camera, which is also what `hybrid.lua` calls it, and its icon.
type Choice = (&'static str, &'static str);
const LOOKS: [Choice; 6] = [
    ("3D", "cube"),
    ("Low poly", "polygon"),
    ("2D", "image"),
    ("Pixel art", "checkerboard"),
    ("2D in 3D", "person-arms-spread"),
    ("Pixel art in 3D", "game-controller"),
];
const VIEWS: [Choice; 5] = [
    ("First person", "eye"),
    ("Third person", "user-focus"),
    ("Side", "arrows-horizontal"),
    ("From above", "arrow-line-down"),
    ("Isometric", "perspective"),
];

/// Two rows of buttons at the top, beside them the one for letters, which goes with
/// everything, and below the names of what is chosen.
fn choices(build: &mut Build, look: &str, view: &str) {
    const SIDE: f32 = 48.0;
    const GAP: f32 = 6.0;
    const EDGE: f32 = 10.0;
    // The colors in `hybrid.lua`.
    const ON: &str = "(1, 0.62, 0.12, 1)";
    const OFF: &str = "(1, 1, 1, 0.1)";
    const INK: &str = "(0.05, 0.02, 0, 1)";
    const PALE: &str = "(1, 1, 1, 1)";
    const WORDS: f32 = 22.0;
    let long = |count: usize| count as f32 * (SIDE + GAP) - GAP;
    // The button for letters is as high as both rows, behind a line.
    const ASCII: f32 = 70.0;
    const APART: f32 = 25.0;
    let size = (
        long(LOOKS.len()) + APART + ASCII + EDGE * 2.0,
        (SIDE + GAP) * 2.0 + WORDS + EDGE * 2.0,
    );
    let interface = build.interface();
    let bar = Object::interface(
        "Choices",
        &format!("(anchor: Top, position: (0, 16), size: {size:?})"),
    )
    .part("UiPanel", "(color: (0.02, 0.03, 0.05, 0.78), corner: 16)")
    .script("hybrid", &[("look", look.into()), ("view", view.into())])
    .inside(interface);
    let bar = build.scene.add(bar);
    for (row, (name, choices, chosen)) in
        [("Looks", &LOOKS[..], look), ("Cameras", &VIEWS[..], view)]
            .into_iter()
            .enumerate()
    {
        let down = EDGE + row as f32 * (SIDE + GAP);
        // In the middle of what is left of the line.
        let place = format!(
            "(anchor: Top, position: ({}, {down}), size: (0, {SIDE}))",
            -(APART + ASCII) * 0.5
        );
        let row = Object::interface(name, &place)
            .part("UiList", format!("(direction: Right, gap: {GAP})"))
            .inside(bar);
        let row = build.scene.add(row);
        for (name, icon) in choices {
            let on = *name == chosen;
            let button = Object::interface(name, &format!("(size: ({SIDE}, {SIDE}))"))
                .part(
                    "UiPanel",
                    format!("(color: {}, corner: 10)", if on { ON } else { OFF }),
                )
                .part(
                    "UiIcon",
                    format!(
                        "(name: {icon:?}, filled: true, size: 28, color: {})",
                        if on { INK } else { PALE }
                    ),
                )
                .part("UiButton", "(keyboard: false)")
                .part("UiToggle", format!("(on: {on}, one_of_many: true)"))
                .part("UiHint", format!("(text: {name:?})"))
                .inside(row);
            build.scene.add(button);
        }
    }
    let high = SIDE * 2.0 + GAP;
    let line = format!(
        "(anchor: TopRight, position: ({}, {}), size: (2, {}))",
        -(EDGE + ASCII + APART * 0.5 - 1.0),
        EDGE + 8.0,
        high - 16.0
    );
    let line = Object::interface("Line", &line)
        .part("UiPanel", "(color: (1, 1, 1, 0.16), corner: 1)")
        .inside(bar);
    build.scene.add(line);
    let place = format!("(anchor: TopRight, position: (-{EDGE}, {EDGE}), size: ({ASCII}, {high}))");
    let ascii = Object::interface("ASCII", &place)
        .part("UiPanel", format!("(color: {OFF}, corner: 10)"))
        .part("UiButton", "(keyboard: false)")
        .part("UiToggle", "(on: false, one_of_many: false)")
        .part("UiHint", "(text: \"Shows this world as letters\")")
        .inside(bar);
    let ascii = build.scene.add(ascii);
    let world = if look == "2D" { "in 2D" } else { "in 3D" };
    let parts = [
        (
            "Icon",
            12.0,
            36.0,
            "UiIcon",
            format!("(name: \"text-aa\", filled: true, size: 34, color: {PALE})"),
        ),
        (
            "Name",
            50.0,
            22.0,
            "UiText",
            format!("(text: \"ASCII\", size: 19, color: {PALE})"),
        ),
        (
            "Where",
            72.0,
            18.0,
            "UiText",
            format!("(text: {world:?}, size: 15, color: {PALE})"),
        ),
    ];
    for (name, down, high, kind, look) in parts {
        let place =
            format!("(anchor: Top, position: (0, {down}), size: (0, {high}), fill: (1, 0))");
        let part = Object::interface(name, &place)
            .part(kind, look)
            .inside(ascii);
        build.scene.add(part);
    }

    let words = Object::interface(
        "Chosen",
        &format!("(anchor: Bottom, position: (0, -{EDGE}), size: (0, {WORDS}), fill: (1, 0))"),
    )
    .part(
        "UiText",
        format!("(text: \"{look}, {view}\", size: 19, align: Center)"),
    )
    .inside(bar);
    build.scene.add(words);
}
