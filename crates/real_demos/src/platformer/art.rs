//! The pictures of the platformer. All of them are drawn here, in code, so the
//! game needs no image files.
//!
//! One meter of the level is [`PIXELS`] pixels of art. Small things are written
//! as text with one letter per pixel, see [`shade`]. Ground, hills, clouds and
//! other things that should not repeat are drawn from numbers.

use real_engine::prelude::*;

/// Pixels of art in one meter of the level.
pub const PIXELS: u32 = 16;

type Rgba = [u8; 4];

const CLEAR: Rgba = [0, 0, 0, 0];
const OUTLINE: Rgba = [34, 32, 52, 255];
const DIRT: Rgba = [156, 106, 70, 255];
const DIRT_DARK: Rgba = [124, 80, 54, 255];
const DIRT_LIGHT: Rgba = [180, 128, 86, 255];
const DIRT_EDGE: Rgba = [84, 52, 40, 255];
const STONE: Rgba = [176, 164, 150, 255];
const STONE_DARK: Rgba = [128, 116, 110, 255];
const GRASS: Rgba = [96, 190, 76, 255];
const GRASS_LIGHT: Rgba = [150, 226, 96, 255];
const GRASS_DARK: Rgba = [58, 148, 66, 255];
const GRASS_EDGE: Rgba = [38, 104, 60, 255];

/// The color that a letter stands for in pictures written as text.
fn shade(letter: u8) -> Rgba {
    match letter {
        b'k' => OUTLINE,
        // The hero.
        b'r' => [226, 72, 72, 255],
        b'R' => [168, 48, 62, 255],
        b's' => [246, 200, 158, 255],
        b'S' => [214, 152, 116, 255],
        b'h' => [110, 64, 44, 255],
        b'b' => [62, 126, 226, 255],
        b'B' => [42, 86, 170, 255],
        b'p' => [70, 78, 128, 255],
        b'o' => [98, 62, 46, 255],
        b'w' => [250, 250, 250, 255],
        // Gold.
        b'y' => [255, 208, 64, 255],
        b'Y' => [255, 240, 160, 255],
        b'O' => [216, 140, 36, 255],
        b'n' => [156, 92, 32, 255],
        // Metal.
        b'i' => [214, 222, 234, 255],
        b'I' => [150, 160, 182, 255],
        b'J' => [98, 106, 132, 255],
        // Wood.
        b'c' => [200, 144, 88, 255],
        b'C' => [156, 104, 62, 255],
        b'e' => [112, 72, 48, 255],
        // Plants.
        b'g' => GRASS,
        b'G' => GRASS_DARK,
        b'l' => GRASS_LIGHT,
        b'f' => [240, 92, 110, 255],
        b'F' => [255, 236, 120, 255],
        b'v' => [250, 250, 255, 255],
        b'm' => [220, 72, 64, 255],
        b't' => STONE,
        b'T' => STONE_DARK,
        _ => CLEAR,
    }
}

/// A picture that is still being drawn.
struct Canvas {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl Canvas {
    fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            rgba: vec![0; (width * height * 4) as usize],
        }
    }

    /// One letter per pixel, see [`shade`].
    fn from_text(rows: &[&str]) -> Self {
        let mut canvas = Self::new(rows[0].len() as u32, rows.len() as u32);
        for (y, row) in rows.iter().enumerate() {
            debug_assert_eq!(row.len(), rows[0].len(), "a row of a picture is too short");
            for (x, letter) in row.bytes().enumerate() {
                canvas.put(x as i32, y as i32, shade(letter));
            }
        }
        canvas
    }

    /// Pixels outside the picture are ignored.
    fn put(&mut self, x: i32, y: i32, color: Rgba) {
        if x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height {
            let at = ((y as u32 * self.width + x as u32) * 4) as usize;
            self.rgba[at..at + 4].copy_from_slice(&color);
        }
    }

    fn get(&self, x: i32, y: i32) -> Rgba {
        if x < 0 || y < 0 || x as u32 >= self.width || y as u32 >= self.height {
            return CLEAR;
        }
        let at = ((y as u32 * self.width + x as u32) * 4) as usize;
        [
            self.rgba[at],
            self.rgba[at + 1],
            self.rgba[at + 2],
            self.rgba[at + 3],
        ]
    }

    /// Copies another picture in, with its top left corner at this place.
    fn stamp(&mut self, other: &Canvas, left: i32, top: i32) {
        for y in 0..other.height as i32 {
            for x in 0..other.width as i32 {
                let color = other.get(x, y);
                if color[3] > 0 {
                    self.put(left + x, top + y, color);
                }
            }
        }
    }

    /// Hard pixels for art, soft ones for the sky and the sun.
    fn image(self, nearest: bool) -> Image {
        Image {
            width: self.width,
            height: self.height,
            rgba: self.rgba,
            nearest,
        }
    }
}

