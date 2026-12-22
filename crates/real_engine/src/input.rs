use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use bevy_ecs::prelude::Resource;
use glam::Vec2;

pub use gilrs::{Axis as GamepadAxis, Button as GamepadButton};
pub use winit::event::{MouseButton, TouchPhase};
pub use winit::keyboard::KeyCode;

use winit::event::{ElementState, MouseScrollDelta, WindowEvent};
use winit::keyboard::PhysicalKey;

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

/// Keyboard, mouse and gamepad state.
#[derive(Resource, Debug)]
pub struct Input {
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
    /// The one that moves the cursor.
    finger: Option<u64>,
    in_fixed: bool,
}

impl Default for Input {
    fn default() -> Self {
        Self {
            keys: Buttons::new(),
            mouse: Buttons::new(),
            pad: Buttons::new(),
            axes: HashMap::new(),
            cursor: Vec2::ZERO,
            mouse_delta: Vec2::ZERO,
            scroll: Vec2::ZERO,
            touch: false,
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

    /// Takes over keyboard and mouse changes from a window. Mouse movement for
    /// `mouse_delta` arrives separately, as a device event.
    pub fn window_event(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::Focused(false) => self.release_all(),
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(key) = event.physical_key {
                    self.set_key(key, event.state == ElementState::Pressed);
                }
            }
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

    /// A finger on a touch screen. The first one acts as the mouse.
    pub fn set_touch(&mut self, finger: u64, phase: TouchPhase, at: Vec2) {
        if phase == TouchPhase::Started && self.finger.is_none() {
            self.finger = Some(finger);
        }
        if self.finger != Some(finger) {
            return;
        }
        self.touch = true;
        self.cursor = at;
        match phase {
            TouchPhase::Started => self.set_mouse(MouseButton::Left, true),
            TouchPhase::Moved => {}
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.finger = None;
                self.set_mouse(MouseButton::Left, false);
            }
        }
    }

    /// Releases everything. Called when the window loses focus, because the
    /// matching key-up events go to another window.
    pub fn release_all(&mut self) {
        self.keys.release_all();
        self.mouse.release_all();
        self.pad.release_all();
        self.axes.clear();
        self.finger = None;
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
        self.keys.frame.clear();
        self.mouse.frame.clear();
        self.pad.frame.clear();
        self.mouse_delta = Vec2::ZERO;
        self.scroll = Vec2::ZERO;
    }
}
