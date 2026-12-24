use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use bevy_ecs::prelude::Resource;
use glam::Vec2;

pub use gilrs::{Axis as GamepadAxis, Button as GamepadButton};
pub use winit::event::{MouseButton, TouchPhase};
pub use winit::keyboard::KeyCode;

use winit::event::{ElementState, Ime, KeyEvent, MouseScrollDelta, WindowEvent};
use winit::keyboard::{Key, PhysicalKey};

/// Presses and releases are kept separately for frame updates and fixed steps.
/// A frame may run zero or several fixed steps, so sharing one set would make
/// fixed-update systems miss presses or see them twice.
#[derive(Debug)]
struct Buttons<T> {
    held: HashSet<T>,
    frame: Edges<T>,
    fixed: Edges<T>,
}

#[derive(Debug)]
struct Edges<T> {
    pressed: HashSet<T>,
    released: HashSet<T>,
}

impl<T> Edges<T> {
    fn new() -> Self {
        Self {
            pressed: HashSet::new(),
            released: HashSet::new(),
        }
    }

    fn clear(&mut self) {
        self.pressed.clear();
        self.released.clear();
    }
}

impl<T: Copy + Eq + Hash> Buttons<T> {
    fn new() -> Self {
        Self {
            held: HashSet::new(),
            frame: Edges::new(),
            fixed: Edges::new(),
        }
    }

    fn set(&mut self, button: T, down: bool) {
        if down {
            // Key repeat sends extra presses, which are not new ones.
            if self.held.insert(button) {
                self.frame.pressed.insert(button);
                self.fixed.pressed.insert(button);
            }
        } else if self.held.remove(&button) {
            self.frame.released.insert(button);
            self.fixed.released.insert(button);
        }
    }

    /// As if the button had never been pressed.
    fn forget(&mut self, button: T) {
        self.held.remove(&button);
        for edges in [&mut self.frame, &mut self.fixed] {
            edges.pressed.remove(&button);
            edges.released.remove(&button);
        }
    }

    fn release_all(&mut self) {
        for button in std::mem::take(&mut self.held) {
            self.frame.released.insert(button);
            self.fixed.released.insert(button);
        }
    }

    fn edges(&self, in_fixed: bool) -> &Edges<T> {
        if in_fixed {
            &self.fixed
        } else {
            &self.frame
        }
    }
}

/// A finger on a touch screen. It is listed from the frame in which it comes
/// down to the one in which it is lifted, both included.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Finger {
    /// Stays the same while the finger is down.
    pub id: u64,
    /// In physical pixels from the top left of the window.
    pub at: Vec2,
    /// How far it moved this frame.
    pub moved: Vec2,
    /// It came down this frame.
    pub began: bool,
    /// It was lifted this frame.
    pub lifted: bool,
    /// It came down on the interface, and so means nothing to the game.
    pub taken: bool,
}

/// What was typed, in order, for text fields.
#[derive(Debug, Clone, PartialEq)]
pub enum Typed {
    Text(String),
    /// A key that writes nothing. Comes again and again while it is held.
    Key {
        key: KeyCode,
        shift: bool,
        /// Ctrl, or Cmd on a Mac: for whole words.
        command: bool,
    },
    /// Ctrl, or Cmd on a Mac, together with a letter, as it is printed on the
    /// player's keyboard.
    Shortcut(char),
    /// The field of a browser has this text now, and this part is selected, in
    /// bytes. The second end is where the player goes on.
    Whole(String, usize, usize),
}

