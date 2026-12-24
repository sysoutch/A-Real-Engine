//! The mouse and fingers: pressing, sliding, dragging and scrolling.

use real_engine::prelude::*;

use crate::components::*;
use crate::controls::*;
use crate::input::{above, activate, is_button, is_slider, By, UiEvent, UiState};
use crate::layout::{Area, Scrolled};
use crate::theme::UiStyle;
use crate::{popup, typing};

/// How far a finger moves, in pixels of a page, before it scrolls.
const DRAG: f32 = 8.0;
/// The size that fingers can hit, in the same.
const FINGER: f32 = 44.0;
/// How far one step of the wheel goes, in units.
const WHEEL: f32 = 90.0;
/// How long two clicks may take to count as one double click.
const DOUBLE: f32 = 0.4;

/// What the mouse or a finger does after it came down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Doing {
    Press,
    Slide,
    /// It could still become scrolling.
    Undecided,
    Scroll,
    /// Drags the bar of something that scrolls, this far from its start.
    Bar(Entity, f32),
    /// Drags a window, this far from its corner.
    Move(Entity, Vec2),
    /// Selects letters.
    Select,
}

#[derive(Debug, Clone)]
pub(crate) struct Held {
    /// The finger, or nothing for the mouse.
    pub id: Option<u64>,
    pub control: Option<Entity>,
    pub at: Vec2,
    start: Vec2,
    doing: Doing,
    scroll: Option<Entity>,
    /// How fast it goes, in pixels per second.
    speed: f32,
    /// What it is on now.
    pub over: Option<Entity>,
    /// Goes on even when a window opens.
    pub stays: bool,
}

impl Held {
    /// Whether what it holds looks pressed.
    pub fn presses(&self, area: Option<Area>) -> bool {
        match self.doing {
            Doing::Slide => true,
            Doing::Press | Doing::Undecided => {
                self.over == self.control || area.is_some_and(|area| area.contains(self.at))
            }
            _ => false,
        }
    }

    pub fn drags_bar(&self, entity: Entity) -> bool {
        matches!(self.doing, Doing::Bar(bar, _) if bar == entity)
            || (self.doing == Doing::Scroll && self.scroll == Some(entity))
    }
}

impl UiState {
    pub(crate) fn held_or_hovered(&self) -> Option<Entity> {
        self.hovered.or(self.rested)
    }

    /// The index and the entity of what a click at this place is for.
    fn hit(&self, at: Vec2) -> Option<(usize, Entity)> {
        let usable = self.usable();
        let hit = usable.iter().rposition(|one| one.solid && one.is_at(at))?;
        Some((hit, usable[hit].entity))
    }

    pub(crate) fn scrolled(&self, entity: Entity) -> Option<Scrolled> {
        self.scrolled
            .iter()
            .find(|one| one.entity == entity)
            .copied()
    }
}

/// A picture inside a button is part of the button.
fn control_of(world: &World, hit: Option<Entity>) -> Option<Entity> {
    above(world, hit?).find(|entity| is_button(world, *entity) || is_slider(world, *entity))
}

/// The closest thing around that can scroll.
fn scroll_of(world: &World, state: &UiState, hit: Option<Entity>) -> Option<Entity> {
    above(world, hit?).find(|one| state.scrolled(*one).is_some_and(|one| one.most > 0.0))
}

/// The ready-made part next to a finger, because fingers are not exact.
fn near_control(world: &World, state: &UiState, at: Vec2, least: usize) -> Option<Entity> {
    let reach = FINGER * world.resource::<WindowState>().scale_factor;
    let usable = state.usable().iter().enumerate().skip(least);
    let near = usable.filter_map(|(_, placed)| {
        let entity = placed.entity;
        let control = is_button(world, entity) || is_slider(world, entity);
        if placed.shade || !control || world.get::<UiStyle>(entity).is_none() {
            return None;
        }
        let grow = ((reach - placed.area.size) * 0.5).max(Vec2::ZERO);
        let area = Area {
            min: placed.area.min - grow,
            size: placed.area.size + grow * 2.0,
        };
        let seen = placed.clip.is_none_or(|clip| clip.contains(at));
        (seen && area.contains(at)).then(|| (placed.area.distance(at), entity))
    });
    let nearest = near.min_by(|a, b| a.0.total_cmp(&b.0));
    nearest.map(|(_, entity)| entity)
}

fn units(world: &World) -> f32 {
    let window = world.resource::<WindowState>();
    window.width.min(window.height).max(1) as f32 / crate::UNITS
}

