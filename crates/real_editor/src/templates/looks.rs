//! What things look like: a material in 3D, a color in 2D. Everything comes
//! from the engine, so a new project needs no pictures or models.

use super::scene::{color, light, number};

/// Materials that come with the engine, see `docs/landscape.md`.
pub const WATER: &str = "water";
/// Water and grass get materials of their own, in colors that suit the rest.
/// Their names are not those of the engine's, so that both can be told apart.
pub const LAKE: &str = "materials/lake.material.ron";
pub const MEADOW: &str = "materials/meadow.material.ron";

/// Clear water with a little foam. The numbers are wave height, speed and
/// size and the amount of foam, then the width of the foam at the shore, how
/// far one sees into the water, the light on the ground below, and rings.
pub fn lake_material() -> String {
    format!(
        "(\n    surface: Water,\n    color: {},\n    color2: {},\n    \
         params: (0.1, 1, 1, 0.35),\n    extra: (0.6, 3.5, 1, 1),\n)\n",
        color([0.20, 0.68, 0.72]),
        color([0.03, 0.22, 0.38]),
    )
}

/// Grass in the colors of the ground. `emissive` is the color of its flowers.
/// The numbers are wind strength and speed and color variation, then hue
/// variation, how far blades bend away from the player, and the share of
/// flowers that shows.
pub fn meadow_material() -> String {
    format!(
        "(\n    surface: Grass,\n    color: {},\n    color2: {},\n    emissive: {},\n    \
         params: (0.35, 1, 0.5, 0),\n    extra: (0.2, 1, 60, 0.4),\n)\n",
        color([0.44, 0.68, 0.28]),
        color([0.13, 0.36, 0.15]),
        light([1.0, 0.86, 0.45]),
    )
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Look {
    /// Turf with some bare earth.
    Ground,
    /// The side of the ground in a 2D game seen from the side.
    Earth,
    /// Gray stone with a little moss, for walls and platforms.
    Stone,
    /// Asphalt.
    Road,
    /// Turf seen from far away.
    Hill,
    Sand,
    Player,
    Trousers,
    Skin,
    Accent,
    Gold,
    Gem,
    Target,
    White,
    Crate,
    /// The darker bands around a crate.
    Band,
    Mark,
    Block,
    Dark,
    /// Dark windows.
    Glass,
    /// White from every side.
    Cloud,
    /// A ring to fly through, which shines.
    Hoop,
    /// A soft creature.
    Slime,
}

/// How a look catches the light in 3D.
enum Finish {
    /// A plain color. `glow` is how much of it shines by itself, which the
    /// look of the scene turns into a soft glow around it.
    Plain {
        metallic: f32,
        roughness: f32,
        glow: f32,
    },
    /// Ground with fine detail drawn on it: turf in one color, and earth with
    /// pebbles and cracks in the other.
    Soil {
        turf: [f32; 3],
        earth: [f32; 3],
        /// How large the detail is.
        detail: f32,
        pebbles: f32,
        /// How much of it is earth instead of turf.
        bare: f32,
    },
}

const MATTE: Finish = Finish::Plain {
    metallic: 0.0,
    roughness: 0.85,
    glow: 0.0,
};
const SMOOTH: Finish = Finish::Plain {
    metallic: 0.0,
    roughness: 0.5,
    glow: 0.0,
};

impl Look {
    fn name(self) -> &'static str {
        match self {
            Self::Ground => "ground",
            Self::Earth => "earth",
            Self::Stone => "stone",
            Self::Road => "road",
            Self::Hill => "hill",
            Self::Sand => "sand",
            Self::Player => "player",
            Self::Trousers => "trousers",
            Self::Skin => "skin",
            Self::Accent => "accent",
            Self::Gold => "gold",
            Self::Gem => "gem",
            Self::Target => "target",
            Self::White => "white",
            Self::Crate => "crate",
            Self::Band => "band",
            Self::Mark => "mark",
            Self::Block => "block",
            Self::Dark => "dark",
            Self::Glass => "glass",
            Self::Hoop => "ring",
            Self::Slime => "slime",
            Self::Cloud => "cloud",
        }
    }

    /// As a color picker shows it.
    pub fn color(self) -> [f32; 3] {
        match self {
            Self::Ground => [0.33, 0.56, 0.25],
            Self::Earth => [0.52, 0.38, 0.25],
            Self::Stone => [0.60, 0.60, 0.63],
            Self::Road => [0.30, 0.31, 0.35],
            Self::Hill => [0.40, 0.60, 0.26],
            Self::Sand => [0.86, 0.77, 0.54],
            Self::Player => [0.16, 0.45, 0.95],
            Self::Trousers => [0.15, 0.20, 0.40],
            Self::Skin => [0.98, 0.78, 0.62],
            Self::Accent => [1.0, 0.80, 0.25],
            Self::Gold => [1.0, 0.74, 0.12],
            Self::Gem => [0.25, 0.85, 0.9],
            Self::Target => [0.92, 0.24, 0.20],
            Self::White => [0.96, 0.96, 0.94],
            Self::Crate => [0.74, 0.52, 0.30],
            Self::Band => [0.48, 0.31, 0.17],
            Self::Mark => [0.25, 0.85, 0.50],
            Self::Block => [0.88, 0.55, 0.30],
            Self::Dark => [0.10, 0.10, 0.13],
            Self::Glass => [0.10, 0.18, 0.24],
            Self::Hoop => [1.0, 0.62, 0.08],
            Self::Slime => [0.72, 0.36, 0.92],
            Self::Cloud => [0.86, 0.93, 0.99],
        }
    }

    fn finish(self) -> Finish {
        match self {
            Self::Ground => Finish::Soil {
                turf: self.color(),
                earth: Self::Earth.color(),
                detail: 1.0,
                pebbles: 0.8,
                bare: 0.18,
            },
            // Moss is the turf of a stone.
            Self::Stone => Finish::Soil {
                turf: MOSS,
                earth: self.color(),
                detail: 1.4,
                pebbles: 1.0,
                bare: 0.86,
            },
            // Asphalt is earth without turf.
            Self::Road => Finish::Soil {
                turf: self.color(),
                earth: self.color(),
                detail: 0.6,
                pebbles: 0.15,
                bare: 1.0,
            },
            Self::Hill => Finish::Soil {
                turf: self.color(),
                earth: Self::Earth.color(),
                detail: 3.0,
                pebbles: 0.3,
                bare: 0.12,
            },
            Self::Gold => Finish::Plain {
                metallic: 1.0,
                roughness: 0.35,
                glow: 0.3,
            },
            Self::Gem => Finish::Plain {
                metallic: 0.0,
                roughness: 0.2,
                glow: 1.0,
            },
            Self::Mark => Finish::Plain {
                metallic: 0.0,
                roughness: 0.6,
                glow: 0.6,
            },
            Self::Accent | Self::Target => Finish::Plain {
                metallic: 0.0,
                roughness: 0.5,
                glow: 0.12,
            },
            Self::Glass => Finish::Plain {
                metallic: 0.0,
                roughness: 0.08,
                glow: 0.0,
            },
            Self::Slime => Finish::Plain {
                metallic: 0.0,
                roughness: 0.18,
                glow: 0.15,
            },
            Self::Cloud => Finish::Plain {
                metallic: 0.0,
                roughness: 1.0,
                glow: 0.85,
            },
            Self::Hoop => Finish::Plain {
                metallic: 0.0,
                roughness: 0.4,
                glow: 0.9,
            },
            Self::Player | Self::White | Self::Dark => SMOOTH,
            _ => MATTE,
        }
    }

    /// Where the material of this look is in a project.
    pub fn file(self) -> String {
        format!("materials/{}.material.ron", self.name())
    }

    /// The material's file.
    pub fn material(self) -> String {
        match self.finish() {
            Finish::Plain {
                metallic,
                roughness,
                glow,
            } => {
                let shine = self.color().map(|part| part * glow);
                format!(
                    "(\n    surface: Lit,\n    color: {},\n    emissive: {},\n    \
                     params: ({}, {}, 0, 0),\n)\n",
                    color(self.color()),
                    light(shine),
                    number(metallic),
                    number(roughness),
                )
            }
            Finish::Soil {
                turf,
                earth,
                detail,
                pebbles,
                bare,
            } => {
                format!(
                    "(\n    surface: Ground,\n    color: {},\n    color2: {},\n    \
                     params: ({}, 1, {}, {}),\n    extra: (0, 0, 0, 0),\n)\n",
                    color(turf),
                    color(earth),
                    number(detail),
                    number(pebbles),
                    number(bare),
                )
            }
        }
    }

    /// The color of a part that lies in the shade, for 2D.
    pub fn shaded(self) -> [f32; 3] {
        self.color().map(|part| part * SHADE)
    }

    /// The color of a part that the light falls on, for 2D.
    pub fn lit(self) -> [f32; 3] {
        self.color().map(|part| part + (1.0 - part) * SHINE)
    }
}

const MOSS: [f32; 3] = [0.38, 0.50, 0.26];
/// How dark the shaded side of a 2D block is, and how much lighter its top.
const SHADE: f32 = 0.72;
const SHINE: f32 = 0.28;

/// The colors of a 2D world, as a color picker shows them.
pub mod flat {
    /// Behind a world seen from the side.
    pub const SKY: [f32; 3] = [0.42, 0.63, 0.86];
    pub const HAZE: [f32; 3] = [0.64, 0.80, 0.92];
    pub const FAR_HILL: [f32; 3] = [0.40, 0.58, 0.72];
    pub const NEAR_HILL: [f32; 3] = [0.32, 0.50, 0.62];
    pub const LAND: [f32; 3] = [0.27, 0.43, 0.52];
    /// Around a world seen from above.
    pub const WATER: [f32; 3] = [0.22, 0.52, 0.70];
    pub const SHALLOWS: [f32; 3] = [0.36, 0.66, 0.78];
    pub const TUFT: [f32; 3] = [0.40, 0.63, 0.29];
    /// Deep below the grass of a world seen from the side.
    pub const DEEP_EARTH: [f32; 3] = [0.36, 0.26, 0.19];
}
