//! What figures are made of: skin, cloth, leather, hair, fur and shells. All of it is
//! in one picture that repeats nowhere by itself. So each triangle gets its own place
//! in it, and a whole figure needs no more materials than before.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::rc::Rc;

use real_engine::background::each;
use real_engine::dice::Dice;
use real_engine::model::Model;
use real_engine::prelude::*;
use real_engine::render::BoneWeights;

use crate::surface::{ramp, Hills};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stuff {
    /// Nothing is drawn on it: eyes, buttons and lips.
    Smooth,
    Skin,
    Cloth,
    /// Strong cloth with slanted lines.
    Denim,
    Knit,
    Leather,
    /// Strands along it.
    Hair,
    /// The short coat of animals.
    Fur,
    /// Hard and uneven.
    Shell,
    Straw,
}

/// In the order of their fields in the picture, row by row.
const FIELDS: [Stuff; 9] = [
    Stuff::Skin,
    Stuff::Cloth,
    Stuff::Denim,
    Stuff::Knit,
    Stuff::Leather,
    Stuff::Hair,
    Stuff::Fur,
    Stuff::Shell,
    Stuff::Straw,
];

/// Pixels along the whole picture, along a field, and along the part of it that
/// repeats. The rest of a field shows that part once more, for triangles that go over
/// its end.
const PICTURE: usize = 1024 / SMALLER;
const FIELD: usize = 333 / SMALLER;
const TILE: usize = 256 / SMALLER;
const EDGE: usize = 4 / SMALLER;
/// Browsers draw them on one processor, which phones would notice.
const SMALLER: usize = if cfg!(target_arch = "wasm32") { 2 } else { 1 };
/// How far a triangle can go over the end, as a share of a tile.
const MORE: f32 = (FIELD - TILE - EDGE * 2) as f32 / TILE as f32;
/// The pictures are this light, so the colors in the meshes are lighter.
const LIGHT: f32 = 0.80;
/// What the pictures are called in files.
pub const NAMES: [&str; 3] = ["Figure", "Figure bumps", "Figure surface"];

impl Stuff {
    /// How many meters a field covers before it repeats.
    fn meters(self) -> f32 {
        match self {
            Self::Fur | Self::Shell => 0.40,
            Self::Hair => 0.24,
            _ => 0.20,
        }
    }
}

/// How a picture lies on a part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lay {
    /// From the side that a triangle looks to, for what has no direction.
    Sides,
    /// Around a line, for sleeves and hair, with about this radius. Its threads and
    /// strands run along the line.
    Around { from: Vec3, to: Vec3, radius: f32 },
}

/// What a part is made of, and how that lies at each place.
#[derive(Clone)]
pub struct Dress {
    pub stuff: Stuff,
    pub lay: Rc<dyn Fn(Vec3) -> Lay>,
}

impl Dress {
    pub fn new(stuff: Stuff, lay: impl Fn(Vec3) -> Lay + 'static) -> Self {
        Self {
            stuff,
            lay: Rc::new(lay),
        }
    }

    pub fn plain(stuff: Stuff) -> Self {
        Self::new(stuff, |_| Lay::Sides)
    }

