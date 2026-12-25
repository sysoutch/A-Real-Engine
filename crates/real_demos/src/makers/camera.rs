//! The view: it turns around a vehicle that stands or goes around by itself, and
//! stays behind one that the player drives.

use std::f32::consts::{PI, TAU};

use bevy_ecs::prelude::*;
use real_engine::prelude::*;
use real_ui::{UiElement, UiState};
use real_vehicles::Ship;

use super::{panel, scene, Maker, Vehicles};

pub(super) const FIELD_OF_VIEW: f32 = 0.8;
/// How far the camera stands to the side to see the car and the ship from the
/// front.
pub(super) const FRONT: [f32; 2] = [-0.62, -1.02];
/// How high it looks down on a vehicle.
pub(super) const DOWN: f32 = 0.24;
const DOWN_BEHIND: f32 = 0.27;
/// Seconds after which the camera goes back behind a vehicle that the player
/// looked around, and how quickly, by second.
const LOOKS: f32 = 1.4;
const GOES_BEHIND: f32 = 5.5;
/// Slower vehicles may be looked at from anywhere.
const SLOW: f32 = 1.2;
/// How much it looks where a drifting vehicle goes, from 0 to 1.
const DRIFTS: f32 = 0.45;
/// Longer ways between two pictures are jumps to another place.
const JUMP: f32 = 8.0;
/// Radians per second with the stick of a gamepad.
const STICK: f32 = 2.6;

/// What the view is like right now.
pub(super) struct View {
    /// Where the camera is, seen from the vehicle, in radians.
    pub yaw: f32,
    pub pitch: f32,
    /// Smaller is closer.
    pub zoom: f32,
    /// How fast the view still turns after it was let go.
    swing: Vec2,
    /// The visitor looked around, so the view no longer turns by itself.
    pub touched: bool,
    /// Seconds since then.
    since: f32,
    pub dragging: bool,
    pub cursor: Vec2,
    pub middle: Vec3,
    far: f32,
    /// Where the vehicle was in the last picture.
    before: Vec3,
}

impl View {
    pub fn first(at_sea: bool) -> Self {
        Self {
            yaw: FRONT[at_sea as usize],
            pitch: DOWN,
            zoom: 1.0,
            swing: Vec2::ZERO,
            touched: false,
            since: 9.0,
            dragging: false,
            cursor: Vec2::ZERO,
            middle: Vec3::ZERO,
            far: 0.0,
            before: Vec3::ZERO,
        }
    }

    /// Goes behind the vehicle, as the player drives now.
    pub fn go_behind(&mut self) {
        (self.touched, self.since, self.swing) = (false, LOOKS, Vec2::ZERO);
    }
}

