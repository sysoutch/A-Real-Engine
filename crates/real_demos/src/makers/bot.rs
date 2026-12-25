//! A player that tries the demos for pictures and films: it presses buttons with
//! the mouse, and drives with the keys.

use bevy_ecs::prelude::*;
use real_engine::prelude::*;
use real_ui::{UiElement, UiState};
use real_vehicles::{Car, Ship};

use super::drive::yaw_of;
use super::{panel, scene, Maker};

/// What the bot presses, and when.
type Presses = [(f32, &'static str)];
const CAR_PRESSES: [(f32, &str); 11] = [
    (1.4, "Off-road"),
    (2.6, "Van"),
    (3.8, "Kart"),
    (5.0, "Surprise me"),
    (6.4, "Surprise me"),
    (7.8, "Sports"),
    (8.4, "Drive"),
    // While it drives.
    (24.0, "Fold"),
    (25.6, "Fold"),
    (26.4, "Drive"),
    (28.0, "Watch"),
];
const SHIP_PRESSES: [(f32, &str); 6] = [
    (1.6, "Surprise me"),
    (3.2, "Surprise me"),
    (4.8, "Drive"),
    (20.0, "Fold"),
    (22.0, "Drive"),
    (23.0, "Watch"),
];

pub const CAR_PICTURES: [(f32, &str); 17] = [
    (1.2, "01-car"),
    (2.4, "02-off-road"),
    (3.6, "03-van"),
    (4.8, "04-kart"),
    (6.2, "05-surprise"),
    (7.6, "06-surprise"),
    (10.6, "07-driving"),
    (12.3, "08-ramp"),
    (12.95, "09-jump"),
    (16.0, "10-coast"),
    (17.65, "11-drift"),
    (18.1, "12-drift"),
    (21.5, "13-around"),
    (25.4, "14-settings"),
    (27.6, "15-parked"),
    (30.6, "16-watching"),
    (32.0, "17-paused"),
];
pub const SHIP_PICTURES: [(f32, &str); 8] = [
    (1.4, "01-ship"),
    (3.0, "02-surprise"),
    (4.6, "03-surprise"),
    (10.0, "04-sailing"),
    (15.0, "05-turning"),
    (21.6, "06-settings"),
    (26.0, "07-watching"),
    (27.6, "08-paused"),
];

/// When the bot drifts, and which way it steers then.
const DRIFT: (f32, f32) = (17.1, 17.8);

pub fn car_bot(world: &mut World, time: f32) {
    press(world, time, &CAR_PRESSES, 31.4);
    if (8.6..26.3).contains(&time) {
        let keys = match time {
            time if (DRIFT.0..DRIFT.1).contains(&time) => Keys {
                ahead: true,
                left: true,
                hold: time < DRIFT.0 + 0.55,
                ..Keys::default()
            },
            // Over both ramps.
            time if time < 13.2 => along_the_coast(world, scene::RAMPS[0].1 + 1.0),
            time if (DRIFT.1..20.6).contains(&time) => {
                along_the_coast(world, scene::RAMPS[1].1 + 1.0)
            }
            time if time < 23.9 => along_the_coast(world, 1.8),
            _ => Keys {
                hold: true,
                ..Keys::default()
            },
        };
        keys.press(world);
    } else {
        Keys::default().press(world);
    }
}

pub fn ship_bot(world: &mut World, time: f32) {
    press(world, time, &SHIP_PRESSES, 27.0);
    let keys = Keys {
        ahead: (5.0..19.6).contains(&time),
        left: (12.0..17.0).contains(&time),
        ..Keys::default()
    };
    keys.press(world);
}

/// The keys that a driver holds down.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Keys {
    pub ahead: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    pub hold: bool,
}

impl Keys {
    pub fn press(self, world: &mut World) {
        let mut input = world.resource_mut::<Input>();
        for (key, down) in [
            (KeyCode::KeyW, self.ahead),
            (KeyCode::KeyS, self.back),
            (KeyCode::KeyA, self.left),
            (KeyCode::KeyD, self.right),
            (KeyCode::Space, self.hold),
        ] {
            input.set_key(key, down);
        }
    }
}

/// Follows the coast road clockwise with taps on the keys, `aside` from its
/// middle, as a player would.
pub(super) fn along_the_coast(world: &mut World, aside: f32) -> Keys {
    let mut cars = world.query_filtered::<&Transform, (With<Car>, Without<Ship>)>();
    let Some(place) = cars.iter(world).next().copied() else {
        return Keys::default();
    };
    let speed = world.resource::<Maker>().going.length();
    let at = place.translation;
    let turn = scene::coast_turn(at.x, at.z);
    let goal = scene::coast(turn - (6.0 + speed * 0.3) / 45.0, aside) - at;
    let wanted = (-goal.x).atan2(-goal.z);
    let error = super::camera::turn_to(yaw_of(place.rotation), wanted);
    Keys {
        ahead: true,
        left: error > 0.05,
        right: error < -0.05,
        ..Keys::default()
    }
}

/// Tries some of the buttons with the mouse, and then the menu.
fn press(world: &mut World, time: f32, presses: &Presses, paused: f32) {
    let pause = (paused..paused + 0.1).contains(&time);
    world.resource_mut::<Input>().set_key(KeyCode::KeyP, pause);
    let now = (presses.iter()).find(|(at, _)| (*at..at + 0.2).contains(&time));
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