/// Moves a slider to where the mouse or a finger is.
fn slide(world: &mut World, state: &mut UiState, entity: Entity, at: Vec2) {
    let scale = units(world);
    let Some(area) = state.area(entity).filter(|_| is_slider(world, entity)) else {
        return;
    };
    let element = world.get::<UiElement>(entity).copied().unwrap_or_default();
    let Some(mut bar) = world.get_mut::<UiBar>(entity) else {
        return;
    };
    let padding = element.padding.x * scale;
    let width = (area.size.x - padding * 2.0).max(1.0);
    let value = ((at.x - area.min.x - padding) / width).clamp(0.0, 1.0);
    if value != bar.value {
        bar.value = value;
        state.events.push(UiEvent::Changed(entity, value));
    }
}

/// The mouse or a finger came down. Returns whether it did on the interface.
fn down(world: &mut World, state: &mut UiState, id: Option<u64>, at: Vec2) -> bool {
    state.focused = None;
    state.by_keys = false;
    state.gliding = None;
    let found = state.hit(at);
    if let Some((popup, _)) = state.popup {
        // Next to an open list, a click only closes it.
        if !found.is_some_and(|(_, hit)| above(world, hit).any(|one| one == popup)) {
            popup::close(world, state);
            return true;
        }
    }
    let hit = found.map(|(_, hit)| hit);
    let mut control = control_of(world, hit);
    if control.is_none() && id.is_some() {
        let least = found.map_or(0, |(index, _)| index);
        control = near_control(world, state, at, least);
    }
    if state.writing().is_some_and(|field| Some(field) != control) {
        state.editing = None;
    }
    if hit.is_none() && control.is_none() {
        return false;
    }
    let mut held = Held {
        id,
        control,
        at,
        start: at,
        doing: Doing::Press,
        scroll: scroll_of(world, state, hit),
        speed: 0.0,
        over: control,
        stays: false,
    };
    let bar = state.scrolled.iter().find(|one| {
        let near = one.thumb.is_some_and(|thumb| {
            let grow = if id.is_some() { 14.0 } else { 5.0 } * units(world);
            thumb.distance(at) <= grow
        });
        let usable = hit.is_some_and(|hit| above(world, hit).any(|above| above == one.entity));
        near && usable
    });
    let slider = control.filter(|control| is_slider(world, *control));
    if let (Some(bar), None) = (bar, slider) {
        let axis = axis(bar.direction);
        let start = bar.thumb.map_or(0.0, |thumb| thumb.min[axis]);
        held.doing = Doing::Bar(bar.entity, at[axis] - start);
        held.control = None;
        held.scroll = None;
    } else if id.is_some() && held.scroll.is_some() {
        held.doing = Doing::Undecided;
    } else if let Some(slider) = slider {
        held.doing = Doing::Slide;
        slide(world, state, slider, at);
    } else if let Some(field) = control.filter(|one| world.get::<UiField>(*one).is_some()) {
        if id.is_none() {
            held.doing = Doing::Select;
            typing::open(world, state, field, By::Pointer(at));
            state.events.push(UiEvent::Clicked(field));
            count_click(world, state, at);
        }
    } else if let (None, Some(hit)) = (control, hit) {
        let window = above(world, hit).find(|one| world.get::<UiWindow>(*one).is_some());
        let window = window.filter(|window| {
            let area = state.area(*window);
            let moves = world.get::<UiWindow>(*window).is_some_and(|one| one.moves);
            moves && area.is_some_and(|area| area.contains(at))
        });
        if let Some(window) = window {
            let corner = state.area(window).unwrap_or_default().min;
            held.doing = Doing::Move(window, at - corner);
        }
    }
    state.held.push(held);
    true
}

/// Two clicks select a word, three select everything.
fn count_click(world: &World, state: &mut UiState, at: Vec2) {
    let (since, place, count) = state.clicks;
    let quick = since < DOUBLE && (place - at).length() < DRAG * units(world).max(1.0);
    let count = if quick { count + 1 } else { 1 };
    state.clicks = (0.0, at, count);
    if count > 1 {
        typing::select_word(world, state, count > 2);
    }
}

