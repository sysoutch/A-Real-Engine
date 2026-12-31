//! What the player does with the interface, and what comes of it.

use std::collections::{HashMap, HashSet};

use real_engine::prelude::*;

use crate::components::*;
use crate::controls::*;
use crate::keys;
use crate::layout::{Area, Names, Placed, Scrolled, Written};
use crate::pointer::{self, Held};
use crate::popup;
use crate::theme::{Motion, UiLook, UiStyle};
use crate::typing::{self, Editing};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UiEvent {
    Clicked(Entity),
    /// The player moved a slider.
    Changed(Entity, f32),
    /// A switch, checkbox or tab went on or off.
    Toggled(Entity, bool),
    /// Another option was chosen, counted from 0.
    Chose(Entity, u32),
    /// The text of a field changed.
    Typed(Entity),
    /// The player ended writing with Enter.
    Submitted(Entity),
    /// A window was closed by the player.
    Closed(Entity),
}

/// The bubble that explains something, from 0 (gone) to 1 (there).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Hint {
    pub entity: Entity,
    pub shown: f32,
}

/// How full a bar looks, which follows its value.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Level {
    pub shown: f32,
    pub lost: f32,
    /// How long the lost part still waits before it goes.
    wait: f32,
}

/// An opacity on its way to another one.
#[derive(Debug, Clone, Copy)]
struct Fading {
    from: f32,
    to: f32,
    seconds: f32,
    passed: f32,
}

/// What the player does with the interface.
#[derive(Resource, Debug, Default)]
pub struct UiState {
    /// The button or slider under the mouse.
    pub hovered: Option<Entity>,
    /// The one that the mouse holds down. See `is_held` for fingers too.
    pub pressed: Option<Entity>,
    /// The one chosen with keys or a gamepad.
    pub focused: Option<Entity>,
    /// Whether the mouse is over any part of the interface, so that a click is
    /// not meant for the world behind it.
    pub over: bool,
    /// What happened this frame. Ready from `Update` on.
    pub events: Vec<UiEvent>,

    // What was arranged last.
    pub(crate) placed: Vec<Placed>,
    pub(crate) scrolled: Vec<Scrolled>,
    pub(crate) written: Vec<Written>,
    /// Only what was placed from here on can be used.
    pub(crate) blocked: usize,
    pub(crate) hidden: HashSet<Entity>,

    // What moves.
    pub(crate) motions: HashMap<Entity, Motion>,
    pub(crate) fades: HashMap<Entity, f32>,
    pub(crate) levels: HashMap<Entity, Level>,
    pub(crate) hint: Option<Hint>,
    fading: HashMap<Entity, Fading>,
    /// Where scrolled things are going, in units.
    pub(crate) targets: HashMap<Entity, f32>,
    /// What goes on by itself after a finger let go, in units per second.
    pub(crate) gliding: Option<(Entity, f32)>,

    /// The mouse and the fingers that hold something.
    pub(crate) held: Vec<Held>,
    pub(crate) cursor: Vec2,
    /// What the mouse is on, whether it can be clicked or not.
    pub(crate) rested: Option<Entity>,
    /// What the mouse can scroll, and the bar of it that it is over.
    pub(crate) scroll_at: Option<Entity>,
    pub(crate) scroll_hovered: Option<Entity>,
    /// When and where the last click was, and how many came quickly.
    pub(crate) clicks: (f32, Vec2, u32),
    /// What the player rests on, for how long.
    resting: Option<(Entity, f32)>,

    pub(crate) keys: keys::Held,
    /// Whether keys can choose anything.
    pub(crate) choices: bool,
    /// Keys or a gamepad were used last, not the mouse or a finger.
    pub(crate) by_keys: bool,
    /// Scroll until this can be seen.
    pub(crate) reveal: Option<Entity>,
    /// Open windows, with what was chosen before each.
    layers: Vec<(Entity, Option<Entity>)>,
    pub(crate) editing: Option<Editing>,
    /// An open list, and the choice it belongs to.
    pub(crate) popup: Option<(Entity, Entity)>,
}

impl UiState {
    /// Whether a window or a list is open that has to be answered first, so that
    /// nothing behind it can be used.
    pub fn is_menu_open(&self) -> bool {
        self.top_window().is_some() || self.popup.is_some()
    }