/// A number from 0 to 1 that is always the same for the same place.
fn chance(x: i32, y: i32, seed: u32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA77)
        ^ seed.wrapping_mul(0xC2B2_AE3D);
    n ^= n >> 15;
    n = n.wrapping_mul(0x2C1B_3C6D);
    n ^= n >> 12;
    (n & 0xFFFF) as f32 / 65535.0
}

fn mix(a: Rgba, b: Rgba, amount: f32) -> Rgba {
    let blend = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * amount.clamp(0.0, 1.0)) as u8;
    [
        blend(a[0], b[0]),
        blend(a[1], b[1]),
        blend(a[2], b[2]),
        blend(a[3], b[3]),
    ]
}

/// The part of a picture that holds one of `count` cells side by side. It is
/// a hair smaller than the cell, so that the neighbors never show at its edge.
fn cell(index: u32, count: u32) -> Vec4 {
    let inset = 0.01 / (count * PIXELS) as f32;
    let left = index as f32 / count as f32;
    Vec4::new(left + inset, 0.0, left + 1.0 / count as f32 - inset, 1.0)
}

// ------------------------------------------------------------------ ground

/// Which sides of a ground tile have no ground next to them.
#[derive(Clone, Copy, Default)]
pub struct Open {
    pub top: bool,
    pub bottom: bool,
    pub left: bool,
    pub right: bool,
}

impl Open {
    fn number(self) -> u32 {
        self.top as u32
            | (self.bottom as u32) << 1
            | (self.left as u32) << 2
            | (self.right as u32) << 3
    }
}

/// Every tile exists this many times with small differences, so that rows of
/// them do not look stamped.
const TILE_KINDS: u32 = 4;
/// One tile for every way of having open sides.
const TILE_SHAPES: u32 = 16;

/// The part of [`ground`] that shows a tile with these open sides. `at` is
/// where the tile lies, which picks one of its kinds.
pub fn ground_region(open: Open, at: (i32, i32)) -> Vec4 {
    let kind = (chance(at.0, at.1, 7) * TILE_KINDS as f32) as u32 % TILE_KINDS;
    let across = cell(open.number(), TILE_SHAPES);
    let inset = 0.01 / (TILE_KINDS * PIXELS) as f32;
    let top = kind as f32 / TILE_KINDS as f32;
    Vec4::new(
        across.x,
        top + inset,
        across.z,
        top + 1.0 / TILE_KINDS as f32 - inset,
    )
}

/// All ground tiles in one picture: earth with grains and stones, grass that
/// hangs over the top edge, and darker rims on open sides.
pub fn ground() -> Image {
    let size = PIXELS as i32;
    let mut canvas = Canvas::new(PIXELS * TILE_SHAPES, PIXELS * TILE_KINDS);
    for kind in 0..TILE_KINDS {
        for shape in 0..TILE_SHAPES {
            let open = Open {
                top: shape & 1 != 0,
                bottom: shape & 2 != 0,
                left: shape & 4 != 0,
                right: shape & 8 != 0,
            };
            let seed = kind * 31 + 1;
            for y in 0..size {
                for x in 0..size {
                    let color = ground_pixel(open, x, y, seed);
                    canvas.put(
                        (shape * PIXELS) as i32 + x,
                        (kind * PIXELS) as i32 + y,
                        color,
                    );
                }
            }
        }
    }
    canvas.image(true)
}