/// It moved, or stays where it is.
fn hold(world: &mut World, state: &mut UiState, index: usize, at: Vec2, delta: f32) {
    let mut held = state.held[index].clone();
    let moved = at - held.at;
    held.at = at;
    let under = state.hit(at).map(|(_, hit)| hit);
    held.over = control_of(world, under);
    if held.over.is_none() && held.id.is_some() {
        held.over = near_control(world, state, at, 0);
    }
    if held.doing == Doing::Undecided {
        let way = (at - held.start).abs();
        let scale = world.resource::<WindowState>().scale_factor;
        let scroll = held.scroll.and_then(|scroll| state.scrolled(scroll));
        if let Some(scroll) = scroll.filter(|_| way.max_element() > DRAG * scale) {
            let along = axis(scroll.direction);
            let slider = held.control.filter(|one| is_slider(world, *one));
            if way[along] >= way[1 - along] || slider.is_none() {
                held.doing = Doing::Scroll;
                held.control = None;
            } else {
                held.doing = Doing::Slide;
            }
        }
    }
    match held.doing {
        Doing::Slide => {
            if let Some(control) = held.control {
                slide(world, state, control, at);
            }
        }
        Doing::Scroll => {
            if let Some(scroll) = held.scroll.and_then(|scroll| state.scrolled(scroll)) {
                let step = moved[axis(scroll.direction)];
                if delta > 0.0 {
                    let near = 1.0 - (-20.0 * delta).exp();
                    held.speed += (step / delta - held.speed) * near;
                }
                state.targets.remove(&scroll.entity);
                let step = step / units(world);
                move_to(world, &scroll, |now| now - step);
            }
        }
        Doing::Bar(entity, grip) => {
            if let Some(scroll) = state.scrolled(entity) {
                if let Some(thumb) = scroll.thumb {
                    let axis = axis(scroll.direction);
                    let room = (scroll.view.size[axis] - thumb.size[axis]).max(1.0);
                    let part = (at[axis] - grip - scroll.view.min[axis]) / room;
                    state.targets.remove(&entity);
                    let scale = units(world);
                    set_scroll(world, &scroll, part * scroll.most / scale, scale);
                }
            }
        }
        Doing::Move(window, grip) => {
            if let Some(area) = state.area(window) {
                let size = world.resource::<WindowState>();
                let screen = Vec2::new(size.width as f32, size.height as f32);
                let most = (screen - area.size).max(Vec2::ZERO);
                let corner = (at - grip).clamp(Vec2::ZERO, most);
                let step = (corner - area.min) / units(world);
                if let Some(mut element) = world.get_mut::<UiElement>(window) {
                    element.position += step;
                }
            }
        }
        Doing::Select => typing::select_to(state, at),
        Doing::Press | Doing::Undecided => {}
    }
    state.held[index] = held;
}

/// It was lifted.
fn up(world: &mut World, state: &mut UiState, index: usize) {
    let held = state.held.remove(index);
    match (held.doing, held.control) {
        (Doing::Press | Doing::Undecided, Some(control)) if held.over == Some(control) => {
            if is_slider(world, control) {
                slide(world, state, control, held.at);
            } else if is_button(world, control) {
                activate(world, state, control, By::Pointer(held.at));
                if world.get::<UiField>(control).is_some() {
                    count_click(world, state, held.at);
                }
            }
        }
        (Doing::Scroll, _) => {
            let speed = -held.speed / units(world);
            state.gliding = held.scroll.map(|scroll| (scroll, speed));
        }
        _ => {}
    }
}

/// Fingers. Each holds what it came down on, and one that came down on the
/// interface does not act as the mouse.
pub(crate) fn fingers(world: &mut World, state: &mut UiState, delta: f32) {
    state.clicks.0 += delta;
    let fingers = world.resource::<Input>().fingers().to_vec();
    for finger in &fingers {
        let id = Some(finger.id);
        if finger.began && !finger.taken && down(world, state, id, finger.at - finger.moved) {
            world.resource_mut::<Input>().take_finger(finger.id);
        }
        let Some(index) = state.held.iter().position(|held| held.id == id) else {
            continue;
        };
        hold(world, state, index, finger.at, delta);
        if finger.lifted {
            up(world, state, index);
        }
    }
    let is_down = |id| fingers.iter().any(|finger| finger.id == id);
    state.held.retain(|held| held.id.is_none_or(is_down));
}

pub(crate) fn mouse(world: &mut World, state: &mut UiState, delta: f32) {
    let left = MouseButton::Left;
    let input = world.resource::<Input>();
    let (pressed, released) = (input.mouse_pressed(left), input.mouse_released(left));
    let (at, held, touch) = (input.cursor, input.mouse(left), input.touch);
    let locked = world.resource::<WindowState>().cursor_locked;
    let points = !(locked || touch);
    let index = |state: &UiState| state.held.iter().position(|held| held.id.is_none());

    if at != state.cursor {
        state.cursor = at;
        state.focused = None;
        state.by_keys = false;
    }
    if pressed {
        if let Some(index) = index(state) {
            state.held.remove(index);
        }
        match points {
            true => {
                down(world, state, None, at);
            }
            false => state.focused = None,
        }
    }
    if let Some(now) = index(state) {
        hold(world, state, now, at, delta);
        if released {
            up(world, state, now);
        } else if !held {
            state.held.remove(now);
        }
    }

    let hit = state.hit(at).filter(|_| points).map(|(_, hit)| hit);
    state.over = hit.is_some();
    state.hovered = control_of(world, hit);
    state.rested = hit;
    state.scroll_at = scroll_of(world, state, hit);
    state.scroll_hovered = state.scroll_at;
    state.pressed = index(state).and_then(|index| state.held[index].control);
}

