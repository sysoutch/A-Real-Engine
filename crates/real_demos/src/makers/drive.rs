//! The car that the player drives: the numbers of its physics come from what
//! was made with the sliders.

use std::f32::consts::FRAC_PI_2;

use bevy_ecs::prelude::*;
use real_engine::prelude::*;
use real_particles::{presets, ParticleEmitter};
use real_physics::{
    CarControls, CarPhysics, CarState, CarWheels, Dimension, DrivenWheels, Physics, PhysicsFilter,
    RigidBody, Teleport, Velocity,
};
use real_runtime::TireMarks;
use real_vehicles::{Car, CarKind, Driven};

use super::controls::Wanted;
use super::sound::Noise;
use super::{scene, Doing, Maker, WAYS};

/// A car whose middle is this deep in the water is gone.
const DROWNED: f32 = -1.0;
/// Below this the water slows it down.
const WET: f32 = 0.0;
/// It also comes back after so many seconds in water that is not as deep, where
/// it may lie on its roof.
const SOAKED: f32 = 2.2;
const SLOWS: f32 = 1.6;
/// How strongly a car that flies or tips over is turned level again, and how much
/// that is slowed down, by second. Halfway over a ramp it would roll over.
const LEVELS: f32 = 26.0;
const LEVELS_SOFTLY: f32 = 5.0;
/// Seconds between two looks at where the car was safe.
const REMEMBERS: f32 = 0.5;
/// How high a car is put down.
const DROPS: f32 = 0.35;
/// How quickly it goes up when it gets another shape, in meters per second.
const HOPS: f32 = 2.2;
/// A change of speed from one picture to the next that can be heard.
const BUMP: f32 = 2.6;

/// A place on the ground, and which way the car stood there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Spot {
    pub at: Vec3,
    pub yaw: f32,
}

/// What is remembered about the car while it drives.
#[derive(Component, Debug, Clone, Copy)]
pub(super) struct Trip {
    /// The last two safe places. The older one is far enough from the danger.
    safe: [Spot; 2],
    since: f32,
    speed: Vec3,
    /// How many seconds it has been in the water.
    wet: f32,
    /// The shape that the physics has.
    car: Car,
}

/// How a car of this shape drives. Each kind has its own character, and heavy,
/// tall or loaded ones are slower.
pub(super) fn physics_of(car: &Car) -> CarPhysics {
    let usual = Car::of(car.kind);
    // Top speed, acceleration, grip, stiffness, travel, lean, drift.
    let (numbers, driven) = match car.kind {
        CarKind::Kart => ([19.0, 11.0, 2.0, 2.6, 0.09, 0.12, 0.40], DrivenWheels::Back),
        CarKind::Small => ([18.0, 9.0, 1.7, 1.5, 0.14, 0.35, 0.40], DrivenWheels::Front),
        CarKind::Sports => (
            [24.0, 13.0, 2.15, 2.2, 0.10, 0.20, 0.40],
            DrivenWheels::Back,
        ),
        CarKind::OffRoad => ([17.5, 12.0, 1.6, 1.2, 0.24, 0.40, 0.40], DrivenWheels::All),
        CarKind::Pickup => ([20.0, 8.0, 1.5, 1.3, 0.18, 0.35, 0.32], DrivenWheels::Back),
        CarKind::Van => (
            [16.5, 6.5, 1.45, 1.2, 0.16, 0.45, 0.38],
            DrivenWheels::Front,
        ),
    };
    let [top, quick, grip, stiffness, travel, lean, drift] = numbers;
    let weight = weight_of(car);
    // A tall and narrow car would fall over in the first corner.
    let slim = (car.height / car.width) / (usual.height / usual.width);
    let spoiler = car.spoiler as u8 as f32;
    CarPhysics {
        top_speed: top * car.wheels.powf(0.3) / weight.powf(0.15),
        acceleration: (quick * car.wheels.powf(-0.3) / weight.powf(0.6)).clamp(3.0, 18.0),
        braking: 17.0 / weight.powf(0.3),
        driven,
        steering: 0.6 * (usual.length / car.length).sqrt().clamp(0.8, 1.2),
        grip: grip / weight.powf(0.12),
        drift,
        downforce: 4.0 + spoiler * 3.0,
        travel: travel * car.wheels,
        stiffness: stiffness / weight.powf(0.25),
        lean: (lean / slim.max(0.6)).clamp(0.05, 0.5),
        ..CarPhysics::default()
    }
}

