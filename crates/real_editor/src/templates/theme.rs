//! What makes the 3D worlds of the games different places: the time of day, the
//! season, and what walls are built of.

use std::fmt::Write;

use real_engine::prelude::*;
use real_engine::render::{Environment, Skybox};

use super::options::Game;
use super::scene::{color, light, number, vector};

/// What lies on walls and platforms, as `Prop` calls it.
pub struct Wall {
    pub body: &'static str,
    /// As a color picker shows it.
    pub color: [f32; 3],
    pub top: &'static str,
    pub top_color: Option<[f32; 3]>,
    pub moss: f32,
}

/// The colors of blades, their lower ends and flowers, and how many of those there are.
type Blades = ([f32; 3], [f32; 3], [f32; 3], f32);

/// Colors as a color picker shows them.
pub struct Theme {
    pub sky: SkyPreset,
    /// Where the sun stands: degrees to the right from behind a player that looks
    /// into the distance, and degrees above the ground.
    pub sun: [f32; 2],
    pub sunlight: f32,
    pub ambient: f32,
    pub fog: f32,
    pub look: &'static str,
    pub turf: [f32; 3],
    pub sand: [f32; 3],
    pub rock: [f32; 3],
    pub earth: [f32; 3],
    /// Blades, their lower ends, flowers, and how many of those there are. `None` where
    /// no grass grows.
    pub grass: Option<Blades>,
    pub water: [[f32; 3]; 2],
    pub wall: Wall,
    /// What grows on the land, as settings of a `Plant`.
    pub trees: &'static [&'static str],
    /// What a `Plant` gets as a bush.
    pub bush: &'static str,
}

const FRESH: [f32; 3] = [0.40, 0.60, 0.22];
const SAND: [f32; 3] = [0.88, 0.77, 0.55];
const CLIFF: [f32; 3] = [0.62, 0.56, 0.48];
const EARTH: [f32; 3] = [0.45, 0.32, 0.21];
const GRAY: [f32; 3] = [0.62, 0.63, 0.67];
const LAKE: [[f32; 3]; 2] = [[0.20, 0.68, 0.72], [0.03, 0.22, 0.38]];

const FAIR: Theme = Theme {
    sky: SkyPreset::Fair,
    sun: [48.0, 42.0],
    sunlight: 3.0,
    ambient: 0.8,
    fog: 0.0025,
    look: "contrast: 1.08, saturation: 1.12, temperature: 0.08, bloom: 0.3, bloom_threshold: 0.8, vignette: 0.15",
    turf: FRESH,
    sand: SAND,
    rock: CLIFF,
    earth: EARTH,
    grass: Some(([0.47, 0.70, 0.27], [0.15, 0.38, 0.14], [1.0, 0.86, 0.45], 0.4)),
    water: LAKE,
    wall: Wall {
        body: "Bricks",
        color: GRAY,
        top: "Grass",
        top_color: None,
        moss: 0.5,
    },
    trees: &["kind: Leafy", "kind: Fir", "kind: Leafy, leaf_color: (0.24, 0.50, 0.05)"],
    bush: "kind: Bush",
};

/// Spring, with blossoms and bright water.
const SPRING: Theme = Theme {
    sun: [62.0, 40.0],
    trees: &[
        "kind: Leafy, leaf_color: (0.86, 0.36, 0.46), blossoms: 0.6",
        "kind: Leafy",
        "kind: Fir",
        "kind: Leafy, leaf_color: (0.24, 0.50, 0.05)",
    ],
    ..FAIR
};

/// A late afternoon in autumn, with warm stone.
const AUTUMN: Theme = Theme {
    sky: SkyPreset::GoldenHour,
    sun: [74.0, 25.0],
    sunlight: 3.4,
    ambient: 0.8,
    fog: 0.003,
    look: "exposure: 1.08, contrast: 1.1, saturation: 1.12, temperature: 0.12, bloom: 0.45, bloom_threshold: 0.8, vignette: 0.2",
    turf: [0.52, 0.52, 0.22],
    sand: [0.86, 0.72, 0.50],
    rock: [0.66, 0.54, 0.42],
    earth: [0.50, 0.35, 0.22],
    grass: Some(([0.68, 0.62, 0.26], [0.34, 0.34, 0.12], [0.95, 0.52, 0.20], 0.3)),
    water: [[0.18, 0.54, 0.60], [0.03, 0.16, 0.32]],
    wall: Wall {
        body: "Bricks",
        color: [0.80, 0.64, 0.46],
        top: "Slabs",
        top_color: Some([0.86, 0.74, 0.58]),
        moss: 0.25,
    },
    trees: &[
        "kind: Leafy, seed: 4, leaf_color: (0.85, 0.27, 0.02)",
        "kind: Leafy, leaf_color: (0.80, 0.42, 0.03)",
        "kind: Leafy, seed: 2, leaf_color: (0.62, 0.11, 0.02)",
        "kind: Fir",
    ],
    bush: "kind: Bush, leaf_color: (0.42, 0.26, 0.03), blossoms: 0",
};

