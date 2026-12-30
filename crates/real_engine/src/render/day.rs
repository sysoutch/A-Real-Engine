//! What the sky and its light are like at an hour of the day, in a season and with
//! some weather. It only answers with a sky: who shows it is up to others.

use glam::{Quat, Vec3, Vec4};
use serde::{Deserialize, Serialize};

use super::scene::{DirectionalLight, Environment};
use super::sky::{SkyPreset, Skybox};

const HOURS: f32 = 24.0;
/// How far from the equator games play, which gives long days in summer and low
/// suns in winter.
const LATITUDE: f32 = 47.0;
/// How far the axis of the earth is tilted.
const TILT: f32 = 23.4;
/// Heights of the sun in degrees with their skies, from low to high. In between, one
/// becomes the other.
const SKIES: [(f32, SkyPreset); 4] = [
    (-10.0, SkyPreset::Night),
    (0.0, SkyPreset::Sunset),
    (9.0, SkyPreset::GoldenHour),
    (18.0, SkyPreset::Clear),
];
/// Below this height the moon shines instead of the sun. Neither gives any light then,
/// so nobody sees how the shadows jump to the other side.
const MOONRISE: f32 = -5.0;
/// Over how many degrees the light of a sun or moon that rises gets strong.
const RISING: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Season {
    Spring,
    #[default]
    Summer,
    Autumn,
    Winter,
}

impl Season {
    pub const ALL: [Self; 4] = [Self::Spring, Self::Summer, Self::Autumn, Self::Winter];

    /// The season of a month from 1 to 12, north of the equator.
    pub fn of_month(month: u32) -> Self {
        match month {
            3..=5 => Self::Spring,
            6..=8 => Self::Summer,
            9..=11 => Self::Autumn,
            _ => Self::Winter,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Spring => Self::Summer,
            Self::Summer => Self::Autumn,
            Self::Autumn => Self::Winter,
            Self::Winter => Self::Spring,
        }
    }

    /// How far north the sun stands, in radians.
    fn declination(self) -> f32 {
        match self {
            Self::Spring => 0.3 * TILT,
            Self::Summer => TILT,
            Self::Autumn => -0.3 * TILT,
            Self::Winter => -TILT,
        }
        .to_radians()
    }

    /// The hour at which the sun rises. It sets as long after noon as it rises before.
    pub fn sunrise(self) -> f32 {
        let along = -LATITUDE.to_radians().tan() * self.declination().tan();
        HOURS * 0.5 - along.clamp(-1.0, 1.0).acos().to_degrees() / 15.0
    }

    /// The tint of the light.
    fn tint(self) -> Vec3 {
        match self {
            Self::Spring => Vec3::new(1.0, 1.0, 0.98),
            Self::Summer => Vec3::ONE,
            Self::Autumn => Vec3::new(1.05, 0.98, 0.88),
            Self::Winter => Vec3::new(0.93, 0.98, 1.07),
        }
    }
}

/// Four times of a day that one can pick by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayTime {
    Morning,
    Day,
    Evening,
    Night,
}

impl DayTime {
    pub const ALL: [Self; 4] = [Self::Morning, Self::Day, Self::Evening, Self::Night];