fn ground_pixel(open: Open, x: i32, y: i32, seed: u32) -> Rgba {
    let last = PIXELS as i32 - 1;
    // Round the corners that stick out.
    let corner = |near_x: bool, near_y: bool| near_x && near_y;
    if corner(
        open.left && x == 0,
        (open.top && y == 0) || (open.bottom && y == last),
    ) || corner(
        open.right && x == last,
        (open.top && y == 0) || (open.bottom && y == last),
    ) {
        return CLEAR;
    }

    // Earth: mostly one color, with grains and a few stones of 2 by 2 pixels.
    let grain = chance(x, y, seed);
    let mut color = match grain {
        g if g < 0.10 => DIRT_DARK,
        g if g > 0.93 => DIRT_LIGHT,
        _ => DIRT,
    };
    let stone = chance(x / 2, y / 2, seed + 5);
    if stone > 0.955 && (5..last - 1).contains(&y) {
        let lit = x % 2 == 0 && y % 2 == 0;
        color = if lit { STONE } else { STONE_DARK };
    }

    // Open sides are darker, as if the light came from above.
    if open.bottom && y >= last - 1 {
        color = if y == last { DIRT_EDGE } else { DIRT_DARK };
    }
    if (open.left && x == 0) || (open.right && x == last) {
        color = DIRT_EDGE;
    }
    if open.right && x == last - 1 && color == DIRT {
        color = DIRT_DARK;
    }
    if open.left && x == 1 && color == DIRT {
        color = DIRT_LIGHT;
    }

    if open.top {
        // The grass hangs down a different length at every column.
        let depth = 4 + (chance(x, 0, seed + 11) * 3.2) as i32;
        let edge = (open.left && x == 0) || (open.right && x == last);
        if y < depth {
            color = match y {
                0 => GRASS_LIGHT,
                1 if chance(x, 1, seed + 3) > 0.45 => GRASS_LIGHT,
                _ if y == depth - 1 => GRASS_DARK,
                _ => GRASS,
            };
            if edge {
                color = GRASS_EDGE;
            }
        } else if y == depth && !edge {
            // Its shadow on the earth.
            color = DIRT_DARK;
        }
    }
    color
}

// -------------------------------------------------------------------- hero

/// How many pictures of the hero lie side by side in [`hero`].
pub const HERO_FRAMES: u32 = 6;

/// The pictures of the hero, by position in [`hero`].
#[derive(Clone, Copy, PartialEq)]
pub enum Pose {
    Stand = 0,
    Blink = 1,
    Stride = 2,
    Pass = 3,
    Jump = 4,
    Fall = 5,
}

/// The part of [`hero`] that shows a pose.
pub fn pose_region(pose: Pose) -> Vec4 {
    cell(pose as u32, HERO_FRAMES)
}

const HEAD: [&str; 9] = [
    "................",
    ".....kkkkkk.....",
    "....krrrrrrk....",
    "...krrrrrrrrkk..",
    "...kRRRrrrrrrrk.",
    "...khhssssskkk..",
    "..khhssswkssk...",
    "..khsssssssSk...",
    "...kssssssSk....",
];

const HEAD_BLINK: [&str; 9] = [
    "................",
    ".....kkkkkk.....",
    "....krrrrrrk....",
    "...krrrrrrrrkk..",
    "...kRRRrrrrrrrk.",
    "...khhssssskkk..",
    "..khhsssSSssk...",
    "..khsssssssSk...",
    "...kssssssSk....",
];

const ARMS_DOWN: [&str; 3] = ["...kkbbbbbkk....", "..ksbbbybbbsk...", "..kskBbbbBksk..."];

const ARMS_SWING: [&str; 3] = ["...kkbbbbbkk....", ".kssbbbybbbkk...", ".kkkkBbbbBssk..."];

const ARMS_UP: [&str; 3] = ["..kskbbbbbksk...", "..kskbbybbksk...", "...kkBbbbBkk...."];

const ARMS_OUT: [&str; 3] = ["...kkbbbbbkk....", "kssbbbbybbbbssk.", "kkkkkBbbbBkkkkk."];

const LEGS_STAND: [&str; 4] = [
    "...kkpppppkk....",
    "...kppkkkppk....",
    "..kookk.kkook...",
    "..kkkk...kkkk...",
];

const LEGS_STRIDE: [&str; 4] = [
    "...kkpppppkk....",
    "..kppkk.kkppk...",
    ".kookk...kkook..",
    ".kkkk.....kkkk..",
];

const LEGS_PASS: [&str; 4] = [
    "...kkpppppkk....",
    "....kpppppk.....",
    "....kkoookk.....",
    ".....kkkkk......",
];