/// A bright day at the race.
const RACE: Theme = Theme {
    sun: [38.0, 50.0],
    fog: 0.002,
    wall: Wall {
        top: "Slabs",
        moss: 0.1,
        ..FAIR.wall
    },
    ..FAIR
};

/// From high above, the haze has to be thinner.
const FLIGHT: Theme = Theme {
    sun: [40.0, 44.0],
    fog: 0.0011,
    ..FAIR
};

/// Pink and mint.
const CANDY: Theme = Theme {
    sky: SkyPreset::Candy,
    sun: [52.0, 38.0],
    sunlight: 2.9,
    ambient: 0.85,
    fog: 0.003,
    look: "contrast: 1.05, saturation: 1.1, bloom: 0.35, bloom_threshold: 0.8, vignette: 0.12",
    turf: [0.42, 0.66, 0.36],
    sand: [0.95, 0.82, 0.70],
    rock: [0.70, 0.60, 0.66],
    grass: Some((
        [0.52, 0.78, 0.44],
        [0.20, 0.46, 0.28],
        [1.0, 0.66, 0.80],
        0.6,
    )),
    water: [[0.30, 0.74, 0.76], [0.12, 0.34, 0.56]],
    trees: &[
        "kind: Leafy, seed: 2, leaf_color: (0.86, 0.36, 0.46), blossoms: 0.6",
        "kind: Leafy, seed: 3, leaf_color: (0.90, 0.52, 0.60), blossoms: 0.8",
        "kind: Leafy, leaf_color: (0.20, 0.52, 0.16)",
    ],
    bush: "kind: Bush, blossoms: 0.8, blossom_color: (0.95, 0.42, 0.62)",
    ..FAIR
};

/// A clear night with fires.
const NIGHT: Theme = Theme {
    sky: SkyPreset::Night,
    sun: [-38.0, 46.0],
    sunlight: 1.9,
    ambient: 3.2,
    fog: 0.006,
    look: "exposure: 1.3, contrast: 1.08, saturation: 1.12, temperature: -0.02, bloom: 0.5, bloom_threshold: 0.7, vignette: 0.24",
    turf: [0.34, 0.50, 0.24],
    rock: [0.52, 0.52, 0.56],
    grass: Some(([0.36, 0.58, 0.28], [0.12, 0.30, 0.16], [0.70, 0.80, 1.0], 0.4)),
    water: [[0.10, 0.34, 0.44], [0.02, 0.08, 0.18]],
    wall: Wall {
        body: "Stone",
        top: "Moss",
        moss: 0.7,
        ..FAIR.wall
    },
    trees: &["kind: Fir", "kind: Leafy", "kind: Fir, seed: 3"],
    ..FAIR
};

/// Snow, and a low sun.
const WINTER: Theme = Theme {
    sky: SkyPreset::Clear,
    sun: [58.0, 34.0],
    sunlight: 2.7,
    ambient: 0.85,
    fog: 0.006,
    look: "contrast: 1.08, saturation: 1.1, temperature: -0.03, bloom: 0.35, bloom_threshold: 0.85, vignette: 0.18",
    turf: [0.90, 0.94, 0.99],
    sand: [0.80, 0.88, 0.96],
    rock: [0.52, 0.57, 0.66],
    earth: [0.70, 0.76, 0.84],
    grass: None,
    water: [[0.32, 0.66, 0.78], [0.05, 0.24, 0.42]],
    wall: Wall {
        body: "Bricks",
        color: [0.50, 0.56, 0.68],
        top: "Snow",
        top_color: None,
        moss: 0.0,
    },
    trees: &["kind: Fir, seed: 2, snow: 0.75", "kind: Fir, snow: 0.6", "kind: Fir, seed: 3, snow: 0.85"],
    bush: "kind: Bush, snow: 0.7, blossoms: 0",
};

