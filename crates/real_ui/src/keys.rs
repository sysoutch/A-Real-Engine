//! Moving through the interface with a keyboard or a gamepad.

use real_engine::prelude::*;

use crate::components::*;
use crate::controls::*;
use crate::input::{
    above, activate, close, is_button, is_slider, step_choice, By, UiEvent, UiState,
};
use crate::layout::Area;
use crate::pointer::{axis, scroll_by};
use crate::popup;
use crate::theme::{UiLook, UiStyle};

/// How long a direction is held before it repeats, and how fast it does.
const REPEAT_AFTER: f32 = 0.4;
const REPEAT_EVERY: f32 = 0.12;
/// How far one key press moves a slider.
const SLIDER_STEP: f32 = 0.05;
/// How far keys scroll text, and how fast a stick does, in units.
const SCROLL_STEP: f32 = 90.0;
const STICK_SPEED: f32 = 1100.0;

/// The direction that is held down, to the right and down.
#[derive(Debug, Default)]
pub(crate) struct Held {
    direction: (i32, i32),
    repeat_in: f32,
}

impl Held {
    /// Whether to go one step in the direction now.
    pub fn steps(&mut self, direction: (i32, i32), delta: f32) -> bool {
        if direction != self.direction {
            self.direction = direction;
            self.repeat_in = REPEAT_AFTER;
            return direction != (0, 0);
        }
        self.repeat_in -= delta;
        let again = self.repeat_in <= 0.0;
        if again {
            self.repeat_in = REPEAT_EVERY;
        }
        again && direction != (0, 0)
    }
}

pub(crate) fn held_direction(input: &Input, with_keys: bool) -> (i32, i32) {
    let axis = |keys: [KeyCode; 2], pads: [GamepadButton; 2], stick: f32| {
        let key = |index: usize| with_keys && input.key(keys[index]);
        let forward = key(1) || input.pad(pads[1]) || stick > 0.5;
        let back = key(0) || input.pad(pads[0]) || stick < -0.5;
        forward as i32 - back as i32
    };
    (
        axis(
            [KeyCode::ArrowLeft, KeyCode::ArrowRight],
            [GamepadButton::DPadLeft, GamepadButton::DPadRight],
            input.pad_axis(GamepadAxis::LeftStickX),
        ),
        axis(
            [KeyCode::ArrowUp, KeyCode::ArrowDown],
            [GamepadButton::DPadUp, GamepadButton::DPadDown],
            -input.pad_axis(GamepadAxis::LeftStickY),
        ),
    )
}

/// Something that keys can choose.
#[derive(Clone, Copy)]
pub(crate) struct Control {
    pub entity: Entity,
    pub area: Area,
    /// Not hidden by what it scrolls in.
    seen: bool,
}

pub(crate) fn controls(world: &World, state: &UiState) -> Vec<Control> {
    let usable = state.usable().iter();
    let usable = usable.filter(|placed| {
        let entity = placed.entity;
        let button = world.get::<UiButton>(entity);
        let button = button.is_none_or(|button| button.keyboard);
        !placed.shade
            && placed.solid
            && button
            && (is_button(world, entity) || is_slider(world, entity))
    });
    usable
        .map(|placed| Control {
            entity: placed.entity,
            area: placed.area,
            seen: placed.clip.is_none_or(|clip| {
                let common = clip.common(&placed.area);
                common.size.min_element() > 0.0
            }),
        })
        .collect()
}

/// The control that is best reached by going in a direction, and whether it is
/// really there: after the last one it goes on at the other end.
fn neighbor(controls: &[Control], from: Area, direction: Vec2) -> Option<(Entity, bool)> {
    let score = |area: &Area| {
        let way = area.center() - from.center();
        let along = way.dot(direction);
        (along, along + way.dot(direction.perp()).abs() * 2.0)
    };
    let ahead = controls.iter().filter(|one| score(&one.area).0 > 1.0);
    let behind = controls.iter().filter(|one| score(&one.area).0 < -1.0);
    let best = |a: &&Control, b: &&Control| score(&a.area).1.total_cmp(&score(&b.area).1);
    if let Some(found) = ahead.min_by(best) {
        return Some((found.entity, true));
    }
    behind.min_by(best).map(|found| (found.entity, false))
}