const LEGS_TUCK: [&str; 4] = [
    "...kkpppppkk....",
    "..kppkkkkkppk...",
    "..kook...kook...",
    "..kkk.....kkk...",
];

const LEGS_HANG: [&str; 4] = [
    "...kkpppppkk....",
    "...kppk.kppk....",
    "...kook.kook....",
    "...kkkk.kkkk....",
];

/// The hero in all poses, side by side. Each is put together from a head, a
/// pair of arms and a pair of legs.
pub fn hero() -> Image {
    let poses: [(&[&str], &[&str], &[&str]); HERO_FRAMES as usize] = [
        (&HEAD, &ARMS_DOWN, &LEGS_STAND),
        (&HEAD_BLINK, &ARMS_DOWN, &LEGS_STAND),
        (&HEAD, &ARMS_SWING, &LEGS_STRIDE),
        (&HEAD, &ARMS_DOWN, &LEGS_PASS),
        (&HEAD, &ARMS_UP, &LEGS_TUCK),
        (&HEAD, &ARMS_OUT, &LEGS_HANG),
    ];
    let mut canvas = Canvas::new(PIXELS * HERO_FRAMES, PIXELS);
    for (index, (head, arms, legs)) in poses.into_iter().enumerate() {
        let rows: Vec<&str> = head.iter().chain(arms).chain(legs).copied().collect();
        canvas.stamp(&Canvas::from_text(&rows), index as i32 * PIXELS as i32, 0);
    }
    canvas.image(true)
}

// ------------------------------------------------------------------- coins

/// How many pictures of a turning coin lie side by side in [`coin`].
pub const COIN_FRAMES: u32 = 8;
const COIN_SIZE: u32 = 12;

/// The part of [`coin`] for a moment of the turn, from 0 to 1.
pub fn coin_region(turn: f32) -> Vec4 {
    cell(
        (turn.rem_euclid(1.0) * COIN_FRAMES as f32) as u32 % COIN_FRAMES,
        COIN_FRAMES,
    )
}

/// A coin that turns around: wide, narrow, on its edge, and back.
pub fn coin() -> Image {
    let size = COIN_SIZE as i32;
    let mut canvas = Canvas::new(COIN_SIZE * COIN_FRAMES, COIN_SIZE);
    for frame in 0..COIN_FRAMES as i32 {
        let angle = frame as f32 / COIN_FRAMES as f32 * std::f32::consts::TAU;
        // Seen from the side a coin is as wide as the cosine of its turn, but
        // never thinner than its edge.
        let half = (angle.cos().abs() * 5.5).max(1.0);
        let back = angle.cos() < 0.0;
        for y in 0..size {
            for x in 0..size {
                let dx = (x as f32 + 0.5 - size as f32 * 0.5) / half;
                let dy = (y as f32 + 0.5 - size as f32 * 0.5) / 5.5;
                let far = dx * dx + dy * dy;
                if far > 1.0 {
                    continue;
                }
                let rim = far > 0.62 || half < 2.0;
                // Both faces are gold; only the front has a shine.
                let mut color = if rim { shade(b'O') } else { shade(b'y') };
                if !rim && !back && dx < -0.15 && dy < -0.1 && dx + dy > -0.95 {
                    color = shade(b'Y');
                }
                if !rim && half > 3.5 && dx.abs() < 0.22 && dy.abs() < 0.5 {
                    color = shade(b'O');
                }
                if far > 0.86 || (half < 2.0 && (dx.abs() > 0.55 || dy.abs() > 0.8)) {
                    color = shade(b'n');
                }
                canvas.put(frame * size + x, y, color);
            }
        }
    }
    canvas.image(true)
}

// ------------------------------------------------------------------ things

pub fn spikes() -> Image {
    Canvas::from_text(&[
        "................",
        "................",
        "................",
        "................",
        "................",
        "...k.......k....",
        "..kik.....kik...",
        "..kik..k..kik...",
        ".kiiIk.kik.kiIk.",
        ".kiiIkkiIkkiiIk.",
        ".kiiIkkiIkkiiIk.",
        "kiiIIkiiIJkiIIJk",
        "kiiIJkiiIJkiIIJk",
        "kiIIJkiIIJkiIJJk",
        "kkkkkkkkkkkkkkkk",
        "JJJJJJJJJJJJJJJJ",
    ])
    .image(true)
}

