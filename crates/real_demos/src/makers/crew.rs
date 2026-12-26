//! Who drives: someone in the seat of an open car, and someone at the wheel of
//! the ship. Their hands hold on to it and follow when it turns.

use bevy_ecs::prelude::*;
use real_animation::AnimationPlayer;
use real_engine::prelude::*;
use real_props::{Figure, Hair, Hat};
use real_runtime::{Limbs, Reach};
use real_vehicles::{Car, CarKind, Ship, VehiclePart};

/// How tall the driver of a usual kart is, and how high the hips are of someone
/// that tall.
const DRIVER: (f32, f32) = (1.32, 0.42);
/// Larger and smaller karts get another driver, up to this.
const DRIVER_SIZES: (f32, f32) = (0.6, 1.5);
/// Where the hands are on the rim of the steering wheel.
const ON_RIM: Vec3 = Vec3::new(0.13, 0.03, 0.02);

/// How tall someone is on a usual ship, and where the hands are on its wheel.
const SAILOR: f32 = 1.8;
const ON_HELM: Vec3 = Vec3::new(0.33, 0.24, 0.03);
/// The object that the hands hold on the ship.
const HELM: &str = "Helm";

/// Someone on board of a vehicle that looks like this.
#[derive(Component, PartialEq, Clone, Copy)]
pub(super) enum Aboard {
    Kart(Car),
    Ship(Ship),
}

/// Puts people into new vehicles, and takes them out of those with a roof.
pub(super) fn board(
    mut commands: Commands,
    cars: Query<(Entity, &Car)>,
    ships: Query<(Entity, &Ship)>,
    parts: Query<(Entity, &VehiclePart, &ChildOf)>,
    aboard: Query<(Entity, &Aboard)>,
) {
    let mut missing = Vec::new();
    for (entity, car) in &cars {
        if car.kind == CarKind::Kart {
            missing.push((entity, Aboard::Kart(*car)));
        }
    }
    for (entity, ship) in &ships {
        // It rocks with the hull, which is another one after every change.
        let mut hulls = parts.iter();
        let hull = hulls.find(|(_, part, parent)| {
            parent.parent() == entity && matches!(part, VehiclePart::Body)
        });
        if let Some((hull, ..)) = hull {
            missing.push((hull, Aboard::Ship(*ship)));
        }
    }
    for (person, own) in &aboard {
        match missing.iter().position(|(_, wanted)| wanted == own) {
            Some(index) => drop(missing.swap_remove(index)),
            None => commands.entity(person).despawn(),
        }
    }
    for (on, who) in missing {
        match who {
            Aboard::Kart(car) => driver(&mut commands, on, &car),
            Aboard::Ship(ship) => sailor(&mut commands, on, &ship),
        }
    }
}

fn holds(name: &str, at: Vec3) -> Limbs {
    let hand = |side: &str, sign: f32| Reach {
        part: format!("Hand {side}"),
        to: name.into(),
        at: at * Vec3::new(sign, 1.0, 1.0),
        strength: 1.0,
    };
    Limbs {
        feet: false,
        fade: 0.0,
        reach: vec![hand("left", -1.0), hand("right", 1.0)],
        ..Limbs::default()
    }
}

fn moves(clip: &str) -> AnimationPlayer {
    AnimationPlayer {
        model: "Person".into(),
        clip: clip.into(),
        ..AnimationPlayer::default()
    }
}

fn driver(commands: &mut Commands, car: Entity, shape: &Car) {
    let Some(seat) = shape.seat() else {
        return;
    };
    let usual = Car::of(CarKind::Kart);
    let size = (shape.length / usual.length).min(shape.height / usual.height);
    let size = size.clamp(DRIVER_SIZES.0, DRIVER_SIZES.1);
    let looks = Figure {
        height: DRIVER.0 * size,
        hat: Hat::Goggles,
        hat_color: shape.accent,
        shirt: shape.color,
        trousers: shape.color * 0.35,
        scarf: true,
        scarf_color: shape.accent,
        ..Figure::default()
    };
    commands.spawn((
        Name::new("Driver"),
        Aboard::Kart(*shape),
        looks,
        moves("Sit"),
        holds("Steering wheel", ON_RIM),
        Transform::from_translation(seat - Vec3::Y * DRIVER.1 * size),
        ChildOf(car),
    ));
}

fn sailor(commands: &mut Commands, hull: Entity, shape: &Ship) {
    let (stands, wheel, size) = shape.helm();
    let at = Transform::from_translation(wheel);
    commands.spawn((Name::new(HELM), at, ChildOf(hull)));
    let looks = Figure {
        height: SAILOR * size,
        hair: Hair::Tail,
        hair_color: Vec3::new(0.10, 0.045, 0.02),
        shirt: Vec3::new(0.78, 0.74, 0.64),
        vest: true,
        vest_color: shape.accent * 0.6,
        boots: true,
        ..Figure::default()
    };
    commands.spawn((
        Name::new("Sailor"),
        Aboard::Ship(*shape),
        looks,
        moves("Idle"),
        holds(HELM, ON_HELM * size),
        Transform::from_translation(stands),
        ChildOf(hull),
    ));
}