/// How heavy it is, compared to the usual car of its kind.
pub(super) fn weight_of(car: &Car) -> f32 {
    let usual = Car::of(car.kind);
    let room = |car: &Car| car.length * car.width * car.height;
    let loaded = car.rack && !usual.rack && car.kind != CarKind::Kart;
    room(car) / room(&usual) * if loaded { 1.15 } else { 1.0 }
}

fn tires_of(car: &Car) -> TireMarks {
    let width = if car.kind == CarKind::Kart { 0.16 } else { 0.2 };
    TireMarks {
        width: width * car.wheels,
        ..TireMarks::default()
    }
}

pub(super) fn yaw_of(rotation: Quat) -> f32 {
    let ahead = rotation * Vec3::NEG_Z;
    (-ahead.x).atan2(-ahead.z)
}

/// Gives the car to the player, and takes it back for its round.
pub(super) fn hand_over(world: &mut World) {
    let maker = world.resource::<Maker>();
    let (doing, home, car) = (maker.doing[0], maker.home, maker.car);
    let mut cars = world.query_filtered::<(Entity, &Transform, Has<CarPhysics>), With<Car>>();
    let Some((entity, place, has_physics)) = cars.iter(world).next() else {
        return;
    };
    let place = *place;
    if has_physics && (home || doing == Doing::Round) {
        world.entity_mut(entity).remove::<(
            RigidBody,
            CarPhysics,
            CarControls,
            CarState,
            CarWheels,
            TireMarks,
            Velocity,
            Driven,
            Trip,
            Presence,
        )>();
        if !home {
            // On at the nearest place of the round.
            let away = Vec2::new(place.translation.x, place.translation.z) - WAYS[0].0;
            let mut maker = world.resource_mut::<Maker>();
            maker.angles[0] = (-away.x).atan2(-away.y);
            maker.speeds[0] = 0.0;
        }
    } else if !has_physics && doing == Doing::Driven {
        let spot = Spot {
            at: place.translation,
            yaw: yaw_of(place.rotation),
        };
        world.entity_mut(entity).insert((
            RigidBody {
                ccd: true,
                ..RigidBody::dynamic()
            },
            physics_of(&car),
            tires_of(&car),
            Presence { radius: 1.5 },
            Trip {
                safe: [spot; 2],
                since: 0.0,
                speed: Vec3::ZERO,
                wet: 0.0,
                car,
            },
            Transform {
                scale: Vec3::ONE,
                ..place
            },
        ));
    }
}

type Parts<'a> = (
    Entity,
    &'a mut Transform,
    &'a mut CarPhysics,
    &'a mut CarControls,
    &'a CarState,
    &'a mut Velocity,
    &'a mut RigidBody,
    &'a mut TireMarks,
    &'a mut Trip,
);