    pub fn name(self) -> &'static str {
        match self {
            Self::Morning => "Morning",
            Self::Day => "Day",
            Self::Evening => "Evening",
            Self::Night => "Night",
        }
    }

    /// The hour that shows it best.
    pub fn hour(self, season: Season) -> f32 {
        let quarter = |hour: f32| (hour * 4.0).round() / 4.0;
        match self {
            Self::Morning => quarter(season.sunrise() + 1.0),
            Self::Day => 12.0,
            Self::Evening => quarter(HOURS - season.sunrise() - 0.5),
            Self::Night => 0.0,
        }
    }

    /// The one that an hour belongs to.
    pub fn of(hour: f32, season: Season) -> Self {
        let hour = hour.rem_euclid(HOURS);
        let (rise, set) = (season.sunrise(), HOURS - season.sunrise());
        match hour {
            _ if hour < rise - 0.5 || hour > set + 0.5 => Self::Night,
            _ if hour < rise + 3.0 => Self::Morning,
            _ if hour > set - 2.0 => Self::Evening,
            _ => Self::Day,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Weather {
    Clear,
    /// Heaps of white clouds.
    #[default]
    Fair,
    Overcast,
    Rain,
    Storm,
    Snow,
    Fog,
}

impl Weather {
    pub const ALL: [Self; 7] = [
        Self::Clear,
        Self::Fair,
        Self::Overcast,
        Self::Rain,
        Self::Storm,
        Self::Snow,
        Self::Fog,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Clear => "Clear",
            Self::Fair => "Fair",
            Self::Overcast => "Overcast",
            Self::Rain => "Rain",
            Self::Storm => "Storm",
            Self::Snow => "Snow",
            Self::Fog => "Fog",
        }
    }

    /// Another one that suits the season. `chance` is from 0 to 1.
    pub fn another(season: Season, chance: f32) -> Self {
        let some: &[Self] = match season {
            Season::Spring => &[
                Self::Clear,
                Self::Fair,
                Self::Fair,
                Self::Overcast,
                Self::Rain,
            ],
            Season::Summer => &[
                Self::Clear,
                Self::Clear,
                Self::Fair,
                Self::Fair,
                Self::Storm,
            ],
            Season::Autumn => &[
                Self::Fair,
                Self::Overcast,
                Self::Rain,
                Self::Storm,
                Self::Fog,
            ],
            Season::Winter => &[
                Self::Clear,
                Self::Fair,
                Self::Overcast,
                Self::Snow,
                Self::Fog,
            ],
        };
        some[((chance * some.len() as f32) as usize).min(some.len() - 1)]
    }

    pub fn air(self) -> Air {
        let air = |clouds, softness, size, speed, gray, light, fog| Air {
            clouds,
            softness,
            size,
            speed,
            gray,
            light,
            fog,
            rain: 0.0,
            snow: 0.0,
        };
        match self {
            Self::Clear => air(0.0, 0.35, 1.0, 1.0, 0.0, 1.0, 0.0),
            Self::Fair => air(0.45, 0.35, 1.0, 1.0, 0.0, 1.0, 0.0),
            Self::Overcast => air(0.92, 0.9, 1.6, 1.0, 0.8, 0.35, 0.002),
            Self::Rain => Air {
                rain: 0.6,
                ..air(0.95, 0.8, 1.7, 1.8, 0.85, 0.25, 0.008)
            },
            Self::Storm => Air {
                rain: 1.0,
                ..air(0.88, 0.6, 1.8, 3.0, 0.85, 0.15, 0.012)
            },
            Self::Snow => Air {
                snow: 1.0,
                ..air(0.95, 0.9, 1.6, 0.8, 0.7, 0.4, 0.012)
            },
            Self::Fog => air(0.7, 1.0, 1.8, 0.4, 0.85, 0.3, 0.05),
        }
    }
}

/// What weather does. One can become another bit by bit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Air {
    clouds: f32,
    softness: f32,
    size: f32,
    speed: f32,
    /// How much color the sky loses.
    gray: f32,
    /// How much of the light of the sun or the moon comes through.
    light: f32,
    /// What is added to the fog.
    fog: f32,
    /// How strongly it rains and snows, 0 to 1.
    pub rain: f32,
    pub snow: f32,
}

impl Air {
    pub fn mix(self, to: Self, part: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * part;
        Self {
            clouds: mix(self.clouds, to.clouds),
            softness: mix(self.softness, to.softness),
            size: mix(self.size, to.size),
            speed: mix(self.speed, to.speed),
            gray: mix(self.gray, to.gray),
            light: mix(self.light, to.light),
            fog: mix(self.fog, to.fog),
            rain: mix(self.rain, to.rain),
            snow: mix(self.snow, to.snow),
        }
    }
}

/// So many degrees below the horizon the sun stands when it is quite dark.
const NIGHT_AT: f32 = -12.0;
/// How much brighter than the ready-made sky a night is, from the sky and from the moon.
const NIGHT_AMBIENT: f32 = 1.9;
const NIGHT_LIGHT: f32 = 1.7;

