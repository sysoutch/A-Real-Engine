use std::collections::{BTreeMap, HashMap, HashSet};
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

    /// Says whether that is something new.
    fn set(&mut self, button: T, down: bool) -> bool {
        if down {
            // Key repeat sends extra presses, which are not new ones.
            let new = self.held.insert(button);
            if new {
                self.frame.pressed.insert(button);
                self.fixed.pressed.insert(button);
            }
            return new;
        }
        let new = self.held.remove(&button);
        if new {
            self.frame.released.insert(button);
            self.fixed.released.insert(button);
        }
        new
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

/// Something that a keyboard, mouse or gamepad reported. Gamepads have a number each.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Key(KeyCode, bool),
    Mouse(MouseButton, bool),
    Pad(u32, GamepadButton, bool),
    PadAxis(u32, GamepadAxis, f32),
    /// How far a button is pressed, from 0 to 1, for triggers.
    PadPressure(u32, GamepadButton, f32),
    /// With its name.
    PadJoined(u32, String),
    PadLeft(u32),
    /// The window is no longer in front, so nothing is held any more.
    AllReleased,
}

impl Change {
    /// Whether this says anew what `other` said about a control, so that only this counts.
    fn replaces(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Key(key, _), Self::Key(other, _)) => key == other,
            (Self::Mouse(button, _), Self::Mouse(other, _)) => button == other,
            (Self::Pad(pad, button, _), Self::Pad(from, other, _)) => {
                (pad, button) == (from, other)
            }
            (Self::PadAxis(pad, axis, _), Self::PadAxis(from, other, _)) => {
                (pad, axis) == (from, other)
            }
            (Self::PadPressure(pad, button, _), Self::PadPressure(from, other, _)) => {
                (pad, button) == (from, other)
            }
            (
                Self::PadJoined(pad, _) | Self::PadLeft(pad),
                Self::Pad(from, ..)
                | Self::PadAxis(from, ..)
                | Self::PadPressure(from, ..)
                | Self::PadJoined(from, _),
            ) => pad == from,
            (Self::AllReleased, other) => !matches!(other, Self::PadJoined(..)),
            _ => false,
        }
    }

    /// Whether a control rests after this, as it does before anything happens.
    fn is_rest(&self) -> bool {
        match self {
            Self::Key(_, down) | Self::Mouse(_, down) | Self::Pad(_, _, down) => !down,
            Self::PadAxis(_, _, value) | Self::PadPressure(_, _, value) => *value == 0.0,
            Self::PadJoined(..) => false,
            Self::PadLeft(_) | Self::AllReleased => true,
        }
    }
}

/// Which gamepad it is when nobody says so, as in tests.
const SOME_PAD: u32 = 0;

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
    /// What happened since [`Self::take_changes`], in order. Until someone asks, only
    /// what is held and plugged in, which stays as short as there are controls.
    changes: Vec<Change>,
    asked: bool,
    /// Buttons that each gamepad holds.
    pads: BTreeMap<u32, HashSet<GamepadButton>>,
    /// See [`Self::capture`].
    captured: bool,
    /// See [`Self::used`].
    used: Vec<Change>,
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
            changes: Vec::new(),
            asked: false,
            pads: BTreeMap::new(),
            captured: false,
            used: Vec::new(),
        }
    }
}

impl Input {
    /// What keyboard, mouse and gamepads reported since the last call, in order. The
    /// first call gives what is held and plugged in by then.
    pub fn take_changes(&mut self) -> Vec<Change> {
        self.asked = true;
        std::mem::take(&mut self.changes)
    }

    fn note(&mut self, change: Change) {
        if !self.asked {
            self.changes.retain(|known| !change.replaces(known));
            if change.is_rest() {
                return;
            }
        }
        self.changes.push(change);
    }

    /// Hides keys and buttons from everyone else, while the game waits for the one
    /// that the player wants to use for something.
    pub fn capture(&mut self, captured: bool) {
        self.captured = captured;
    }

    /// Whether a fixed step runs now.
    pub fn is_in_fixed(&self) -> bool {
        self.in_fixed
    }

    pub fn key(&self, key: KeyCode) -> bool {
        !self.captured && self.keys.held.contains(&key)
    }

    pub fn key_pressed(&self, key: KeyCode) -> bool {
        !self.captured && self.keys.edges(self.in_fixed).pressed.contains(&key)
    }

    pub fn key_released(&self, key: KeyCode) -> bool {
        self.keys.edges(self.in_fixed).released.contains(&key)
    }

