//! Kart: a winding road over an island in 3D, and a track around grass in 2D.

use std::f32::consts::FRAC_PI_2;

use real_engine::glam::IVec2;
use real_engine::prelude::*;
use real_paths::Pathway;
use real_tiles::TileMap;

use crate::templates::build::{Build, Button, Plan, Rig};
use crate::templates::figure::CAR_SCALE_2D;
use crate::templates::flat::{island, sprinkle};
use crate::templates::land::{hill, inside, shore, spot, usual, Land};
use crate::templates::looks::Look;
use crate::templates::options::Game;
use crate::templates::scene::Object;
use crate::templates::things::Air;

/// An island with room for the road, and hills around it.
pub const LAND: Land = Land {
    file: "terrain/racetrack.terrain",
    middle: [6.0, 0.0],
    blocks: [5, 4],
    cell: 0.75,
    height,
    paint: usual,
};

fn height(at: Vec2) -> f32 {
    shore(inside(at, [6.0, 0.0], [47.0, 36.0], 14.0))
        + hill(at, [-28.0, -27.0], 11.0, 7.0)
        + hill(at, [8.0, -32.0], 10.0, 5.0)
        + hill(at, [40.0, -26.0], 11.0, 8.0)
        + hill(at, [43.0, 18.0], 8.5, 4.5)
        + hill(at, [-31.0, 25.0], 9.0, 4.0)
        // Between the bends.
        + hill(at, [23.0, 1.6], 6.5, 2.6)
        + POND_DEEP * spot(at, POND, 3.0, 5.0)
}

const POND: [f32; 2] = [-7.0, -4.0];
const POND_DEEP: f32 = -2.6;

/// The middle of the road, as X and Z. It begins on the left and goes away from there.
const ROAD: [[f32; 2]; 16] = [
    [-22.0, 10.0],
    [-22.0, 0.0],
    [-22.0, -10.0],
    [-15.0, -19.0],
    [-4.0, -21.0],
    [7.0, -19.0],
    [13.0, -11.0],
    [21.0, -9.0],
    [29.0, -14.0],
    [35.0, -4.0],
    [32.0, 9.0],
    [20.0, 13.0],
    [10.0, 7.0],
    [1.0, 6.0],
    [-5.0, 13.0],
    [-14.0, 19.0],
];

/// The line that the road follows.
pub fn middle_of_road() -> Pathway {
    Pathway {
        points: ROAD.map(|[x, z]| Vec3::new(x, 0.0, z)).to_vec(),
        smooth: true,
        closed: true,
        ..Default::default()
    }
}

const ROAD_WIDTH: f32 = 8.0;
const ROAD_SETTINGS: &str =
    "surface: Asphalt, lines: MiddleAndSides, smooth: true, closed: true, uneven: 0";
/// How long a red or white stone at the edge of a bend is.
const CURB: f32 = 1.4;
/// Where the road turns more than this between two stones, it has them.
const BEND: f32 = 0.045;

/// The bends of the 2D track, from the straight on the left where one starts, and how
/// many tiles of road there are on both sides of them.
const TRACK: [[i32; 2]; 14] = [
    [-15, 0],
    [-15, 9],
    [-4, 9],
    [-4, 4],
    [5, 4],
    [5, 10],
    [16, 10],
    [16, 0],
    [9, 0],
    [9, -9],
    [0, -9],
    [0, -4],
    [-7, -4],
    [-7, -10],
];
const TRACK_END: [i32; 2] = [-15, -10];
const SIDE: i32 = 2;
/// Where the ramp is, how long and wide, and how high.
const RAMP: ([f32; 2], [f32; 2], f32) = ([-4.0, 22.0], [4.5, 3.4], 0.7);
/// How far in front of the start the line across the road is.
const START_LINE: f32 = 2.0;