/// A sky with its light, for one moment.
#[derive(Debug, Clone, PartialEq)]
pub struct DaySky {
    sky: Vec4,
    horizon: Vec4,
    ambient: f32,
    skybox: Skybox,
    fog: f32,
    color: Vec3,
    intensity: f32,
    /// Where the sun or the moon is, with Z as south.
    toward: Vec3,
}

/// Where the sun is: X is west, Y up and Z south.
fn sun_at(hour: f32, season: Season) -> Vec3 {
    let turned = ((hour - 12.0) * 15.0).to_radians();
    let (high, low) = LATITUDE.to_radians().sin_cos();
    let (north, around) = season.declination().sin_cos();
    Vec3::new(
        around * turned.sin(),
        high * north + low * around * turned.cos(),
        high * around * turned.cos() - low * north,
    )
}

fn mix_sky(a: &Skybox, b: &Skybox, part: f32) -> Skybox {
    let mix = |a: f32, b: f32| a + (b - a) * part;
    Skybox {
        clouds: mix(a.clouds, b.clouds),
        cloud_softness: mix(a.cloud_softness, b.cloud_softness),
        cloud_size: mix(a.cloud_size, b.cloud_size),
        cloud_speed: mix(a.cloud_speed, b.cloud_speed),
        cloud_color: a.cloud_color.lerp(b.cloud_color, part),
        cloud_shade: a.cloud_shade.lerp(b.cloud_shade, part),
        glow: a.glow.lerp(b.glow, part),
        glow_strength: mix(a.glow_strength, b.glow_strength),
        sun_size: mix(a.sun_size, b.sun_size),
        stars: mix(a.stars, b.stars),
        aurora: mix(a.aurora, b.aurora),
        ..Skybox::default()
    }
}

/// Without `part` of its color, as bright as before.
fn grayed(color: Vec4, part: f32) -> Vec4 {
    let light = color.truncate().dot(Vec3::new(0.21, 0.72, 0.07));
    let gray = Vec3::new(0.94, 0.99, 1.08) * light;
    color.truncate().lerp(gray, part).extend(color.w)
}

fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let part = ((value - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

impl DaySky {
    pub fn new(hour: f32, season: Season, air: &Air) -> Self {
        let sun = sun_at(hour.rem_euclid(HOURS), season);
        let height = sun.y.clamp(-1.0, 1.0).asin().to_degrees();
        let after = SKIES.iter().position(|(at, _)| height < *at);
        let (from, to, part) = match after {
            Some(0) => (SKIES[0].1, SKIES[0].1, 0.0),
            None => (SKIES[3].1, SKIES[3].1, 0.0),
            Some(next) => {
                let ((low, a), (high, b)) = (SKIES[next - 1], SKIES[next]);
                (a, b, smooth(low, high, height))
            }
        };
        let (a, b) = (from.parts(), to.parts());
        let (_, color_a, light_a) = from.sun();
        let (_, color_b, light_b) = to.sun();
        let mut skybox = mix_sky(&a.3, &b.3, part);

        let moon = height < MOONRISE;
        let toward = if moon { -sun } else { sun };
        let above = if moon { -height } else { height };
        let start = if moon { -MOONRISE } else { 0.0 };
        let risen = smooth(start, start + RISING, above);

        // Mornings are paler and more pink than evenings.
        if hour.rem_euclid(HOURS) < HOURS * 0.5 {
            skybox.glow = skybox.glow.lerp(Vec4::new(1.0, 0.42, 0.30, 1.0), 0.5);
            skybox.glow_strength *= 0.8;
        }
        // A game goes on at night, so there is more light than the ready-made night has, and it
        // is less blue: green and brown things would be black under it.
        let night = smooth(0.0, NIGHT_AT, height);
        let bright = |more: f32| 1.0 + (more - 1.0) * night;
        let color = color_a.lerp(color_b, part);
        let color = color.lerp(Vec3::splat(color.max_element()), 0.45 * night);
        let tint = season.tint();
        let day = |color: Vec4| (color.truncate() * tint).extend(color.w);
        skybox.moon = moon;
        skybox.clouds = air.clouds;
        skybox.cloud_softness = air.softness;
        skybox.cloud_size = air.size;
        skybox.cloud_speed = air.speed;
        // Thick clouds are darker, and only a thin one lets the light through.
        let dim = 1.0 - air.gray * (1.0 - air.light) * 0.6;
        let cloud = |color: Vec4, dark: f32| {
            (grayed(color, air.gray).truncate() * (1.0 - air.gray * dark)).extend(color.w)
        };
        skybox.cloud_color = cloud(skybox.cloud_color, 0.45 * (1.1 - air.light));
        skybox.cloud_shade = cloud(skybox.cloud_shade, 0.6 * (1.1 - air.light));
        skybox.glow_strength *= 1.0 - air.gray;
        skybox.stars *= 1.0 - air.gray;
        skybox.sun_size *= 1.0 - air.gray;
        let under = |color: Vec4| (grayed(day(color), air.gray).truncate() * dim).extend(color.w);
        // Below a closed cover of clouds the sky is as bright as the horizon.
        let (sky, horizon) = (a.0.lerp(b.0, part), a.1.lerp(b.1, part));
        Self {
            sky: under(sky.lerp(horizon, air.gray * 0.5)),
            horizon: under(horizon),
            ambient: (a.2 + (b.2 - a.2) * part) * bright(NIGHT_AMBIENT),
            skybox,
            fog: air.fog,
            color: color * tint,
            // Clouds take less of the moon's light, of which there is little.
            intensity: (light_a + (light_b - light_a) * part)
                * risen
                * bright(NIGHT_LIGHT)
                * (air.light + (1.0 - air.light) * 0.5 * night),
            toward,
        }
    }

    /// Changes the sky and the light from it. `own_fog` is the fog of the scene. The
    /// picture of a sky and everything else stay.
    pub fn change(&self, environment: &mut Environment, own_fog: f32) {
        environment.sky = self.sky;
        environment.horizon = self.horizon;
        environment.ambient = self.ambient;
        environment.fog_density = own_fog + self.fog;
        let old = std::mem::replace(&mut environment.skybox, self.skybox.clone());
        environment.skybox.image = old.image;
        environment.skybox.image_turn = old.image_turn;
        environment.skybox.image_brightness = old.image_brightness;
    }

    pub fn light(&self, old: DirectionalLight) -> DirectionalLight {
        DirectionalLight {
            color: self.color,
            intensity: self.intensity,
            ..old
        }
    }

    /// How the sun is turned. `side` is where it stands at noon, as an angle around Y.
    pub fn turn(&self, side: f32) -> Quat {
        let toward =
            Quat::from_rotation_y(side) * Vec3::new(-self.toward.x, self.toward.y, self.toward.z);
        let around = toward.x.atan2(toward.z);
        Quat::from_rotation_y(around) * Quat::from_rotation_x(-toward.y.clamp(-1.0, 1.0).asin())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(hour: f32, season: Season) -> DaySky {
        DaySky::new(hour, season, &Weather::Fair.air())
    }

    #[test]
    fn the_sun_is_high_at_noon_and_the_moon_shines_at_night() {
        for season in Season::ALL {
            let (noon, night) = (at(12.0, season), at(0.0, season));
            assert!(noon.intensity > 1.5 && !noon.skybox.moon, "{season:?}");
            assert!(night.intensity > 0.3 && night.skybox.moon, "{season:?}");
            assert!((noon.turn(0.7) * Vec3::Z).y > 0.3);
            assert!((night.turn(0.7) * Vec3::Z).y > 0.3);
        }
        assert!(Season::Summer.sunrise() < 5.0 && Season::Winter.sunrise() > 7.0);
    }

    #[test]
    fn nothing_jumps_during_a_day() {
        for season in Season::ALL {
            let mut before = at(0.0, season);
            for step in 1..=2400 {
                let now = at(step as f32 * 0.01, season);
                assert!((now.sky - before.sky).length() < 0.03, "{season:?} {step}");
                assert!((now.intensity - before.intensity).abs() < 0.12);
                if now.skybox.moon != before.skybox.moon {
                    assert!(now.intensity < 0.02 && before.intensity < 0.02);
                }
                before = now;
            }
        }
    }

    #[test]
    fn the_times_of_a_day_find_their_own_hours() {
        for season in Season::ALL {
            for time in DayTime::ALL {
                assert_eq!(DayTime::of(time.hour(season), season), time, "{season:?}");
            }
        }
    }
}