/// A wooden box with a frame, boards and nails.
pub fn crate_box() -> Image {
    let size = PIXELS as i32;
    let mut canvas = Canvas::new(PIXELS, PIXELS);
    for y in 0..size {
        for x in 0..size {
            let rim = x == 0 || y == 0 || x == size - 1 || y == size - 1;
            let frame = x <= 2 || y <= 2 || x >= size - 3 || y >= size - 3;
            let brace = (x - y).abs() <= 1 && !frame;
            let board = (y - 3) % 4 == 3 && !frame;
            let mut color = match (rim, frame, brace, board) {
                (true, ..) => OUTLINE,
                (_, true, ..) => shade(b'c'),
                (_, _, true, _) => shade(b'c'),
                (_, _, _, true) => shade(b'e'),
                _ => shade(b'C'),
            };
            // Light on the top and left of the frame, shade below the brace.
            if frame && !rim && (x == 1 || y == 1) {
                color = mix(color, [255, 236, 200, 255], 0.35);
            }
            if !frame && !brace && (x - y).abs() == 2 {
                color = shade(b'e');
            }
            let nail = (x == 2 || x == size - 3) && (y == 2 || y == size - 3);
            if nail {
                color = shade(b'J');
            }
            canvas.put(x, y, color);
        }
    }
    canvas.image(true)
}

/// A plank on two metal brackets, for the platform that moves. Three meters
/// wide and half a meter high.
pub fn plank() -> Image {
    let (width, height) = (PIXELS as i32 * 3, PIXELS as i32 / 2);
    let mut canvas = Canvas::new(width as u32, height as u32);
    for y in 0..height {
        for x in 0..width {
            let rim = x == 0 || y == 0 || x == width - 1 || y == height - 1;
            let bracket = !(4..width - 4).contains(&x);
            let mut color = match (rim, bracket) {
                (true, _) => OUTLINE,
                (_, true) => shade(b'I'),
                _ if y == 1 => shade(b'c'),
                _ if y >= height - 3 => shade(b'e'),
                _ => shade(b'C'),
            };
            if !rim && !bracket && x % 12 == 5 {
                color = shade(b'e');
            }
            if bracket && !rim && y == 1 {
                color = shade(b'i');
            }
            if bracket && !rim && (x == 2 || x == width - 3) && y == 3 {
                color = shade(b'J');
            }
            canvas.put(x, y, color);
        }
    }
    canvas.image(true)
}

/// How many pictures of the waving flag lie side by side in [`flag`].
pub const FLAG_FRAMES: u32 = 4;

/// The part of [`flag`] for a moment of the wave, from 0 to 1.
pub fn flag_region(wave: f32) -> Vec4 {
    cell(
        (wave.rem_euclid(1.0) * FLAG_FRAMES as f32) as u32 % FLAG_FRAMES,
        FLAG_FRAMES,
    )
}

/// A pole with a knob and a flag that waves. Two meters high.
pub fn flag() -> Image {
    let (width, height) = (PIXELS as i32, PIXELS as i32 * 2);
    let mut canvas = Canvas::new(PIXELS * FLAG_FRAMES, height as u32);
    for frame in 0..FLAG_FRAMES as i32 {
        let left = frame * width;
        for y in 2..height {
            canvas.put(left + 2, y, OUTLINE);
            canvas.put(left + 3, y, shade(b'i'));
            canvas.put(left + 4, y, shade(b'I'));
            canvas.put(left + 5, y, OUTLINE);
        }
        for (x, y) in [(3, 0), (4, 0), (2, 1), (5, 1)] {
            canvas.put(left + x, y, OUTLINE);
        }
        canvas.put(left + 3, 1, shade(b'Y'));
        canvas.put(left + 4, 1, shade(b'y'));
        // The cloth moves up and down in a wave that travels outwards.
        let phase = frame as f32 / FLAG_FRAMES as f32 * std::f32::consts::TAU;
        for x in 6..width {
            let lift = ((x as f32 * 0.7 - phase).sin() * (x - 5) as f32 * 0.16).round() as i32;
            let (top, bottom) = (3 + lift, 11 + lift);
            for y in top..=bottom {
                let edge = y == top || y == bottom || x == width - 1;
                let stripe = (y - top) / 3 % 2 == 1;
                let color = match (edge, stripe) {
                    (true, _) => OUTLINE,
                    (_, true) => shade(b'v'),
                    _ => shade(b'r'),
                };
                canvas.put(left + x, y, color);
            }
        }
    }
    canvas.image(true)
}

