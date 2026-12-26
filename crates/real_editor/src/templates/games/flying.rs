//! Flying: a runway on an island, and rings around the hills of others.

use real_engine::glam::IVec2;
use real_engine::prelude::*;
use real_terrain::Layer;

use crate::templates::build::{Build, Button, Plan, Rig};
use crate::templates::land::{hill, inside, shore, usual, Land, WATER_LEVEL};
use crate::templates::looks::Look;
use crate::templates::scene::Object;
use crate::tiles::{first_map, MEADOW};

/// The runway in 3D, along the way the plane looks, and the ground around it.
const RUNWAY: [f32; 2] = [13.0, 170.0];
const GROUND: [f32; 2] = [64.0, 186.0];

/// The island with the runway.
pub const LAND: Land = Land {
    file: "terrain/airfield.terrain",
    middle: [-6.0, 0.0],
    blocks: [4, 8],
    cell: 1.0,
    height,
    paint: field,
};

/// Asphalt: middle and size of the runway, of where planes wait and of the way between.
const APRON: [[f32; 2]; 2] = [[-21.0, -40.0], [22.0, 62.0]];
const TAXIWAY: [[f32; 2]; 2] = [[-8.5, -62.0], [6.0, 9.0]];

/// Nothing grows through the asphalt.
fn field(place: Vec2, high: f32) -> Layer {
    const MARGIN: f32 = 0.6;
    // Up on the plan is away from the camera.
    let at = Vec2::new(place.x, -place.y);
    let on = |[middle, size]: [[f32; 2]; 2]| {
        let away = (at - Vec2::from(middle)).abs();
        away.cmplt(Vec2::from(size) * 0.5 + MARGIN).all()
    };
    match on([[0.0, 0.0], RUNWAY]) || on(APRON) || on(TAXIWAY) {
        true => Layer::Bare,
        false => usual(place, high),
    }
}

fn height(at: Vec2) -> f32 {
    shore(inside(at, [-6.0, 0.0], [48.0, 104.0], 26.0))
        + hill(at, [-44.0, -44.0], 14.0, 9.0)
        + hill(at, [34.0, 36.0], 15.0, 7.0)
        + hill(at, [-42.0, 62.0], 13.0, 6.0)
}

/// Ships under sail: place, turn and settings.
const SHIPS: [([f32; 2], f32, &str); 3] = [
    (
        [84.0, 60.0],
        30.0,
        "(pirate: false, seed: 4, accent: (0.03, 0.10, 0.30))",
    ),
    ([-96.0, 120.0], 140.0, "()"),
    (
        [210.0, 150.0],
        250.0,
        "(pirate: false, seed: 7, accent: (0.35, 0.04, 0.03))",
    ),
];
/// Where the plane stands at the start.
const START: f32 = -72.0;
/// Where each ring is, how high, and where one flies to from there, in degrees
/// to the right. They lead around the islands and back to the runway.
pub const RINGS: [([f32; 2], f32, f32); 8] = [
    ([0.0, 190.0], 26.0, 5.0),
    ([50.0, 310.0], 40.0, 45.0),
    ([170.0, 360.0], 50.0, 90.0),
    ([290.0, 310.0], 42.0, 135.0),
    ([340.0, 180.0], 24.0, 178.0),
    ([320.0, -60.0], 40.0, 192.0),
    ([210.0, -250.0], 50.0, 235.0),
    ([60.0, -310.0], 38.0, 285.0),
];
/// Islands to fly around: place, size and turn.
const ISLANDS: [([f32; 2], f32, f32); 7] = [
    ([-150.0, 235.0], 46.0, 20.0),
    ([110.0, 235.0], 38.0, 140.0),
    ([270.0, 435.0], 42.0, 250.0),
    ([440.0, 50.0], 48.0, 80.0),
    ([160.0, 20.0], 34.0, 200.0),
    ([140.0, -410.0], 44.0, 310.0),
    ([-190.0, -90.0], 40.0, 165.0),
];
/// Needles of rock. The ring between two of them is a narrow one.
const STACKS: [([f32; 2], f32, f32); 5] = [
    ([321.0, 178.0], 15.0, 30.0),
    ([361.0, 184.0], 18.0, 210.0),
    ([377.0, 208.0], 11.0, 100.0),
    ([-70.0, 160.0], 12.0, 70.0),
    ([-92.0, 172.0], 17.0, 300.0),
];

