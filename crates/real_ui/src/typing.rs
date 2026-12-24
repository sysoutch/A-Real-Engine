//! Writing in text fields.

use real_engine::input::Typed;
use real_engine::prelude::*;
use real_engine::writing::Clipboard;

use crate::components::*;
use crate::controls::*;
use crate::input::{is_button, By, UiEvent, UiState};
use crate::keys;

/// How many steps back are kept.
const STEPS: usize = 100;
/// What a gamepad goes through.
const LETTERS: &str = " ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789.,!?-_'";
const DIGITS: &str = "0123456789.-";

type Step = (String, usize, usize);

/// The field that is open.
#[derive(Debug, Clone)]
pub(crate) struct Editing {
    pub entity: Entity,
    /// The selected part, in bytes. The player goes on at `to`.
    pub from: usize,
    pub to: usize,
    /// How far the text is moved to the left, in pixels.
    pub shift: f32,
    /// Opened with a gamepad, which then goes through the letters.
    pub with_pad: bool,
    blink: f32,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// The last thing was a letter, which belongs to the same step as the next.
    writes: bool,
}

impl Editing {
    pub fn caret_shows(&self) -> bool {
        self.blink % 1.06 < 0.53
    }

    fn range(&self) -> (usize, usize) {
        (self.from.min(self.to), self.from.max(self.to))
    }

    fn go(&mut self, to: usize, select: bool) {
        self.to = to;
        if !select {
            self.from = to;
        }
        self.blink = 0.0;
        self.writes = false;
    }

