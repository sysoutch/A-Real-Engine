//! Draws the pictures of wood, stone and metal, and their bumps. All of them
//! repeat. They are nearly white, because the color comes from the mesh.

use std::f32::consts::TAU;
use std::sync::Mutex;

use bevy_ecs::prelude::World;
use real_engine::dice::Dice;
use real_engine::model::ModelMaterial;
use real_engine::prelude::*;

use crate::shape::Skin;

/// Along the grain and across it.
const SIZE: usize = 512;

/// Smooth chance that repeats after `cells`.
struct Hills {
    cells: [usize; 2],
    heights: Vec<f32>,
}

impl Hills {
    fn new(cells: [usize; 2], dice: &mut Dice) -> Self {
        Self {
            cells,
            heights: (0..cells[0] * cells[1]).map(|_| dice.about(1.0)).collect(),
        }
    }

    /// From -1 to 1, at a place from 0 to 1.
    fn at(&self, x: f32, y: f32) -> f32 {
        let [wide, high] = self.cells;
        let (x, y) = (
            x.rem_euclid(1.0) * wide as f32,
            y.rem_euclid(1.0) * high as f32,
        );
        let (column, row) = (x.floor(), y.floor());
        let soft = |part: f32| part * part * (3.0 - 2.0 * part);
        let (right, down) = (soft(x - column), soft(y - row));
        let height = |column: usize, row: usize| self.heights[row % high * wide + column % wide];
        let (column, row) = (column as usize, row as usize);
        let up = height(column, row) * (1.0 - right) + height(column + 1, row) * right;
        let low = height(column, row + 1) * (1.0 - right) + height(column + 1, row + 1) * right;
        up * (1.0 - down) + low * down
    }
}

/// A picture and its bumps, from a color and a height for every place.
fn drawn(draw: impl Fn(f32, f32) -> (Vec3, f32), steep: f32) -> [Image; 2] {
    let mut colors = Vec::with_capacity(SIZE * SIZE * 4);
    let mut heights = Vec::with_capacity(SIZE * SIZE);
    for row in 0..SIZE {
        for column in 0..SIZE {
            let (color, height) = draw(
                (column as f32 + 0.5) / SIZE as f32,
                (row as f32 + 0.5) / SIZE as f32,
            );
            let color = color.clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
            colors.extend(color.to_array().map(|part| (part + 0.5) as u8));
            colors.push(255);
            heights.push(height);
        }
    }
    let at = |x: usize, y: usize| heights[(y % SIZE) * SIZE + x % SIZE];
    let mut bumps = Vec::with_capacity(SIZE * SIZE * 4);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let right = at(x + 1, y) - at(x + SIZE - 1, y);
            let down = at(x, y + 1) - at(x, y + SIZE - 1);
            let way = Vec3::new(-right * steep, down * steep, 1.0).normalize();
            bumps.extend(
                way.to_array()
                    .map(|part| ((part * 0.5 + 0.5) * 255.0 + 0.5) as u8),
            );
            bumps.push(255);
        }
    }
    [colors, bumps].map(|rgba| Image {
        width: SIZE as u32,
        height: SIZE as u32,
        rgba,
        nearest: false,
    })
}