/// The runway in 2D, from its left to its right end.
pub const RUNWAY_2D: [f32; 2] = [-78.0, 42.0];
pub const RINGS_2D: [[f32; 2]; 7] = [
    [92.0, 17.0],
    [155.0, 30.0],
    [220.0, 24.0],
    [285.0, 34.0],
    [250.0, 72.0],
    [180.0, 66.0],
    [100.0, 48.0],
];
/// How deep the ground goes down in 2D, in tiles.
const FOOT_2D: i32 = -7;
/// Islands in 2D: from, to and how high.
const ISLANDS_2D: [[f32; 3]; 9] = [
    [112.0, 142.0, 6.0],
    [120.0, 135.0, 11.0],
    [176.0, 250.0, 4.0],
    [184.0, 204.0, 9.0],
    [228.0, 244.0, 8.0],
    [306.0, 372.0, 7.0],
    [316.0, 356.0, 15.0],
    [326.0, 346.0, 24.0],
    [-150.0, -108.0, 5.0],
];

pub fn build(build: &mut Build) {
    let plane = match build.flat() {
        true => side(build),
        false => around(build),
    };
    build.camera(Rig::Plane, plane);
    build.help("Throttle", "W and S");
    build.help("Nose", "Up and down");
    if build.flat() {
        build.help("Turn around", "Hold up for half a loop, let go");
    } else {
        build.help("Lean", "A and D, or left and right");
        build.help("Rudder", "Q and E");
    }
    build.help("Brake", "Space");
    build.help("Another plane", "C, on the ground");
    build.help("Start again", "R");
    build.status(
        "Rings",
        "",
        Some((
            "counter",
            &[
                ("count", "Ring".into()),
                ("label", "Rings left".into()),
                ("done", "All rings!".into()),
            ],
        )),
    );
    build.gauges();
    let (level, all) = (
        [
            Button::Up,
            Button::Down,
            Button::Faster,
            Button::Slower,
            Button::Plane,
        ],
        [
            Button::Left,
            Button::Right,
            Button::Up,
            Button::Down,
            Button::Faster,
            Button::Slower,
            Button::Plane,
        ],
    );
    build.touch(if build.flat() { &level } else { &all });
}

fn around(build: &mut Build) -> usize {
    let [wide, long] = GROUND;
    build.lay_out(Plan::Ground);
    build.floor(wide, long);
    around_the_field(build);
    let runway = build.plate("Runway", Look::Road, [0.0, 0.0], RUNWAY);
    build.harden(runway);
    let apron = build.plate("Apron", Look::Road, APRON[0], APRON[1]);
    build.harden(apron);
    let way = build.plate("Taxiway", Look::Road, TAXIWAY[0], TAXIWAY[1]);
    build.harden(way);
    // The marks do not touch each other, so all lie equally high.
    let level = build.plates;
    let half = RUNWAY[1] * 0.5;
    for dash in 0..9 {
        build.plates = level;
        let along = -half + 27.0 + dash as f32 * 14.5;
        build.plate("Line", Look::White, [0.0, along], [0.4, 7.0]);
    }
    for end in [-1.0, 1.0] {
        for bar in 0..6 {
            build.plates = level;
            let across = (bar as f32 - 2.5) * 1.9;
            let along = end * (half - 6.0);
            build.plate("Line", Look::White, [across, along], [0.9, 7.0]);
        }
    }
    // A hangar with a tower, and planes that wait for someone.
    build.airport();
    build.parked("Biplane", [-23.0, -18.0], -90.0);
    build.parked("Stunt", [-23.0, -33.0], -90.0);
    build.parked("Jet", [-22.0, -50.0], -90.0);
    for (at, size, turn) in ISLANDS {
        build.hill_island(at, size, turn);
    }
    for (at, size, turn) in STACKS {
        build.sea_stack(at, size, turn);
    }
    for (at, high, turn) in RINGS {
        build.ring(at, high, turn);
    }
    build.airplane([0.0, START])
}