    /// Whether there is a button that keys or a gamepad can choose.
    pub fn has_choices(&self) -> bool {
        self.choices
    }

    /// Where an element was drawn, in pixels from the top left.
    pub fn area(&self, entity: Entity) -> Option<Area> {
        let mut placed = self.placed.iter();
        let placed = placed.find(|placed| placed.entity == entity && !placed.shade);
        placed.map(|placed| placed.area)
    }

    /// The topmost element at a point in pixels, whether it can be clicked or
    /// not.
    pub fn element_at(&self, point: Vec2) -> Option<Entity> {
        let mut placed = self.placed.iter().rev();
        let found = placed.find(|placed| placed.is_at(point) && !placed.shade);
        found.map(|placed| placed.entity)
    }

    /// Whether the mouse or a finger holds this button or slider down.
    pub fn is_held(&self, entity: Entity) -> bool {
        self.held.iter().any(|held| held.control == Some(entity))
    }

    /// Where the mouse or the finger is that holds a button, seen from the
    /// button's middle: to the right and up, with 1 at its edges and more
    /// outside. For sticks on a touch screen.
    pub fn held_at(&self, entity: Entity) -> Option<Vec2> {
        let mut held = self.held.iter();
        let at = held.find(|held| held.control == Some(entity))?.at;
        let area = self.area(entity)?;
        let way = (at - area.center()) / (area.size * 0.5).max(Vec2::ONE);
        Some(Vec2::new(way.x, -way.y))
    }

    /// What the mouse or the finger is on that holds a button. For pulling
    /// something onto another one.
    pub fn held_over(&self, entity: Entity) -> Option<Entity> {
        let mut held = self.held.iter();
        held.find(|held| held.control == Some(entity))?.over
    }

    pub fn clicked(&self, entity: Entity) -> bool {
        self.events.contains(&UiEvent::Clicked(entity))
    }

    /// The text field that the player writes in.
    pub fn writing(&self) -> Option<Entity> {
        self.editing.as_ref().map(|editing| editing.entity)
    }

    /// Opens a text field for the player, or closes it. Phones show their
    /// keyboard only when the player touches the field.
    pub fn write_in(&mut self, world: &mut World, field: Entity, writing: bool) {
        if writing {
            typing::open(world, self, field, By::Keys);
        } else if self.writing() == Some(field) {
            self.editing = None;
        }
    }

    /// Forgets where something was scrolling to, for a place that a game sets.
    pub fn stop_scrolling(&mut self, entity: Entity) {
        self.targets.remove(&entity);
        self.gliding = self.gliding.filter(|(moving, _)| *moving != entity);
    }

    /// Changes the opacity of an element over some time.
    pub fn fade(&mut self, world: &mut World, entity: Entity, to: f32, seconds: f32) {
        let Some(mut element) = world.get_mut::<UiElement>(entity) else {
            return;
        };
        self.fading.remove(&entity);
        if seconds <= 0.0 {
            element.opacity = to;
            return;
        }
        let fading = Fading {
            from: element.opacity,
            to,
            seconds,
            passed: 0.0,
        };
        self.fading.insert(entity, fading);
    }

    /// The part of what was arranged that can be used now.
    pub(crate) fn usable(&self) -> &[Placed] {
        let popup = self.popup.and_then(|(popup, _)| {
            let mut placed = self.placed.iter();
            placed.position(|placed| placed.entity == popup)
        });
        let first = popup.unwrap_or(self.blocked);
        self.placed.get(first..).unwrap_or_default()
    }

    /// The window that nothing behind can be used of.
    pub(crate) fn top_window(&self) -> Option<Entity> {
        let first = self.placed.get(self.blocked)?;
        first.shade.then_some(first.entity)
    }

    pub(crate) fn popup_of(&self, owner: Entity) -> Option<Entity> {
        self.popup
            .filter(|(_, of)| *of == owner)
            .map(|(popup, _)| popup)
    }

    pub(crate) fn drags_bar(&self, entity: Entity) -> bool {
        self.held.iter().any(|held| held.drags_bar(entity))
    }

