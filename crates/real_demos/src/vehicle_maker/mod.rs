//! Makes cars and sailing ships from a few settings, and lets them drive and
//! sail around an island.

mod panel;
mod pause;
mod scene;

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy_ecs::prelude::*;
use real_audio::{Audio, AudioSettings, Sound, Synth};
use real_engine::prelude::*;
use real_ui::{UiElement, UiState};
use real_vehicles::{Car, CarKind, Ship, Stripes};

use panel::Control;

/// The round ways of the car and the ship: the middle, how far from it, and the
/// speed in meters per second.
const WAYS: [(Vec2, f32, f32); 2] = [(Vec2::ZERO, 9.0, 6.0), (Vec2::new(12.0, -76.0), 24.0, 4.5)];
const FIELD_OF_VIEW: f32 = 0.8;
/// How far the camera stands to the side to see the car and the ship from the
/// front.
const FRONT: [f32; 2] = [-0.62, -1.02];
/// How many seconds pass at least between two new versions of a vehicle while a
/// slider is pulled.
const REBUILD: f32 = 0.05;

/// The settings, and how they are looked at.
#[derive(Resource)]
pub struct Maker {
    pub car: Car,
    pub ship: Ship,
    /// The ship is shown, not the car.
    pub at_sea: bool,
    /// Whether the car and the ship are on their way.
    pub moving: [bool; 2],
    /// How far they are on their round, in radians, and how fast they go, as a
    /// part of their speed.
    angles: [f32; 2],
    speeds: [f32; 2],
    dice: u32,
    since_build: f32,
    /// Seconds since something new was made, for a small jump.
    since_surprise: f32,

    /// Where the camera is, seen from the vehicle, in radians.
    yaw: f32,
    pitch: f32,
    /// Smaller is closer.
    zoom: f32,
    /// The view turns to here by itself, to show the front of a vehicle.
    turning: Option<f32>,
    /// How fast the view still turns after it was let go.
    swing: Vec2,
    /// The visitor looked around, so the view no longer turns by itself.
    touched: bool,
    dragging: bool,
    cursor: Vec2,
    middle: Vec3,
    far: f32,
}

#[derive(Resource)]
struct Sounds {
    click: Handle<Sound>,
    surprise: Handle<Sound>,
}

