//! Two demos: one makes cars and one makes sailing ships from a few settings.
//! The player drives them around the same island, or watches them go around by
//! themselves, each with the other in view.

mod bot;
mod camera;
mod controls;
mod crew;
mod drive;
mod panel;
mod pause;
mod sail;
mod scene;
mod sound;

use std::f32::consts::TAU;

use bevy_ecs::prelude::*;
use real_audio::{Audio, AudioSettings, Sound, Synth};
use real_engine::prelude::*;
use real_physics::CarPhysics;
use real_ui::UiState;
use real_vehicles::{Car, CarKind, Ship, Stripes};

pub use bot::{car_bot, ship_bot, CAR_PICTURES, SHIP_PICTURES};
use camera::View;
use panel::Control;

/// The round ways of the car and the ship: the middle, how far from it, and the
/// speed in meters per second.
const WAYS: [(Vec2, f32, f32); 2] = [(Vec2::ZERO, 9.0, 6.0), (Vec2::new(12.0, -76.0), 24.0, 4.5)];
/// How many seconds pass at least between two new versions of a vehicle while a
/// slider is pulled.
const REBUILD: f32 = 0.05;

/// What a vehicle does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Doing {
    /// It stands, where the player left it.
    #[default]
    Nothing,
    /// It goes around by itself, for those who only want to watch.
    Round,
    /// The player drives.
    Driven,
}

/// The settings, and how they are looked at.
#[derive(Resource)]
pub struct Maker {
    pub car: Car,
    pub ship: Ship,
    /// This is the demo of the ship, not of the car.
    pub at_sea: bool,
    /// The car and the ship.
    doing: [Doing; 2],
    /// How far they are on their round, in radians, and how fast they go, as a
    /// part of their speed.
    angles: [f32; 2],
    speeds: [f32; 2],
    dice: u32,
    since_build: f32,
    /// Seconds since something new was made, for a small jump.
    since_surprise: f32,
    /// How long the player has been driving, in seconds.
    drives: f32,
    /// How the vehicle moves that the player drives, in meters per second.
    going: Vec3,
    /// The player wants it back on its wheels, or off the shore.
    upright: bool,
    /// Everything goes back to where it was at the start.
    home: bool,
    /// The vehicle stands where the player left it, away from its round.
    away: bool,
    view: View,
}

#[derive(Resource)]
struct Sounds {
    click: Handle<Sound>,
    surprise: Handle<Sound>,
}

pub fn cars(app: &mut App) {
    game(app, false);
}

pub fn ships(app: &mut App) {
    game(app, true);
}

fn game(app: &mut App, at_sea: bool) {
    app.add_plugin(real_ui::plugin)
        .add_plugin(real_audio::plugin)
        // Trees, vehicles and everything that lets them drive.
        .add_plugin(real_runtime::driving)
        .add_plugin(real_runtime::people)
        .add_plugin(real_paths::plugin)
        .insert_resource(Maker::first(at_sea))
        .insert_resource(controls::Wanted::default())
        .insert_resource(sound::Noise::default())
        .add_systems(
            Stage::Startup,
            (scene::setup, setup, sound::setup, panel::setup).chain(),
        )
        .add_systems(
            Stage::Update,
            (
                pause::pause,
                panel::arrange,
                use_panel,
                build,
                crew::board,
                controls::read,
                (drive::hand_over, sail::hand_over, go_home).chain(),
                (drive::drive, sail::steer, travel).chain(),
                camera::look,
                (scene::move_sea, scene::change_ground),
                sound::play,
                panel::show,
            )
                .chain(),
        );
}

fn setup(world: &mut World) {
    let maker = world.resource::<Maker>();
    let (car, ship) = (maker.car, maker.ship);
    world.spawn((Name::new("Car"), car, Transform::default()));
    world.spawn((Name::new("Ship"), ship, Transform::default()));
    let mut camera = Camera::perspective();
    camera.projection = Projection::Perspective {
        fov_y: camera::FIELD_OF_VIEW,
        near: 0.1,
        far: 1000.0,
    };
    world.spawn((camera, Transform::default()));

    let mut sounds = world.resource_mut::<Assets<Sound>>();
    let click = Synth {
        seconds: 0.05,
        frequency: (520.0, 380.0),
        volume: 0.09,
        ..Synth::jump()
    };
    let surprise = Synth {
        seconds: 0.35,
        frequency: (440.0, 660.0),
        step: Some((0.09, 1.5)),
        volume: 0.13,
        ..Synth::coin()
    };
    let sounds = Sounds {
        click: sounds.add(click.into()),
        surprise: sounds.add(surprise.into()),
    };
    world.insert_resource(sounds);
    let music = include_bytes!("../../../real_engine/examples/landscape/music.ogg");
    let music = Sound::streamed(&music[..]).expect("the music is complete");
    let music = world.resource_mut::<Assets<Sound>>().add(music);
    world.resource_mut::<Audio>().play_music(music, 2.0);
    world.resource_mut::<AudioSettings>().music = 0.45;
}