    /// What a button or slider should look like now, before it gets there.
    pub(crate) fn wanted_motion(&self, world: &World, entity: Entity) -> Motion {
        let on = if let Some(toggle) = world.get::<UiToggle>(entity) {
            toggle.on
        } else if let Some(item) = world.get::<popup::Item>(entity) {
            item.chosen
        } else {
            self.writing() == Some(entity) || self.popup_of(entity).is_some()
        };
        let mut held = self.held.iter();
        let area = self.area(entity);
        let press = held.any(|held| held.control == Some(entity) && held.presses(area));
        // A choice is still chosen while its list is open.
        let focused = self.focused == Some(entity) && self.writing() != Some(entity);
        Motion {
            hover: (self.hovered == Some(entity)) as u8 as f32,
            press: press as u8 as f32,
            focus: focused as u8 as f32,
            on: on as u8 as f32,
        }
    }

    fn forget_lost(&mut self, world: &World) {
        let there = |entity: &Entity| world.get_entity(*entity).is_ok();
        for one in [
            &mut self.focused,
            &mut self.hovered,
            &mut self.reveal,
            &mut self.rested,
        ] {
            *one = one.filter(there);
        }
        self.held
            .retain(|held| held.control.as_ref().is_none_or(there));
        self.scrolled.retain(|one| there(&one.entity));
        self.targets.retain(|entity, _| there(entity));
        self.motions.retain(|entity, _| there(entity));
        self.fades.retain(|entity, _| there(entity));
        self.levels.retain(|entity, _| there(entity));
        self.fading.retain(|entity, _| there(entity));
        self.layers.retain(|(entity, _)| there(entity));
        self.gliding = self.gliding.filter(|(entity, _)| there(entity));
        self.hint = self.hint.filter(|hint| there(&hint.entity));
        self.resting = self.resting.filter(|(entity, _)| there(entity));
    }
}

/// Itself and all it is inside of, from the inside out.
pub(crate) fn above(world: &World, entity: Entity) -> impl Iterator<Item = Entity> + '_ {
    std::iter::successors(Some(entity), |&entity| {
        world.get::<ChildOf>(entity).map(ChildOf::parent)
    })
}

pub(crate) fn is_button(world: &World, entity: Entity) -> bool {
    let button = world.get::<UiButton>(entity);
    button.is_some_and(|button| button.enabled)
}

/// A slider with a [`UiButton`] can be turned off by it.
pub(crate) fn is_slider(world: &World, entity: Entity) -> bool {
    let button = world.get::<UiButton>(entity);
    world.get::<UiBar>(entity).is_some_and(|bar| bar.slider)
        && button.is_none_or(|button| button.enabled)
}

/// Switches something on or off, and the others off if only one can be on.
/// Returns what changed.
pub fn set_toggle(world: &mut World, entity: Entity, on: bool) -> Vec<(Entity, bool)> {
    let mut changed = Vec::new();
    let mut set = |world: &mut World, entity: Entity, on: bool| {
        if let Some(mut toggle) = world.get_mut::<UiToggle>(entity) {
            if toggle.on != on {
                toggle.on = on;
                changed.push((entity, on));
            }
        }
    };
    let one = world.get::<UiToggle>(entity).is_some_and(|t| t.one_of_many);
    let parent = world.get::<ChildOf>(entity).map(ChildOf::parent);
    if let Some(parent) = parent.filter(|_| one && on) {
        let all = world.get::<Children>(parent);
        let all: Vec<Entity> = all.into_iter().flat_map(|all| all.iter()).collect();
        for other in all {
            let toggle = world.get::<UiToggle>(other);
            if other != entity && toggle.is_some_and(|toggle| toggle.one_of_many) {
                set(world, other, false);
            }
        }
    }
    set(world, entity, on);
    changed
}

/// How a button was pressed.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum By {
    /// At this place.
    Pointer(Vec2),
    Keys,
    Gamepad,
}