    /// All keys that were pressed this frame, in no order.
    pub fn keys_pressed(&self) -> impl Iterator<Item = KeyCode> + '_ {
        let pressed = self.keys.edges(self.in_fixed).pressed.iter().copied();
        pressed.filter(|_| !self.captured)
    }

    /// All keys that were let go this frame, in no order.
    pub fn keys_released(&self) -> impl Iterator<Item = KeyCode> + '_ {
        self.keys.edges(self.in_fixed).released.iter().copied()
    }

    pub fn mouse(&self, button: MouseButton) -> bool {
        !self.captured && self.mouse.held.contains(&button)
    }

    pub fn mouse_pressed(&self, button: MouseButton) -> bool {
        !self.captured && self.mouse.edges(self.in_fixed).pressed.contains(&button)
    }

    pub fn mouse_released(&self, button: MouseButton) -> bool {
        self.mouse.edges(self.in_fixed).released.contains(&button)
    }

    pub fn pad(&self, button: GamepadButton) -> bool {
        !self.captured && self.pad.held.contains(&button)
    }

    pub fn pad_pressed(&self, button: GamepadButton) -> bool {
        !self.captured && self.pad.edges(self.in_fixed).pressed.contains(&button)
    }

    /// Stick position in -1..1, with a small dead zone.
    pub fn pad_axis(&self, axis: GamepadAxis) -> f32 {
        let value = self.axes.get(&axis).copied().unwrap_or(0.0);
        if self.captured || value.abs() < 0.12 {
            0.0
        } else {
            value
        }
    }

    /// -1, 0 or 1 from a pair of keys.
    pub fn key_axis(&self, negative: KeyCode, positive: KeyCode) -> f32 {
        self.key(positive) as i32 as f32 - self.key(negative) as i32 as f32
    }

    /// Keys and buttons of gamepads that something was done with in this picture.
    pub fn used(&self) -> &[Change] {
        &self.used
    }

    /// Something was done with this press, so that nothing else reacts to it.
    pub fn use_key(&mut self, key: KeyCode) {
        self.used.push(Change::Key(key, true));
        self.keys.frame.pressed.remove(&key);
        self.keys.fixed.pressed.remove(&key);
    }

    /// The same for a button of a gamepad.
    pub fn use_pad(&mut self, button: GamepadButton) {
        self.used.push(Change::Pad(SOME_PAD, button, true));
        self.pad.frame.pressed.remove(&button);
        self.pad.fixed.pressed.remove(&button);
    }

    pub fn set_key(&mut self, key: KeyCode, down: bool) {
        if self.keys.set(key, down) {
            self.note(Change::Key(key, down));
        }
    }

    pub fn set_mouse(&mut self, button: MouseButton, down: bool) {
        if self.mouse.set(button, down) {
            self.note(Change::Mouse(button, down));
        }
    }

    pub fn set_pad(&mut self, button: GamepadButton, down: bool) {
        self.set_pad_of(SOME_PAD, button, down);
    }

    pub fn set_pad_axis(&mut self, axis: GamepadAxis, value: f32) {
        self.set_pad_axis_of(SOME_PAD, axis, value);
    }

    /// A button of one of several gamepads.
    pub fn set_pad_of(&mut self, pad: u32, button: GamepadButton, down: bool) {
        let held = self.pads.entry(pad).or_default();
        let new = match down {
            true => held.insert(button),
            false => held.remove(&button),
        };
        if new {
            self.note(Change::Pad(pad, button, down));
        }
        // Another one may still hold the same button.
        let down = self.pads.values().any(|held| held.contains(&button));
        self.pad.set(button, down);
    }

    /// A stick or trigger of one of several gamepads.
    pub fn set_pad_axis_of(&mut self, pad: u32, axis: GamepadAxis, value: f32) {
        self.axes.insert(axis, value);
        self.note(Change::PadAxis(pad, axis, value));
    }

    /// How far a button of a gamepad is pressed, from 0 to 1.
    pub fn set_pad_pressure(&mut self, pad: u32, button: GamepadButton, amount: f32) {
        self.note(Change::PadPressure(pad, button, amount));
    }

    pub fn add_pad(&mut self, pad: u32, name: &str) {
        self.pads.entry(pad).or_default();
        self.note(Change::PadJoined(pad, name.into()));
    }

    /// The gamepad is gone, and with it everything that it held.
    pub fn remove_pad(&mut self, pad: u32) {
        for button in self.pads.remove(&pad).unwrap_or_default() {
            let down = self.pads.values().any(|held| held.contains(&button));
            self.pad.set(button, down);
        }
        self.axes.clear();
        self.note(Change::PadLeft(pad));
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
            for key in self.keys.held.clone() {
                self.set_key(key, false);
            }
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
                    self.mouse.set(MouseButton::Left, true);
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
                self.mouse.set(MouseButton::Left, false);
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
        self.pads.values_mut().for_each(HashSet::clear);
        self.axes.clear();
        self.note(Change::AllReleased);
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
        self.used.clear();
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
    fn a_gamepad_that_is_unplugged_lets_go_of_everything() {
        let mut input = Input::default();
        input.take_changes();
        input.add_pad(3, "Pad");
        input.set_pad_of(3, GamepadButton::South, true);
        input.set_pad_of(4, GamepadButton::South, true);
        input.set_pad_axis_of(3, GamepadAxis::LeftStickX, 1.0);
        input.remove_pad(3);
        assert!(input.pad(GamepadButton::South), "the other one holds it");
        assert_eq!(input.pad_axis(GamepadAxis::LeftStickX), 0.0);
        input.remove_pad(4);
        assert!(!input.pad(GamepadButton::South));
        assert_eq!(input.take_changes().last(), Some(&Change::PadLeft(4)));
    }

    #[test]
    fn who_asks_first_hears_what_is_held_already() {
        let mut input = Input::default();
        input.add_pad(3, "Pad");
        input.set_key(KeyCode::KeyW, true);
        for down in [true, false] {
            input.set_key(KeyCode::Space, down);
        }
        for value in [0.2, 0.7] {
            input.set_pad_axis_of(3, GamepadAxis::LeftStickX, value);
        }
        let held = [
            Change::PadJoined(3, "Pad".into()),
            Change::Key(KeyCode::KeyW, true),
            Change::PadAxis(3, GamepadAxis::LeftStickX, 0.7),
        ];
        assert_eq!(input.take_changes(), held);
        input.set_key(KeyCode::KeyW, false);
        assert_eq!(input.take_changes(), [Change::Key(KeyCode::KeyW, false)]);
    }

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