/// What scrolls with keys: around what is chosen, under the mouse, or in the
/// window on top.
fn scrolls(world: &World, state: &UiState) -> Option<Entity> {
    let can = |one: &Entity| state.scrolled(*one).is_some_and(|one| one.most > 0.0);
    let around = state.focused.and_then(|on| above(world, on).find(can));
    let in_window = || {
        let window = state.popup.map(|(popup, _)| popup).or(state.top_window())?;
        let mut all = state.scrolled.iter().rev().map(|one| one.entity);
        all.find(|one| can(one) && above(world, *one).any(|above| above == window))
    };
    around
        .or(state.scroll_at.filter(|_| !state.by_keys).filter(can))
        .or_else(in_window)
}

fn go(world: &mut World, state: &mut UiState, direction: (i32, i32)) {
    let controls = controls(world, state);
    let chosen = controls
        .iter()
        .find(|one| Some(one.entity) == state.focused);
    // One way at a time.
    let way = match direction {
        (x, 0) => Vec2::new(x as f32, 0.0),
        (_, y) => Vec2::new(0.0, y as f32),
    };
    let scroll = scrolls(world, state);
    let scroll_on = |state: &mut UiState| {
        scroll.is_some_and(|entity| {
            let along = state.scrolled(entity).map_or(1, |one| axis(one.direction));
            way[along] != 0.0 && scroll_by(world, state, entity, way[along] * SCROLL_STEP)
        })
    };
    let Some(&Control { entity, area, .. }) = chosen else {
        // Text to read comes before the buttons below it.
        let first = controls.iter().find(|one| one.seen).or(controls.first());
        if first.is_some() || !scroll_on(state) {
            state.focused = first.map(|one| one.entity);
            state.reveal = state.focused;
        }
        return;
    };
    if direction.0 != 0 {
        if is_slider(world, entity) {
            let mut bar = world.get_mut::<UiBar>(entity).expect("a slider has one");
            let change = direction.0 as f32 * SLIDER_STEP;
            let value = (bar.value + change).clamp(0.0, 1.0);
            if value != bar.value {
                bar.value = value;
                state.events.push(UiEvent::Changed(entity, value));
            }
            return;
        }
        if world
            .get::<UiChoice>(entity)
            .is_some_and(|choice| !choice.list)
        {
            step_choice(world, state, entity, direction.0);
            return;
        }
    }
    // What is in the same list comes first, even if it cannot be seen yet.
    let inside = |one: &Control| {
        scroll.is_some_and(|scroll| above(world, one.entity).any(|above| above == scroll))
    };
    let same: Vec<Control> = controls.iter().filter(|one| inside(one)).copied().collect();
    let near = match inside(&Control {
        entity,
        area,
        seen: true,
    }) {
        true => neighbor(&same, area, way).filter(|(_, ahead)| *ahead),
        false => None,
    };
    let seen: Vec<Control> = controls.iter().filter(|one| one.seen).copied().collect();
    let next = near.or_else(|| neighbor(&seen, area, way));
    if !next.is_some_and(|(_, ahead)| ahead) && scroll_on(state) {
        return;
    }
    state.focused = Some(next.map_or(entity, |(found, _)| found));
    state.reveal = state.focused;
}

/// The next one in reading order, for Tab.
pub(crate) fn next(world: &World, state: &UiState, back: bool) -> Option<Entity> {
    let controls = controls(world, state);
    let now = state.writing().or(state.focused);
    let at = controls.iter().position(|one| Some(one.entity) == now);
    let count = controls.len();
    let to = match (at, back) {
        (_, _) if count == 0 => return None,
        (Some(at), false) => (at + 1) % count,
        (Some(at), true) => (at + count - 1) % count,
        (None, false) => 0,
        (None, true) => count - 1,
    };
    Some(controls[to].entity)
}

/// Goes to the next tab.
fn turn_tabs(world: &mut World, state: &mut UiState, step: i32) {
    let is_tab = |entity: Entity| {
        let style = world.get::<UiStyle>(entity);
        style.is_some_and(|style| style.look == UiLook::Tab)
            && world
                .get::<UiToggle>(entity)
                .is_some_and(|one| one.one_of_many)
            && is_button(world, entity)
    };
    let usable = state.usable().iter();
    let tabs: Vec<Entity> = usable
        .map(|one| one.entity)
        .filter(|one| is_tab(*one))
        .collect();
    // The innermost ones, if there are several rows of tabs.
    let Some(row) = tabs.last().map(|tab| world.get::<ChildOf>(*tab)) else {
        return;
    };
    let row: Vec<Entity> = tabs
        .into_iter()
        .filter(|tab| world.get::<ChildOf>(*tab) == row)
        .collect();
    let on = |tab: &Entity| world.get::<UiToggle>(*tab).is_some_and(|tab| tab.on);
    let now = row.iter().position(on).unwrap_or(0) as i32;
    let to = row[(now + step).rem_euclid(row.len() as i32) as usize];
    activate(world, state, to, By::Gamepad);
    state.reveal = Some(to);
    // The page that it was on may be gone.
    state.focused = Some(to);
}

