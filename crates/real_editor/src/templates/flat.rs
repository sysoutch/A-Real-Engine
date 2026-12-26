//! 2D worlds: ground painted with tiles, pictures of things that stand on it, and
//! what lies far behind a world seen from the side. The pictures are in `art.rs`.

use real_engine::glam::IVec2;
use real_engine::prelude::*;
use real_tiles::{Layer, TileMap};

use super::art::Picture;
use super::build::{Build, Plan};
use super::land::inside;
use super::options::Game;
use super::scene::{color, vector, Object};
use super::things::Air;
use crate::tiles::{HAZE, ISLAND};

/// Where figures and things are. Whoever stands lower in the picture is in front.
pub(super) const FIGURES: f32 = 0.5;
/// Shadows lie on the ground, below everything that stands.
const SHADOWS: f32 = -0.6;
/// In front of all figures.
const AIR: f32 = 3.0;
/// The columns and rows of `tiles/island.png`, and where a shadow is in it.
const SHEET: f32 = 10.0;
const SHADOW: [f32; 2] = [8.0, 8.0];
/// A camera sees this much around the player, in tiles.
const SEEN: IVec2 = IVec2::new(17, 10);
const BEACH: f32 = -2.6;

/// The layer, the tile, and the columns and rows it goes from and to.
pub type Patch = (&'static str, &'static str, [i32; 2], [i32; 2]);

pub fn paint(map: &mut TileMap, patches: &[Patch]) {
    for (layer, tile, from, to) in patches {
        let cell = map.cell_from(tile).expect("the name is fine");
        let layer = map.layer(layer).expect("the map has it");
        map.fill(
            layer,
            IVec2::from_array(*from),
            IVec2::from_array(*to),
            cell,
        );
    }
}

/// The colors of a 2D world, which go with those of the 3D one.
struct Mood {
    sky: [f32; 3],
    /// Far away.
    sea: [f32; 3],
    /// Multiplied with the tiles of the grass.
    turf: Vec3,
    /// What things far away are multiplied with.
    far: [f32; 3],
}

fn mood(game: Game) -> Mood {
    let fair = Mood {
        sky: [0.36, 0.62, 0.90],
        sea: [0.25, 0.58, 0.74],
        turf: Vec3::ONE,
        far: [1.0; 3],
    };
    match game {
        Game::Shooter => Mood {
            sky: [0.86, 0.62, 0.42],
            sea: [0.42, 0.46, 0.52],
            turf: Vec3::new(2.5, 0.74, 0.8),
            far: [1.0, 0.74, 0.58],
        },
        Game::Puzzle => Mood {
            turf: Vec3::new(0.74, 0.84, 0.97),
            ..fair
        },
        Game::Adventure => Mood {
            turf: Vec3::new(0.85, 0.95, 0.95),
            ..fair
        },
        _ => fair,
    }
}

/// A 2D map with the layers of a world seen from above. Things are at whole meters, so
/// a tile lies around its place instead of beside it.
pub fn island(game: Game, half: [f32; 2], round: f32) -> TileMap {
    let mut map = TileMap::new(ISLAND, 1.0);
    let turf = mood(game).turf;
    let mut grass = Layer::new("Grass", -1.8).only_picture();
    grass.color = turf.extend(1.0);
    map.layers = vec![
        Layer::new("Water", -2.0).only_picture(),
        Layer::new("Sand", -1.9).only_picture(),
        grass,
        Layer::new("Paths", -1.7).only_picture(),
        Layer::new("Marks", -1.6).only_picture(),
        Layer::new("Plants", -1.5).only_picture(),
        Layer::new("Walls", 0.0),
    ];
    let edge = IVec2::new(half[0].ceil() as i32, half[1].ceil() as i32) + SEEN;
    paint(
        &mut map,
        &[("Water", "water", (-edge).to_array(), edge.to_array())],
    );
    let grass = match game {
        Game::Puzzle => "snow",
        _ => "grass",
    };
    for (layer, tile, from) in [("Sand", "sand", BEACH), ("Grass", grass, 0.0)] {
        let cell = map.cell_from(tile).expect("the name is fine");
        let layer = map.layer(layer).expect("it was just made");
        for y in -edge.y..=edge.y {
            for x in -edge.x..=edge.x {
                let at = IVec2::new(x, y);
                if inside(at.as_vec2(), [0.0, 0.0], half, round) >= from {
                    map.layers[layer].set(at, cell);
                }
            }
        }
    }
    map
}