    /// Gives a mesh its places in the picture. Corners are doubled where the picture
    /// begins anew.
    pub fn put_on(&self, mesh: Mesh, weights: Vec<BoneWeights>) -> (Mesh, Vec<BoneWeights>) {
        let Some(field) = FIELDS.iter().position(|own| *own == self.stuff) else {
            let mut mesh = mesh;
            for vertex in &mut mesh.vertices {
                let [x, y, z] = vertex.position;
                // Its bumps need a little way from corner to corner.
                let place = Vec2::new(x, y + z) * 2.0;
                let middle = Vec2::new((PICTURE + FIELD * 3) as f32 * 0.5, PICTURE as f32 * 0.5);
                let place = place.clamp(Vec2::splat(-6.0), Vec2::splat(6.0));
                vertex.uv = ((middle + place) / PICTURE as f32).to_array();
            }
            return (mesh, weights);
        };
        let corner = Vec2::new((field % 3) as f32, (field / 3) as f32) * FIELD as f32;
        let mut known: HashMap<(u32, [i32; 2]), u32> = HashMap::new();
        let mut dressed = Mesh::default();
        let mut own_weights = Vec::new();
        for three in mesh.indices.as_chunks::<3>().0 {
            let corners = [0, 1, 2].map(|at| mesh.vertices[three[at] as usize]);
            let places = corners.map(|vertex| Vec3::from(vertex.position));
            let middle = (places[0] + places[1] + places[2]) / 3.0;
            let normal: Vec3 = corners.iter().map(|vertex| Vec3::from(vertex.normal)).sum();
            let tiles = self.tiles(places, middle, normal);
            let first = tiles.iter().copied().fold(Vec2::MAX, Vec2::min).floor();
            for (index, tile) in three.iter().zip(tiles) {
                let tile = (tile - first).min(Vec2::splat(1.0 + MORE));
                let key = (*index, (tile * 2000.0).round().as_ivec2().to_array());
                let index = *known.entry(key).or_insert_with(|| {
                    let mut vertex = mesh.vertices[*index as usize];
                    let at = corner + EDGE as f32 + tile * TILE as f32;
                    vertex.uv = (at / PICTURE as f32).to_array();
                    for part in &mut vertex.color[..3] {
                        *part = (*part as f32 / LIGHT + 0.5).min(255.0) as u8;
                    }
                    dressed.vertices.push(vertex);
                    own_weights.push(weights[*index as usize]);
                    dressed.vertices.len() as u32 - 1
                });
                dressed.indices.push(index);
            }
        }
        (dressed, own_weights)
    }

    /// Where the corners of a triangle are, counted in tiles.
    fn tiles(&self, places: [Vec3; 3], middle: Vec3, normal: Vec3) -> [Vec2; 3] {
        let meters = self.stuff.meters();
        match (self.lay)(middle) {
            Lay::Sides => {
                let size = normal.abs();
                let side = if size.x > size.y && size.x > size.z {
                    |at: Vec3| Vec2::new(at.z, -at.y)
                } else if size.y > size.z {
                    |at: Vec3| Vec2::new(at.x, at.z)
                } else {
                    |at: Vec3| Vec2::new(at.x, -at.y)
                };
                places.map(|at| side(at) / meters)
            }
            Lay::Around { from, to, radius } => {
                let axis = (to - from).normalize_or(Vec3::Y);
                let right = axis.cross(Vec3::Z).normalize_or(Vec3::X);
                let front = axis.cross(right);
                let times = (radius * TAU / meters).round().max(1.0);
                let turn = |at: Vec3| {
                    let out = at - from;
                    out.dot(front).atan2(out.dot(right))
                };
                let own = turn(middle);
                places.map(|at| {
                    let out = at - from;
                    let along = out.dot(axis);
                    let far = (out - axis * along).length();
                    // The short way around from the middle.
                    let more = (turn(at) - own + PI).rem_euclid(TAU) - PI;
                    Vec2::new((own + more) / TAU * times, (along + far) / meters)
                })
            }
        }
    }
}

/// What is drawn in one place: its color, its height in millimeters, and how rough it
/// is compared to its material.
type Dot = (Vec3, f32, f32);

fn gray(light: f32, height: f32, rough: f32) -> Dot {
    (Vec3::splat(light), height, rough)
}

/// How far the nearest middle of a cell is, and the next but one, in a picture that
/// repeats after so many cells.
struct Cells {
    count: usize,
    middles: Vec<Vec2>,
}

