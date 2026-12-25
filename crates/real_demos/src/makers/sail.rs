//! The ship that the player steers. It is slow to get going and slow to stop,
//! leans in bends, and slides along whatever is in its way.

use std::f32::consts::FRAC_PI_2;

use bevy_ecs::prelude::*;
use real_engine::prelude::*;
use real_particles::{presets, ParticleEmitter};
use real_vehicles::Ship;

use super::controls::Wanted;
use super::drive::{splash, yaw_of};
use super::sound::Noise;
use super::{scene, Doing, Maker, WAYS};

/// Meters per second for each root of a meter of length: long ships are faster.
const FAST: f32 = 1.75;
/// The part of its speed that a ship has without any sail, and going back.
const BARE: f32 = 0.3;
const BACKWARDS: f32 = 0.25;
/// A ship of this length is the usual one.
const USUAL: f32 = 18.0;
/// Speed that it gains by second, loses with nothing done, and with the anchor.
const GAINS: f32 = 1.5;
const GLIDES: f32 = 0.45;
const ANCHOR: f32 = 4.5;
/// How far it turns by second at full speed, and how slowly the rudder follows.
const TURNS: f32 = 0.5;
const RUDDER: f32 = 1.8;
/// How far it leans in a bend.
const LEANS: f32 = 0.34;
/// How deep a hull is, as a part of its length.
const DEEP: f32 = 0.06;
/// The slope of the ground under water, see `scene::height`.
const SLOPE: f32 = 0.24;
/// The wind turns ships around that go further from the middle than this.
const SEA: (Vec2, f32) = (Vec2::new(0.0, -20.0), 185.0);

/// How the ship goes that the player steers.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Sailing {
    pub speed: f32,
    heading: f32,
    rudder: f32,
    lean: f32,
    /// Runs along something right now.
    touches: bool,
}

/// Water that the bow throws to the side.
#[derive(Component)]
pub(super) struct Spray(f32);

/// How fast a ship of this shape is, in meters per second.
pub(super) fn top_speed(ship: &Ship) -> f32 {
    let sails = BARE + (1.0 - BARE) * ship.sails;
    let masts = 0.85 + 0.075 * ship.masts as f32;
    let wide = (0.32 * ship.length / ship.width).clamp(0.8, 1.2).sqrt();
    let loaded = 1.0 - 0.012 * ship.cannons as f32;
    FAST * ship.length.sqrt() * sails * masts * wide * loaded
}

/// Gives the ship to the player, and takes it back for its round.
pub(super) fn hand_over(world: &mut World) {
    let maker = world.resource::<Maker>();
    let (doing, home, ship) = (maker.doing[1], maker.home, maker.ship);
    let mut ships = world.query_filtered::<(Entity, &Transform, Has<Sailing>), With<Ship>>();
    let Some((entity, place, sails)) = ships.iter(world).next() else {
        return;
    };
    let place = *place;
    if sails && (home || doing == Doing::Round) {
        world.entity_mut(entity).remove::<Sailing>();
        let mut sprays = world.query_filtered::<Entity, With<Spray>>();
        for spray in sprays.iter(world).collect::<Vec<_>>() {
            world.despawn(spray);
        }
        if !home {
            let away = Vec2::new(place.translation.x, place.translation.z) - WAYS[1].0;
            let mut maker = world.resource_mut::<Maker>();
            maker.angles[1] = (-away.x).atan2(away.y);
            maker.speeds[1] = 0.0;
        }
    } else if !sails && doing == Doing::Driven {
        let heading = yaw_of(place.rotation);
        let speed = world.resource::<Maker>().speeds[1] * WAYS[1].2;
        world.entity_mut(entity).insert(Sailing {
            speed,
            heading,
            ..Default::default()
        });
        for side in [-1.0, 1.0] {
            let mut settings = presets::splash();
            settings.bursts.clear();
            (settings.looping, settings.despawn_when_finished) = (true, false);
            settings.duration = 1.0;
            settings.max_particles = 160;
            settings.speed = (0.8, 2.6).into();
            settings.size = (0.08, 0.26).into();
            let place = bow(&ship, side);
            let spray = (Spray(side), ParticleEmitter::new(settings), place);
            world.spawn((spray, ChildOf(entity)));
        }
    }
}

/// Where the hull cuts the water, on one side.
fn bow(ship: &Ship, side: f32) -> Transform {
    let at = Vec3::new(side * ship.width * 0.24, 0.1, -ship.length * 0.40);
    Transform::from_translation(at).with_rotation(Quat::from_rotation_z(-side * 0.7))
}