/// Flowers, tufts and pebbles where nothing else is.
pub fn sprinkle(map: &mut TileMap, tiles: &[&str], every: u32) {
    let busy = ["Paths", "Marks", "Walls"].map(|name| map.layer(name));
    let grass = map.layer("Grass").expect("the map has it");
    let plants = map.layer("Plants").expect("the map has it");
    let cells: Vec<_> = tiles
        .iter()
        .map(|tile| map.cell_from(tile).expect("the name is fine"))
        .collect();
    let places: Vec<IVec2> = map.layers[grass].tiles().map(|(at, _)| at).collect();
    for at in places {
        // The same every time, but without a pattern.
        let mixed =
            (at.x as u32).wrapping_mul(0x9E37_79B1) ^ (at.y as u32).wrapping_mul(0x85EB_CA6B);
        let mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x2C1B_3C6D);
        let mixed = mixed ^ (mixed >> 13);
        let free = busy
            .iter()
            .flatten()
            .all(|layer| map.layers[*layer].get(at).is_empty());
        if free && mixed.is_multiple_of(every) {
            let cell = cells[(mixed / every) as usize % cells.len()];
            map.layers[plants].set(at, cell);
        }
    }
}

/// A box that figures bump into in 2D.
pub(super) fn box_of([width, height]: [f32; 2], offset: Vec2) -> String {
    let offset = match offset {
        Vec2::ZERO => String::new(),
        offset => format!(", offset: {}", vector(offset.extend(0.0))),
    };
    format!("(shape: Box(size: ({width}, {height}, 1.0)){offset})")
}