impl Theme {
    pub fn of(game: Game) -> &'static Self {
        match game {
            Game::Empty => &FAIR,
            Game::Platformer | Game::Hybrid => &SPRING,
            Game::Shooter => &AUTUMN,
            Game::Kart => &RACE,
            Game::Flying => &FLIGHT,
            Game::Blocks => &CANDY,
            Game::Adventure => &NIGHT,
            Game::Puzzle => &WINTER,
        }
    }

    /// Sky, fog, soft shadows, shade in corners and the look of the picture. See
    /// "Looks" and "Shadows and corner shade" in the guide to landscapes. `wide` is a
    /// world that one sees from high above.
    pub fn environment(&self, wide: bool) -> String {
        let mut there = Environment::default();
        self.sky.change(&mut there);
        let skybox = skybox(&there.skybox, wide);
        let shadows = if wide { 110 } else { 36 };
        format!(
            "(\n        sky: {},\n        horizon: {},\n        skybox: ({skybox}),\n        ambient: {},\n        \
             fog_density: {},\n        shadow_distance: {shadows},\n        shadow_resolution: 4096,\n        \
             shadow_softness: 1.5,\n        shadow_strength: 0.85,\n        ambient_occlusion: 0.7,\n        \
             reflections: true,\n        look: ({}),\n    )",
            tuple(there.sky),
            tuple(there.horizon),
            number(self.ambient),
            number(self.fog),
            self.look,
        )
    }

    /// How the sun is turned, and its light.
    pub fn sun(&self) -> (Quat, String) {
        let [side, high] = self.sun.map(f32::to_radians);
        let turn = Quat::from_rotation_y(side) * Quat::from_rotation_x(-high);
        let shines = self.sky.light(DirectionalLight::default());
        let text = format!(
            "(color: {}, intensity: {})",
            vector(shines.color),
            number(self.sunlight)
        );
        (turn, text)
    }

    /// The material of the ground: turf, rock, sand and earth.
    pub fn land(&self) -> String {
        format!(
            "(\n    surface: Terrain,\n    color: {},\n    color2: {},\n    emissive: {},\n    \
             params: (1, 1, -100, 0.62),\n    extra: {},\n)\n",
            color(self.turf),
            color(self.rock),
            light(self.sand),
            color(self.earth),
        )
    }

    /// Grass in the colors of the ground, see `looks::meadow_material`.
    pub fn meadow(&self) -> Option<String> {
        let (top, foot, flowers, share) = self.grass?;
        Some(super::looks::grass_material(top, foot, flowers, share))
    }

    pub fn lake(&self) -> String {
        super::looks::water_material(self.water)
    }
}

fn tuple(value: Vec4) -> String {
    let parts = value.to_array().map(number);
    format!("({})", parts.join(", "))
}

/// Only what differs from an empty sky.
fn skybox(sky: &Skybox, wide: bool) -> String {
    let plain = Skybox::default();
    let mut text = String::new();
    let mut add = |name: &str, value: String| {
        let gap = if text.is_empty() { "" } else { ", " };
        write!(text, "{gap}{name}: {value}").ok();
    };
    // From high above there is more of the sky to see.
    let clouds = sky.clouds * if wide { 1.13 } else { 1.0 };
    for (name, value, usual) in [
        ("clouds", clouds, plain.clouds),
        ("cloud_softness", sky.cloud_softness, plain.cloud_softness),
        ("cloud_size", sky.cloud_size, plain.cloud_size),
        ("glow_strength", sky.glow_strength, plain.glow_strength),
        ("sun_size", sky.sun_size, plain.sun_size),
        ("stars", sky.stars, plain.stars),
    ] {
        if value != usual {
            add(name, number(value));
        }
    }
    for (name, value, usual) in [
        ("cloud_color", sky.cloud_color, plain.cloud_color),
        ("cloud_shade", sky.cloud_shade, plain.cloud_shade),
        ("glow", sky.glow, plain.glow),
    ] {
        if value != usual {
            add(name, tuple(value));
        }
    }
    if sky.moon {
        add("moon", "true".into());
    }
    text
}
