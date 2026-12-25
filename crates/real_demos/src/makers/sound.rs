//! What the car and the ship sound like. Everything is made from numbers and
//! repeats without a seam.

use std::f32::consts::TAU;

use bevy_ecs::prelude::*;
use real_audio::{Audio, AudioSource, Play, Sound, Synth, Wave};
use real_engine::prelude::*;
use real_physics::CarControls;
use real_vehicles::CarKind;

use super::{drive, scene, Maker, Vehicles};

const RATE: usize = 22_050;
/// How often the engine fires in a second at a pitch of 1, and how loud each
/// multiple of that is.
const FIRES: f32 = 62.0;
const OVERTONES: [f32; 10] = [0.55, 1.0, 0.5, 0.62, 0.28, 0.3, 0.16, 0.14, 0.08, 0.06];
/// Speeds, as parts of the fastest, at which the next gear begins.
const GEARS: [f32; 5] = [0.0, 0.2, 0.42, 0.7, 1.15];

/// What there is to hear in this picture.
#[derive(Resource, Default)]
pub(super) struct Noise {
    /// How fast the car is, what the driver does, how much it slides, and how
    /// many wheels are on the ground.
    pub car: Option<(f32, CarControls, f32, u8)>,
    /// How fast the ship is, compared to its fastest.
    pub ship: Option<f32>,
    /// How strong something was hit, and how much water went up.
    pub bump: f32,
    pub splash: f32,
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hum {
    Engine,
    /// Tires that slide on the road, and what flies up beside it.
    Squeal,
    Gravel,
    Water,
}

#[derive(Resource)]
pub(super) struct Hits {
    bump: Handle<Sound>,
    splash: Handle<Sound>,
}

/// Small random numbers from -1 to 1.
fn rough(count: usize, mut seed: u32) -> Vec<f32> {
    let next = |_| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    (0..count).map(next).collect()
}

/// Noise between two pitches in Hz, whose end goes over into its start.
fn hiss(low: f32, high: f32, seed: u32) -> Vec<f32> {
    let rough = rough(RATE * 2, seed);
    let part = |pitch: f32| 1.0 - (-TAU * pitch / RATE as f32).exp();
    let (low, high) = (part(low), part(high));
    let mut state = [0.0f32; 3];
    let mut heard = vec![0.0; rough.len()];
    // The second time around, the filters come from the end of the sound.
    for _ in 0..2 {
        for (value, rough) in heard.iter_mut().zip(&rough) {
            state[0] += (rough - state[0]) * high;
            state[1] += (state[0] - state[1]) * high;
            state[2] += (state[1] - state[2]) * low;
            *value = state[1] - state[2];
        }
    }
    level(heard)
}

/// As loud as a sound that plays all the time may be.
fn level(mut samples: Vec<f32>) -> Vec<f32> {
    let most = samples
        .iter()
        .fold(0.001f32, |most, one| most.max(one.abs()));
    samples.iter_mut().for_each(|one| *one *= 0.6 / most);
    samples
}

fn engine() -> Vec<f32> {
    let air = hiss(80.0, 900.0, 77);
    let sound = (0..RATE * 2).map(|index| {
        let time = index as f32 / RATE as f32;
        let hum: f32 = (OVERTONES.iter().enumerate())
            .map(|(over, loud)| {
                let turn = time * FIRES * 0.5 * (over + 1) as f32 + (over * over) as f32 * 0.21;
                (turn.fract() * TAU).sin() * loud
            })
            .sum();
        // Soft clipping makes it growl.
        (hum * 0.9).tanh() + air[index] * 0.25
    });
    level(sound.collect())
}

fn squeal() -> Vec<f32> {
    let wobbles = hiss(3.0, 24.0, 5);
    let air = hiss(900.0, 3200.0, 9);
    let mut turns = [0.0f32; 3];
    let mut sound: Vec<f32> = (0..RATE * 2)
        .map(|index| {
            let bend = 1.0 + wobbles[index] * 0.05;
            let tones: f32 = [730.0, 962.0, 1470.0]
                .iter()
                .zip(&mut turns)
                .map(|(pitch, turn)| {
                    *turn = (*turn + pitch * bend / RATE as f32).fract();
                    (*turn * TAU).sin()
                })
                .sum();
            tones * (0.22 + 0.2 * wobbles[index].abs()) + air[index] * 0.8
        })
        .collect();
    // The tones do not end where they began, so both ends fade into each other.
    let fade = RATE / 10;
    let keep = sound.len() - fade;
    for index in 0..fade {
        let part = index as f32 / fade as f32;
        sound[index] = sound[index] * part + sound[keep + index] * (1.0 - part);
    }
    sound.truncate(keep);
    level(sound)
}

pub(super) fn setup(world: &mut World) {
    let bump = Synth {
        wave: Wave::Boom,
        seconds: 0.35,
        frequency: (1500.0, 120.0),
        volume: 0.5,
        ..Synth::explosion()
    };
    let splash = Synth {
        wave: Wave::Noise,
        seconds: 0.9,
        frequency: (5200.0, 700.0),
        attack: 0.03,
        decay: 2.2,
        volume: 0.32,
        ..Synth::hit()
    };
    let hums = [
        (Hum::Engine, engine()),
        (Hum::Squeal, squeal()),
        (Hum::Gravel, hiss(250.0, 1500.0, 31)),
        (Hum::Water, hiss(120.0, 700.0, 43)),
    ];
    let mut sounds = world.resource_mut::<Assets<Sound>>();
    let hits = Hits {
        bump: sounds.add(bump.into()),
        splash: sounds.add(splash.into()),
    };
    let hums =
        hums.map(|(hum, samples)| (hum, sounds.add(Sound::from_samples(RATE as u32, &samples))));
    world.insert_resource(hits);
    for (hum, sound) in hums {
        let source = AudioSource::looping(sound)
            .with_falloff(None)
            .with_volume(0.0);
        world.spawn((hum, source));
    }
}

/// Where the engine stands within its gear, from 0 to 1.
fn turns(part: f32) -> f32 {
    let gear = GEARS.iter().rposition(|from| part >= *from).unwrap_or(0);
    let gear = gear.min(GEARS.len() - 2);
    let (from, to) = (GEARS[gear], GEARS[gear + 1]);
    let start = if gear == 0 { 0.0 } else { 0.42 };
    start + (1.0 - start) * ((part - from) / (to - from)).clamp(0.0, 1.0)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn play(
    time: Res<Time>,
    maker: Res<Maker>,
    hits: Res<Hits>,
    mut noise: ResMut<Noise>,
    mut audio: ResMut<Audio>,
    mut hums: Query<(&Hum, &mut AudioSource)>,
    vehicles: Query<(&Transform, Has<real_vehicles::Ship>), Vehicles>,
) {
    let noise = std::mem::take(&mut *noise);
    let is_driven = maker.is_driven();
    let car = noise.car.filter(|_| is_driven && !time.paused);
    let ship = noise.ship.filter(|_| is_driven && !time.paused);
    let place = vehicles.iter().find(|(_, ship)| !*ship);
    let place = place.map_or(Vec3::ZERO, |(place, _)| place.translation);
    let on_road = scene::is_road(place.x, place.z, 0.3);
    let near = 1.0 - (-time.real_delta * 9.0).exp();
    for (hum, mut source) in &mut hums {
        let (volume, pitch) = match (hum, car, ship) {
            (Hum::Engine, Some((speed, controls, ..)), _) => {
                let top = drive::physics_of(&maker.car).top_speed;
                let kind = match maker.car.kind {
                    CarKind::Kart => 1.75,
                    CarKind::Small => 1.25,
                    CarKind::Sports => 1.2,
                    CarKind::OffRoad => 0.95,
                    CarKind::Pickup => 0.88,
                    CarKind::Van => 0.85,
                };
                let deep = kind / drive::weight_of(&maker.car).powf(0.25);
                let gas = controls.throttle.abs();
                let part = turns(speed.abs() / top);
                (
                    0.16 + gas * 0.16 + part * 0.08,
                    deep * (0.7 + part * 1.25 + gas * 0.08),
                )
            }
            (Hum::Squeal, Some((speed, _, sliding, wheels)), _) if on_road && wheels > 0 => {
                let loud = ((sliding - 0.25) / 0.6).clamp(0.0, 1.0);
                (loud * 0.2, 0.85 + (speed.abs() / 30.0).min(0.4))
            }
            (Hum::Gravel, Some((speed, _, sliding, wheels)), _) if !on_road && wheels > 0 => {
                let fast = (speed.abs() / 16.0).min(1.0);
                (fast * (0.14 + sliding * 0.22), 0.8 + fast * 0.4)
            }
            (Hum::Water, _, Some(part)) => (0.06 + part * 0.3, 0.75 + part * 0.5),
            _ => (0.0, source.pitch),
        };
        source.volume += (volume - source.volume) * near;
        source.pitch += (pitch - source.pitch) * near;
    }
    for (strength, sound) in [(noise.bump, hits.bump), (noise.splash, hits.splash)] {
        if strength > 0.0 {
            let options = Play {
                volume: strength,
                pitch_variation: 0.1,
                ..Play::default()
            };
            audio.play_with(sound, options);
        }
    }
}