impl Build<'_> {
    /// Adds the map of a world seen from above.
    pub fn ground_2d(&mut self, map: &TileMap) {
        self.level(map, Vec2::splat(-0.5));
    }

    /// A picture inside of an object that shows where it stands: `foot` below its middle,
    /// with a shadow in worlds seen from above.
    pub(super) fn show(&mut self, parent: usize, name: &str, times: f32, foot: f32) -> usize {
        let above = self.plan() == Plan::Ground;
        let below = Vec3::NEG_Y * foot;
        let mut picture = Object::new("Picture")
            .at(below)
            .shows(name, times)
            .inside(parent);
        if above {
            let height = Picture::of(name).origin[1] * times;
            picture = picture.part("SpriteFoot", format!("(below: {:.3})", -height));
            let wide = Picture::of(name).size[0] * times;
            let shadow = shadow(below + Vec3::Z * (SHADOWS - FIGURES), wide * 0.9);
            let picture = self.scene.add(picture);
            self.scene.add(shadow.inside(parent));
            return picture;
        }
        self.scene.add(picture)
    }

    /// Something that stands around in 2D. `solid` is how wide and deep its foot is.
    pub fn stands_2d(&mut self, name: &str, at: [f32; 2], times: f32, solid: Option<[f32; 2]>) {
        let above = self.plan() == Plan::Ground;
        let place = self.spot(at);
        let layer = if above { FIGURES } else { -0.3 };
        let label = name.split('_').next_back().unwrap_or(name);
        let label = label[..1].to_uppercase() + &label[1..];
        let label = match label.as_str() {
            "Above" => "Tree",
            other => other,
        };
        let height = Picture::of(name).origin[1] * times;
        let mut object = Object::new(label)
            .at(place + Vec3::Z * layer)
            .shows(name, times);
        if above {
            object = object.part("SpriteFoot", format!("(below: {:.3})", -height));
            let wide = Picture::of(name).size[0] * times;
            self.decorate(shadow(place + Vec3::Z * SHADOWS, wide * 0.85));
        }
        if let Some(size) = solid {
            let foot = Vec2::new(0.0, height + size[1] * 0.3);
            object = object
                .part("Dimension", "D2")
                .part("Collider", box_of(size, foot));
        }
        self.decorate(object);
    }

    /// Several of the same kind: across, up and how large.
    pub fn all_stand_2d(&mut self, name: &str, places: &[[f32; 3]]) {
        for [x, y, times] in places {
            self.stands_2d(name, [*x, *y], *times, None);
        }
    }

    /// A bowl with fire in it, which shines where 2D lights are.
    pub fn fire_2d(&mut self, at: [f32; 2], shines: bool) {
        const BOWL: f32 = 1.02;
        self.stands_2d("fire_bowl", at, 0.9, Some([0.8, 0.6]));
        let middle = self.spot(at) + Vec3::Y * BOWL;
        let flame = Object::new("Flame")
            .at(middle + Vec3::Z * (FIGURES + 0.05))
            .scale(0.62, 0.62, 0.62)
            .part("ParticleEmitter", super::things::FLAME);
        self.decorate(flame);
        if shines {
            self.lamp_2d(middle, [1.0, 0.56, 0.24], 2.1, 9.0);
        }
    }

    pub fn lamp_2d(&mut self, at: Vec3, tone: [f32; 3], intensity: f32, range: f32) {
        let [red, green, blue] = tone;
        let lamp = Object::new("Light").at(at.with_z(FIGURES)).part(
            "Light2d",
            format!(
                "(color: ({red}, {green}, {blue}), intensity: {intensity}, range: {range}, height: 1.4, \
                 shadows: 0.0)"
            ),
        );
        self.decorate(lamp);
    }

    /// What floats in the air of a 2D world.
    pub fn air_2d(&mut self, air: Air, middle: [f32; 2], size: [f32; 2]) {
        let object = Object::new(&format!("{air:?}"))
            .at(self.spot(middle).with_z(AIR))
            .part("ParticleEmitter", air.settings_2d(size));
        self.decorate(object);
    }

    // --------------------------------------------------------- behind side views

    /// The color behind everything in 2D.
    pub(super) fn sky_2d(&self) -> [f32; 3] {
        self.sky_of(self.plan())
    }

    /// The same for a world seen in a certain way.
    pub(super) fn sky_of(&self, plan: Plan) -> [f32; 3] {
        let mood = mood(self.recipe.game);
        match plan {
            Plan::Side => mood.sky,
            // The water of the island goes on.
            Plan::Ground => [0.20, 0.60, 0.74],
        }
    }

    /// The sea with islands and clouds behind a world seen from the side. Each follows
    /// the camera a little less the closer it is.
    pub(super) fn backdrop(&mut self) {
        /// Where the sea ends, with the camera at the ground.
        const HORIZON: f32 = 1.4;
        const SKY: [f32; 2] = [1.0, 0.75];
        const FAR: [f32; 2] = [0.86, 0.75];
        const NEAR: [f32; 2] = [0.70, 0.60];
        const CLOUDS: [f32; 2] = [0.92, 0.85];
        // How large the picture is that the camera shows.
        let times = if self.wide() { 3.2 } else { 1.0 };
        let mood = mood(self.recipe.game);
        let far = |object: Object, follow: [f32; 2]| {
            let follow = match times {
                1.0 => follow,
                // One flies high, so the sea stays where the world has it.
                _ => [follow[0], 0.0],
            };
            object.part(
                "Parallax",
                format!("(follow: ({}, {}))", follow[0], follow[1]),
            )
        };
        let horizon = HORIZON * times;
        let strip = |name: &str, looks: String, middle: f32, tall: f32, z: f32| {
            let size = format!("({}, {tall})", 60.0 * times);
            Object::new(name)
                .at(Vec3::new(0.0, middle, z))
                .part("Sprite", format!("({looks}, size: {size}, unlit: true)"))
        };
        for (z, tall) in [(-9.0, 11.0), (-8.0, 5.0)] {
            let tall = tall * times;
            // Not to its very ends, which would mix with each other.
            let looks = format!("image: Some({HAZE:?}), region: (0, 0.01, 1, 0.99)");
            let haze = strip("Haze", looks, horizon + tall * 0.5, tall, z);
            self.decorate(far(haze, SKY));
        }
        let looks = format!("color: {}", color(mood.sea));
        let sea = strip("Sea", looks, horizon - 20.0 * times, 40.0 * times, -7.8);
        self.decorate(far(sea, SKY));
        for (x, y, size) in [
            (-16.0, 6.0, 0.8),
            (-7.0, 7.6, 1.1),
            (2.0, 5.6, 0.7),
            (10.0, 7.2, 1.0),
            (19.0, 5.8, 0.9),
            (27.0, 7.8, 1.2),
        ] {
            let cloud = Object::new("Cloud")
                .at(Vec3::new(x, y, -8.5) * Vec3::new(times, times, 1.0))
                .shows_in("cloud", size * times, mood.far);
            self.decorate(far(cloud, CLOUDS));
        }
        // Their beaches lie below the horizon.
        for (x, size, z, follow) in [
            (-14.0, 0.34, -8.2, FAR),
            (0.5, 0.24, -8.3, FAR),
            (15.0, 0.42, -8.2, FAR),
            (30.0, 0.30, -8.3, FAR),
            (-9.0, 0.46, -7.6, NEAR),
            (9.0, 0.36, -7.5, NEAR),
            (25.0, 0.52, -7.6, NEAR),
        ] {
            let down = if follow == FAR { 0.4 * size } else { 0.5 };
            let isle = Object::new("Island")
                .at(Vec3::new(x * times, horizon - down * times, z))
                .shows_in("isle", size * times, mood.far);
            self.decorate(far(isle, follow));
        }
    }
}

/// A soft spot on the ground.
pub(super) fn shadow(at: Vec3, wide: f32) -> Object {
    let [left, top] = SHADOW;
    let region = [left, top, left + 1.0, top + 1.0].map(|side| side / SHEET);
    let [left, top, right, bottom] = region;
    Object::new("Shadow").at(at).part(
        "Sprite",
        format!(
            "(image: Some(\"tiles/island.png\"), size: ({wide:.3}, {:.3}), \
             region: ({left}, {top}, {right}, {bottom}))",
            wide * 0.5
        ),
    )
}
