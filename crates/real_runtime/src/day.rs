//! Day and night, seasons and weather: turns the sun of a scene, changes the sky and
//! lets it rain and snow.

use real_engine::prelude::*;
use real_engine::render::{Air, DaySky};
use real_particles::{presets, EmitterSettings, ParticleEmitter, Shape};
use real_physics::PhysicsSet;
use real_scene::{Hint, Registry};
use serde::{Deserialize, Serialize};

const HOURS: f32 = 24.0;
/// How many seconds one weather takes to become another.
const CHANGING: f32 = 8.0;
/// Rain and snow fall around the camera: how far above it they start, how wide the
/// place is, and how far in front of the camera its middle lies.
const ABOVE: f32 = 5.0;
const WIDE: f32 = 22.0;
const AHEAD: f32 = 6.0;
/// Drops and flakes per second at full strength.
const DROPS: f32 = 1900.0;
const FLAKES: f32 = 260.0;

/// Belongs to the sun of a scene. It turns the sun, and changes its light, the colors of
/// the sky, clouds, stars and fog, from morning to night.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct DayCycle {
    /// The hour, 0 to 24. 12 is noon. It goes on by itself if `minutes` is not 0.
    pub hour: f32,
    /// How many minutes a whole day takes. 0 stops the time.
    pub minutes: f32,
    /// Takes the hour and the season from the clock of whoever plays.
    pub real_time: bool,
    pub season: Season,
    /// After how many days the next season begins. 0 keeps the season.
    pub season_days: f32,
    pub weather: Weather,
    /// After how many hours of the day another weather comes that suits the season.
    /// 0 keeps the weather.
    pub weather_hours: f32,
}

impl Default for DayCycle {
    fn default() -> Self {
        Self {
            hour: 12.0,
            minutes: 0.0,
            real_time: false,
            season: Season::default(),
            season_days: 0.0,
            weather: Weather::default(),
            weather_hours: 0.0,
        }
    }
}

impl DayCycle {
    /// Now, as it is where the user is.
    pub fn now() -> Self {
        let now = LocalTime::now();
        Self {
            hour: (now.hour * 4.0).round() / 4.0 % HOURS,
            season: Season::of_month(now.month),
            ..Self::default()
        }
    }

    /// Lets time go by. Answers with the hours that passed and whether it was midnight.
    fn go_on(&mut self, seconds: f32) -> (f32, bool) {
        if self.real_time {
            let now = LocalTime::now();
            (self.hour, self.season) = (now.hour, Season::of_month(now.month));
            return (seconds / 3600.0, false);
        }
        if self.minutes <= 0.0 {
            return (0.0, false);
        }
        let hours = seconds * HOURS / (self.minutes * 60.0);
        let midnight = self.hour + hours >= HOURS;
        self.hour = (self.hour + hours).rem_euclid(HOURS);
        (hours, midnight)
    }
}

/// What the cycle has to remember.
#[derive(Component, Debug, Clone, Copy)]
struct Moment {
    /// Where the sun stands at noon, and how it was turned last. If it is turned
    /// otherwise now, somebody else did it, and noon is there.
    side: f32,
    turned: Quat,
    /// The fog of the scene itself, and the one that was shown last.
    own_fog: f32,
    fog: f32,
    air: Air,
    days: f32,
    hours: f32,
}

/// Rain or snow around the camera.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
enum Falling {
    Rain,
    Snow,
}

pub(crate) fn plugin(app: &mut App) {
    let mut registry = app.world.resource_mut::<Registry>();
    registry
        .register::<DayCycle>("DayCycle")
        .hint("DayCycle.hour", Hint::Range(0.0, HOURS))
        .hint("DayCycle.minutes", Hint::Range(0.0, 60.0))
        .hint("DayCycle.season_days", Hint::Range(0.0, 30.0))
        .hint("DayCycle.weather_hours", Hint::Range(0.0, 48.0));
    let turn = go_on
        .pipe(follow)
        .after(PhysicsSet::Show)
        .before(EngineSet::Transforms);
    app.add_systems(Stage::PostUpdate, turn);
}

fn go_on() -> bool {
    true
}

/// Shows the time of the day without letting it go on, for editors.
pub fn show_day(world: &mut World) {
    world
        .run_system_cached_with(follow, false)
        .expect("only needs what every game has");
}

/// The side that a sun shines from, as an angle around Y.
fn side_of(rotation: Quat) -> f32 {
    let from = rotation * Vec3::Z;
    match from.x.hypot(from.z) < 0.01 {
        true => 0.6,
        false => from.x.atan2(from.z),
    }
}

type Sun<'a> = (
    Entity,
    &'a mut DayCycle,
    &'a mut Transform,
    Option<&'a mut DirectionalLight>,
    Option<&'a mut Moment>,
);