impl Cells {
    fn new(count: usize, dice: &mut Dice) -> Self {
        let middles = (0..count * count).map(|_| Vec2::new(dice.roll(), dice.roll()));
        Self {
            count,
            middles: middles.collect(),
        }
    }

    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        let place = Vec2::new(x, y) * self.count as f32;
        let cell = place.floor();
        let (mut first, mut second) = (9.0f32, 9.0f32);
        for down in -1..=1 {
            for right in -1..=1 {
                let other = cell + Vec2::new(right as f32, down as f32);
                let wrapped = |value: f32| value.rem_euclid(self.count as f32) as usize;
                let index = wrapped(other.y) * self.count + wrapped(other.x);
                let middle = self.middles[index] * 0.8 + 0.1;
                let far = (other + middle).distance(place);
                if far < first {
                    (second, first) = (first, far);
                } else {
                    second = second.min(far);
                }
            }
        }
        (first, second)
    }
}

/// How high a round thread is across it, from 0 at its edges to 1.
fn round(part: f32) -> f32 {
    let off = part.rem_euclid(1.0) * 2.0 - 1.0;
    (1.0 - off * off).max(0.0).sqrt()
}

fn skin(dice: &mut Dice) -> Box<dyn Fn(f32, f32) -> Dot> {
    let pores = Cells::new(74, dice);
    let blush = [3, 8].map(|cells| Hills::new([cells, cells], dice));
    let fine = Hills::new([60, 60], dice);
    Box::new(move |x, y| {
        let (near, second) = pores.at(x, y);
        let line = 1.0 - ramp(0.0, 0.16, second - near);
        let blush = blush[0].at(x, y) * 0.6 + blush[1].at(x, y) * 0.4;
        let light = 0.90 + fine.at(x, y) * 0.012 - line * 0.022;
        let warm = Vec3::new(
            1.0 + blush * 0.012,
            1.0 - blush * 0.030,
            1.0 - blush * 0.030,
        );
        (
            warm * light,
            -line * 0.10,
            0.60 + blush * 0.06 + line * 0.05,
        )
    })
}

fn cloth(dice: &mut Dice) -> Box<dyn Fn(f32, f32) -> Dot> {
    // A whole number of pixels for each, or they look like a checked pattern.
    const THREADS: f32 = (TILE / 4) as f32;
    let uneven = [Hills::new([64, 9], dice), Hills::new([9, 64], dice)];
    let broad = Hills::new([6, 6], dice);
    let fuzz = Hills::new([128, 128], dice);
    Box::new(move |x, y| {
        let (column, row) = ((x * THREADS).floor(), (y * THREADS).floor());
        let is_over = (column + row).rem_euclid(2.0) < 0.5;
        let (across, along, own) = match is_over {
            true => (x * THREADS, y * THREADS, uneven[0].at(x, y)),
            false => (y * THREADS, x * THREADS, uneven[1].at(x, y)),
        };
        let high = round(across) * (0.5 + 0.5 * round(along));
        let light = 0.74 + high * 0.20 + own * 0.05 + broad.at(x, y) * 0.02 + fuzz.at(x, y) * 0.02;
        gray(light, high * 0.55 + own * 0.12, 1.0 - high * 0.04)
    })
}

fn denim(dice: &mut Dice) -> Box<dyn Fn(f32, f32) -> Dot> {
    const THREADS: f32 = 64.0;
    let uneven = [Hills::new([64, 7], dice), Hills::new([10, 64], dice)];
    let broad = [5, 13].map(|cells| Hills::new([cells, cells], dice));
    Box::new(move |x, y| {
        let (column, row) = ((x * THREADS).floor(), (y * THREADS).floor());
        // Each thread goes over three others and below the fourth, one further in
        // every row.
        let is_over = (column + row).rem_euclid(4.0) > 0.5;
        let slant = ((x + y) * THREADS / 4.0).rem_euclid(1.0);
        let faded = broad[0].at(x, y) * 0.6 + broad[1].at(x, y) * 0.4;
        let (light, high) = match is_over {
            true => (
                0.70 + 0.09 * uneven[0].at(x, y),
                0.45 + 0.55 * round(x * THREADS),
            ),
            false => (0.97 + 0.03 * uneven[1].at(x, y), 0.35 * round(y * THREADS)),
        };
        let light = light + high * 0.07 + faded * 0.05 + (slant - 0.5) * 0.03;
        gray(light, high * 0.5, 0.98)
    })
}