/// The sign in [`decorations`].
pub const SIGN: usize = 6;

/// Which of the [`decorations`] stands on the grass at this place, if any.
pub fn decoration_at(x: i32, y: i32) -> Option<usize> {
    match chance(x, y, 21) {
        roll if roll < 0.30 => Some(0),
        roll if roll < 0.38 => Some(1),
        roll if roll < 0.46 => Some(2),
        roll if roll < 0.52 => Some(3),
        roll if roll < 0.57 => Some(4),
        roll if roll < 0.61 => Some(5),
        _ => None,
    }
}

/// Small plants and stones that stand on the grass. All are one meter wide
/// and stand on the bottom edge of their picture.
pub fn decorations() -> Vec<Image> {
    let pictures: [&[&str]; 7] = [
        // Tall grass.
        &[
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "......l.........",
            "..l...l....l....",
            "..lg.lg...lg..l.",
            ".lgg.lgg.lgg.lg.",
            ".lgGlgGglgGglgG.",
            ".gGGgGGggGGggGG.",
        ],
        // A red flower.
        &[
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "......kk........",
            ".....kffk.......",
            "....kfFFfk......",
            ".....kffk.......",
            "......kk........",
            "......G.........",
            "......Gg........",
            ".....gG.........",
            "......G...l.....",
            "..l..gGg.lg.....",
        ],
        // White flowers.
        &[
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "..........v.....",
            ".........vFv....",
            "....v.....v.....",
            "...vFv....G.....",
            "....v.....G.....",
            "....G....gG.....",
            "....Gg....G..l..",
            "..l.G..l.gGg.lg.",
        ],
        // A bush.
        &[
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "......kkkk......",
            "....kkllggkk....",
            "...kllggggggk...",
            "..klgggggggGGk..",
            "..kgggmggggGGk..",
            ".klggggggmgGGGk.",
            ".kggggggggGGGGk.",
            ".kgGggggGGGGGGk.",
            ".kGGGGGGGGGGGGk.",
            "..kkkkkkkkkkkk..",
        ],
        // A stone.
        &[
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            ".....kkkkk......",
            "....ktttttkk....",
            "...kttttttTTk...",
            "..ktttttTTTTTk..",
            "..kttTTTTTTTTk..",
            "..kkkkkkkkkkkk..",
        ],
        // A mushroom.
        &[
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            "................",
            ".....kkkkk......",
            "....kmmvmmk.....",
            "...kmvmmmmmk....",
            "...kkkkkkkkk....",
            ".....kvvk.......",
            ".....kvvk....l..",
            "..l..kkkk...lg..",
        ],
        // A sign that points on.
        &[
            "................",
            "................",
            "................",
            "................",
            "..kkkkkkkkkk....",
            "..kcccccccckk...",
            "..kccccCcccckk..",
            "..kcCCCCCCccck..",
            "..kccccCcccckk..",
            "..kcccccccckk...",
            "..kkkkkkkkkk....",
            "......kek.......",
            "......kek.......",
            "......kek.......",
            "......kek.......",
            ".....kkekk......",
        ],
    ];
    pictures
        .into_iter()
        .map(|rows| Canvas::from_text(rows).image(true))
        .collect()
}

// ---------------------------------------------------------------- backdrop

/// The sky: deep blue at the top, pale near the ground. One pixel wide.
pub fn sky() -> Image {
    let height = 64;
    let mut canvas = Canvas::new(1, height);
    let (top, middle, low) = (
        [62, 146, 232, 255],
        [132, 200, 244, 255],
        [214, 240, 250, 255],
    );
    for y in 0..height as i32 {
        let down = y as f32 / (height - 1) as f32;
        let color = if down < 0.55 {
            mix(top, middle, down / 0.55)
        } else {
            mix(middle, low, (down - 0.55) / 0.45)
        };
        canvas.put(0, y, color);
    }
    canvas.image(false)
}