/// Tells the car what the player wants, and brings it back from where it cannot
/// go on.
pub(super) fn drive(
    time: Res<Time>,
    wanted: Res<Wanted>,
    physics: Res<Physics>,
    mut maker: ResMut<Maker>,
    mut noise: ResMut<Noise>,
    mut commands: Commands,
    mut cars: Query<Parts>,
) {
    if time.paused {
        return;
    }
    let Some((entity, mut place, mut numbers, mut controls, state, velocity, body, marks, trip)) =
        cars.iter_mut().next()
    else {
        maker.upright &= maker.at_sea;
        return;
    };
    let (mut velocity, mut body, mut marks, mut trip) = (velocity, body, marks, trip);
    let driven = maker.doing[0] == Doing::Driven;
    *controls = match driven {
        true => CarControls {
            throttle: wanted.ahead,
            steer: wanted.right,
            handbrake: wanted.hold,
        },
        // It waits where it was left.
        false => CarControls {
            handbrake: true,
            ..Default::default()
        },
    };
    let shape = maker.car;
    if trip.car != shape {
        *numbers = physics_of(&shape);
        *marks = tires_of(&shape);
        // A lively hop says that it is another one.
        if maker.since_surprise < 0.2 || trip.car.kind != shape.kind {
            velocity.linear.y += HOPS;
        }
        trip.car = shape;
    }

    let at = place.translation;
    let is_wet = at.y < WET && scene::height(at.x, at.z) < WET;
    body.linear_damping = if is_wet { SLOWS } else { 0.0 };
    if is_wet && trip.wet == 0.0 {
        let strength = (velocity.linear.length() / 14.0).clamp(0.3, 1.0);
        noise.splash = noise.splash.max(strength);
        splash(&mut commands, at.with_y(0.05), strength, velocity.linear);
    }
    trip.wet = if is_wet { trip.wet + time.delta } else { 0.0 };
    let change = (velocity.linear - trip.speed).length();
    if change > BUMP && !is_wet {
        noise.bump = noise.bump.max(((change - BUMP) / 9.0 + 0.25).min(1.0));
    }
    trip.speed = velocity.linear;
    maker.going = velocity.linear;
    noise.car = Some((state.speed, *controls, state.sliding, state.grounded));

    let is_level = place.rotation * Vec3::Y;
    // Not one that lies there already: that is what the button is for.
    if state.grounded < 3 && is_level.y > 0.2 {
        let ahead = place.rotation * Vec3::NEG_Z;
        let right = place.rotation * Vec3::X;
        let tilt = is_level.cross(Vec3::Y);
        let spin = velocity.angular;
        // It may fly with its nose up, but not roll as much.
        for (axis, share) in [(ahead, 1.0), (right, 0.35)] {
            let pull = tilt.dot(axis) * LEVELS - spin.dot(axis) * LEVELS_SOFTLY;
            velocity.angular += axis * pull * share * time.delta;
        }
    }
    trip.since += time.delta;
    let is_safe = state.grounded == 4 && is_level.y > 0.8 && scene::is_safe(at.x, at.z);
    if trip.since > REMEMBERS && is_safe {
        trip.since = 0.0;
        let now = Spot {
            at,
            yaw: yaw_of(place.rotation),
        };
        trip.safe = [trip.safe[1], now];
    }

    let drowned = at.y < DROWNED || trip.wet > SOAKED || !at.is_finite();
    let asked = std::mem::take(&mut maker.upright);
    if !drowned && !asked {
        return;
    }
    let spot = match drowned || is_wet {
        true => trip.safe[0],
        false => Spot {
            at,
            yaw: yaw_of(place.rotation),
        },
    };
    // On top of whatever is there now, such as a crate.
    let from = spot.at + Vec3::Y * 3.0;
    let filter = PhysicsFilter::default().excluding(entity);
    let below = physics.raycast(Dimension::D3, from, Vec3::NEG_Y, 8.0, filter);
    let ground = below.map_or(spot.at.y, |hit| hit.point.y);
    place.translation = spot.at.with_y(ground + DROPS);
    place.rotation = Quat::from_rotation_y(spot.yaw);
    *velocity = Velocity::default();
    trip.speed = Vec3::ZERO;
    trip.wet = 0.0;
    if drowned {
        // Looking the same way as the car once it is back.
        maker.view.yaw = spot.yaw;
    }
    commands.entity(entity).insert(Teleport);
}

pub(super) fn splash(commands: &mut Commands, at: Vec3, strength: f32, way: Vec3) {
    let mut settings = presets::splash();
    let count = (90.0 * strength) as u32;
    settings.max_particles = count;
    settings.bursts[0].count = count;
    settings.speed = (1.5, 4.0 + strength * 3.5).into();
    settings.size = (0.07, 0.24).into();
    settings.wind = way.with_y(0.0) * 0.5;
    commands.spawn((
        ParticleEmitter::new(settings),
        Transform::from_translation(at).with_scale(Vec3::splat(1.0 + strength * 0.6)),
    ));
}

/// Where a car is that goes around by itself. It starts at the near side of its
/// round, and the ship at the far side and the other way around, so that both
/// show the sun the same side.
pub(super) fn on_round(angle: f32) -> Transform {
    let (middle, radius, _) = WAYS[0];
    let (sin, cos) = angle.sin_cos();
    let at = Vec3::new(
        middle.x - sin * radius,
        scene::GROUND + 0.05,
        middle.y - cos * radius,
    );
    Transform::from_translation(at).with_rotation(Quat::from_rotation_y(FRAC_PI_2 + angle))
}