fn knit(dice: &mut Dice) -> Box<dyn Fn(f32, f32) -> Dot> {
    const COLUMNS: f32 = 20.0;
    const ROWS: f32 = 24.0;
    let fuzz = [Hills::new([128, 128], dice), Hills::new([50, 50], dice)];
    Box::new(move |x, y| {
        // Two legs of each stitch meet in a point below.
        let across = (x * COLUMNS).rem_euclid(1.0) - 0.5;
        let along = y * ROWS + across.abs() * 1.3;
        let leg = round(across.abs() * 2.0);
        let stitch = round(along);
        let high = leg * (0.35 + 0.65 * stitch);
        let hair = ((along * 3.0 + across * 8.0) * TAU).sin() * 0.5;
        let fuzz = fuzz[0].at(x, y) * 0.5 + fuzz[1].at(x, y) * 0.5;
        let light = 0.58 + high * 0.38 + hair * 0.025 + fuzz * 0.05;
        gray(light, high * 2.2 + hair * 0.15 + fuzz * 0.2, 1.0)
    })
}

fn leather(dice: &mut Dice) -> Box<dyn Fn(f32, f32) -> Dot> {
    let hide = Cells::new(52, dice);
    let bend = [(); 2].map(|_| Hills::new([12, 12], dice));
    let creases = Hills::new([7, 9], dice);
    let broad = [4, 10].map(|cells| Hills::new([cells, cells], dice));
    Box::new(move |x, y| {
        let moved = (x + bend[0].at(x, y) * 0.010, y + bend[1].at(x, y) * 0.010);
        let (near, second) = hide.at(moved.0, moved.1);
        let gap = 1.0 - ramp(0.02, 0.24, second - near);
        let crease = 1.0 - ramp(0.0, 0.05, creases.at(moved.0, moved.1).abs());
        let worn = broad[0].at(x, y) * 0.6 + broad[1].at(x, y) * 0.4;
        let light = 0.90 + worn * 0.09 - gap * 0.13 - crease * 0.10;
        let warm = Vec3::new(1.0, 0.995 - worn * 0.01, 0.985 - worn * 0.03);
        (
            warm * light,
            -gap * 0.30 - crease * 0.45 - near * 0.10,
            0.74 - worn * 0.10 + gap * 0.10,
        )
    })
}

fn hair(dice: &mut Dice) -> Box<dyn Fn(f32, f32) -> Dot> {
    let sway = Hills::new([5, 4], dice);
    let strands = [(26, 3), (64, 4), (128, 5)].map(|(a, b)| Hills::new([a, b], dice));
    Box::new(move |x, y| {
        let x = x + sway.at(x, y) * 0.022;
        let [lock, strand, thin] = [0, 1, 2].map(|at| strands[at].at(x, y));
        let high = lock * 0.5 + strand * 0.35 + thin * 0.2;
        let gap = ramp(0.25, 0.75, -lock);
        let light = 0.84 + high * 0.17 - gap * 0.14;
        gray(light, high * 1.1 - gap * 0.6, 0.60 - high * 0.07)
    })
}

fn fur(dice: &mut Dice) -> Box<dyn Fn(f32, f32) -> Dot> {
    let bend = Hills::new([5, 4], dice);
    let hairs = [(70, 12), (128, 22)].map(|(a, b)| Hills::new([a, b], dice));
    let broad = [4, 9].map(|cells| Hills::new([cells, cells], dice));
    Box::new(move |x, y| {
        let x = x + bend.at(x, y) * 0.03;
        let hair = hairs[0].at(x, y) * 0.55 + hairs[1].at(x, y) * 0.45;
        let broad = broad[0].at(x, y) * 0.6 + broad[1].at(x, y) * 0.4;
        let light = 0.89 + hair * 0.085 + broad * 0.045;
        gray(light, hair * 0.55, 0.62 - hair * 0.06 + broad * 0.05)
    })
}