impl Maker {
    /// What a visitor finds.
    fn first(at_sea: bool) -> Self {
        let mut car = Car::of(CarKind::Sports);
        (car.color, car.accent) = (
            panel::color(&panel::PAINTS, 0),
            panel::color(&panel::TRIMS, 0),
        );
        let ship = Ship {
            wood_color: panel::color(&panel::WOODS, 0),
            accent: panel::color(&panel::BANDS, 0),
            sail_color: panel::color(&panel::SAILS, 0),
            // It steers clear of everything by itself.
            solid: false,
            ..Ship::default()
        };
        Self {
            car,
            ship,
            at_sea,
            doing: [Doing::Nothing; 2],
            angles: [0.0; 2],
            speeds: [0.0; 2],
            dice: 11,
            since_build: 0.0,
            since_surprise: 9.0,
            drives: 0.0,
            going: Vec3::ZERO,
            upright: false,
            home: true,
            away: false,
            view: View::first(at_sea),
        }
    }

    /// Whether the player drives the vehicle of this demo.
    fn is_driven(&self) -> bool {
        self.doing[self.at_sea as usize] == Doing::Driven
    }

    /// Whether the vehicle of this demo left its round.
    fn is_away(&self) -> bool {
        self.away
    }

    fn chance(&mut self) -> f32 {
        self.dice = self
            .dice
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.dice >> 8) as f32 / (1 << 24) as f32
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + self.chance() * (high - low)
    }

    fn one_of(&mut self, count: usize) -> usize {
        ((self.chance() * count as f32) as usize).min(count - 1)
    }

    /// Another vehicle of the sort that is shown.
    pub fn surprise(&mut self) {
        self.since_surprise = 0.0;
        let seed = self.dice % 9999 + 1;
        if self.at_sea {
            let length = (self.between(9.0, 28.0) * 2.0).round() * 0.5;
            let masts = if length < 13.0 { 1 } else { 2 } + self.one_of(2) as u32;
            self.ship = Ship {
                seed,
                length,
                width: length * self.between(0.25, 0.36),
                masts,
                cannons: self.one_of((length * 0.28) as usize + 1) as u32,
                wood_color: panel::color(&panel::WOODS, self.dice as usize >> 9),
                accent: panel::color(&panel::BANDS, self.one_of(6)),
                sail_color: panel::color(&panel::SAILS, self.one_of(6)),
                sails: if self.chance() < 0.7 {
                    1.0
                } else {
                    self.between(0.4, 0.9)
                },
                pirate: self.chance() < 0.45,
                ..self.ship
            };
            return;
        }
        // Never the same kind twice.
        let others = CarKind::ALL
            .into_iter()
            .filter(|kind| *kind != self.car.kind);
        let others: Vec<CarKind> = others.collect();
        let usual = Car::of(others[self.one_of(others.len())]);
        let paint = self.one_of(panel::PAINTS.len());
        let trim = self.one_of(panel::TRIMS.len());
        // Stripes that cannot be seen are none.
        let trim = match panel::PAINTS[paint] == panel::TRIMS[trim] {
            true => (trim + 1) % panel::TRIMS.len(),
            false => trim,
        };
        self.car = Car {
            seed,
            length: usual.length * self.between(0.82, 1.25),
            width: usual.width * self.between(0.92, 1.12),
            height: usual.height * self.between(0.88, 1.22),
            wheels: self.between(0.85, 1.3),
            color: panel::color(&panel::PAINTS, paint),
            accent: panel::color(&panel::TRIMS, trim),
            stripes: [Stripes::None, Stripes::One, Stripes::Two][self.one_of(3)],
            spoiler: self.chance() < 0.4,
            rack: usual.kind != CarKind::Kart && self.chance() < 0.4,
            ..usual
        };
    }

    /// Half of how wide and high the vehicle is, and how high its middle is.
    fn size(&self) -> (Vec2, f32) {
        match self.at_sea {
            true => {
                let ship = &self.ship;
                let long = ship.length;
                (Vec2::new(long * 0.68, long * 0.56), long * 0.44)
            }
            false => {
                let car = &self.car;
                let high = car.height + if car.rack { 0.4 } else { 0.1 };
                (Vec2::new(car.length * 0.56, high * 0.5), high * 0.46)
            }
        }
    }
}