/// How far the hull is in the ground or in something else at some place, and
/// which way leads out.
fn stuck(at: Vec2, deep: f32) -> Option<(Vec2, f32)> {
    let height = |x: f32, z: f32| scene::height(x, z);
    let over = height(at.x, at.y) + deep;
    if over > 0.0 {
        let step = 0.5;
        let up = Vec2::new(
            height(at.x + step, at.y) - height(at.x - step, at.y),
            height(at.x, at.y + step) - height(at.x, at.y - step),
        );
        let out = -up.normalize_or(Vec2::NEG_Y);
        return Some((out, over / SLOPE));
    }
    let hits = scene::in_the_sea().map(|(middle, radius)| {
        let way = at - middle;
        (way.normalize_or(Vec2::Y), radius - way.length())
    });
    hits.filter(|(_, far)| *far > 0.0)
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

#[allow(clippy::type_complexity)]
pub(super) fn steer(
    time: Res<Time>,
    wanted: Res<Wanted>,
    mut maker: ResMut<Maker>,
    mut noise: ResMut<Noise>,
    mut commands: Commands,
    mut ships: Query<(&mut Transform, &mut Sailing), Without<Spray>>,
    mut sprays: Query<(&Spray, &mut Transform, &mut ParticleEmitter)>,
) {
    let dt = time.delta.min(0.1);
    if time.paused || dt <= 0.0 {
        return;
    }
    let Ok((mut place, mut sailing)) = ships.single_mut() else {
        return;
    };
    let ship = maker.ship;
    let driven = maker.doing[1] == Doing::Driven;
    let wanted = if driven { *wanted } else { Wanted::default() };
    let top = top_speed(&ship);
    let heavy = (ship.length / USUAL).sqrt();

    // The wind blows back who leaves the bay.
    let at = Vec2::new(place.translation.x, place.translation.z);
    let home = SEA.0 - at;
    let ahead = place.rotation * Vec3::NEG_Z;
    let ahead = Vec2::new(ahead.x, ahead.z).normalize_or(Vec2::NEG_Y);
    let is_out = home.length() > SEA.1 && ahead.dot(home) < home.length() * 0.7;
    let right = match is_out {
        true if ahead.perp_dot(home) >= 0.0 => 1.0,
        true => -1.0,
        false => wanted.right,
    };

    let goal = match wanted.ahead {
        ahead if ahead > 0.0 => top * ahead,
        ahead => top * BACKWARDS * ahead,
    };
    let rate = match (wanted.hold, wanted.ahead == 0.0) {
        (true, _) => ANCHOR,
        (_, true) => GLIDES,
        _ => GAINS,
    } / heavy;
    let goal = if wanted.hold { 0.0 } else { goal };
    // Slower and slower towards full speed.
    let way = goal - sailing.speed;
    let rate = rate * (way.abs() / top).clamp(0.25, 1.0).sqrt();
    sailing.speed += way.clamp(-rate * dt, rate * dt);

    sailing.rudder += (right - sailing.rudder).clamp(-RUDDER * dt, RUDDER * dt);
    let part = (sailing.speed / top.max(0.1)).clamp(-1.0, 1.0);
    // Even a slow ship turns a little, and one on its anchor quicker.
    let grips = part.signum() * part.abs().sqrt() * if wanted.hold { 1.5 } else { 1.0 };
    let spin = -sailing.rudder * grips * TURNS / heavy;
    sailing.heading += spin * dt;
    let lean = spin * part.abs() * LEANS / TURNS * heavy.min(1.2);
    sailing.lean += (-lean - sailing.lean) * (1.0 - (-dt * 1.6).exp());

    let ahead = Quat::from_rotation_y(sailing.heading) * Vec3::NEG_Z;
    let mut at = place.translation + ahead * sailing.speed * dt;
    let (long, wide) = (ship.length * 0.46, ship.width * 0.4);
    let mut push = Vec2::ZERO;
    let mut turn = 0.0;
    for (along, across) in [
        (1.0, 0.0),
        (0.5, 1.0),
        (0.5, -1.0),
        (-0.4, 1.0),
        (-0.4, -1.0),
        (-1.0, 0.0),
    ] {
        let side = ahead.cross(Vec3::Y);
        let part = ahead * long * along + side * wide * across;
        let part = Vec2::new(part.x, part.z);
        let point = Vec2::new(at.x, at.z) + part;
        if let Some((out, far)) = stuck(point, ship.length * DEEP) {
            if far > push.length() {
                push = out * far;
            }
            // Its bow is pushed aside, which turns the ship.
            turn -= part.normalize_or_zero().perp_dot(out) * far.min(1.0);
        }
    }
    let touches = push != Vec2::ZERO;
    if touches {
        let most = (sailing.speed.abs() + 2.0) * dt;
        let step = push.clamp_length_max(most);
        at += Vec3::new(step.x, 0.0, step.y);
        sailing.heading += turn.clamp(-1.0, 1.0) * dt * 0.8;
        if !sailing.touches && sailing.speed.abs() > 1.0 {
            noise.bump = (sailing.speed.abs() / 8.0).clamp(0.3, 1.0);
            let bow = at + ahead * long * sailing.speed.signum();
            splash(&mut commands, bow.with_y(0.1), 0.8, Vec3::ZERO);
        }
        sailing.speed *= (-dt * 1.4).exp();
    }
    sailing.touches = touches;
    if std::mem::take(&mut maker.upright) {
        // Off the shore, on the usual way.
        let away = Vec2::new(at.x, at.z) - WAYS[1].0;
        let free = WAYS[1].0 + away.normalize_or(Vec2::NEG_Y) * WAYS[1].1;
        at = Vec3::new(free.x, 0.0, free.y);
        (sailing.speed, sailing.lean, sailing.rudder) = (0.0, 0.0, 0.0);
    }

    place.translation = at.with_y(0.0);
    place.rotation = Quat::from_rotation_y(sailing.heading) * Quat::from_rotation_z(sailing.lean);
    maker.going = ahead * sailing.speed;
    noise.ship = Some(part.abs());
    for (spray, mut place, mut emitter) in &mut sprays {
        *place = bow(&ship, spray.0);
        emitter.settings.rate = (part.max(0.0) - 0.25).max(0.0) * 130.0;
        emitter.settings.wind = ahead * sailing.speed * 0.3;
    }
}

/// Where a ship is that goes around by itself.
pub(super) fn on_round(angle: f32) -> Transform {
    let (middle, radius, _) = WAYS[1];
    let (sin, cos) = angle.sin_cos();
    let at = Vec3::new(middle.x - sin * radius, 0.0, middle.y + cos * radius);
    Transform::from_translation(at).with_rotation(Quat::from_rotation_y(FRAC_PI_2 - angle))
}
