//! Clouds, stars, northern lights and pictures for the sky, and ready-made
//! skies that also set the sun.

use bevy_ecs::prelude::*;
use glam::{Quat, Vec3, Vec4};
use serde::{Deserialize, Serialize};

use super::scene::{srgb, DirectionalLight, Environment};
use crate::transform::Transform;

/// What is in the sky besides its two colors. Part of [`Environment`]. Without
/// changes it is empty, which costs nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Skybox {
    /// How much of the sky is behind clouds, 0 to 1. Zero for none.
    pub clouds: f32,
    /// How soft the edges of clouds are: 0 for crisp heaps, 1 for veils.
    pub cloud_softness: f32,
    /// How large clouds are. 1 is usual.
    pub cloud_size: f32,
    /// How fast they move. Zero keeps them still.
    pub cloud_speed: f32,
    /// Where light falls on clouds.
    pub cloud_color: Vec4,
    /// Where it does not.
    pub cloud_shade: Vec4,
    /// Light above the horizon on the side of the sun, for mornings and
    /// evenings.
    pub glow: Vec4,
    pub glow_strength: f32,
    /// How large the sun or the moon is. 1 is usual, 0 hides it.
    pub sun_size: f32,
    /// The light comes from a moon, which is drawn instead of the sun.
    pub moon: bool,
    /// How bright stars are.
    pub stars: f32,
    /// How bright northern lights are.
    pub aurora: f32,
    /// A picture of a whole sky, twice as wide as high, by its name in the
    /// project. It takes the place of colors, sun and stars. Clouds can still
    /// move over it. Empty for none.
    pub image: String,
    /// Turns the picture around, in degrees.
    pub image_turn: f32,
    pub image_brightness: f32,
}

impl Default for Skybox {
    fn default() -> Self {
        Self {
            clouds: 0.0,
            cloud_softness: 0.35,
            cloud_size: 1.0,
            cloud_speed: 1.0,
            cloud_color: srgb(1.0, 0.99, 0.97),
            cloud_shade: srgb(0.62, 0.71, 0.84),
            glow: srgb(1.0, 0.55, 0.25),
            glow_strength: 0.0,
            sun_size: 1.0,
            moon: false,
            stars: 0.0,
            aurora: 0.0,
            image: String::new(),
            image_turn: 0.0,
            image_brightness: 1.0,
        }
    }
}

/// Ready-made skies with the light that belongs to them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SkyPreset {
    /// Blue from edge to edge.
    Clear,
    /// A summer day with heaps of white clouds.
    Fair,
    /// A gray, soft day without shadows worth naming.
    Overcast,
    /// Dark clouds and little light.
    Storm,
    /// Low, warm sun.
    GoldenHour,
    /// Red and violet, the sun at the horizon.
    Sunset,
    /// Moonlight and stars.
    Night,
    /// A cold night with northern lights.
    Aurora,
    /// Pink and mint, for dreams and sweets.
    Candy,
}

impl SkyPreset {
    pub const ALL: [Self; 9] = [
        Self::Clear,
        Self::Fair,
        Self::Overcast,
        Self::Storm,
        Self::GoldenHour,
        Self::Sunset,
        Self::Night,
        Self::Aurora,
        Self::Candy,
    ];