pub(crate) fn keys(world: &mut World, state: &mut UiState, delta: f32) {
    let all = controls(world, state);
    let there = |entity: &Entity| all.iter().any(|one| one.entity == *entity);
    state.focused = state.focused.filter(there);

    let input = world.resource::<Input>();
    let direction = held_direction(input, true);
    let pad = |button| input.pad_pressed(button);
    let key = |key| input.key_pressed(key);
    let enter = key(KeyCode::Enter) || key(KeyCode::NumpadEnter);
    let south = pad(GamepadButton::South);
    let space = key(KeyCode::Space);
    let escape = key(KeyCode::Escape) || pad(GamepadButton::East);
    let tab = key(KeyCode::Tab).then(|| input.shift());
    let turn = pad(GamepadButton::RightTrigger) as i32 - pad(GamepadButton::LeftTrigger) as i32;
    let page = key(KeyCode::PageDown) as i32 - key(KeyCode::PageUp) as i32;
    let end = key(KeyCode::End) as i32 - key(KeyCode::Home) as i32;
    let stick = -input.pad_axis(GamepadAxis::RightStickY);
    let stick_x = input.pad_axis(GamepadAxis::RightStickX);
    let menu = state.focused.is_some() || state.top_window().is_some() || state.popup.is_some();

    if escape {
        let windows = state.placed.iter().rev().filter(|one| !one.shade);
        let closes = |entity: &Entity| {
            let window = world.get::<UiWindow>(*entity);
            window.is_some_and(|window| window.escape)
                && world
                    .get::<UiElement>(*entity)
                    .is_some_and(|one| one.visible)
        };
        let window = windows.map(|one| one.entity).find(closes);
        // A window that has to be answered keeps those behind it open.
        let window = window.filter(|window| state.usable().iter().any(|one| one.entity == *window));
        let used = if state.popup.is_some() {
            popup::close(world, state);
            true
        } else if let Some(window) = window {
            close(world, state, window);
            true
        } else {
            false
        };
        if used {
            // Otherwise the same key would open the pause menu again.
            let mut input = world.resource_mut::<Input>();
            input.use_key(KeyCode::Escape);
            input.use_pad(GamepadButton::East);
            return;
        }
    }
    if direction != (0, 0) || enter || south {
        state.by_keys = true;
    }
    if state.keys.steps(direction, delta) {
        go(world, state, direction);
    }
    if let Some(back) = tab.filter(|_| menu) {
        state.by_keys = true;
        state.focused = next(world, state, back);
        state.reveal = state.focused;
    }
    if turn != 0 && menu && state.popup.is_none() {
        state.by_keys = true;
        turn_tabs(world, state, turn);
    }
    if page != 0 || end != 0 || stick != 0.0 || stick_x != 0.0 {
        if let Some(scroll) = scrolls(world, state).and_then(|one| state.scrolled(one)) {
            let along = axis(scroll.direction);
            let scale = world.resource::<WindowState>();
            let scale = scale.width.min(scale.height).max(1) as f32 / crate::UNITS;
            let tilt = if along == 1 { stick } else { stick_x };
            let by = page as f32 * scroll.view.size[along] / scale * 0.9
                + end as f32 * scroll.most / scale
                + tilt * STICK_SPEED * delta;
            scroll_by(world, state, scroll.entity, by);
        }
    }
    if enter || south || space {
        match state.focused {
            Some(entity) if is_button(world, entity) => {
                let by = if south { By::Gamepad } else { By::Keys };
                activate(world, state, entity, by);
            }
            None if enter || south => {
                let controls = controls(world, state);
                state.focused = controls.first().map(|one| one.entity);
                state.reveal = state.focused;
            }
            _ => {}
        }
    }
}