/// Does what was pressed, moved and switched.
fn use_panel(world: &mut World) {
    let events = world.resource::<UiState>().events.clone();
    let mut sound = None;
    for event in events {
        use real_ui::UiEvent::*;
        let (entity, value) = match event {
            Clicked(entity) => (entity, None),
            Changed(entity, value) => (entity, Some(value)),
            _ => continue,
        };
        let Some(control) = world.get::<Control>(entity).copied() else {
            continue;
        };
        let elapsed = world.resource::<Time>().elapsed;
        let mut maker = world.resource_mut::<Maker>();
        match value {
            Some(value) => control.slide(&mut maker, value),
            None => {
                // Nobody presses a button at the same moment twice.
                maker.dice = maker.dice.wrapping_add((elapsed * 977.0) as u32);
                sound = Some(control == Control::Surprise);
                control.press(&mut maker);
                let driven = maker.is_driven();
                let mut layout = world.resource_mut::<panel::Layout>();
                match control {
                    Control::Fold => layout.fold(),
                    Control::Drive | Control::Round => layout.drive(driven),
                    _ => {}
                }
            }
        }
    }
    if let Some(is_surprise) = sound {
        let sounds = world.resource::<Sounds>();
        let sound = if is_surprise {
            sounds.surprise
        } else {
            sounds.click
        };
        world.resource_mut::<Audio>().play(sound);
    }
}

/// Builds the vehicles again when their settings are others.
fn build(
    time: Res<Time>,
    mut maker: ResMut<Maker>,
    mut commands: Commands,
    cars: Query<(Entity, &Car)>,
    ships: Query<(Entity, &Ship)>,
) {
    maker.since_build += time.real_delta;
    maker.since_surprise += time.real_delta;
    if maker.since_build < REBUILD {
        return;
    }
    for (entity, car) in &cars {
        if *car != maker.car {
            commands.entity(entity).insert(maker.car);
            maker.since_build = 0.0;
        }
    }
    for (entity, ship) in &ships {
        if *ship != maker.ship {
            commands.entity(entity).insert(maker.ship);
            maker.since_build = 0.0;
        }
    }
}

type Vehicles = Or<(With<Car>, With<Ship>)>;

/// Begins anew when the player asked for it, and notices who drives.
fn go_home(world: &mut World) {
    if std::mem::take(&mut world.resource_mut::<Maker>().home) {
        scene::tidy(world);
    }
    let mut cars = world.query_filtered::<(), (With<Car>, With<CarPhysics>)>();
    let mut ships = world.query_filtered::<(), With<sail::Sailing>>();
    let away = [
        cars.iter(world).next().is_some(),
        ships.iter(world).next().is_some(),
    ];
    let delta = world.resource::<Time>().delta;
    let mut maker = world.resource_mut::<Maker>();
    maker.away = away[maker.at_sea as usize];
    if !maker.away {
        maker.going = Vec3::ZERO;
    }
    if !maker.is_driven() {
        maker.drives = 0.0;
        return;
    }
    if maker.drives == 0.0 {
        maker.view.go_behind();
    }
    maker.drives += delta.max(1e-4);
}

/// What the player does not drive goes around in a circle. The wheels turn by
/// themselves.
#[allow(clippy::type_complexity)]
fn travel(
    time: Res<Time>,
    mut maker: ResMut<Maker>,
    mut commands: Commands,
    mut vehicles: Query<
        (
            Entity,
            &mut Transform,
            Has<Ship>,
            Has<Presence>,
            Has<CarPhysics>,
            Option<&sail::Sailing>,
        ),
        Vehicles,
    >,
) {
    let maker = &mut *maker;
    for (index, (_, radius, speed)) in WAYS.into_iter().enumerate() {
        let wanted = (maker.doing[index] == Doing::Round) as u8 as f32;
        let most = time.delta * [0.6, 0.35][index];
        maker.speeds[index] += (wanted - maker.speeds[index]).clamp(-most, most);
        let way = maker.speeds[index] * speed * time.delta;
        maker.angles[index] = (maker.angles[index] + way / radius) % TAU;
    }
    // Something new swells up for a moment.
    let since = maker.since_surprise;
    let jump = 1.0 + 0.11 * (-since * 7.0).exp() * (since * 17.0).sin();
    for (entity, mut place, at_sea, makes_waves, drives, sailing) in &mut vehicles {
        if drives {
            continue;
        }
        // Rings in the water around a ship that sails.
        let sails = match sailing {
            Some(sailing) => sailing.speed.abs() > 0.3,
            None => maker.speeds[1] > 0.1,
        };
        match (at_sea && sails, makes_waves) {
            (true, false) => drop(commands.entity(entity).insert(Presence { radius: 2.6 })),
            (false, true) => drop(commands.entity(entity).remove::<Presence>()),
            _ => {}
        }
        place.scale = Vec3::splat(if at_sea == maker.at_sea { jump } else { 1.0 });
        if sailing.is_some() {
            continue;
        }
        let angle = maker.angles[at_sea as usize];
        let round = match at_sea {
            true => sail::on_round(angle),
            false => drive::on_round(angle),
        };
        (place.translation, place.rotation) = (round.translation, round.rotation);
    }
}

#[cfg(test)]
mod tests;
