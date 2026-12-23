//! Mouse, touch, keyboard and gamepad.

use real_engine::prelude::*;

use crate::components::*;
use crate::layout::{Area, Placed};

/// How long a direction is held before it repeats, and how fast it does.
const REPEAT_AFTER: f32 = 0.4;
const REPEAT_EVERY: f32 = 0.12;
/// How far one key press moves a slider.
const SLIDER_STEP: f32 = 0.05;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UiEvent {
    Clicked(Entity),
    /// The player moved a slider.
    Changed(Entity, f32),
}

/// What the player does with the interface.
#[derive(Resource, Debug, Default)]
pub struct UiState {
    /// The button or slider under the mouse.
    pub hovered: Option<Entity>,
    /// The one that the mouse holds down. See `is_held` for fingers too.
    pub pressed: Option<Entity>,
    /// What each finger holds down, and where the finger is.
    fingers: Vec<(u64, Entity, Vec2)>,
    /// The one chosen with keys or a gamepad.
    pub focused: Option<Entity>,
    /// Whether the mouse is over any part of the interface, so that a click is
    /// not meant for the world behind it.
    pub over: bool,
    /// What happened this frame. Ready from `Update` on.
    pub events: Vec<UiEvent>,
    pub(crate) placed: Vec<Placed>,
    cursor: Vec2,
    /// Held down, to the right and down.
    direction: (i32, i32),
    repeat_in: f32,
}

impl UiState {
    /// Where an element was drawn, in pixels from the top left.
    pub fn area(&self, entity: Entity) -> Option<Area> {
        let placed = self.placed.iter().find(|placed| placed.entity == entity);
        placed.map(|placed| placed.area)
    }

    /// The topmost element at a point in pixels, whether it can be clicked or
    /// not.
    pub fn element_at(&self, point: Vec2) -> Option<Entity> {
        let mut placed = self.placed.iter().rev();
        let found = placed.find(|placed| placed.area.contains(point));
        found.map(|placed| placed.entity)
    }

    /// Whether the mouse or a finger holds this button or slider down.
    pub fn is_held(&self, entity: Entity) -> bool {
        self.pressed == Some(entity) || self.fingers.iter().any(|held| held.1 == entity)
    }

    /// Where the mouse or the finger is that holds a button, seen from the
    /// button's middle: to the right and up, with 1 at its edges and more
    /// outside. For sticks on a touch screen.
    pub fn held_at(&self, entity: Entity) -> Option<Vec2> {
        let mut fingers = self.fingers.iter();
        let finger = fingers.find(|held| held.1 == entity).map(|held| held.2);
        let at = finger.or((self.pressed == Some(entity)).then_some(self.cursor))?;
        let area = self.area(entity)?;
        let way = (at - area.center()) / (area.size * 0.5).max(Vec2::ONE);
        Some(Vec2::new(way.x, -way.y))
    }

    pub fn clicked(&self, entity: Entity) -> bool {
        self.events.contains(&UiEvent::Clicked(entity))
    }
}