    /// Remembers the text before it changes.
    fn remember(&mut self, text: &str, letter: bool) {
        if !(letter && self.writes) {
            self.undo.push((text.into(), self.from, self.to));
            if self.undo.len() > STEPS {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.writes = letter;
        self.blink = 0.0;
    }

    /// Writes something in place of what is selected.
    fn insert(&mut self, text: &mut String, new: &str, field: &UiField) {
        let (low, high) = self.range();
        let mut result = String::from(&text[..low]);
        let rest = text[high..].to_string();
        let mut count = (result.chars().count() + rest.chars().count()) as u32;
        let mut wrote = false;
        for letter in new.chars() {
            let letter = match letter {
                '\r' => continue,
                '\n' | '\t' => ' ',
                // Many keyboards for numbers have a comma there.
                ',' if field.kind == FieldKind::Number => '.',
                other if other.is_control() => continue,
                other => other,
            };
            if field.longest > 0 && count >= field.longest {
                break;
            }
            result.push(letter);
            if field.kind == FieldKind::Number && !is_number(&format!("{result}{rest}")) {
                result.pop();
                continue;
            }
            count += 1;
            wrote = true;
        }
        if !wrote && low == high {
            return;
        }
        let one = new.chars().count() == 1 && !new.contains(' ') && low == high;
        self.remember(text, one);
        let at = result.len();
        *text = result + &rest;
        (self.from, self.to) = (at, at);
    }

    /// Removes what is selected, or everything up to a place.
    fn delete(&mut self, text: &mut String, up_to: usize) {
        if self.from == self.to {
            self.from = up_to;
        }
        let (low, high) = self.range();
        if low != high {
            let before = self.to;
            self.remember(text, false);
            if let Some(step) = self.undo.last_mut() {
                (step.1, step.2) = if low == high {
                    (before, before)
                } else {
                    (low, high)
                };
            }
            text.replace_range(low..high, "");
        }
        (self.from, self.to) = (low, low);
    }

    fn back(&mut self, text: &mut String, again: bool) {
        let from = if again {
            &mut self.redo
        } else {
            &mut self.undo
        };
        let Some((old, low, high)) = from.pop() else {
            return;
        };
        let now = (std::mem::replace(text, old), self.from, self.to);
        match again {
            true => self.undo.push(now),
            false => self.redo.push(now),
        }
        (self.from, self.to) = (low, high);
        self.writes = false;
        self.blink = 0.0;
    }
}

/// Whether something is a number, or can become one.
fn is_number(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    digits.chars().all(|c| c.is_ascii_digit() || c == '.') && digits.matches('.').count() < 2
}

/// The place one letter further, or one word.
fn step(text: &str, at: usize, forward: bool, word: bool) -> usize {
    if !word {
        return match forward {
            true => text[at..].chars().next().map_or(at, |c| at + c.len_utf8()),
            false => text[..at].chars().last().map_or(at, |c| at - c.len_utf8()),
        };
    }
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    if forward {
        let rest = &text[at..];
        let after = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
        let space = rest[after..].find(is_word).unwrap_or(rest.len() - after);
        at + after + space
    } else {
        let rest = text[..at].trim_end_matches(|c| !is_word(c));
        rest.trim_end_matches(is_word).len()
    }
}

/// Lets the player write in a field.
pub(crate) fn open(world: &mut World, state: &mut UiState, entity: Entity, by: By) {
    let end = world
        .get::<UiText>(entity)
        .map_or(0, |text| text.text.len());
    if state.writing() != Some(entity) {
        state.editing = Some(Editing {
            entity,
            from: end,
            to: end,
            shift: 0.0,
            with_pad: by == By::Gamepad,
            blink: 0.0,
            undo: Vec::new(),
            redo: Vec::new(),
            writes: false,
        });
        state.reveal = Some(entity);
    }
    if let By::Pointer(at) = by {
        let place = letter_at(state, entity, at);
        let select = world.resource::<Input>().shift();
        if let (Some(place), Some(editing)) = (place, &mut state.editing) {
            editing.go(place.min(end), select);
        }
    }
}

/// The place in the text that is closest to a place on the screen.
fn letter_at(state: &UiState, entity: Entity, at: Vec2) -> Option<usize> {
    let written = state.written.iter().find(|one| one.entity == entity)?;
    let away = |x: f32| (x - at.x).abs();
    let stops = written.stops.iter();
    let nearest = stops.min_by(|a, b| away(a.1).total_cmp(&away(b.1)));
    nearest.map(|(place, _)| *place)
}

/// The mouse goes on selecting.
pub(crate) fn select_to(state: &mut UiState, at: Vec2) {
    let place = state
        .writing()
        .and_then(|field| letter_at(state, field, at));
    if state.clicks.2 > 1 {
        return;
    }
    if let (Some(place), Some(editing)) = (place, &mut state.editing) {
        if editing.to != place {
            editing.go(place, true);
        }
    }
}

pub(crate) fn select_word(world: &World, state: &mut UiState, all: bool) {
    let Some(editing) = &mut state.editing else {
        return;
    };
    let Some(text) = world.get::<UiText>(editing.entity) else {
        return;
    };
    let secret = world.get::<UiField>(editing.entity);
    let secret = secret.is_some_and(|field| field.kind == FieldKind::Secret);
    let text = &text.text;
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    (editing.from, editing.to) = if all || secret {
        (0, text.len())
    } else {
        let at = editing.to.min(text.len());
        let low = text[..at].trim_end_matches(is_word).len();
        let high = text[at..].find(|c| !is_word(c));
        (low, high.map_or(text.len(), |high| at + high))
    };
}

/// Takes over what was typed. Returns whether a field was open, so that keys
/// mean nothing else.
pub(crate) fn write(world: &mut World, state: &mut UiState, delta: f32) -> bool {
    let Some(mut editing) = state.editing.take() else {
        return false;
    };
    let entity = editing.entity;
    let field = world.get::<UiField>(entity).cloned();
    let old = world.get::<UiText>(entity).map(|text| text.text.clone());
    let (Some(field), Some(old)) = (field, old) else {
        return false;
    };
    if state.area(entity).is_none() || !is_button(world, entity) {
        return false;
    }
    let mut text = old.clone();
    // A script may have changed it.
    let fit = |at: usize| {
        let mut at = at.min(old.len());
        while !old.is_char_boundary(at) {
            at -= 1;
        }
        at
    };
    (editing.from, editing.to) = (fit(editing.from), fit(editing.to));
    editing.blink += delta;

    let secret = field.kind == FieldKind::Secret;
    let mut done = false;
    let mut submitted = false;
    let mut tab = None;
    let shift_held = world.resource::<Input>().shift();
    let typed = std::mem::take(&mut world.resource_mut::<Input>().typed);
    for typed in &typed {
        match typed {
            Typed::Text(new) => {
                editing.with_pad = false;
                editing.insert(&mut text, new, &field);
            }
            Typed::Whole(new, from, to) => {
                let mut clean = String::new();
                let mut whole = editing.clone();
                (whole.from, whole.to) = (0, 0);
                whole.insert(&mut clean, new, &field);
                if clean != text {
                    editing.remember(&text, false);
                }
                // The places are those of what the browser has.
                if clean == *new {
                    (editing.from, editing.to) = (*from, *to);
                } else {
                    let end = clean.len().min(*to);
                    let end = (0..=end).rev().find(|at| clean.is_char_boundary(*at));
                    (editing.from, editing.to) = (end.unwrap_or(0), end.unwrap_or(0));
                }
                text = clean;
                editing.blink = 0.0;
            }
            Typed::Shortcut(letter) => {
                let (low, high) = editing.range();
                let selected = text[low..high].to_string();
                match letter {
                    'a' => {
                        editing.go(0, false);
                        editing.go(text.len(), true);
                    }
                    'c' | 'x' if !selected.is_empty() && !secret => {
                        world.resource_mut::<Clipboard>().copy(&selected);
                        if *letter == 'x' {
                            editing.delete(&mut text, low);
                        }
                    }
                    'v' => {
                        let new = world.resource::<Clipboard>().paste();
                        editing.writes = false;
                        editing.insert(&mut text, &new, &field);
                        editing.writes = false;
                    }
                    'z' => editing.back(&mut text, shift_held),
                    'y' => editing.back(&mut text, true),
                    _ => {}
                }
            }
            Typed::Key {
                key,
                shift,
                command,
            } => {
                let (low, high) = editing.range();
                // Dots do not tell where words end.
                let word = |forward: bool| match (secret && *command, forward) {
                    (true, true) => text.len(),
                    (true, false) => 0,
                    _ => step(&text, editing.to, forward, *command),
                };
                match key {
                    KeyCode::ArrowLeft if low != high && !shift => editing.go(low, false),
                    KeyCode::ArrowRight if low != high && !shift => editing.go(high, false),
                    KeyCode::ArrowLeft => editing.go(word(false), *shift),
                    KeyCode::ArrowRight => editing.go(word(true), *shift),
                    KeyCode::Home | KeyCode::ArrowUp => editing.go(0, *shift),
                    KeyCode::End | KeyCode::ArrowDown => editing.go(text.len(), *shift),
                    KeyCode::Backspace => {
                        let to = word(false);
                        editing.delete(&mut text, to);
                    }
                    KeyCode::Delete => {
                        let to = word(true);
                        editing.delete(&mut text, to);
                    }
                    KeyCode::Enter | KeyCode::NumpadEnter => (done, submitted) = (true, true),
                    KeyCode::Escape => done = true,
                    KeyCode::Tab => (done, tab) = (true, Some(*shift)),
                    _ => {}
                }
            }
        }
        if done {
            break;
        }
    }

    let input = world.resource::<Input>();
    let direction = keys::held_direction(input, false);
    let pressed = |button| input.pad_pressed(button);
    let (accept, stop, remove) = (
        pressed(GamepadButton::South),
        pressed(GamepadButton::East),
        pressed(GamepadButton::West),
    );
    if direction != (0, 0) || remove {
        editing.with_pad = true;
        state.by_keys = true;
    }
    if state.keys.steps(direction, delta) {
        turn_letter(&mut editing, &mut text, &field, direction);
    }
    if remove {
        let to = step(&text, editing.to, false, false);
        editing.delete(&mut text, to);
    }
    if accept || stop {
        (done, submitted) = (true, submitted || accept);
        let mut input = world.resource_mut::<Input>();
        input.use_pad(GamepadButton::East);
        input.use_pad(GamepadButton::South);
    }

    if text != old {
        if let Some(mut now) = world.get_mut::<UiText>(entity) {
            now.text = text;
        }
        state.events.push(UiEvent::Typed(entity));
    }
    if submitted {
        state.events.push(UiEvent::Submitted(entity));
    }
    state.editing = Some(editing);
    if done {
        state.by_keys = true;
        state.focused = Some(entity);
        if let Some(back) = tab {
            let next = keys::next(world, state, back);
            state.editing = None;
            state.focused = next;
            state.reveal = next;
            // Forms are filled in without opening each field.
            if let Some(next) = next.filter(|one| world.get::<UiField>(*one).is_some()) {
                open(world, state, next, By::Keys);
                let end = world.get::<UiText>(next).map_or(0, |text| text.text.len());
                if let Some(editing) = &mut state.editing {
                    (editing.from, editing.to) = (0, end);
                }
            }
        }
        if tab.is_none() {
            state.editing = None;
        }
    }
    true
}

/// Writes with a gamepad: up and down change the letter before the caret, left
/// and right move, and further to the right is a new one.
fn turn_letter(editing: &mut Editing, text: &mut String, field: &UiField, way: (i32, i32)) {
    let letters: Vec<char> = match field.kind {
        FieldKind::Number => DIGITS,
        _ => LETTERS,
    }
    .chars()
    .collect();
    let first = match field.kind {
        FieldKind::Number => "0",
        _ => "A",
    };
    let at = editing.to;
    editing.go(at, false);
    match way {
        (1, _) if at == text.len() => {
            if !text.is_empty() || field.longest != 0 {
                let new = text.chars().last().map(String::from);
                editing.insert(text, new.as_deref().unwrap_or(first), field);
            } else {
                editing.insert(text, first, field);
            }
        }
        (1, _) => editing.go(step(text, at, true, false), false),
        (-1, _) => editing.go(step(text, at, false, false), false),
        (_, down) => {
            let Some(now) = text[..at].chars().last() else {
                editing.insert(text, first, field);
                return;
            };
            let count = letters.len() as i32;
            let mut index = letters.iter().position(|c| *c == now).unwrap_or(0) as i32;
            // Not every sign fits everywhere in a number.
            for _ in 0..count {
                index = (index + down).rem_euclid(count);
                let mut new = text.clone();
                let new_letter = letters[index as usize].to_string();
                new.replace_range(at - now.len_utf8()..at, &new_letter);
                if field.kind != FieldKind::Number || is_number(&new) {
                    editing.remember(text, true);
                    *text = new;
                    let to = at - now.len_utf8() + new_letter.len();
                    (editing.from, editing.to) = (to, to);
                    return;
                }
            }
        }
    }
}

/// Closes the field when it is gone.
pub(crate) fn follow(world: &World, state: &mut UiState) {
    if let Some(field) = state.writing() {
        let there = state.area(field).is_some() && is_button(world, field);
        if !there {
            state.editing = None;
        }
    }
}