pub(crate) fn axis(direction: Direction) -> usize {
    match direction {
        Direction::Down => 1,
        Direction::Right => 0,
    }
}

fn set_scroll(world: &mut World, scroll: &Scrolled, position: f32, scale: f32) {
    let position = position.clamp(0.0, scroll.most / scale);
    if let Some(mut scrolls) = world.get_mut::<UiScroll>(scroll.entity) {
        if scrolls.position != position {
            scrolls.position = position;
        }
    }
}

fn move_to(world: &mut World, scroll: &Scrolled, to: impl Fn(f32) -> f32) {
    let now = world.get::<UiScroll>(scroll.entity);
    let now = now.map_or(0.0, |scroll| scroll.position);
    set_scroll(world, scroll, to(now), units(world));
}

/// Where something is scrolled to, or on its way.
pub(crate) fn target(world: &World, state: &UiState, entity: Entity) -> f32 {
    let now = world.get::<UiScroll>(entity);
    let now = now.map_or(0.0, |scroll| scroll.position);
    state.targets.get(&entity).copied().unwrap_or(now)
}

/// Scrolls smoothly. Returns whether there was any way to go.
pub(crate) fn scroll_by(world: &World, state: &mut UiState, entity: Entity, by: f32) -> bool {
    let Some(scroll) = state.scrolled(entity) else {
        return false;
    };
    let now = target(world, state, entity);
    let to = (now + by).clamp(0.0, scroll.most / units(world));
    if (to - now).abs() < 0.01 {
        return false;
    }
    state.targets.insert(entity, to);
    true
}

/// The wheel, and everything that is on its way.
pub(crate) fn scroll(world: &mut World, state: &mut UiState, delta: f32) {
    // A script may ask for a place that is too far, or what is inside shrank.
    for scroll in &state.scrolled {
        move_to(world, scroll, |now| now);
    }
    let input = world.resource::<Input>();
    let (wheel, shift) = (input.scroll, input.shift());
    if wheel != Vec2::ZERO && !world.resource::<WindowState>().cursor_locked {
        // The next one around goes on where the inner one ends.
        let mut inside = state.rested;
        while let Some(entity) = scroll_of(world, state, inside) {
            let along = state.scrolled(entity).map_or(1, |one| axis(one.direction));
            let sideways = if shift { wheel.y } else { wheel.x };
            let step = match along {
                1 => wheel.y,
                _ if sideways != 0.0 => sideways,
                _ => wheel.y,
            };
            if scroll_by(world, state, entity, -step * WHEEL) {
                state.gliding = None;
                break;
            }
            inside = world.get::<ChildOf>(entity).map(ChildOf::parent);
        }
    }

    if let Some((entity, speed)) = state.gliding {
        let scroll = state.scrolled(entity);
        if let Some(scroll) = scroll.filter(|_| speed.abs() > 20.0) {
            move_to(world, &scroll, |now| now + speed * delta);
            state.gliding = Some((entity, speed * (-3.5 * delta).exp()));
        } else {
            state.gliding = None;
        }
    }

    if let Some(entity) = state.reveal.take() {
        reveal(world, state, entity);
    }
    let near = 1.0 - (-18.0 * delta).exp();
    for (entity, to) in state.targets.clone() {
        let Some(scroll) = state.scrolled(entity) else {
            state.targets.remove(&entity);
            continue;
        };
        let to = to.clamp(0.0, scroll.most / units(world));
        let now = world.get::<UiScroll>(entity);
        let now = now.map_or(0.0, |scroll| scroll.position);
        let next = match (to - now).abs() < 0.5 {
            true => {
                state.targets.remove(&entity);
                to
            }
            false => now + (to - now) * near,
        };
        set_scroll(world, &scroll, next, units(world));
    }
}

/// Scrolls until something can be seen.
fn reveal(world: &World, state: &mut UiState, entity: Entity) {
    const AROUND: f32 = 12.0;
    let Some(mut area) = state.area(entity) else {
        return;
    };
    let scale = units(world);
    let around: Vec<Entity> = above(world, entity).skip(1).collect();
    for outer in around {
        let Some(scroll) = state.scrolled(outer) else {
            continue;
        };
        let axis = axis(scroll.direction);
        let now = world.get::<UiScroll>(outer).map_or(0.0, |one| one.position);
        // Where it will be when everything has moved.
        let ahead = (target(world, state, outer) - now) * scale;
        let edge = AROUND * scale;
        let low = area.min[axis] - ahead - edge - scroll.view.min[axis];
        let high = area.max()[axis] - ahead + edge - scroll.view.max()[axis];
        let by = if low < 0.0 {
            low
        } else if high > 0.0 {
            high.min(low)
        } else {
            0.0
        };
        if by != 0.0 {
            scroll_by(world, state, outer, by / scale);
        }
        area.min[axis] -= by + ahead;
    }
}