/// Keyboard, mouse, touch and gamepad state.
#[derive(Resource, Debug)]
pub struct Input {
    /// What was typed this frame.
    pub typed: Vec<Typed>,
    /// A text field is open. Keys are then only in `typed`, so that writing a
    /// name does not make the hero jump. The interface sets it.
    typing: bool,
    /// Keys that wrote something and are still held. The game never hears of
    /// them, even if the field closed because of them.
    wrote: HashSet<KeyCode>,
    shift: bool,
    control: bool,
    alt: bool,
    logo: bool,
    keys: Buttons<KeyCode>,
    mouse: Buttons<MouseButton>,
    pad: Buttons<GamepadButton>,
    axes: HashMap<GamepadAxis, f32>,
    /// Cursor position in physical pixels from the top left of the window.
    pub cursor: Vec2,
    /// Raw mouse movement this frame. Keeps working while the cursor is locked.
    pub mouse_delta: Vec2,
    /// Scroll this frame, in lines.
    pub scroll: Vec2,
    /// Whether `cursor` comes from a finger, which acts as the left mouse
    /// button. It points at nothing while the button is up.
    pub touch: bool,
    /// Fingers are the usual way to use this device, as on a phone.
    pub touch_device: bool,
    /// Leaves out false jumps of the mouse. Browsers report one now and then
    /// while the mouse is locked, and the view would snap around. Does nothing
    /// outside of browsers, where the mouse is read without such jumps.
    pub fix_mouse_jumps: bool,
    /// How far the mouse moved in the last event that counted.
    last_move: f32,
    fingers: Vec<Finger>,
    /// The one that moves the cursor.
    finger: Option<u64>,
    in_fixed: bool,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            typed: Vec::new(),
            typing: false,
            wrote: HashSet::new(),
            shift: false,
            control: false,
            alt: false,
            logo: false,
            keys: Buttons::new(),
            mouse: Buttons::new(),
            pad: Buttons::new(),
            axes: HashMap::new(),
            cursor: Vec2::ZERO,
            mouse_delta: Vec2::ZERO,
            fix_mouse_jumps: true,
            last_move: 0.0,
            scroll: Vec2::ZERO,
            touch: false,
            touch_device: cfg!(any(target_os = "android", target_os = "ios")),
            fingers: Vec::new(),
            finger: None,
            in_fixed: false,
        }
    }
}

impl Input {
    pub fn key(&self, key: KeyCode) -> bool {
        self.keys.held.contains(&key)
    }

    pub fn key_pressed(&self, key: KeyCode) -> bool {
        self.keys.edges(self.in_fixed).pressed.contains(&key)
    }

    pub fn key_released(&self, key: KeyCode) -> bool {
        self.keys.edges(self.in_fixed).released.contains(&key)
    }