/// Rises from 0 to 1 between two values.
fn ramp(from: f32, to: f32, value: f32) -> f32 {
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// Broad strokes of grain, with a few knots and cracks.
pub fn wood() -> [Image; 2] {
    let mut dice = Dice::new(31);
    let sway = Hills::new([3, 5], &mut dice);
    let broad = Hills::new([2, 14], &mut dice);
    let lines = Hills::new([4, 58], &mut dice);
    let fine = Hills::new([9, 170], &mut dice);
    let breaks = Hills::new([7, 40], &mut dice);
    let knots: Vec<(f32, f32, f32)> = (0..5)
        .map(|_| (dice.roll(), dice.roll(), dice.between(0.012, 0.024)))
        .collect();
    let draw = |x: f32, y: f32| {
        let mut across = y + sway.at(x, y) * 0.022;
        let mut knot = 0.0f32;
        for &(at_x, at_y, size) in &knots {
            let off = |a: f32, b: f32| (a - b + 1.5).rem_euclid(1.0) - 0.5;
            // Knots are longer along the grain, which flows around them.
            let away = Vec2::new(off(x, at_x) * 0.55, off(y, at_y));
            let far = away.length() / size;
            across += away.y.signum() * size * 0.75 * (-far * far * 0.22).exp();
            knot = knot.max(1.0 - ramp(0.45, 1.15, far));
        }
        let broad = broad.at(x, across);
        let line = lines.at(x, across);
        // Thin dark strokes, broken here and there.
        let stroke = ramp(0.30, 0.62, line) * ramp(-0.5, 0.15, breaks.at(x, across));
        let hair = fine.at(x, across);
        let crack = ramp(0.80, 0.90, line);
        let light =
            0.90 + broad * 0.055 + hair * 0.035 - stroke * 0.17 - crack * 0.20 - knot * 0.34;
        let warm = Vec3::new(
            1.0,
            0.985 - stroke * 0.03 - knot * 0.05,
            0.96 - stroke * 0.07,
        );
        let height = broad * 0.25 + hair * 0.16 - stroke * 0.55 - crack * 0.9 - knot * 0.5;
        (warm * light, height)
    };
    drawn(draw, 1.5)
}

/// Worn stone with spots, small holes and a few thin cracks.
pub fn stone() -> [Image; 2] {
    let mut dice = Dice::new(57);
    let layers: Vec<Hills> = [4, 9, 19, 41, 90]
        .map(|cells| Hills::new([cells, cells], &mut dice))
        .into();
    let bend = [Hills::new([5, 5], &mut dice), Hills::new([5, 5], &mut dice)];
    let draw = |x: f32, y: f32| {
        let shares = [0.42, 0.28, 0.17, 0.09, 0.07];
        let hills = layers.iter().zip(shares);
        let hills: f32 = hills.map(|(hill, share)| hill.at(x, y) * share).sum();
        let (bent_x, bent_y) = (x + bend[0].at(x, y) * 0.05, y + bend[1].at(x, y) * 0.05);
        // Where a slow wave crosses zero there is a crack, but only here and there.
        let wave = layers[0].at(bent_x + 0.31, bent_y + 0.77);
        let somewhere = ramp(0.1, 0.5, layers[1].at(bent_y, bent_x));
        let crack = (1.0 - ramp(0.0, 0.045, wave.abs())) * somewhere;
        let hole = ramp(0.52, 0.80, layers[3].at(y, x)) * ramp(0.0, 0.5, layers[1].at(x, y));
        let light = 0.885 + hills * 0.30 - crack * 0.24 - hole * 0.16;
        let cool = Vec3::new(0.99, 0.99, 1.0 - hills * 0.05);
        (cool * light, hills * 2.4 - crack * 1.5 - hole * 1.1)
    };
    drawn(draw, 1.6)
}

/// Beaten metal: shallow dents and scratches.
pub fn metal() -> [Image; 2] {
    let mut dice = Dice::new(83);
    const DENTS: usize = 11;
    let dents: Vec<Vec2> = (0..DENTS * DENTS)
        .map(|_| Vec2::new(dice.roll(), dice.roll()))
        .collect();
    let broad = Hills::new([6, 6], &mut dice);
    let grime = Hills::new([23, 23], &mut dice);
    let scratches: Vec<(Vec2, f32, f32)> = (0..26)
        .map(|_| {
            let from = Vec2::new(dice.roll(), dice.roll());
            (from, dice.between(0.0, TAU), dice.between(0.05, 0.16))
        })
        .collect();
    let draw = |x: f32, y: f32| {
        let place = Vec2::new(x, y) * DENTS as f32;
        let cell = place.floor();
        let mut nearest = 9.0f32;
        for down in -1..=1 {
            for right in -1..=1 {
                let other = cell + Vec2::new(right as f32, down as f32);
                let wrapped = |value: f32| value.rem_euclid(DENTS as f32) as usize;
                let dent = dents[wrapped(other.y) * DENTS + wrapped(other.x)];
                nearest = nearest.min((other + dent).distance(place));
            }
        }
        let mut scratch = 0.0f32;
        for &(from, turn, long) in &scratches {
            let off = |a: f32, b: f32| (a - b + 1.5).rem_euclid(1.0) - 0.5;
            let away = Vec2::new(off(x, from.x), off(y, from.y));
            let along = Vec2::from_angle(turn);
            let (far, aside) = (away.dot(along), away.perp_dot(along).abs());
            if far.abs() < long {
                scratch = scratch.max(1.0 - ramp(0.0004, 0.0022, aside));
            }
        }
        let grime = ramp(-0.1, 0.8, broad.at(x, y) * 0.6 + grime.at(x, y) * 0.5);
        let light = 0.93 - grime * 0.16 + scratch * 0.07 - (1.0 - nearest.min(1.0)) * 0.03;
        (
            Vec3::splat(light),
            (nearest * nearest).min(1.0) * 1.3 - scratch * 0.4,
        )
    };
    drawn(draw, 1.0)
}

/// Large plates with cracks between them.
struct Plates {
    middles: Vec<(Vec2, f32)>,
    bend: [Hills; 2],
    cloud: Hills,
}

const PLATES: usize = 3;

impl Plates {
    fn new(seed: u32) -> Self {
        let mut dice = Dice::new(seed);
        let lights = [0.62, 0.95, 0.78, 0.70, 1.0, 0.84, 0.66, 0.90, 0.74];
        let middle =
            |dice: &mut Dice| Vec2::new(dice.between(0.15, 0.85), dice.between(0.15, 0.85));
        let middles = lights.map(|light| (middle(&mut dice), light));
        Self {
            middles: middles.into(),
            bend: [(); 2].map(|_| Hills::new([7, 7], &mut dice)),
            cloud: Hills::new([5, 5], &mut dice),
        }
    }

    /// How far the next crack is, from 0 to about 1, and the light of the plate.
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        let bent = Vec2::new(self.bend[0].at(x, y), self.bend[1].at(x, y)) * 0.012;
        let place = (Vec2::new(x, y) + bent) * PLATES as f32;
        let cell = place.floor();
        let (mut first, mut second, mut own) = (9.0f32, 9.0f32, 0);
        for down in -1..=1 {
            for right in -1..=1 {
                let other = cell + Vec2::new(right as f32, down as f32);
                let wrapped = |value: f32| value.rem_euclid(PLATES as f32) as usize;
                let index = wrapped(other.y) * PLATES + wrapped(other.x);
                let far = (other + self.middles[index].0).distance(place);
                if far < first {
                    (second, first, own) = (first, far, index);
                } else {
                    second = second.min(far);
                }
            }
        }
        (second - first, self.middles[own].1)
    }
}

