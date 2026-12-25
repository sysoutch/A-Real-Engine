//! Flying: a runway on an island, and rings around the hills of others.

use crate::templates::build::{Build, Button, Plan, Rig};
use crate::templates::looks::Look;

/// The runway in 3D, along the way the plane looks, and the ground around it.
const RUNWAY: [f32; 2] = [13.0, 170.0];
const GROUND: [f32; 2] = [64.0, 186.0];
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
    build.plants(wide, long);
    let runway = build.plate("Runway", Look::Road, [0.0, 0.0], RUNWAY);
    build.harden(runway);
    let apron = build.plate("Apron", Look::Road, [-21.0, -40.0], [22.0, 62.0]);
    build.harden(apron);
    let way = build.plate("Taxiway", Look::Road, [-8.5, -62.0], [6.0, 9.0]);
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
    build.solid("Hangar", Look::White, [-32.0, 14.0], [14.0, 20.0], 7.0);
    build.solid("Door", Look::Dark, [-24.9, 14.0], [0.3, 15.0], 5.4);
    build.solid("Tower", Look::White, [-32.0, 34.0], [5.0, 5.0], 12.0);
    build.raised("Lookout", Look::Glass, [-32.0, 34.0], 6.6, [12.0, 14.6]);
    build.raised("Roof", Look::Target, [-32.0, 34.0], 7.4, [14.6, 15.2]);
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

fn side(build: &mut Build) -> usize {
    build.lay_out(Plan::Side);
    build.sea_2d(-900.0, 1300.0);
    let [left, right] = RUNWAY_2D;
    let (middle, wide) = ((left + right) * 0.5, right - left);
    build.solid("Ground", Look::Ground, [middle, -1.0], [wide, 2.0], 1.0);
    build.airport_2d(left + 9.0);
    for [from, to, high] in ISLANDS_2D {
        // From below the water up.
        let at = [(from + to) * 0.5, high * 0.5 - 1.5];
        build.solid("Island", Look::Ground, at, [to - from, high + 3.0], 1.0);
    }
    for cloud in 0..16 {
        let part = cloud as f32;
        let high = 34.0 + (part * 0.618_034).fract() * 46.0;
        build.cloud_2d(
            [-170.0 + part * 37.0, high],
            7.0 + (part * 0.754_878).fract() * 9.0,
        );
    }
    for [along, high] in RINGS_2D {
        build.ring([along, 0.0], high, 0.0);
    }
    build.airplane([left + 34.0, 0.0])
}