fn shell(dice: &mut Dice) -> Box<dyn Fn(f32, f32) -> Dot> {
    let warts = Cells::new(22, dice);
    let pits = Cells::new(60, dice);
    let broad = [4, 9].map(|cells| Hills::new([cells, cells], dice));
    let is_there = Hills::new([22, 22], dice);
    Box::new(move |x, y| {
        let (near, _) = warts.at(x, y);
        let there = ramp(-0.1, 0.5, is_there.at(x, y));
        let wart = (1.0 - ramp(0.0, 0.42, near)) * there;
        let (near, _) = pits.at(x, y);
        let pit = 1.0 - ramp(0.10, 0.34, near);
        let broad = broad[0].at(x, y) * 0.6 + broad[1].at(x, y) * 0.4;
        let light = 0.89 + broad * 0.07 + wart * 0.07 - pit * 0.10;
        gray(
            light,
            wart * 1.7 - pit * 0.40 + broad * 0.6,
            0.74 + broad * 0.10 + pit * 0.12 - wart * 0.08,
        )
    })
}

fn straw(dice: &mut Dice) -> Box<dyn Fn(f32, f32) -> Dot> {
    const STRIPS: f32 = 20.0;
    let fibers = [Hills::new([14, 120], dice), Hills::new([120, 14], dice)];
    let tones: Vec<f32> = (0..400).map(|_| dice.about(0.05)).collect();
    Box::new(move |x, y| {
        let (column, row) = ((x * STRIPS).floor(), (y * STRIPS).floor());
        let wrapped = |value: f32| value.rem_euclid(STRIPS) as usize;
        let is_over = (column + row).rem_euclid(2.0) < 0.5;
        let (across, along, fiber) = match is_over {
            true => (y * STRIPS, x * STRIPS, fibers[0].at(x, y)),
            false => (x * STRIPS, y * STRIPS, fibers[1].at(x, y)),
        };
        let off = (across.rem_euclid(1.0) * 2.0 - 1.0).abs();
        let gap = ramp(0.80, 1.0, off);
        let high = (1.0 - gap) * (0.4 + 0.6 * round(along));
        let tone = tones[wrapped(row) * 20 + wrapped(column)];
        let light = 0.70 + high * 0.24 + fiber * 0.06 + tone - gap * 0.22;
        let warm = Vec3::new(1.0, 0.99, 0.95 + high * 0.04);
        (warm * light, high * 1.5 + fiber * 0.15, 0.74 + gap * 0.2)
    })
}

/// How much of the sky a place sees, from the heights around it in millimeters (ambient
/// occlusion): gaps are darker than what rises beside them.
fn openness(own: f32, pixel: f32, height: impl Fn(i32, i32) -> f32) -> f32 {
    let hidden = [(1, 0), (-1, 0), (0, 1), (0, -1)].map(|(right, down)| {
        let steep = [1, 2, 4]
            .map(|far| (height(right * far, down * far) - own) * 0.001 / (pixel * far as f32));
        let steep = steep.into_iter().fold(0.0, f32::max);
        steep * steep / (1.0 + steep * steep)
    });
    1.0 - hidden.iter().sum::<f32>() * 0.25
}