/// Ice with white cracks and a few bubbles.
pub fn ice() -> [Image; 2] {
    let plates = Plates::new(19);
    let mut dice = Dice::new(20);
    let bubbles: Vec<(Vec2, f32)> = (0..22)
        .map(|_| {
            (
                Vec2::new(dice.roll(), dice.roll()),
                dice.between(0.004, 0.013),
            )
        })
        .collect();
    let draw = |x: f32, y: f32| {
        let (edge, light) = plates.at(x, y);
        let cloud = plates.cloud.at(x, y);
        // Thick here, thin there.
        let wide = 0.024 + 0.022 * plates.cloud.at(y, x);
        let crack = 1.0 - ramp(wide * 0.4, wide.max(0.006), edge);
        let frost = (1.0 - ramp(0.0, 0.30, edge)) * 0.20;
        let mut bubble = 0.0f32;
        for &(at, size) in &bubbles {
            let off = |a: f32, b: f32| (a - b + 1.5).rem_euclid(1.0) - 0.5;
            let far = Vec2::new(off(x, at.x), off(y, at.y)).length() / size;
            bubble = bubble.max((1.0 - ramp(0.72, 1.0, far)) * 0.5);
        }
        let light = light * 0.80 + cloud * 0.05;
        // The mesh is blue: what is white here is as light as it can be.
        let white = (crack + frost + bubble).min(1.0);
        let color = Vec3::new(light * 0.55, light * 0.88, light).lerp(Vec3::ONE, white);
        (color, -crack * 1.6 + cloud * 0.3)
    };
    drawn(draw, 1.2)
}