/// The sun with a soft glow around it.
pub fn sun() -> Image {
    let size = 96;
    let mut canvas = Canvas::new(size, size);
    let middle = size as f32 * 0.5;
    for y in 0..size as i32 {
        for x in 0..size as i32 {
            let far = Vec2::new(x as f32 + 0.5 - middle, y as f32 + 0.5 - middle).length() / middle;
            let core = 1.0 - ((far - 0.30) * 40.0).clamp(0.0, 1.0);
            let glow = (1.0 - far).clamp(0.0, 1.0).powf(2.2) * 0.55;
            let alpha = core.max(glow);
            let color = mix([255, 236, 150, 255], [255, 250, 222, 255], core);
            canvas.put(x, y, [color[0], color[1], color[2], (alpha * 255.0) as u8]);
        }
    }
    canvas.image(false)
}

/// Three clouds of different shapes: white on top, shaded below.
pub fn clouds() -> Vec<Image> {
    // Each cloud is a row of puffs: where their middles are, and how large.
    let shapes: [&[(f32, f32, f32)]; 3] = [
        &[
            (9.0, 12.0, 6.0),
            (17.0, 9.0, 8.0),
            (27.0, 11.0, 7.0),
            (35.0, 13.0, 5.0),
        ],
        &[(8.0, 11.0, 5.0), (15.0, 8.0, 6.5), (23.0, 11.0, 5.5)],
        &[
            (10.0, 13.0, 6.0),
            (19.0, 10.0, 7.0),
            (29.0, 8.0, 8.5),
            (40.0, 11.0, 7.0),
            (49.0, 13.5, 5.0),
        ],
    ];
    let (white, shade, edge) = (
        [255, 255, 255, 255],
        [214, 232, 246, 255],
        [178, 208, 232, 255],
    );
    shapes
        .into_iter()
        .map(|puffs| {
            let width = puffs.iter().map(|puff| puff.0 + puff.2).fold(0.0, f32::max) as u32 + 3;
            let floor = 16;
            let mut canvas = Canvas::new(width, floor as u32 + 2);
            let inside = |x: i32, y: i32| {
                y <= floor
                    && puffs.iter().any(|(cx, cy, r)| {
                        Vec2::new(x as f32 + 0.5 - cx, y as f32 + 0.5 - cy).length() < *r
                    })
            };
            for y in 0..=floor {
                for x in 0..width as i32 {
                    if !inside(x, y) {
                        continue;
                    }
                    let color = match y {
                        _ if !inside(x, y + 1) => edge,
                        _ if y >= floor - 3 => shade,
                        _ => white,
                    };
                    canvas.put(x, y, color);
                }
            }
            canvas.image(true)
        })
        .collect()
}

/// A height that repeats after `width` pixels, built from a few waves.
fn ridge(x: i32, width: u32, waves: &[(f32, f32, f32)]) -> f32 {
    let turn = x as f32 / width as f32 * std::f32::consts::TAU;
    waves
        .iter()
        .map(|(count, height, shift)| (turn * count + shift).sin() * height)
        .sum()
}

/// Far mountains with snow on their tops. Repeats sideways.
pub fn mountains() -> Image {
    let (width, height) = (256u32, 128u32);
    let mut canvas = Canvas::new(width, height);
    let top = |x: i32| {
        // Folding the waves gives sharp peaks instead of round hills.
        let folded = ridge(x, width, &[(3.0, 30.0, 0.4), (7.0, 13.0, 2.0)]).abs();
        46.0 + folded * 1.5 + ridge(x, width, &[(19.0, 3.0, 1.0), (41.0, 1.5, 0.0)])
    };
    let (rock, lit, dark, haze) = (
        [120, 160, 204, 255],
        [150, 186, 222, 255],
        [100, 140, 190, 255],
        [176, 212, 238, 255],
    );
    let snow = [240, 248, 255, 255];
    for x in 0..width as i32 {
        let peak = top(x);
        let rising = top(x + 2) > peak;
        for up in 0..peak as i32 {
            let below = peak - up as f32;
            let mut color = if rising { lit } else { dark };
            if below > 14.0 {
                color = rock;
            }
            // Snow only on high tops, with a ragged lower edge.
            if peak > 84.0 && below < 7.0 + chance(x / 2, 0, 3) * 7.0 {
                color = if rising { snow } else { mix(snow, dark, 0.3) };
            }
            // Farther down the air makes it paler.
            color = mix(color, haze, (1.0 - up as f32 / 70.0).clamp(0.0, 1.0) * 0.75);
            canvas.put(x, height as i32 - 1 - up, color);
        }
    }
    canvas.image(true)
}