fn held_direction(input: &Input) -> (i32, i32) {
    let axis = |keys: [KeyCode; 2], pads: [GamepadButton; 2], stick: f32| {
        let forward = input.key(keys[1]) || input.pad(pads[1]) || stick > 0.5;
        let back = input.key(keys[0]) || input.pad(pads[0]) || stick < -0.5;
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

/// The control that is best reached by going in a direction. Goes on at the
/// other end after the last one.
fn neighbor(controls: &[(Entity, Area)], from: Area, direction: Vec2) -> Option<Entity> {
    let score = |area: &Area| {
        let way = area.center() - from.center();
        let along = way.dot(direction);
        (along, along + way.dot(direction.perp()).abs() * 2.0)
    };
    let ahead = controls.iter().filter(|(_, area)| score(area).0 > 1.0);
    let behind = controls.iter().filter(|(_, area)| score(area).0 < -1.0);
    let best = |a: &&(Entity, Area), b: &&(Entity, Area)| score(&a.1).1.total_cmp(&score(&b.1).1);
    let found = ahead.min_by(best).or_else(|| behind.min_by(best));
    found.map(|(entity, _)| *entity)
}

/// Moves a slider to where the mouse or a finger is.
fn slide(state: &mut UiState, bars: &mut Bars, window: &WindowState, entity: Entity, at: Vec2) {
    let area = state.area(entity);
    let (Ok((mut bar, element)), Some(area)) = (bars.get_mut(entity), area) else {
        return;
    };
    if bar.slider {
        let scale = window.width.min(window.height) as f32 / crate::UNITS;
        let padding = element.padding.x * scale;
        let width = (area.size.x - padding * 2.0).max(1.0);
        let value = ((at.x - area.min.x - padding) / width).clamp(0.0, 1.0);
        if value != bar.value {
            bar.value = value;
            state.events.push(UiEvent::Changed(entity, value));
        }
    }
}

type Bars<'w, 's> = Query<'w, 's, (&'static mut UiBar, &'static UiElement)>;

pub(crate) fn interact(
    mut state: ResMut<UiState>,
    mut input: ResMut<Input>,
    window: Res<WindowState>,
    time: Res<Time>,
    buttons: Query<&UiButton>,
    mut bars: Bars,
    parents: Query<&ChildOf>,
) {
    let state = &mut *state;
    state.events.clear();
    let is_button = |entity| buttons.get(entity).is_ok_and(|button| button.enabled);

    let hit_at = |state: &UiState, at: Vec2| {
        let mut placed = state.placed.iter().rev();
        let hit = placed.find(|placed| placed.solid && placed.area.contains(at));
        hit.map(|placed| placed.entity)
    };
    // A picture inside a button is part of the button.
    let control_of = |hit: Option<Entity>, bars: &Bars| {
        let mut control = hit;
        while let Some(entity) = control {
            if is_button(entity) || bars.get(entity).is_ok_and(|(bar, _)| bar.slider) {
                break;
            }
            control = parents.get(entity).ok().map(ChildOf::parent);
        }
        control
    };

    // Fingers. Each holds what it came down on, and one that came down on the
    // interface does not act as the mouse.
    for finger in input.fingers().to_vec() {
        if finger.began && !finger.taken {
            if let Some(hit) = hit_at(state, finger.at) {
                input.take_finger(finger.id);
                state.focused = None;
                if let Some(control) = control_of(Some(hit), &bars) {
                    state.fingers.push((finger.id, control, finger.at));
                }
            }
        }
        let held = state.fingers.iter().position(|held| held.0 == finger.id);
        let Some(index) = held else { continue };
        state.fingers[index].2 = finger.at;
        let control = state.fingers[index].1;
        slide(state, &mut bars, &window, control, finger.at);
        if finger.lifted {
            state.fingers.remove(index);
            let over = control_of(hit_at(state, finger.at), &bars);
            if over == Some(control) && is_button(control) {
                state.events.push(UiEvent::Clicked(control));
            }
        }
    }
    let down = input.fingers();
    let is_down = |id| down.iter().any(|finger| finger.id == id);
    state.fingers.retain(|held| is_down(held.0));

    // Mouse.
    let left = MouseButton::Left;
    let (pressed, released) = (input.mouse_pressed(left), input.mouse_released(left));
    let at = input.cursor;
    let hit = match window.cursor_locked || input.touch {
        true => None,
        false => hit_at(state, at),
    };
    state.over = hit.is_some();
    let control = control_of(hit, &bars);
    if at != state.cursor || pressed {
        state.cursor = at;
        state.focused = None;
    }
    state.hovered = control;
    if pressed {
        state.pressed = control;
    }
    if let Some(entity) = state.pressed {
        slide(state, &mut bars, &window, entity, at);
        if released && control == Some(entity) && is_button(entity) {
            state.events.push(UiEvent::Clicked(entity));
        }
    }
    if !input.mouse(left) {
        state.pressed = None;
    }

    // Keyboard and gamepad.
    let controls: Vec<(Entity, Area)> = state
        .placed
        .iter()
        .filter(|placed| {
            let button = buttons.get(placed.entity);
            button.is_ok_and(|button| button.enabled && button.keyboard)
                || bars.get(placed.entity).is_ok_and(|(bar, _)| bar.slider)
        })
        .map(|placed| (placed.entity, placed.area))
        .collect();
    let mut chosen = controls.iter();
    let focused = chosen.find(|(entity, _)| Some(*entity) == state.focused);
    state.focused = focused.map(|(entity, _)| *entity);

    let direction = held_direction(&input);
    let step = if direction != state.direction {
        state.direction = direction;
        state.repeat_in = REPEAT_AFTER;
        true
    } else {
        state.repeat_in -= time.real_delta;
        let again = state.repeat_in <= 0.0;
        if again {
            state.repeat_in = REPEAT_EVERY;
        }
        again
    };
    let first = controls.first().map(|(entity, _)| *entity);
    if step && direction != (0, 0) {
        match focused {
            None => state.focused = first,
            Some(&(entity, area)) => match bars.get_mut(entity) {
                Ok((mut bar, _)) if bar.slider && direction.0 != 0 => {
                    let change = direction.0 as f32 * SLIDER_STEP;
                    let value = (bar.value + change).clamp(0.0, 1.0);
                    if value != bar.value {
                        bar.value = value;
                        state.events.push(UiEvent::Changed(entity, value));
                    }
                }
                _ => {
                    // One way at a time.
                    let way = match direction {
                        (x, 0) => Vec2::new(x as f32, 0.0),
                        (_, y) => Vec2::new(0.0, y as f32),
                    };
                    state.focused = neighbor(&controls, area, way).or(Some(entity));
                }
            },
        }
    }
    let confirm = input.key_pressed(KeyCode::Enter)
        || input.key_pressed(KeyCode::NumpadEnter)
        || input.pad_pressed(GamepadButton::South);
    match focused {
        Some(&(entity, _)) if confirm || input.key_pressed(KeyCode::Space) => {
            if is_button(entity) {
                state.events.push(UiEvent::Clicked(entity));
            }
        }
        None if confirm => state.focused = first,
        _ => {}
    }
}