pub fn game(app: &mut App) {
    app.add_plugin(real_ui::plugin)
        .add_plugin(real_audio::plugin)
        .add_plugin(real_plants::plugin)
        .add_plugin(real_paths::plugin)
        .add_plugin(real_vehicles::plugin)
        .insert_resource(Maker::first())
        .add_systems(Stage::Startup, (scene::setup, setup, panel::setup).chain())
        .add_systems(
            Stage::Update,
            (
                pause::pause,
                panel::arrange,
                use_panel,
                build,
                travel,
                look,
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
        fov_y: FIELD_OF_VIEW,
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
    fn first() -> Self {
        let mut car = Car::of(CarKind::Sports);
        (car.color, car.accent) = (
            panel::color(&panel::PAINTS, 0),
            panel::color(&panel::TRIMS, 0),
        );
        let ship = Ship {
            wood_color: panel::color(&panel::WOODS, 0),
            accent: panel::color(&panel::BANDS, 0),
            sail_color: panel::color(&panel::SAILS, 0),
            ..Ship::default()
        };
        Self {
            car,
            ship,
            at_sea: false,
            moving: [false; 2],
            angles: [0.0; 2],
            speeds: [0.0; 2],
            dice: 11,
            since_build: 0.0,
            since_surprise: 9.0,
            yaw: FRONT[0],
            pitch: 0.24,
            zoom: 1.0,
            turning: None,
            swing: Vec2::ZERO,
            touched: false,
            dragging: false,
            cursor: Vec2::ZERO,
            middle: Vec3::ZERO,
            far: 0.0,
        }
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

    /// Shows the car or the ship, from its front.
    fn show(&mut self, at_sea: bool) {
        if self.at_sea != at_sea {
            let side = if at_sea { -1.0 } else { 1.0 };
            self.at_sea = at_sea;
            // Closer to one is not closer to the other.
            self.zoom = 1.0;
            self.turning = Some(FRONT[at_sea as usize] + side * self.angles[at_sea as usize]);
        }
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
                if control == Control::Fold {
                    world.resource_mut::<panel::Layout>().fold();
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

/// Goes around in a circle. The wheels turn by themselves.
#[allow(clippy::type_complexity)]
fn travel(
    time: Res<Time>,
    mut maker: ResMut<Maker>,
    mut commands: Commands,
    mut vehicles: Query<(Entity, &mut Transform, Has<Ship>, Has<Presence>), Vehicles>,
) {
    let maker = &mut *maker;
    for (index, (_, radius, speed)) in WAYS.into_iter().enumerate() {
        let wanted = maker.moving[index] as u8 as f32;
        let most = time.delta * [0.6, 0.35][index];
        maker.speeds[index] += (wanted - maker.speeds[index]).clamp(-most, most);
        let way = maker.speeds[index] * speed * time.delta;
        maker.angles[index] = (maker.angles[index] + way / radius) % TAU;
    }
    // Something new swells up for a moment.
    let since = maker.since_surprise;
    let jump = 1.0 + 0.11 * (-since * 7.0).exp() * (since * 17.0).sin();
    for (entity, mut place, at_sea, makes_waves) in &mut vehicles {
        // Rings in the water around a ship that sails.
        let sails = at_sea && maker.speeds[1] > 0.1;
        match (sails, makes_waves) {
            (true, false) => drop(commands.entity(entity).insert(Presence { radius: 2.6 })),
            (false, true) => drop(commands.entity(entity).remove::<Presence>()),
            _ => {}
        }
        let (middle, radius, _) = WAYS[at_sea as usize];
        let angle = maker.angles[at_sea as usize];
        let (sin, cos) = angle.sin_cos();
        // The car starts at the near side of its round, the ship at the far side
        // and the other way around, so that both show the sun the same side.
        let (side, up) = match at_sea {
            true => (-1.0, 0.0),
            false => (1.0, scene::GROUND + 0.05),
        };
        place.translation = Vec3::new(middle.x - sin * radius, up, middle.y - side * cos * radius);
        place.rotation = Quat::from_rotation_y(FRAC_PI_2 + side * angle);
        place.scale = Vec3::splat(if at_sea == maker.at_sea { jump } else { 1.0 });
    }
}

/// Turns the camera around the vehicle and keeps it in the part of the picture
/// that the panel leaves free.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn look(
    time: Res<Time>,
    input: Res<Input>,
    window: Res<WindowState>,
    state: Res<UiState>,
    layout: Res<panel::Layout>,
    mut maker: ResMut<Maker>,
    mut environment: ResMut<Environment>,
    vehicles: Query<(&Transform, Has<Ship>), (Vehicles, Without<Camera>)>,
    elements: Query<&UiElement>,
    mut camera: Single<&mut Transform, With<Camera>>,
) {
    let maker = &mut *maker;
    let delta = if time.paused { 0.0 } else { time.real_delta };
    let pixels = Vec2::new(window.width as f32, window.height as f32).max(Vec2::ONE);

    let free: Vec<_> = (input.fingers().iter())
        .filter(|finger| !finger.taken)
        .collect();
    let mut moved = Vec2::ZERO;
    if time.paused {
        (maker.dragging, maker.swing) = (false, Vec2::ZERO);
    } else if let [one, two, ..] = free[..] {
        let now = one.at.distance(two.at);
        let before = (one.at - one.moved).distance(two.at - two.moved);
        if now > 1.0 && before > 1.0 {
            maker.zoom *= before / now;
        }
        maker.touched = true;
    } else if input.touch {
        moved = input.dragged();
        maker.dragging = free.iter().any(|finger| !finger.lifted);
    } else {
        if input.mouse_pressed(MouseButton::Left) {
            maker.dragging = !state.over;
        } else if maker.dragging {
            moved = input.cursor - maker.cursor;
        }
        maker.dragging &= input.mouse(MouseButton::Left);
    }
    maker.cursor = input.cursor;
    if !time.paused && !state.over && input.scroll.y != 0.0 {
        maker.zoom *= (-input.scroll.y * 0.1).exp();
        maker.touched = true;
    }
    maker.zoom = maker.zoom.clamp(0.55, 1.9);
    if moved != Vec2::ZERO {
        maker.touched = true;
        maker.turning = None;
    }
    let turned = moved * 3.4 / pixels.min_element();
    if maker.dragging {
        // Letting go keeps the speed of the last moments.
        let speed = turned / delta.max(0.004);
        maker.swing = maker.swing.lerp(speed, (delta * 18.0).min(1.0));
        maker.yaw -= turned.x;
        maker.pitch += turned.y;
    } else {
        maker.yaw -= maker.swing.x * delta;
        maker.pitch += maker.swing.y * delta;
        maker.swing *= (-delta * 5.0).exp();
        if let Some(wanted) = maker.turning {
            // The shorter way around.
            let way = (wanted - maker.yaw + PI).rem_euclid(TAU) - PI;
            maker.yaw += way * (1.0 - (-delta * 3.2).exp());
            maker.turning = maker.turning.filter(|_| way.abs() > 0.02);
        } else if !maker.touched {
            maker.yaw += delta * 0.09;
        }
    }
    maker.pitch = maker.pitch.clamp(0.02, 1.25);

    // Where it is, and how far away it fits into the free part.
    let found = vehicles.iter().find(|(_, ship)| *ship == maker.at_sea);
    let Some((place, _)) = found else {
        return;
    };
    let (half, up) = maker.size();
    let shown = layout.root.and_then(|root| elements.get(root).ok());
    let (low, high) = match shown.is_none_or(|root| root.visible) {
        true => layout.free,
        // For pictures without the interface.
        false => (Vec2::ZERO, Vec2::ONE),
    };
    let part = (high - low).max(Vec2::splat(0.15));
    let across = (FIELD_OF_VIEW * 0.5).tan() * Vec2::new(pixels.x / pixels.y, 1.0);
    let fits = (half / (across * part)).max_element();
    let far = (fits * 1.24 + half.x * if maker.at_sea { 0.15 } else { 0.45 }) * maker.zoom;
    let middle = place.translation + Vec3::Y * up;
    if maker.far == 0.0 {
        (maker.middle, maker.far) = (middle, far);
    }
    // Close by it follows at once, and from one to the other it flies.
    let way = middle - maker.middle;
    let near = 1.0 - (-delta * 3.2).exp();
    let flown = way * near;
    let speed = WAYS[maker.at_sea as usize].2 * maker.speeds[maker.at_sea as usize] * delta;
    maker.middle += match way.length() {
        length if length <= speed + 0.002 => way,
        length => flown + way / length * speed.min(length - flown.length()),
    };
    maker.far += (far - maker.far) * near;

    let aside = (low + high - Vec2::ONE) * across;
    // Above a panel at the bottom it is seen from higher up, over the trees.
    let pitch = (maker.pitch - aside.y).min(1.4);
    let turn = Quat::from_euler(EulerRot::YXZ, maker.yaw, -pitch, 0.0);
    let aside = aside * maker.far;
    let eye = maker.middle + turn * Vec3::new(-aside.x, aside.y, maker.far);
    let ground = scene::height(eye.x, eye.z).max(0.0) + 0.55;
    camera.translation = eye.with_y(eye.y.max(ground));
    camera.rotation = turn;
    environment.shadow_distance = (maker.far * 2.2).clamp(26.0, 90.0);
}

/// What the bot presses, and when.
const PRESSES: [(f32, &str); 13] = [
    (1.4, "Off-road"),
    (2.6, "Van"),
    (3.8, "Kart"),
    (5.0, "Surprise me"),
    (6.4, "Surprise me"),
    (7.8, "Drive"),
    (10.6, "Ship"),
    (14.0, "Surprise me"),
    (15.6, "Surprise me"),
    (17.2, "Drive"),
    (20.6, "Fold"),
    (22.2, "Car"),
    (22.6, "Fold"),
];

pub const PICTURES: [(f32, &str); 13] = [
    (1.2, "01-car"),
    (2.4, "02-off-road"),
    (3.6, "03-van"),
    (4.8, "04-kart"),
    (6.2, "05-surprise"),
    (7.6, "06-surprise"),
    (10.4, "07-driving"),
    (13.8, "08-ship"),
    (15.4, "09-surprise-ship"),
    (17.0, "10-surprise-ship"),
    (20.4, "11-sailing"),
    (22.0, "12-folded"),
    (25.4, "13-paused"),
];

/// Tries some of the buttons with the mouse.
pub fn bot(world: &mut World, time: f32) {
    let pause = (24.8..24.9).contains(&time);
    world.resource_mut::<Input>().set_key(KeyCode::KeyP, pause);
    let now = (PRESSES.iter()).find(|(at, _)| (*at..at + 0.2).contains(&time));
    let mut names = world.query_filtered::<(Entity, &Name), With<UiElement>>();
    let place = now.and_then(|(_, wanted)| {
        let mut found = names
            .iter(world)
            .filter(|(_, name)| name.as_str() == *wanted);
        let state = world.resource::<UiState>();
        found.find_map(|(entity, _)| state.area(entity))
    });
    if let Some((at, wanted)) = now.filter(|_| place.is_none()) {
        // Without the interface, for pictures.
        if (*at + 0.05..at + 0.05 + crate::STEP).contains(&time) {
            let all = panel::NAMED.iter().find(|(name, _)| name == wanted);
            let mut maker = world.resource_mut::<Maker>();
            if let Some((_, control)) = all {
                control.press(&mut maker);
            }
        }
        return;
    }
    let mut input = world.resource_mut::<Input>();
    // First there, then down, then up again.
    let down = now.is_some_and(|(at, _)| (at + 0.05..at + 0.12).contains(&time));
    input.cursor = place.map_or(Vec2::ZERO, |place| place.center());
    input.set_mouse(MouseButton::Left, down && place.is_some());
}

#[cfg(test)]
mod tests;