pub fn build(build: &mut Build) {
    build.lay_out(Plan::Ground);
    let start = match build.flat() {
        true => track_2d(build),
        false => road(build),
    };
    let car = build.car(start);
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

/// A road of tiles between barriers. Returns where the car starts.
fn track_2d(build: &mut Build) -> [f32; 2] {
    let mut map = island(Game::Kart, [25.0, 18.0], 9.0);
    let layer = |map: &TileMap, name| map.layer(name).expect("the map has it");
    let (road, walls, marks) = (
        layer(&map, "Paths"),
        layer(&map, "Walls"),
        layer(&map, "Marks"),
    );
    let mut cell = |name| map.cell_from(name).expect("the name is fine");
    let (asphalt, barrier) = (cell("road"), cell("barrier"));
    let (up, along) = (cell("dash"), cell("dash, turned"));
    let start = cell("start");
    let mut bends: Vec<IVec2> = TRACK.map(IVec2::from_array).to_vec();
    bends.push(IVec2::from_array(TRACK_END));
    let next = |index: usize| bends[(index + 1) % bends.len()];
    let side = IVec2::splat(SIDE);
    for (index, from) in bends.iter().enumerate() {
        let to = next(index);
        map.fill(road, from.min(to) - side, from.max(to) + side, asphalt);
    }
    // Barriers wherever the road ends.
    let tiles: Vec<IVec2> = map.layers[road].tiles().map(|(at, _)| at).collect();
    for at in tiles {
        for y in -1..=1 {
            for x in -1..=1 {
                let beside = at + IVec2::new(x, y);
                if map.layers[road].get(beside).is_empty() {
                    map.layers[walls].set(beside, barrier);
                }
            }
        }
    }
    for (index, from) in bends.iter().enumerate() {
        let to = next(index);
        let way = (to - from).signum();
        let dash = if way.x == 0 { up } else { along };
        let mut at = *from + way * 2;
        while (to - at).dot(way) > 1 {
            map.layers[marks].set(at, dash);
            at += way * 2;
        }
    }
    let [x, y] = TRACK[0];
    let line = y + START_LINE as i32;
    map.fill(
        marks,
        IVec2::new(x - SIDE, line),
        IVec2::new(x + SIDE, line),
        start,
    );
    sprinkle(&mut map, &["tuft", "flowers", "blossoms", "tuft"], 5);
    build.ground_2d(&map);
    beside_the_track(build);
    [x as f32, y as f32]
}

fn beside_the_track(build: &mut Build) {
    build.all_stand_2d(
        "tree_above",
        &[
            [-9.6, 3.0, 1.0],
            [-9.4, -6.6, 0.9],
            [0.6, 0.2, 0.95],
            [-20.4, 7.0, 1.1],
            [-21.0, -9.0, 1.0],
            [-10.0, 14.6, 1.0],
            [0.6, 13.4, 1.1],
            [21.4, 8.0, 1.05],
            [20.8, -3.2, 1.0],
            [14.6, -10.0, 1.1],
            [4.6, -15.6, 1.0],
        ],
    );
    build.all_stand_2d(
        "fir_above",
        &[
            [-10.4, 5.0, 0.9],
            [-22.6, 1.6, 1.0],
            [-3.4, 14.4, 1.0],
            [10.6, 5.4, 0.9],
            [17.2, -7.2, 1.0],
            [-3.6, -15.4, 1.0],
            [-19.8, -11.8, 0.95],
        ],
    );
    build.all_stand_2d(
        "blossom_above",
        &[
            [-8.6, -0.4, 0.9],
            [22.6, 2.4, 1.0],
            [13.4, -5.0, 1.0],
            [-6.4, 13.6, 0.9],
        ],
    );
    for (name, at, size) in [
        ("bush_above", [3.4, 0.2], 0.9),
        ("rock", [-11.0, 0.6], 1.0),
        ("bush_above", [-19.6, 2.8], 1.0),
        ("rock", [13.0, -13.0], 1.2),
        ("drum", [-19.0, 12.8], 1.1),
        ("drum", [-18.0, 13.2], 1.1),
        ("drum", [20.0, 13.4], 1.1),
        ("barrel", [20.6, 12.4], 1.0),
    ] {
        build.stands_2d(name, at, size, None);
    }
    // Models, like the one that drives.
    for (kind, at, turn) in [
        ("(kind: Van)", [-19.6, -1.6], 70.0_f32),
        ("(kind: Small)", [-19.8, -3.6], 96.0),
        ("(kind: Pickup)", [-19.7, 0.4], 84.0),
    ] {
        let car = Object::new("Parked car")
            .at(build.spot(at))
            .rotation(Quat::from_rotation_z(turn.to_radians()) * Quat::from_rotation_x(FRAC_PI_2))
            .scale(CAR_SCALE_2D, CAR_SCALE_2D, CAR_SCALE_2D)
            .part("Car", kind);
        build.decorate(car);
    }
}

/// The road over the island. Returns where the car starts.
fn road(build: &mut Build) -> [f32; 2] {
    build.floor(0.0, 0.0);
    build.path("Road", &ROAD, ROAD_WIDTH, ROAD_SETTINGS);
    curbs(build);
    // One can jump over it, or drive around it.
    build.ramp(RAMP.0, RAMP.1, RAMP.2);
    let start = ROAD[1];
    start_line(build, start);
    around(build);
    [start[0], -start[1]]
}

/// Red and white stones along both edges of every bend.
fn curbs(build: &mut Build) {
    let along = middle_of_road().along(CURB);
    let count = along.len();
    let bends = |index: usize| {
        let (way, next) = (along[index % count].1, along[(index + 1) % count].1);
        way.angle_to(next).abs() > BEND
    };
    for (index, (at, way)) in along.iter().enumerate() {
        // They begin a little before the bend and end after it.
        if !(0..=4).any(|near| bends(index + count + near - 2)) {
            continue;
        }
        let look = [Look::Target, Look::White][index % 2];
        let turn = Quat::from_rotation_y(-way.y.atan2(way.x));
        for side in [-1.0, 1.0] {
            let edge = Vec3::new(-way.y, 0.0, way.x) * side * (ROAD_WIDTH * 0.5 + 0.2);
            let curb = Object::new("Curb")
                .at(*at + edge + Vec3::Y * 0.03)
                .rotation(turn)
                .scale(CURB, 0.14, 0.5);
            let curb = build.mesh(curb, "cube", look);
            build.decorate(curb);
        }
    }
}

/// Squares across the road, and an arch over them.
fn start_line(build: &mut Build, [x, z]: [f32; 2]) {
    let z = z - START_LINE;
    let half = ROAD_WIDTH * 0.5;
    let square = ROAD_WIDTH / 10.0;
    for row in 0..2 {
        for column in 0..10 {
            let look = [Look::White, Look::Dark][(row + column) % 2];
            let across = x - half + (column as f32 + 0.5) * square;
            let at = Vec3::new(across, 0.03, z + row as f32 * square);
            build.slab(
                "Start line",
                look,
                at,
                Vec3::new(square, 0.05, square),
                false,
            );
        }
    }
    let post = half + 0.9;
    for side in [-1.0, 1.0] {
        let foot = Vec3::new(x + side * post, 0.0, z);
        build.stone_block("Post", foot, Vec3::new(1.0, 0.8, 1.0), true);
        let at = foot + Vec3::Y * 2.7;
        build.slab("Post", Look::Dark, at, Vec3::new(0.3, 4.0, 0.3), true);
    }
    let beam = Vec3::new(x, 4.8, z);
    let size = Vec3::new(post * 2.0 + 0.6, 1.0, 0.3);
    build.slab("Banner", Look::Target, beam, size, false);
    // A checked strip on both sides of it.
    let count = 18;
    let wide = size.x / count as f32;
    for row in 0..2 {
        for column in 0..count {
            let look = [Look::White, Look::Dark][(row + column) % 2];
            let along = (column as f32 + 0.5) * wide - size.x * 0.5;
            let at = beam + Vec3::new(along, (row as f32 - 0.5) * 0.3, 0.0);
            build.slab("Banner", look, at, Vec3::new(wide, 0.3, 0.36), false);
        }
    }
}

/// People who watch, trees, and what stands beside the road.
fn around(build: &mut Build) {
    let stand = Vec3::new(-28.0, 0.0, -1.0);
    build.stone_block("Wall", stand, Vec3::new(0.8, 1.0, 14.0), true);
    for (looks, clip, z) in [
        ("(shirt: (0.74, 0.07, 0.05), hat: Cap)", "Cheer", 4.2),
        (
            "(height: 1.3, head: 1.2, hair: Curly, hat: None, shirt: (0.86, 0.52, 0.035))",
            "Cheer",
            2.6,
        ),
        ("(hat: Straw, shirt: (0.05, 0.26, 0.60))", "Wave", 0.8),
        (
            "(hair: Curly, hat: None, shirt: (0.10, 0.42, 0.20), scarf: true)",
            "Cheer",
            -1.4,
        ),
        ("(hat: Cap, shirt: (0.40, 0.12, 0.50))", "Wave", -3.4),
        (
            "(height: 1.35, head: 1.2, hat: Straw, shirt: (0.80, 0.24, 0.05))",
            "Cheer",
            -5.4,
        ),
    ] {
        build.someone("Fan", looks, clip, [-29.6, z], -90.0);
    }
    for (kind, at, turn) in [
        ("(kind: Van)", [-33.6, 6.0], 80.0_f32),
        ("(kind: Pickup)", [-33.8, 1.0], 100.0),
        ("(kind: Small)", [-34.0, -4.0], 84.0),
    ] {
        let car = Object::new("Parked car")
            .at(build.on_land(at[0], at[1]))
            .rotation(Quat::from_rotation_y(turn.to_radians()))
            .part("Car", kind);
        build.decorate(car);
    }
    // Drums where one could leave the road.
    for at in [
        [-20.4, -21.0],
        [-18.8, -22.6],
        [-17.0, -23.8],
        [36.0, -13.4],
        [37.6, -11.6],
        [38.8, -9.4],
        [34.6, 14.4],
        [32.6, 15.8],
        [-20.6, 21.6],
        [-22.6, 20.0],
    ] {
        build.stands("Drum", "(kind: Drum)", at, at[0] * 40.0);
    }
    build.trees(&[
        [-14.8, 4.0, 5.6],
        [-14.6, -8.0, 5.0],
        [1.6, -10.4, 5.4],
        [-1.0, 0.0, 4.8],
        [21.0, 3.0, 5.6],
        [25.6, 0.6, 5.0],
        [23.8, 5.4, 4.6],
        [-30.0, -16.0, 6.6],
        [-26.0, -24.0, 6.0],
        [-9.0, -29.0, 6.4],
        [3.0, -29.6, 6.8],
        [14.0, -26.0, 6.0],
        [22.0, -21.0, 6.4],
        [36.0, -23.0, 6.8],
        [43.4, -12.0, 6.0],
        [44.0, 3.0, 6.4],
        [41.0, 14.0, 5.6],
        [25.0, 22.0, 6.2],
        [12.0, 18.0, 5.8],
        [4.0, 24.0, 6.6],
        [-8.0, 27.0, 6.0],
        [-28.0, 18.0, 5.8],
        [-36.0, -10.0, 6.4],
    ]);
    build.bushes(&[
        [-1.6, -8.6, 1.2],
        [-13.0, -2.0, 1.1],
        [18.0, 0.6, 1.3],
        [6.6, 13.0, 1.4],
        [6.0, -26.0, 1.5],
        [28.0, -21.0, 1.4],
        [-28.4, 12.0, 1.3],
    ]);
    build.rocks(&[
        [-4.0, -8.4, 1.4],
        [-11.4, 1.0, 1.2],
        [28.0, 3.4, 1.6],
        [40.6, 9.6, 2.2],
        [-31.0, -20.0, 2.6],
        [16.0, 21.0, 1.8],
    ]);
    build.far_islands(&[
        [-88.0, -90.0, 34.0, 30.0],
        [30.0, -128.0, 42.0, 200.0],
        [136.0, -50.0, 34.0, 90.0],
        [130.0, 70.0, 30.0, 10.0],
        [-128.0, 40.0, 32.0, 300.0],
    ]);
    build.air(Air::Pollen, [0.0, 0.0], [70.0, 44.0]);
}