/// Trees, rocks and ships.
fn around_the_field(build: &mut Build) {
    build.trees(&[
        [-42.0, 0.0, 7.0],
        [-44.0, 14.0, 8.0],
        [-42.0, 27.0, 6.6],
        [-46.0, -20.0, 7.4],
        [-40.0, -34.0, 8.0],
        [-44.0, -52.0, 7.0],
        [-36.0, -64.0, 7.6],
        [-37.0, 48.0, 7.0],
        [-39.0, 60.0, 7.8],
        [-40.0, 72.0, 7.2],
        [-22.0, 76.0, 6.6],
        [24.0, -76.0, 7.4],
        [28.0, -60.0, 6.8],
        [25.0, -42.0, 7.8],
        [30.0, -24.0, 7.0],
        [26.0, -6.0, 7.6],
        [30.0, 12.0, 6.8],
        [27.0, 30.0, 7.4],
        [34.0, 42.0, 8.0],
        [24.0, 56.0, 7.0],
        [27.0, 72.0, 7.4],
    ]);
    build.bushes(&[
        [17.0, -70.0, 1.6],
        [19.0, -30.0, 1.8],
        [18.0, 4.0, 1.5],
        [-35.0, 24.0, 1.6],
        [-35.0, 67.0, 1.7],
        [18.0, 44.0, 1.6],
    ]);
    build.rocks(&[
        [36.0, -50.0, 3.0],
        [-46.0, -72.0, 3.6],
        [37.0, 20.0, 2.6],
        [-30.0, 88.0, 3.2],
    ]);
    for (at, turn, settings) in SHIPS {
        let ship = Object::new("Ship")
            .at(build.spot(at).with_y(WATER_LEVEL))
            .rotation(Quat::from_rotation_y(turn.to_radians()))
            .part("Ship", settings);
        build.decorate(ship);
    }
}

/// Where the pictures of the airport stand, and how much larger than their models.
const AIRPORT_2D: [f32; 2] = [-61.0, 0.0];

fn side(build: &mut Build) -> usize {
    build.lay_out(Plan::Side);
    build.sea_2d(-900.0, 1300.0);
    let [left, right] = RUNWAY_2D;
    let mut map = first_map(MEADOW);
    let grass = map.cell_from("grass").expect("the name is fine");
    let stone = map.cell_from("stone").expect("the name is fine");
    let ground = map.layer("Ground").expect("every new map has it");
    let mut land = |from: f32, to: f32, high: f32| {
        let (from, to, top) = (from as i32, to as i32 - 1, high as i32 - 1);
        map.fill(
            ground,
            IVec2::new(from, FOOT_2D),
            IVec2::new(to, top),
            grass,
        );
        // Rock in the lower part of it.
        let rock = (top - 3).min(top * 2 / 3 - 1);
        if to - from > 6 {
            map.fill(
                ground,
                IVec2::new(from + 2, FOOT_2D),
                IVec2::new(to - 2, rock),
                stone,
            );
        }
    };
    land(left - 6.0, right + 6.0, 0.0);
    // The higher ones come later, so none covers what grows on another.
    let mut islands = ISLANDS_2D;
    islands.sort_by(|a, b| a[2].total_cmp(&b[2]));
    for [from, to, high] in islands {
        land(from, to, high);
    }
    build.level(&map, Vec2::ZERO);
    let (middle, wide) = ((left + right) * 0.5, right - left);
    for (name, tone, at, tall) in [
        ("Runway", "(0.045, 0.05, 0.065, 1)", -0.18, 0.44),
        ("Line", "(0.9, 0.9, 0.86, 1)", -0.08, 0.1),
    ] {
        let strip = Object::new(name)
            .at(Vec3::new(middle, at, if tall > 0.2 { 0.1 } else { 0.15 }))
            .part("Sprite", format!("(size: ({wide}, {tall}), color: {tone})"));
        build.decorate(strip);
    }
    build.stands_2d("hangar", AIRPORT_2D, 1.0, None);
    // Trees on whatever is highest at their place.
    for tree in 0..46 {
        let part = tree as f32;
        let x = -146.0 + (part * 0.618_034).fract() * 512.0;
        let near = |[from, to, _]: &&[f32; 3]| (from + 1.5..to - 1.5).contains(&x);
        let top = ISLANDS_2D.iter().filter(near).map(|island| island[2]);
        let Some(top) = top.reduce(f32::max) else {
            continue;
        };
        let name = ["tree", "fir", "fir", "blossom"][tree % 4];
        build.stands_2d(name, [x, top], 1.2 + (part * 0.37).fract() * 0.7, None);
    }
    build.all_stand_2d(
        "tree",
        &[[-82.0, 0.0, 1.5], [-35.0, 0.0, 1.4], [44.6, 0.0, 1.5]],
    );
    build.all_stand_2d(
        "fir",
        &[[-79.0, 0.0, 1.5], [-38.5, 0.0, 1.6], [47.0, 0.0, 1.4]],
    );
    for cloud in 0..16 {
        let part = cloud as f32;
        let high = 34.0 + (part * 0.618_034).fract() * 46.0;
        let size = 1.6 + (part * 0.754_878).fract() * 1.8;
        let cloud = Object::new("Cloud")
            .at(Vec3::new(-170.0 + part * 37.0, high, -3.0))
            .shows("cloud", size);
        build.decorate(cloud);
    }
    for [along, high] in RINGS_2D {
        build.ring([along, 0.0], high, 0.0);
    }
    build.airplane([left + 34.0, 0.0])
}