/// Color, bumps, and a picture with shading in red, how rough it is in green and no
/// metal in blue.
pub fn pictures() -> Vec<Image> {
    let mut colors = vec![255u8; PICTURE * PICTURE * 4];
    let flat = [128, 128, 255, 255];
    let mut bumps = flat.repeat(PICTURE * PICTURE);
    let smooth = [255, 140, 0, 255];
    let mut surface = smooth.repeat(PICTURE * PICTURE);
    let drawn = each(FIELDS.len(), |field| {
        let stuff = FIELDS[field];
        let mut dice = Dice::new(200 + field as u32);
        let draw = match stuff {
            Stuff::Skin | Stuff::Smooth => skin(&mut dice),
            Stuff::Cloth => cloth(&mut dice),
            Stuff::Denim => denim(&mut dice),
            Stuff::Knit => knit(&mut dice),
            Stuff::Leather => leather(&mut dice),
            Stuff::Hair => hair(&mut dice),
            Stuff::Fur => fur(&mut dice),
            Stuff::Shell => shell(&mut dice),
            Stuff::Straw => straw(&mut dice),
        };
        let dots: Vec<Dot> = (0..TILE * TILE)
            .map(|at| {
                let part = |at: usize| (at as f32 + 0.5) / TILE as f32;
                draw(part(at % TILE), part(at / TILE))
            })
            .collect();
        // All are as light as each other, so colors stay as they were chosen.
        let linear = |value: f32| value.clamp(0.0, 1.0).powf(2.2);
        let mean = dots.iter().map(|dot| linear(dot.0.y)).sum::<f32>() / dots.len() as f32;
        let lift = (LIGHT / mean).powf(1.0 / 2.2);
        let pixel = stuff.meters() / TILE as f32;
        let mut pixels = Vec::with_capacity(FIELD * FIELD);
        for y in 0..FIELD {
            for x in 0..FIELD {
                let at = |x: usize, y: usize| {
                    let wrapped = |value: usize| (value + TILE - EDGE) % TILE;
                    &dots[wrapped(y) * TILE + wrapped(x)]
                };
                let (color, height, rough) = *at(x, y);
                let right = at(x + 1, y).1 - at(x + TILE - 1, y).1;
                let down = at(x, y + 1).1 - at(x, y + TILE - 1).1;
                let steep = 0.001 / (pixel * 2.0);
                let way = Vec3::new(-right * steep, down * steep, 1.0).normalize();
                let open = openness(height, pixel, |right, down| {
                    at(
                        (x as i32 + right + TILE as i32) as usize,
                        (y as i32 + down + TILE as i32) as usize,
                    )
                    .1
                });
                pixels.push([color * lift, way * 0.5 + 0.5, Vec3::new(open, rough, 0.0)]);
            }
        }
        pixels
    });
    for (field, pixels) in drawn.into_iter().enumerate() {
        let (left, top) = (field % 3 * FIELD, field / 3 * FIELD);
        for (index, pixel) in pixels.into_iter().enumerate() {
            let place = ((top + index / FIELD) * PICTURE + left + index % FIELD) * 4;
            for (image, value) in [&mut colors, &mut bumps, &mut surface]
                .into_iter()
                .zip(pixel)
            {
                let value = value.clamp(Vec3::ZERO, Vec3::ONE) * 255.0 + 0.5;
                for (part, value) in image[place..place + 3].iter_mut().zip(value.to_array()) {
                    *part = value as u8;
                }
            }
        }
    }
    [colors, bumps, surface]
        .map(|rgba| Image {
            width: PICTURE as u32,
            height: PICTURE as u32,
            rgba,
            nearest: false,
        })
        .into()
}

/// How long the hairs of an animal are on each of its stuffs, for `Material::fur_texture`:
/// short on the coat, and long where it has a mane.
pub fn hairs() -> Image {
    const SIDE: usize = 128;
    let mut rgba = Vec::with_capacity(SIDE * SIDE * 4);
    for at in 0..SIDE * SIDE {
        let field = |at: usize| ((at * 2 + 1) * PICTURE / (SIDE * 2) / FIELD).min(2);
        let long = match FIELDS[field(at / SIDE) * 3 + field(at % SIDE)] {
            Stuff::Hair => 255,
            Stuff::Fur => 90,
            _ => 0,
        };
        rgba.extend([long, long, long, 255]);
    }
    Image {
        width: SIDE as u32,
        height: SIDE as u32,
        rgba,
        nearest: false,
    }
}