    /// All keys that were pressed this frame, in no order.
    pub fn keys_pressed(&self) -> impl Iterator<Item = KeyCode> + '_ {
        self.keys.edges(self.in_fixed).pressed.iter().copied()
    }

    /// All keys that were let go this frame, in no order.
    pub fn keys_released(&self) -> impl Iterator<Item = KeyCode> + '_ {
        self.keys.edges(self.in_fixed).released.iter().copied()
    }

    pub fn mouse(&self, button: MouseButton) -> bool {
        self.mouse.held.contains(&button)
    }

    pub fn mouse_pressed(&self, button: MouseButton) -> bool {
        self.mouse.edges(self.in_fixed).pressed.contains(&button)
    }

    pub fn mouse_released(&self, button: MouseButton) -> bool {
        self.mouse.edges(self.in_fixed).released.contains(&button)
    }

    pub fn pad(&self, button: GamepadButton) -> bool {
        self.pad.held.contains(&button)
    }

    pub fn pad_pressed(&self, button: GamepadButton) -> bool {
        self.pad.edges(self.in_fixed).pressed.contains(&button)
    }

    /// Stick position in -1..1, with a small dead zone.
    pub fn pad_axis(&self, axis: GamepadAxis) -> f32 {
        let value = self.axes.get(&axis).copied().unwrap_or(0.0);
        if value.abs() < 0.12 {
            0.0
        } else {
            value
        }
    }

    /// -1, 0 or 1 from a pair of keys.
    pub fn key_axis(&self, negative: KeyCode, positive: KeyCode) -> f32 {
        self.key(positive) as i32 as f32 - self.key(negative) as i32 as f32
    }

    /// Something was done with this press, so that nothing else reacts to it.
    pub fn use_key(&mut self, key: KeyCode) {
        self.keys.frame.pressed.remove(&key);
        self.keys.fixed.pressed.remove(&key);
    }

    /// The same for a button of a gamepad.
    pub fn use_pad(&mut self, button: GamepadButton) {
        self.pad.frame.pressed.remove(&button);
        self.pad.fixed.pressed.remove(&button);
    }

    pub fn set_key(&mut self, key: KeyCode, down: bool) {
        self.keys.set(key, down);
    }

    pub fn set_mouse(&mut self, button: MouseButton, down: bool) {
        self.mouse.set(button, down);
    }

    pub fn set_pad(&mut self, button: GamepadButton, down: bool) {
        self.pad.set(button, down);
    }

    pub fn set_pad_axis(&mut self, axis: GamepadAxis, value: f32) {
        self.axes.insert(axis, value);
    }

    /// Adds one movement of the mouse as a browser reports it, unless it is a
    /// false jump. A hand speeds up over several events, a false jump comes out
    /// of nowhere. `scale` is how many pixels of the screen one of the page has.
    pub fn move_in_browser(&mut self, moved: Vec2, scale: f32) {
        // Browsers report fingers as movements of a mouse too.
        if !self.fingers.is_empty() {
            return;
        }
        let size = moved.length() / scale.max(1.0);
        if self.fix_mouse_jumps && size > 180.0 && size > self.last_move * 4.0 + 40.0 {
            return;
        }
        self.last_move = size;
        self.mouse_delta += moved;
    }

    /// Takes over keyboard and mouse changes from a window. Mouse movement for
    /// `mouse_delta` arrives separately, as a device event.
    pub fn window_event(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::Focused(false) => self.release_all(),
            WindowEvent::KeyboardInput { event, .. } => {
                let down = event.state == ElementState::Pressed;
                if let PhysicalKey::Code(key) = event.physical_key {
                    self.hold(key, down);
                    if self.typing && down {
                        self.wrote.insert(key);
                    }
                    if !self.wrote.contains(&key) {
                        self.set_key(key, down);
                    } else if !down {
                        self.wrote.remove(&key);
                    }
                }
                if down {
                    self.type_key(event);
                }
            }
            WindowEvent::Ime(Ime::Commit(text)) => self.type_text(text),
            WindowEvent::MouseInput { state, button, .. } => {
                self.set_mouse(*button, *state == ElementState::Pressed);
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = Vec2::new(position.x as f32, position.y as f32);
                self.touch = false;
            }
            WindowEvent::Touch(touch) => {
                let at = Vec2::new(touch.location.x as f32, touch.location.y as f32);
                self.set_touch(touch.id, touch.phase, at);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                self.scroll += match delta {
                    MouseScrollDelta::LineDelta(x, y) => Vec2::new(*x, *y),
                    MouseScrollDelta::PixelDelta(p) => Vec2::new(p.x as f32, p.y as f32) / 40.0,
                };
            }
            _ => {}
        }
    }

    /// Remembers the keys that change what others mean.
    fn hold(&mut self, key: KeyCode, down: bool) {
        match key {
            KeyCode::ShiftLeft | KeyCode::ShiftRight => self.shift = down,
            KeyCode::ControlLeft | KeyCode::ControlRight => self.control = down,
            KeyCode::AltLeft | KeyCode::AltRight => self.alt = down,
            KeyCode::SuperLeft | KeyCode::SuperRight => self.logo = down,
            _ => {}
        }
    }

    fn type_key(&mut self, event: &KeyEvent) {
        // AltGr is Ctrl and Alt on Windows, and writes signs such as @.
        let command = (self.control || self.logo) && !self.alt;
        if let (true, Key::Character(letter)) = (command, &event.logical_key) {
            let letter = letter
                .chars()
                .next()
                .map(|letter| letter.to_ascii_lowercase());
            self.typed.extend(letter.map(Typed::Shortcut));
            return;
        }
        match (&event.text, event.physical_key) {
            (Some(text), _) if !command && !text.chars().any(char::is_control) => {
                self.type_text(text);
            }
            // Holding the key that opened a field does not close it again.
            (
                _,
                PhysicalKey::Code(
                    KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Escape | KeyCode::Tab,
                ),
            ) if event.repeat => {}
            (_, PhysicalKey::Code(key)) => self.typed.push(Typed::Key {
                key,
                shift: self.shift,
                command,
            }),
            _ => {}
        }
    }

    /// Writes something, as if the player typed it.
    pub fn type_text(&mut self, text: &str) {
        if !text.is_empty() {
            self.typed.push(Typed::Text(text.into()));
        }
    }

    /// Whether a text field is open, which then gets the keyboard for itself.
    pub fn is_typing(&self) -> bool {
        self.typing
    }

    /// Gives the keyboard to a text field, or back to the game.
    pub fn set_typing(&mut self, typing: bool) {
        if typing && !self.typing {
            self.keys.release_all();
        }
        self.typing = typing;
    }

    /// Whether Shift is held, also while the player is typing.
    pub fn shift(&self) -> bool {
        self.shift || self.key(KeyCode::ShiftLeft) || self.key(KeyCode::ShiftRight)
    }

    /// A finger on a touch screen. The first one on the game acts as the mouse.
    pub fn set_touch(&mut self, finger: u64, phase: TouchPhase, at: Vec2) {
        self.touch = true;
        match phase {
            TouchPhase::Started => {
                self.fingers.push(Finger {
                    id: finger,
                    at,
                    moved: Vec2::ZERO,
                    began: true,
                    lifted: false,
                    taken: false,
                });
                if self.finger.is_none() {
                    self.finger = Some(finger);
                    self.set_mouse(MouseButton::Left, true);
                }
            }
            TouchPhase::Moved | TouchPhase::Ended | TouchPhase::Cancelled => {
                let mut down = self.fingers.iter_mut();
                if let Some(known) = down.find(|known| known.id == finger && !known.lifted) {
                    known.moved += at - known.at;
                    known.at = at;
                    known.lifted = phase != TouchPhase::Moved;
                }
            }
        }
        if self.finger == Some(finger) {
            self.cursor = at;
            if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                self.finger = None;
                self.set_mouse(MouseButton::Left, false);
            }
        }
    }

    /// All fingers on the touch screen.
    pub fn fingers(&self) -> &[Finger] {
        &self.fingers
    }

    /// The interface calls this for a finger that came down on it. The finger
    /// no longer acts as the mouse, so the next one on the game does.
    pub fn take_finger(&mut self, finger: u64) {
        for known in self.fingers.iter_mut().filter(|known| known.id == finger) {
            known.taken = true;
        }
        if self.finger == Some(finger) {
            self.finger = None;
        }
        // A quick tap may be over by now, and still have pressed the button.
        if self.finger.is_none() {
            self.mouse.forget(MouseButton::Left);
        }
    }

    /// How far a finger was dragged over the game this frame, in pixels, for
    /// looking around. A finger on a button does not count.
    pub fn dragged(&self) -> Vec2 {
        let free = self.fingers.iter().find(|finger| !finger.taken);
        free.map_or(Vec2::ZERO, |finger| finger.moved)
    }

    /// Releases everything. Called when the window loses focus, because the
    /// matching key-up events go to another window.
    pub fn release_all(&mut self) {
        (self.shift, self.control, self.alt, self.logo) = (false, false, false, false);
        self.wrote.clear();
        self.keys.release_all();
        self.mouse.release_all();
        self.pad.release_all();
        self.axes.clear();
        self.finger = None;
        for finger in &mut self.fingers {
            finger.lifted = true;
        }
    }

    pub(crate) fn begin_fixed(&mut self) {
        self.in_fixed = true;
    }

    pub(crate) fn end_fixed(&mut self) {
        self.in_fixed = false;
        self.keys.fixed.clear();
        self.mouse.fixed.clear();
        self.pad.fixed.clear();
    }

    pub(crate) fn end_frame(&mut self) {
        self.typed.clear();
        self.keys.frame.clear();
        self.mouse.frame.clear();
        self.pad.frame.clear();
        self.mouse_delta = Vec2::ZERO;
        self.scroll = Vec2::ZERO;
        self.fingers.retain(|finger| !finger.lifted);
        for finger in &mut self.fingers {
            finger.moved = Vec2::ZERO;
            finger.began = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn false_jumps_of_the_mouse_are_left_out() {
        let mut input = Input::default();
        input.move_in_browser(Vec2::new(5.0, 0.0), 1.0);
        input.move_in_browser(Vec2::new(-640.0, 90.0), 1.0);
        assert_eq!(input.mouse_delta, Vec2::new(5.0, 0.0));
        // A quick turn of the hand builds up, and all of it counts.
        for speed in [30.0, 90.0, 260.0, 500.0] {
            input.move_in_browser(Vec2::new(speed, 0.0), 1.0);
        }
        assert_eq!(input.mouse_delta, Vec2::new(885.0, 0.0));
        input.fix_mouse_jumps = false;
        input.end_frame();
        input.move_in_browser(Vec2::new(1.0, 0.0), 1.0);
        input.move_in_browser(Vec2::new(640.0, 0.0), 1.0);
        assert_eq!(input.mouse_delta, Vec2::new(641.0, 0.0));
    }
}