/// Does what a button is for.
pub(crate) fn activate(world: &mut World, state: &mut UiState, entity: Entity, by: By) {
    state.events.push(UiEvent::Clicked(entity));
    if let Some(item) = world.get::<popup::Item>(entity).copied() {
        popup::choose(world, state, item.index);
        return;
    }
    if world.get::<UiField>(entity).is_some() {
        typing::open(world, state, entity, by);
    }
    if let Some(toggle) = world.get::<UiToggle>(entity) {
        // One of several goes off only when another one goes on.
        let on = !toggle.on || toggle.one_of_many;
        for (entity, on) in set_toggle(world, entity, on) {
            state.events.push(UiEvent::Toggled(entity, on));
        }
    }
    if let Some(choice) = world.get::<UiChoice>(entity) {
        if choice.list {
            popup::toggle(world, state, entity);
        } else {
            let area = state.area(entity).unwrap_or_default();
            let left = match by {
                By::Pointer(at) => at.x < area.min.x + area.size.x * 0.35,
                _ => false,
            };
            step_choice(world, state, entity, if left { -1 } else { 1 });
        }
    }
    if let Some(open) = world.get::<UiOpen>(entity).cloned() {
        if open.closes {
            let window =
                above(world, entity).find(|entity| world.get::<UiWindow>(*entity).is_some());
            if let Some(window) = window {
                close(world, state, window);
            }
        }
        if !open.opens.is_empty() {
            let names = Names::of(world, &HashSet::from([open.opens.clone()]));
            match names.closest(world, entity, &open.opens) {
                Some(found) => match world.get::<UiElement>(found).map(|e| e.visible) {
                    Some(true) => close(world, state, found),
                    Some(false) => world.get_mut::<UiElement>(found).unwrap().visible = true,
                    None => {}
                },
                None => log::warn!("a button opens \"{}\", which is not there", open.opens),
            }
        }
    }
}

/// Goes to another option, and on at the other end after the last one.
pub(crate) fn step_choice(world: &mut World, state: &mut UiState, entity: Entity, step: i32) {
    if let Some(mut choice) = world.get_mut::<UiChoice>(entity) {
        let count = choice.options.len() as i32;
        if count > 1 {
            choice.chosen = (choice.chosen as i32 + step).rem_euclid(count) as u32;
            state.events.push(UiEvent::Chose(entity, choice.chosen));
        }
    }
}

pub(crate) fn close(world: &mut World, state: &mut UiState, window: Entity) {
    if let Some(mut element) = world.get_mut::<UiElement>(window) {
        if element.visible {
            element.visible = false;
            state.events.push(UiEvent::Closed(window));
        }
    }
}

/// Keeps what was chosen with keys while windows open and close.
fn follow_windows(world: &World, state: &mut UiState) {
    let top = state.top_window();
    if state.layers.last().map(|(window, _)| *window) == top {
        return;
    }
    if let Some(at) = top.and_then(|top| state.layers.iter().position(|one| one.0 == top)) {
        let back = state.layers.get(at + 1).and_then(|(_, before)| *before);
        state.layers.truncate(at + 1);
        state.focused = back.filter(|_| state.by_keys);
    } else if let Some(top) = top {
        // One that replaces another keeps what was chosen before both.
        let mut before = state.focused;
        while let Some(&(window, chosen)) = state.layers.last() {
            if state.area(window).is_some() {
                break;
            }
            before = chosen;
            state.layers.pop();
        }
        state.layers.push((top, before));
        state.focused = None;
        if state.by_keys {
            state.focused = keys::controls(world, state).first().map(|one| one.entity);
        }
        state.held.retain(|held| held.stays);
    } else {
        let back = state.layers.first().and_then(|(_, before)| *before);
        state.layers.clear();
        state.focused = back.filter(|_| state.by_keys);
    }
}

/// What is explained after the player rests on it for a moment.
fn explain(world: &World, state: &mut UiState, delta: f32) {
    const REST: f32 = 0.5;
    const APPEAR: f32 = 0.12;
    let finger = state.held.iter().find(|held| held.id.is_some());
    let on = match finger {
        Some(finger) => finger.over,
        None if state.pressed.is_some() || state.editing.is_some() => None,
        None => state.focused.or(state.held_or_hovered()),
    };
    let on = on.filter(|_| state.popup.is_none());
    let on = on.and_then(|on| above(world, on).find(|one| world.get::<UiHint>(*one).is_some()));
    state.resting = match (on, state.resting) {
        (Some(on), Some((before, time))) if on == before => Some((on, time + delta)),
        // Going from one to the next, there is no need to wait again.
        (Some(on), _) => Some((on, if state.hint.is_some() { REST } else { 0.0 })),
        _ => None,
    };
    let rests = state.resting.filter(|(_, time)| *time >= REST);
    state.hint = match (rests, state.hint) {
        (Some((entity, _)), hint) => Some(Hint {
            entity,
            shown: (hint.map_or(0.0, |hint| hint.shown) + delta / APPEAR).min(1.0),
        }),
        (None, Some(hint)) => Some(Hint {
            shown: hint.shown - delta / APPEAR,
            ..hint
        })
        .filter(|hint| hint.shown > 0.0),
        _ => None,
    };
}

