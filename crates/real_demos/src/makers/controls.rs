//! What the player wants, from the keyboard, a gamepad, or the buttons for
//! fingers. It means the same for the car and the ship.

use bevy_ecs::prelude::*;
use real_engine::prelude::*;
use real_ui::UiState;

use super::{Doing, Maker};

/// A button that fingers hold down.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pedal {
    Left,
    Right,
    Ahead,
    Back,
    /// The handbrake of the car and the anchor of the ship.
    Hold,
}

#[derive(Resource, Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Wanted {
    /// From -1 to 1.
    pub ahead: f32,
    /// From -1, left, to 1, right.
    pub right: f32,
    pub hold: bool,
}

/// Reads the controls. WASD also start driving, and C ends it.
pub(super) fn read(
    input: Res<Input>,
    time: Res<Time>,
    state: Res<UiState>,
    pedals: Query<(Entity, &Pedal)>,
    mut maker: ResMut<Maker>,
    mut layout: ResMut<super::panel::Layout>,
    mut wanted: ResMut<Wanted>,
) {
    *wanted = Wanted::default();
    if time.paused {
        return;
    }
    let at = maker.at_sea as usize;
    if maker.doing[at] != Doing::Driven {
        let keys = [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD];
        let starts = keys.into_iter().any(|key| input.key_pressed(key))
            || input.pad_pressed(GamepadButton::RightTrigger2);
        if starts {
            maker.doing[at] = Doing::Driven;
            layout.drive(true);
        }
        return;
    }
    if input.key_pressed(KeyCode::KeyC) || input.pad_pressed(GamepadButton::West) {
        maker.doing[at] = Doing::Nothing;
        layout.drive(false);
        return;
    }
    if input.key_pressed(KeyCode::KeyR) || input.pad_pressed(GamepadButton::East) {
        maker.upright = true;
    }
    let held = |wanted: Pedal| {
        let mut all = pedals.iter();
        all.any(|(entity, pedal)| *pedal == wanted && state.is_held(entity))
    };
    let axis = |more: [KeyCode; 2], less: [KeyCode; 2], pedals: [Pedal; 2]| {
        let down = |keys: [KeyCode; 2]| keys.into_iter().any(|key| input.key(key));
        (down(more) || held(pedals[0])) as i32 as f32
            - (down(less) || held(pedals[1])) as i32 as f32
    };
    let triggers = input.pad(GamepadButton::RightTrigger2) as i32 as f32
        - input.pad(GamepadButton::LeftTrigger2) as i32 as f32;
    let ahead = axis(
        [KeyCode::KeyW, KeyCode::ArrowUp],
        [KeyCode::KeyS, KeyCode::ArrowDown],
        [Pedal::Ahead, Pedal::Back],
    );
    let right = axis(
        [KeyCode::KeyD, KeyCode::ArrowRight],
        [KeyCode::KeyA, KeyCode::ArrowLeft],
        [Pedal::Right, Pedal::Left],
    );
    *wanted = Wanted {
        ahead: (ahead + triggers).clamp(-1.0, 1.0),
        right: (right + input.pad_axis(GamepadAxis::LeftStickX)).clamp(-1.0, 1.0),
        hold: input.key(KeyCode::Space) || input.pad(GamepadButton::South) || held(Pedal::Hold),
    };
}