/// Raw stone that broke into plates, with dark cracks and light edges.
pub fn rock() -> [Image; 2] {
    let plates = Plates::new(43);
    let mut dice = Dice::new(44);
    let layers = [11, 27, 80].map(|cells| Hills::new([cells, cells], &mut dice));
    let draw = |x: f32, y: f32| {
        let (edge, light) = plates.at(x, y);
        let hills = layers[0].at(x, y) * 0.5 + layers[1].at(x, y) * 0.32 + layers[2].at(x, y) * 0.2;
        // Cracks end here and there.
        let there = ramp(-0.42, 0.05, plates.cloud.at(x, y));
        let wide = (0.050 + 0.030 * plates.cloud.at(y, x)) * there;
        let crack = (1.0 - ramp(wide * 0.35, wide.max(0.004), edge)) * there;
        let rim = (1.0 - ramp(wide, wide + 0.07, edge)) * (1.0 - crack) * there;
        let light = 0.70 + light * 0.17 + hills * 0.10 + rim * 0.16 - crack * 0.58;
        let height = hills * 0.9 - crack * 2.6 + rim * 0.5;
        (Vec3::new(0.985, 0.99, 1.0) * light, height)
    };
    drawn(draw, 1.5)
}

type Drawn = fn() -> [Image; 2];

/// The name of a skin's pictures, and what draws them.
fn drawing(skin: Skin) -> Option<(&'static str, Drawn)> {
    match skin {
        Skin::Wood => Some(("Wood", wood)),
        Skin::Stone => Some(("Stone", stone)),
        Skin::Rock => Some(("Rock", rock)),
        Skin::Iron => Some(("Metal", metal)),
        Skin::Ice => Some(("Ice", ice)),
        _ => None,
    }
}

/// The pictures of a skin, which are drawn only once.
fn pictures(skin: Skin) -> Option<(&'static str, [Image; 2])> {
    type Known = Vec<(&'static str, [Image; 2])>;
    static KNOWN: Mutex<Known> = Mutex::new(Vec::new());
    let (name, draw) = drawing(skin)?;
    let mut known = KNOWN.lock().unwrap_or_else(|broken| broken.into_inner());
    if let Some(both) = known.iter().find(|(own, _)| *own == name) {
        return Some(both.clone());
    }
    known.push((name, draw()));
    known.last().cloned()
}

/// What a skin looks like without its pictures. The color is in the meshes.
fn material(skin: Skin, low: bool) -> Material {
    let (metal, rough) = match (skin, low) {
        (Skin::Gold, _) => (0.38, 0.32),
        (Skin::Glass, _) => (0.0, 0.08),
        (Skin::Ice, _) => (0.0, 0.16),
        (Skin::Glow | Skin::Lamp, _) => (0.0, 0.6),
        (_, true) => (0.0, 0.82),
        (Skin::Wood, _) => (0.0, 0.72),
        (Skin::Stone | Skin::Rock, _) => (0.0, 0.86),
        (Skin::Iron, _) => (0.62, 0.46),
        (Skin::Paint, _) => (0.0, 0.34),
        (Skin::Soft, _) => (0.0, 0.92),
    };
    let mut material = Material::lit(Vec4::ONE).metallic_roughness(metal, rough);
    if skin == Skin::Glow {
        material.emissive = Vec3::new(0.95, 0.135, 0.008);
    }
    if skin == Skin::Lamp {
        material.emissive = Vec3::new(0.62, 0.36, 0.08);
    }
    if skin == Skin::Ice {
        // Light that goes through it comes out everywhere.
        material.emissive = Vec3::new(0.012, 0.06, 0.09);
    }
    material
}

/// The material of a skin in a file, and its pictures. The simple shapes for
/// the low-poly look have none.
pub fn saved(skin: Skin, low: bool, images: &mut Vec<(String, Image)>) -> (String, ModelMaterial) {
    let mut saved = ModelMaterial {
        material: material(skin, low),
        texture: None,
        normal_texture: None,
        surface_texture: None,
        emissive_texture: None,
    };
    if let Some((name, [colors, bumps])) = pictures(skin).filter(|_| !low) {
        images.push((name.into(), colors));
        images.push((format!("{name} bumps"), bumps));
        saved.texture = Some(images.len() - 2);
        saved.normal_texture = Some(images.len() - 1);
    }
    (format!("{skin:?}"), saved)
}

/// The materials that all things in a world share, for the usual and for the
/// low-poly look.
pub fn shared(world: &mut World, skin: Skin) -> [Handle<Material>; 2] {
    let mut full = material(skin, false);
    if let Some((_, both)) = pictures(skin) {
        let mut images = world.resource_mut::<Assets<Image>>();
        let [colors, bumps] = both.map(|image| images.add(image));
        full.texture = Some(colors);
        full.normal_texture = Some(bumps);
    }
    let mut materials = world.resource_mut::<Assets<Material>>();
    [full, material(skin, true)].map(|material| materials.add(material))
}
