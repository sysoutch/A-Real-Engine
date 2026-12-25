//! Kart: a track around an island in the middle.

use real_engine::prelude::*;

use crate::templates::build::{Build, Button, Plan, Rig};
use crate::templates::looks::Look;

/// Width and height of the outer wall and of the island, in 3D.
const OUTER: [f32; 2] = [56.0, 40.0];
const ISLAND: [f32; 2] = [32.0, 16.0];
/// A 2D track is smaller, because the camera shows less of it.
const SCALE_2D: f32 = 0.4;
const ISLAND_HEIGHT: f32 = 1.0;
/// Where bushes stand on the island, as parts of its size, and how large.
const BUSHES: [([f32; 2], f32); 5] = [
    ([-0.38, 0.2], 1.6),
    ([-0.12, -0.25], 1.2),
    ([0.1, 0.22], 1.8),
    ([0.3, -0.15], 1.3),
    ([0.42, 0.28], 1.0),
];
/// Where patches of grass lie along the island, as parts of its width.
const GRASS: [f32; 4] = [-0.36, -0.12, 0.13, 0.37];
const GRASS_SIZE: f32 = 7.0;
/// Where the ramp is, how long and wide, and how high.
const RAMP: ([f32; 2], [f32; 2], f32) = ([-5.0, 17.4], [4.5, 3.6], 0.7);
/// How wide the line in the middle of the road is.
const LINE: f32 = 0.25;
/// How far behind the car the start line is.
const START_LINE: f32 = 2.5;

pub fn build(build: &mut Build) {
    let unit = if build.flat() { SCALE_2D } else { 1.0 };
    let [width, height] = OUTER.map(|side| side * unit);
    let thick = unit.max(0.5);
    build.lay_out(Plan::Ground);
    build.floor(width + 4.0 * unit, height + 4.0 * unit);
    build.plants(width + 4.0 * unit, height + 4.0 * unit);
    build.hills();
    // The road lies on the grass, from wall to wall.
    let road = build.plate("Road", Look::Road, [0.0, 0.0], [width, height]);
    build.harden(road);
    // A line along the middle of the road, halfway between wall and island.
    let [around, across] = [0, 1].map(|side| (OUTER[side] + ISLAND[side]) * 0.5 * unit);
    let line = LINE * unit;
    for (at, size) in [
        ([0.0, across * 0.5], [around + line, line]),
        ([0.0, -across * 0.5], [around + line, line]),
        ([around * 0.5, 0.0], [line, across]),
        ([-around * 0.5, 0.0], [line, across]),
    ] {
        build.plate("Line", Look::White, at, size);
    }
    for (at, size) in [
        ([0.0, height * 0.5], [width + thick, thick]),
        ([0.0, -height * 0.5], [width + thick, thick]),
        ([width * 0.5, 0.0], [thick, height + thick]),
        ([-width * 0.5, 0.0], [thick, height + thick]),
    ] {
        build.solid("Wall", Look::Stone, at, size, 1.0);
    }
    let island = ISLAND.map(|side| side * unit);
    build.solid("Island", Look::Ground, [0.0, 0.0], island, ISLAND_HEIGHT);
    // Something grows on it.
    for (part, size) in BUSHES {
        let at = Vec3::new(island[0] * part[0], ISLAND_HEIGHT, island[1] * part[1]);
        build.bush(at, size);
    }
    for part in GRASS {
        let at = Vec3::new(island[0] * part, ISLAND_HEIGHT, 0.0);
        build.tufts(at, GRASS_SIZE, GRASS_SIZE, part * 360.0);
    }

    // On the straight to the left, looking along it.
    let start = -(OUTER[0] + ISLAND[0]) * 0.25 * unit;
    build.plate(
        "Start line",
        Look::White,
        [start, -START_LINE * unit],
        [(OUTER[0] - ISLAND[0]) * 0.5 * unit - thick, 0.6 * unit],
    );
    // One can jump over it, or drive around it.
    build.ramp(RAMP.0, RAMP.1, RAMP.2);
    let car = build.car([start, 0.0]);
    build.camera(Rig::Kart, car);

    build.help("Drive", "W and S, or up and down");
    build.help("Steer", "A and D, or left and right");
    build.status("Speed", "0 km/h", None);
    build.help("Drift", "Space");
    build.help("Start again", "R");
    build.touch(&[
        Button::Left,
        Button::Right,
        Button::Up,
        Button::Down,
        Button::Handbrake,
    ]);
    build.garage();
}
