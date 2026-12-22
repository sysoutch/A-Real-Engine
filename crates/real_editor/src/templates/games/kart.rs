//! Kart: a track around an island in the middle.

use crate::templates::build::{Build, Look, Plan, Rig, FOUR_WAY};

/// Width and height of the outer wall and of the island, in 3D.
const OUTER: [f32; 2] = [56.0, 40.0];
const ISLAND: [f32; 2] = [32.0, 16.0];
/// A 2D track is smaller, because the camera shows less of it.
const SCALE_2D: f32 = 0.4;

pub fn build(build: &mut Build) {
    let unit = if build.flat() { SCALE_2D } else { 1.0 };
    let [width, height] = OUTER.map(|side| side * unit);
    let thick = unit.max(0.5);
    build.lay_out(Plan::Ground);
    build.floor(width + 4.0 * unit, height + 4.0 * unit);
    for (at, size) in [
        ([0.0, height * 0.5], [width + thick, thick]),
        ([0.0, -height * 0.5], [width + thick, thick]),
        ([width * 0.5, 0.0], [thick, height + thick]),
        ([-width * 0.5, 0.0], [thick, height + thick]),
    ] {
        build.solid("Wall", Look::Wall, at, size, 1.0);
    }
    build.solid(
        "Island",
        Look::Wall,
        [0.0, 0.0],
        ISLAND.map(|side| side * unit),
        1.0,
    );

    // On the straight to the left, looking along it.
    let start = -(OUTER[0] + ISLAND[0]) * 0.25 * unit;
    let kart = build.kart([start, 0.0]);
    build.camera(Rig::Kart, kart);

    build.help("Drive", "W and S, or up and down");
    build.help("Steer", "A and D, or left and right");
    build.status("Speed", "0 km/h", None);
    build.touch(&FOUR_WAY);
}