/// Takes out of the pictures in a model what none of its parts shows, as each picture is
/// a part of its file.
pub fn keep_what_shows(model: &mut Model) {
    let first = model.images.iter().position(|(name, _)| name == NAMES[0]);
    let Some(first) = first else { return };
    let mut shows = [false; FIELDS.len()];
    for ((_, mesh), (_, material)) in model.meshes.iter().zip(&model.materials) {
        if material.texture != Some(first) {
            continue;
        }
        for vertex in &mesh.vertices {
            let [x, y] = vertex.uv.map(|at| (at * PICTURE as f32) as usize / FIELD);
            if x < 3 && y < 3 {
                shows[y * 3 + x] = true;
            }
        }
    }
    for (_, image) in &mut model.images[first..first + NAMES.len()] {
        // Beside the fields, where nothing is drawn.
        let [.., r, g, b, a] = image.rgba[..] else {
            continue;
        };
        for (index, pixel) in image.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (index % PICTURE / FIELD, index / PICTURE / FIELD);
            if x < 3 && y < 3 && !shows[y * 3 + x] {
                pixel.copy_from_slice(&[r, g, b, a]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use real_engine::render::Vertex;

    #[test]
    fn surfaces_have_shade_in_gaps_and_no_metal() {
        let [_, bumps, surface]: [Image; 3] = pictures().try_into().ok().unwrap();
        let part = |image: &Image, which: usize| -> Vec<u8> {
            image.rgba.iter().skip(which).step_by(4).copied().collect()
        };
        assert!(part(&surface, 0).iter().any(|open| *open < 200));
        assert!(part(&surface, 2).iter().all(|metal| *metal == 0));
        // Bumps lean to all sides alike, and never inwards.
        for which in [0, 1] {
            let all = part(&bumps, which);
            let mean = all.iter().map(|value| *value as f32).sum::<f32>() / all.len() as f32;
            assert!((mean - 128.0).abs() < 1.5, "{mean}");
        }
        assert!(part(&bumps, 2).iter().all(|out| *out >= 128));
    }

    #[test]
    fn files_only_hold_what_a_figure_shows() {
        let size = |kind| {
            let model = crate::Figure::of(kind).model(false);
            model.to_bytes().unwrap().len()
        };
        // The pictures as a whole take more than that.
        assert!(size(crate::FigureKind::Chaser) < 1_000_000);
    }

    #[test]
    fn no_triangle_leaves_its_field() {
        let round = super::super::field::wrap(Vec3::splat(-0.3), Vec3::splat(0.3), 0.03, |at| {
            at.length() - 0.25
        });
        let mut mesh = Mesh::default();
        for (place, normal) in round.places.iter().zip(&round.normals) {
            mesh.vertices.push(Vertex::new(*place, *normal, Vec2::ZERO));
        }
        mesh.indices = round.triangles.iter().flatten().copied().collect();
        let none = BoneWeights {
            bones: [0; 4],
            weights: [1, 0, 0, 0],
        };
        let weights = vec![none; mesh.vertices.len()];
        let around = Lay::Around {
            from: Vec3::ZERO,
            to: Vec3::Y,
            radius: 0.25,
        };
        for lay in [Lay::Sides, around] {
            let dress = Dress::new(Stuff::Knit, move |_| lay);
            let (own, weights) = dress.put_on(mesh.clone(), weights.clone());
            assert_eq!(own.indices.len(), mesh.indices.len());
            assert_eq!(own.vertices.len(), weights.len());
            // Only some corners are doubled.
            assert!(own.vertices.len() < mesh.vertices.len() * 2);
            let field = [0.0, FIELD as f32 / PICTURE as f32];
            for vertex in &own.vertices {
                let [x, y] = vertex.uv;
                assert!(x > field[0] && x < field[1], "{x}");
                assert!(y > field[1] && y < field[1] * 2.0, "{y}");
            }
        }
    }
}