    /// The name people see.
    pub fn name(self) -> &'static str {
        match self {
            Self::Clear => "Clear",
            Self::Fair => "Fair",
            Self::Overcast => "Overcast",
            Self::Storm => "Storm",
            Self::GoldenHour => "Golden hour",
            Self::Sunset => "Sunset",
            Self::Night => "Night",
            Self::Aurora => "Aurora",
            Self::Candy => "Candy",
        }
    }

    /// Reads a name, in upper or lower case.
    pub fn from_name(name: &str) -> Option<Self> {
        let plain = |text: &str| text.to_lowercase().replace([' ', '_', '-'], "");
        Self::ALL
            .into_iter()
            .find(|sky| plain(sky.name()) == plain(name))
    }

    /// Sky, horizon and light from the sky, then what is in it.
    pub(super) fn parts(self) -> (Vec4, Vec4, f32, Skybox) {
        let plain = Skybox::default();
        match self {
            Self::Clear => (srgb(0.10, 0.38, 0.86), srgb(0.72, 0.87, 0.97), 0.7, plain),
            Self::Fair => (
                srgb(0.12, 0.42, 0.88),
                srgb(0.74, 0.88, 0.97),
                0.75,
                Skybox {
                    clouds: 0.46,
                    ..plain
                },
            ),
            Self::Overcast => (
                srgb(0.52, 0.58, 0.66),
                srgb(0.76, 0.80, 0.84),
                0.95,
                Skybox {
                    clouds: 0.92,
                    cloud_softness: 0.9,
                    cloud_size: 1.6,
                    cloud_color: srgb(0.86, 0.88, 0.91),
                    cloud_shade: srgb(0.58, 0.63, 0.70),
                    ..plain
                },
            ),
            Self::Storm => (
                srgb(0.16, 0.20, 0.27),
                srgb(0.42, 0.48, 0.53),
                1.0,
                Skybox {
                    clouds: 0.85,
                    cloud_softness: 0.6,
                    cloud_size: 1.8,
                    cloud_speed: 3.0,
                    cloud_color: srgb(0.50, 0.55, 0.61),
                    cloud_shade: srgb(0.17, 0.20, 0.26),
                    ..plain
                },
            ),
            Self::GoldenHour => (
                srgb(0.27, 0.46, 0.76),
                srgb(0.98, 0.80, 0.58),
                0.65,
                Skybox {
                    clouds: 0.42,
                    cloud_softness: 0.45,
                    cloud_color: srgb(1.0, 0.89, 0.70),
                    cloud_shade: srgb(0.70, 0.55, 0.58),
                    glow: srgb(1.0, 0.66, 0.30),
                    glow_strength: 0.6,
                    sun_size: 1.5,
                    ..plain
                },
            ),
            Self::Sunset => (
                srgb(0.19, 0.20, 0.47),
                srgb(0.92, 0.60, 0.54),
                0.5,
                Skybox {
                    clouds: 0.5,
                    cloud_softness: 0.5,
                    cloud_color: srgb(1.0, 0.62, 0.45),
                    cloud_shade: srgb(0.36, 0.24, 0.44),
                    glow: srgb(1.0, 0.42, 0.14),
                    glow_strength: 1.0,
                    sun_size: 2.2,
                    stars: 0.15,
                    ..plain
                },
            ),
            Self::Night => (
                srgb(0.03, 0.06, 0.17),
                srgb(0.13, 0.20, 0.36),
                1.8,
                Skybox {
                    clouds: 0.3,
                    cloud_softness: 0.7,
                    cloud_color: srgb(0.34, 0.41, 0.56),
                    cloud_shade: srgb(0.10, 0.14, 0.26),
                    sun_size: 1.4,
                    moon: true,
                    stars: 1.0,
                    ..plain
                },
            ),
            Self::Aurora => (
                srgb(0.02, 0.06, 0.16),
                srgb(0.09, 0.24, 0.33),
                1.8,
                Skybox {
                    sun_size: 1.0,
                    moon: true,
                    stars: 1.0,
                    aurora: 1.0,
                    ..plain
                },
            ),
            Self::Candy => (
                srgb(0.53, 0.62, 0.95),
                srgb(1.0, 0.80, 0.86),
                0.85,
                Skybox {
                    clouds: 0.5,
                    cloud_softness: 0.3,
                    cloud_color: srgb(1.0, 0.94, 0.96),
                    cloud_shade: srgb(0.86, 0.62, 0.84),
                    glow: srgb(1.0, 0.72, 0.62),
                    glow_strength: 0.35,
                    ..plain
                },
            ),
        }
    }

    /// How high the sun stands in degrees, its color and its strength.
    pub(super) fn sun(self) -> (f32, Vec3, f32) {
        match self {
            Self::Clear | Self::Fair => (50.0, Vec3::new(1.0, 0.95, 0.86), 3.0),
            Self::Overcast => (60.0, Vec3::new(0.95, 0.97, 1.0), 0.9),
            Self::Storm => (55.0, Vec3::new(0.80, 0.88, 1.0), 0.6),
            Self::GoldenHour => (20.0, Vec3::new(1.0, 0.76, 0.46), 3.0),
            Self::Sunset => (8.0, Vec3::new(1.0, 0.62, 0.40), 2.6),
            Self::Night => (42.0, Vec3::new(0.55, 0.70, 1.0), 1.0),
            Self::Aurora => (35.0, Vec3::new(0.50, 0.78, 1.0), 0.8),
            Self::Candy => (38.0, Vec3::new(1.0, 0.86, 0.82), 2.4),
        }
    }

    /// Changes the sky and the light from it. Everything else stays.
    pub fn change(self, environment: &mut Environment) {
        let (sky, horizon, ambient, skybox) = self.parts();
        environment.sky = sky;
        environment.horizon = horizon;
        environment.ambient = ambient;
        environment.skybox = skybox;
    }

    /// Whether the sky is this one, without changes.
    pub fn is_in(self, environment: &Environment) -> bool {
        let (sky, horizon, ambient, skybox) = self.parts();
        environment.sky == sky
            && environment.horizon == horizon
            && environment.ambient == ambient
            && environment.skybox == skybox
    }

    /// The light of the sun, or the moon.
    pub fn light(self, old: DirectionalLight) -> DirectionalLight {
        let (_, color, intensity) = self.sun();
        DirectionalLight {
            color,
            intensity,
            ..old
        }
    }

    /// Raises or lowers a sun that is turned like `old`. It keeps shining from
    /// the same side.
    pub fn turn(self, old: Quat) -> Quat {
        let from = old * Vec3::Z;
        let side = if from.x.hypot(from.z) < 0.01 {
            0.6
        } else {
            from.x.atan2(from.z)
        };
        Quat::from_rotation_y(side) * Quat::from_rotation_x(-self.sun().0.to_radians())
    }

    /// Gives a running game this sky and turns its first sun to suit.
    pub fn apply(self, world: &mut World) {
        self.change(&mut world.resource_mut::<Environment>());
        let mut suns = world.query::<(&mut DirectionalLight, &mut Transform)>();
        if let Some((mut light, mut transform)) = suns.iter_mut(world).next() {
            *light = self.light(*light);
            transform.rotation = self.turn(transform.rotation);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sky_keeps_the_side_the_sun_shines_from() {
        let old = Quat::from_rotation_y(1.2) * Quat::from_rotation_x(-0.9);
        let new = SkyPreset::Sunset.turn(old) * Vec3::Z;
        assert!((new.y - 8f32.to_radians().sin()).abs() < 1e-4);
        assert!((new.x.atan2(new.z) - 1.2).abs() < 1e-4);
        for sky in SkyPreset::ALL {
            assert_eq!(SkyPreset::from_name(sky.name()), Some(sky));
            let mut environment = Environment::default();
            sky.change(&mut environment);
            assert!(sky.is_in(&environment));
        }
        assert_eq!(
            SkyPreset::from_name("golden_hour"),
            Some(SkyPreset::GoldenHour)
        );
    }
}