/// The short way around from one angle to another.
pub(super) fn turn_to(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

/// Turns the camera around the vehicle and keeps it in the part of the picture
/// that the panel leaves free.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn look(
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
    let delta = if time.paused { 0.0 } else { time.real_delta };
    let pixels = Vec2::new(window.width as f32, window.height as f32).max(Vec2::ONE);
    let driven = maker.is_driven();
    let at_sea = maker.at_sea;
    let found = vehicles.iter().find(|(_, ship)| *ship == at_sea);
    let Some((place, _)) = found else {
        return;
    };
    let (half, up) = maker.size();
    let going = maker.going;
    let view = &mut maker.view;

    let free: Vec<_> = (input.fingers().iter())
        .filter(|finger| !finger.taken)
        .collect();
    let mut moved = Vec2::ZERO;
    let was_touched = view.touched;
    view.touched = false;
    if time.paused {
        (view.dragging, view.swing) = (false, Vec2::ZERO);
    } else if let [one, two, ..] = free[..] {
        let now = one.at.distance(two.at);
        let before = (one.at - one.moved).distance(two.at - two.moved);
        if now > 1.0 && before > 1.0 {
            view.zoom *= before / now;
        }
        view.touched = true;
    } else if input.touch {
        moved = input.dragged();
        view.dragging = free.iter().any(|finger| !finger.lifted);
    } else {
        if input.mouse_pressed(MouseButton::Left) {
            view.dragging = !state.over;
        } else if view.dragging {
            moved = input.cursor - view.cursor;
        }
        view.dragging &= input.mouse(MouseButton::Left);
    }
    view.cursor = input.cursor;
    if !time.paused && !state.over && input.scroll.y != 0.0 {
        view.zoom *= (-input.scroll.y * 0.1).exp();
        view.touched |= !driven;
    }
    view.zoom = view.zoom.clamp(0.55, 1.9);
    view.touched |= moved != Vec2::ZERO;
    let stick = Vec2::new(
        input.pad_axis(GamepadAxis::RightStickX),
        -input.pad_axis(GamepadAxis::RightStickY),
    );
    if !time.paused && stick.length() > 0.2 {
        view.yaw -= stick.x * STICK * delta;
        view.pitch += stick.y * STICK * 0.5 * delta;
        view.touched = true;
    }
    view.since = match view.touched || (view.dragging && driven) {
        true => 0.0,
        false => view.since + delta,
    };
    view.touched |= was_touched;

    let turned = moved * 3.4 / pixels.min_element();
    if view.dragging {
        // Letting go keeps the speed of the last moments.
        let speed = turned / delta.max(0.004);
        view.swing = view.swing.lerp(speed, (delta * 18.0).min(1.0));
        view.yaw -= turned.x;
        view.pitch += turned.y;
    } else {
        view.yaw -= view.swing.x * delta;
        view.pitch += view.swing.y * delta;
        view.swing *= (-delta * 5.0).exp();
        if !view.touched && !driven {
            view.yaw += delta * 0.09;
        }
    }
    if driven && view.since > LOOKS {
        // Slowly at first, so that the picture does not jump.
        let part = ((view.since - LOOKS) / 0.8).min(1.0);
        let near = 1.0 - (-delta * GOES_BEHIND * part).exp();
        let ahead = (place.rotation * Vec3::NEG_Z)
            .with_y(0.0)
            .normalize_or_zero();
        let goes = going.with_y(0.0);
        let mut way = ahead;
        if goes.length() > 4.0 && goes.dot(ahead) > 0.0 {
            way = ahead.lerp(goes.normalize(), DRIFTS);
        }
        // What stands may be looked at from anywhere.
        if goes.length() > SLOW {
            view.touched = false;
        }
        // What lies on its nose points nowhere.
        if way.length() > 0.5 && !view.touched {
            view.yaw += turn_to(view.yaw, (-way.x).atan2(-way.z)) * near;
            view.pitch += (DOWN_BEHIND - view.pitch) * near;
        }
    }
    view.pitch = view.pitch.clamp(0.02, 1.25);
    view.yaw = view.yaw.rem_euclid(TAU);

    // Where it is, and how far away it fits into the free part.
    let shown = layout.root.and_then(|root| elements.get(root).ok());
    let (low, high) = match shown.is_none_or(|root| root.visible) {
        true => layout.free,
        // For pictures without the interface.
        false => (Vec2::ZERO, Vec2::ONE),
    };
    let part = (high - low).max(Vec2::splat(0.15));
    let across = (FIELD_OF_VIEW * 0.5).tan() * Vec2::new(pixels.x / pixels.y, 1.0);
    let fits = (half / (across * part)).max_element();
    let far = match driven {
        // The road ahead matters more than the vehicle, also on narrow screens.
        true => {
            let narrow = (1.1 / (across.x * part.x / across.y)).clamp(1.0, 1.7);
            let long = half.x * if at_sea { 2.6 } else { 1.7 };
            (long + if at_sea { 10.0 } else { 3.4 }) * narrow
        }
        false => fits * 1.24 + half.x * if at_sea { 0.15 } else { 0.45 },
    };
    let far = far * view.zoom;
    // A ship is so tall that its hull would go out of the picture.
    let raised = match (driven, at_sea) {
        (true, false) => half.y * 0.9,
        (true, true) => half.y * 0.15,
        _ => 0.0,
    };
    let middle = place.translation + Vec3::Y * (up + raised);
    let step = place.translation - view.before;
    view.before = place.translation;
    if view.far == 0.0 {
        (view.middle, view.far) = (middle, far);
    } else if step.length() > JUMP {
        view.middle = middle;
    }
    // It follows a vehicle at once, but softly up and down, and glides when that
    // gets another size.
    let near = 1.0 - (-delta * 3.2).exp();
    if step.length() <= JUMP {
        let soft = if driven { 0.0 } else { step.y };
        view.middle += step.with_y(soft);
    }
    let near_up = 1.0 - (-delta * if driven { 9.0 } else { 3.2 }).exp();
    view.middle += (middle - view.middle) * Vec3::new(near, near_up, near);
    view.far += (far - view.far) * near;

    let aside = (low + high - Vec2::ONE) * across;
    // Above a panel at the bottom it is seen from higher up, over the trees.
    let above = if driven && part.y > 0.7 { 0.35 } else { 1.0 };
    let pitch = (view.pitch - aside.y * above).min(1.4);
    let turn = Quat::from_euler(EulerRot::YXZ, view.yaw, -pitch, 0.0);
    let aside = aside * view.far;
    let eye = view.middle + turn * Vec3::new(-aside.x, aside.y, view.far);
    let ground = scene::height(eye.x, eye.z).max(0.0) + 0.55;
    camera.translation = eye.with_y(eye.y.max(ground));
    camera.rotation = turn;
    let farther = if driven { 3.4 } else { 2.2 };
    environment.shadow_distance = (view.far * farther).clamp(26.0, 90.0);
}