/// Rolling hills with small firs along their top. Repeats sideways.
pub fn hills() -> Image {
    let (width, height) = (256u32, 80u32);
    let mut canvas = Canvas::new(width, height);
    let top = |x: i32| {
        40.0 + ridge(
            x,
            width,
            &[(2.0, 13.0, 1.2), (5.0, 6.0, 0.3), (11.0, 2.0, 2.0)],
        )
    };
    let (green, rim, dark, fir) = (
        [98, 178, 140, 255],
        [140, 208, 164, 255],
        [80, 156, 126, 255],
        [62, 132, 112, 255],
    );
    for x in 0..width as i32 {
        let peak = top(x);
        for up in 0..peak as i32 {
            let below = peak - up as f32;
            let color = match below {
                b if b < 2.0 => rim,
                // Bands that break up into dots, as painted hills have.
                b if b > 16.0 && (x + up) % 2 == 0 && b < 22.0 => dark,
                b if b >= 22.0 => dark,
                _ => green,
            };
            canvas.put(x, height as i32 - 1 - up, color);
        }
    }
    // Firs: a stack of three triangles on a short trunk.
    for index in 0..width as i32 / 14 {
        let x = index * 14 + (chance(index, 1, 9) * 8.0) as i32;
        let tall = 9 + (chance(index, 2, 9) * 6.0) as i32;
        let foot = height as i32 - top(x) as i32;
        for up in 0..tall {
            let half = (tall - up) * 4 / tall.max(1) / 2 + (up % 3 == 0) as i32;
            for dx in -half..=half {
                canvas.put((x + dx).rem_euclid(width as i32), foot - 1 - up, fir);
            }
        }
    }
    canvas.image(true)
}

/// A row of bushes close behind the level. Repeats sideways.
pub fn bushes() -> Image {
    let (width, height) = (256u32, 48u32);
    let mut canvas = Canvas::new(width, height);
    let (leaf, lit, dark) = ([72, 160, 92, 255], [110, 196, 110, 255], [52, 128, 82, 255]);
    // Round shapes of different sizes along the bottom.
    let puffs: Vec<(f32, f32, f32)> = (0..22)
        .map(|index| {
            let x = index as f32 * width as f32 / 22.0 + chance(index, 4, 5) * 6.0;
            let radius = 9.0 + chance(index, 5, 5) * 9.0;
            (x, height as f32 - radius * 0.55, radius)
        })
        .collect();
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            // Looked at across the seam too, so it repeats without a gap.
            let nearest = puffs
                .iter()
                .flat_map(|(cx, cy, r)| {
                    [-1.0, 0.0, 1.0].map(|turn| (cx + turn * width as f32, *cy, *r))
                })
                .map(|(cx, cy, r)| {
                    let offset = Vec2::new(x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                    (offset.length() / r, offset / r)
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((far, offset)) = nearest else {
                continue;
            };
            if far > 1.0 {
                continue;
            }
            let color = match () {
                _ if offset.y < -0.5 && far > 0.55 => lit,
                _ if offset.y > 0.35 || (far > 0.8 && offset.y > -0.2) => dark,
                _ => leaf,
            };
            canvas.put(x, y, color);
        }
    }
    canvas.image(true)
}

/// A dark plate with round ends for the coin counter, `width` pixels wide.
pub fn plate(width: u32) -> Image {
    let height = 14;
    let mut canvas = Canvas::new(width, height);
    let radius = height as f32 * 0.5;
    for y in 0..height as i32 {
        for x in 0..width as i32 {
            let nearest = (x as f32 + 0.5).clamp(radius, width as f32 - radius);
            let far = Vec2::new(x as f32 + 0.5 - nearest, y as f32 + 0.5 - radius).length();
            if far > radius {
                continue;
            }
            let rim = far > radius - 1.2;
            canvas.put(
                x,
                y,
                if rim {
                    [20, 22, 44, 230]
                } else {
                    [34, 38, 70, 190]
                },
            );
        }
    }
    canvas.image(true)
}

/// One white pixel, for areas of a single color.
pub fn block() -> Image {
    Canvas::from_text(&["v"]).image(true)
}