#[allow(clippy::too_many_arguments)]
fn follow(
    In(running): In<bool>,
    mut commands: Commands,
    time: Res<Time>,
    quality: Option<Res<Quality>>,
    mut environment: ResMut<Environment>,
    mut suns: Query<Sun>,
    cameras: Query<(&Camera, &GlobalTransform), Without<DayCycle>>,
    mut falling: Query<(Entity, &Falling, &mut ParticleEmitter, &mut Transform), Without<DayCycle>>,
) {
    let first = suns.iter_mut().min_by_key(|sun| sun.0);
    let Some((entity, mut cycle, mut place, light, moment)) = first else {
        for (entity, ..) in &falling {
            commands.entity(entity).despawn();
        }
        return;
    };
    let mut now = moment.as_deref().copied().unwrap_or(Moment {
        side: side_of(place.rotation),
        turned: place.rotation,
        own_fog: environment.fog_density,
        fog: environment.fog_density,
        air: cycle.weather.air(),
        days: 0.0,
        hours: 0.0,
    });
    if place.rotation != now.turned {
        now.side = side_of(place.rotation);
    }
    if environment.fog_density != now.fog {
        now.own_fog = environment.fog_density;
    }

    let mut next = *cycle;
    if running {
        let (hours, midnight) = next.go_on(time.delta);
        now.hours += hours;
        now.days += f32::from(midnight);
        if midnight && next.season_days > 0.0 && now.days >= next.season_days {
            next.season = next.season.next();
            now.days = 0.0;
        }
        if next.weather_hours > 0.0 && now.hours >= next.weather_hours {
            // Any part of the time since the start is as good as dice.
            let chance = (time.elapsed * 7919.0).fract() as f32;
            next.weather = Weather::another(next.season, chance);
            now.hours = 0.0;
        }
        let part = (time.delta / CHANGING * 3.0).min(1.0);
        now.air = now.air.mix(next.weather.air(), part);
    } else {
        now.air = next.weather.air();
    }
    cycle.set_if_neq(next);

    let sky = DaySky::new(next.hour, next.season, &now.air);
    let mut shown = environment.clone();
    sky.change(&mut shown, now.own_fog);
    now.fog = shown.fog_density;
    environment.set_if_neq(shown);
    now.turned = sky.turn(now.side);
    if place.rotation != now.turned {
        place.rotation = now.turned;
    }
    if let Some(mut light) = light {
        let shines = sky.light(*light);
        light.set_if_neq(shines);
    }
    match moment {
        Some(mut moment) => *moment = now,
        None => {
            commands.entity(entity).insert(now);
        }
    }

    let camera = cameras.iter().min_by_key(|(camera, _)| camera.order);
    let Some((_, camera)) = camera else {
        return;
    };
    let ahead = camera.0.transform_vector3(Vec3::NEG_Z).with_y(0.0);
    let ahead = ahead.normalize_or_zero() * AHEAD;
    let over = camera.0.w_axis.truncate() + ahead + Vec3::Y * ABOVE;
    let share = quality.map_or(1.0, |quality| crate::share_of(quality.level));
    for (kind, strength) in [(Falling::Rain, now.air.rain), (Falling::Snow, now.air.snow)] {
        let found = falling.iter_mut().find(|(_, one, ..)| **one == kind);
        let strength = if strength < 0.02 { 0.0 } else { strength };
        match found {
            Some((entity, _, mut emitter, mut at)) => {
                at.translation = over;
                emitter.settings.rate = kind.rate() * strength * share;
                // An editor shows the new weather at once.
                if strength == 0.0 && (!running || emitter.particle_count() == 0) {
                    commands.entity(entity).despawn();
                }
            }
            None if strength > 0.0 => {
                let settings = kind.settings(strength * share, !running);
                let at = Transform::from_translation(over);
                commands.spawn((kind, ParticleEmitter::new(settings), at));
            }
            None => {}
        }
    }
}

impl Falling {
    fn rate(self) -> f32 {
        match self {
            Self::Rain => DROPS,
            Self::Snow => FLAKES,
        }
    }

    /// `already` makes it look as if it had been falling for a while.
    fn settings(self, strength: f32, already: bool) -> EmitterSettings {
        let own = match self {
            Self::Rain => presets::rain(),
            Self::Snow => presets::snow(),
        };
        EmitterSettings {
            rate: self.rate() * strength,
            prewarm: if already { own.prewarm } else { 0.0 },
            max_particles: 2600,
            shape: Shape::Box {
                size: Vec3::new(WIDE, 0.5, WIDE),
            },
            ..own
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world(cycle: DayCycle) -> (App, Entity) {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(crate::plugin);
        app.world.spawn((Camera::default(), Transform::default()));
        let sun = app.world.spawn((cycle, DirectionalLight::default()));
        let sun = sun.id();
        (app, sun)
    }

    #[test]
    fn a_day_goes_by_and_the_season_follows() {
        let (mut app, sun) = world(DayCycle {
            hour: 23.0,
            minutes: 0.1,
            season_days: 1.0,
            season: Season::Winter,
            ..DayCycle::default()
        });
        app.tick(1.0 / 60.0);
        assert!(app.world.resource::<Environment>().skybox.moon);
        for _ in 0..60 * 4 {
            app.tick(1.0 / 60.0);
        }
        let cycle = *app.world.get::<DayCycle>(sun).unwrap();
        assert!((14.0..16.0).contains(&cycle.hour), "{}", cycle.hour);
        assert_eq!(cycle.season, Season::Spring);
        assert!(!app.world.resource::<Environment>().skybox.moon);
        assert!(app.world.get::<DirectionalLight>(sun).unwrap().intensity > 1.0);
    }

    #[test]
    fn it_rains_until_the_weather_gets_better() {
        let (mut app, sun) = world(DayCycle {
            weather: Weather::Rain,
            ..DayCycle::default()
        });
        app.world.resource_mut::<Environment>().fog_density = 0.01;
        let drops = |app: &mut App| {
            let mut all = app.world.query::<(&Falling, &ParticleEmitter)>();
            let all = all.iter(&app.world);
            all.map(|(_, emitter)| emitter.particle_count())
                .sum::<usize>()
        };
        (0..60).for_each(|_| app.tick(1.0 / 60.0));
        assert!(drops(&mut app) > 100);
        assert!(app.world.resource::<Environment>().fog_density > 0.015);
        app.world.get_mut::<DayCycle>(sun).unwrap().weather = Weather::Clear;
        (0..60 * 20).for_each(|_| app.tick(1.0 / 60.0));
        assert_eq!(drops(&mut app), 0);
        let fog = app.world.resource::<Environment>().fog_density;
        assert!((fog - 0.01).abs() < 1e-3, "{fog}");
    }
}