pub(crate) fn interact(world: &mut World) {
    world.resource_scope(|world, mut state: Mut<UiState>| {
        let state = &mut *state;
        state.events.clear();
        state.forget_lost(world);
        let delta = world.resource::<Time>().real_delta;
        popup::follow(world, state);
        follow_windows(world, state);
        let wrote = typing::write(world, state, delta);
        pointer::fingers(world, state, delta);
        pointer::mouse(world, state, delta);
        if !wrote {
            keys::keys(world, state, delta);
        }
        pointer::scroll(world, state, delta);
        typing::follow(world, state);
        explain(world, state, delta);
        let typing = state.editing.as_ref().is_some();
        world.resource_mut::<Input>().set_typing(typing);
    });
}

fn towards(now: f32, to: f32, step: f32) -> f32 {
    now + (to - now).clamp(-step, step)
}

/// Moves everything that takes time a little further. Tools that do not run the
/// game leave this out, and then everything is where it ends.
pub(crate) fn animate(world: &mut World) {
    world.resource_scope(|world, mut state: Mut<UiState>| {
        let state = &mut *state;
        state.forget_lost(world);
        let delta = world.resource::<Time>().real_delta;

        let mut controls = world.query_filtered::<Entity, Or<(With<UiButton>, With<UiBar>)>>();
        let controls: Vec<Entity> = controls.iter(world).collect();
        for entity in controls {
            let seconds = crate::layout::theme_of(world, entity).motion;
            let to = state.wanted_motion(world, entity);
            let Some(now) = state.motions.get_mut(&entity) else {
                state.motions.insert(entity, to);
                continue;
            };
            let step = if seconds > 0.0 { delta / seconds } else { 1.0 };
            now.hover = towards(now.hover, to.hover, step);
            // Even a quick click is seen.
            now.press = towards(now.press, to.press, if to.press > 0.0 { 1.0 } else { step });
            now.focus = towards(now.focus, to.focus, step * 2.0);
            now.on = towards(now.on, to.on, step);
        }

        let mut faded = world.query::<(Entity, &UiFade, &UiElement)>();
        for (entity, fade, element) in faded.iter(world) {
            let to = (element.visible && !state.hidden.contains(&entity)) as u8 as f32;
            let now = state.fades.entry(entity).or_insert(0.0);
            let step = match fade.seconds > 0.0 {
                true => delta / fade.seconds,
                false => 1.0,
            };
            *now = towards(*now, to, step);
        }
        let fades = |entity: &Entity| world.get::<UiFade>(*entity).is_some();
        state.fades.retain(|entity, _| fades(entity));

        state.fading.retain(|entity, fading| {
            fading.passed += delta;
            let part = (fading.passed / fading.seconds).min(1.0);
            if let Some(mut element) = world.get_mut::<UiElement>(*entity) {
                element.opacity = fading.from + (fading.to - fading.from) * part;
            }
            part < 1.0
        });

        let mut bars = world.query::<(Entity, &UiBar, &UiStyle)>();
        for (entity, bar, style) in bars.iter(world) {
            let value = bar.value.clamp(0.0, 1.0);
            let level = state.levels.entry(entity).or_insert(Level {
                shown: value,
                lost: 0.0,
                wait: 0.0,
            });
            if style.look == UiLook::Health && value < level.shown - 0.001 {
                level.lost = level.lost.max(level.shown);
                level.wait = 0.35;
            }
            let near = 1.0 - (-16.0 * delta).exp();
            level.shown += (value - level.shown) * near;
            if (level.shown - value).abs() < 0.001 {
                level.shown = value;
            }
            level.wait -= delta;
            if level.wait <= 0.0 {
                level.lost = towards(level.lost, 0.0, delta * 0.7);
                if level.lost <= level.shown {
                    level.lost = 0.0;
                }
            }
        }
    });
}
