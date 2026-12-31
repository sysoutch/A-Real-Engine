use std::sync::atomic::{AtomicU64, Ordering};

use real_engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::text::Font;

/// A place in a rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Anchor {
    TopLeft,
    Top,
    TopRight,
    Left,
    #[default]
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl Anchor {
    /// 0 is left and top, 1 is right and bottom.
    pub fn fraction(self) -> Vec2 {
        let x = match self {
            Self::TopLeft | Self::Left | Self::BottomLeft => 0.0,
            Self::Top | Self::Center | Self::Bottom => 0.5,
            Self::TopRight | Self::Right | Self::BottomRight => 1.0,
        };
        let y = match self {
            Self::TopLeft | Self::Top | Self::TopRight => 0.0,
            Self::Left | Self::Center | Self::Right => 0.5,
            Self::BottomLeft | Self::Bottom | Self::BottomRight => 1.0,
        };
        Vec2::new(x, y)
    }
}

/// Decides which of two elements with the same `order` is on top. Newer ones
/// are, unless a tool changes it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Created(pub u64);

impl Default for Created {
    fn default() -> Self {
        // The editor counts the objects of a scene from 0, and what a script adds goes above them.
        static NEXT: AtomicU64 = AtomicU64::new(1 << 32);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// Where something is on the screen, or inside the element it belongs to.
///
/// Lengths are in units. The shorter side of the screen always has 720 of them,
/// so everything keeps its size relative to the screen.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Created)]
#[serde(default)]
pub struct UiElement {
    /// The place in the surrounding rectangle that this one sticks to.
    pub anchor: Anchor,
    /// Distance from there, to the right and down.
    pub position: Vec2,
    /// Width and height. Zero means as large as the content, unless `fill` is
    /// used.
    pub size: Vec2,
    /// Adds this part of the surrounding size: 1 is all of it.
    pub fill: Vec2,
    /// Empty space inside the edges, left and right, top and bottom.
    pub padding: Vec2,
    pub visible: bool,
    /// Also applies to everything inside.
    pub opacity: f32,
    /// Higher ones are on top, and come later in lists.
    pub order: i32,
    /// Stays at the object it belongs to in the world, such as a name above a
    /// character.
    pub follow: bool,
}

impl Default for UiElement {
    fn default() -> Self {
        Self {
            anchor: Anchor::Center,
            position: Vec2::ZERO,
            size: Vec2::ZERO,
            fill: Vec2::ZERO,
            padding: Vec2::ZERO,
            visible: true,
            opacity: 1.0,
            order: 0,
            follow: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Direction {
    #[default]
    Down,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Align {
    Start,
    #[default]
    Center,
    End,
    /// As wide as the list.
    Stretch,
}

/// Puts the elements inside one after the other.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(UiElement)]
#[serde(default)]
pub struct UiList {
    pub direction: Direction,
    pub gap: f32,
    /// Across the direction.
    pub align: Align,
    /// Starts a new row where there is no more room to the right. The list needs
    /// a width for that.
    pub wrap: bool,
}

impl Default for UiList {
    fn default() -> Self {
        Self {
            direction: Direction::Down,
            gap: 12.0,
            align: Align::Center,
            wrap: false,
        }
    }
}

/// A box or a picture.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(UiElement)]
pub struct UiPanel {
    /// Linear color. Multiplied with the image.
    pub color: Vec4,
    pub image: Option<Handle<Image>>,
    /// Pixels at the image's edges that keep their size when it is stretched.
    pub slice: f32,
    /// Radius of round corners.
    pub corner: f32,
    pub border: f32,
    pub border_color: Vec4,
}

impl Default for UiPanel {
    fn default() -> Self {
        Self {
            color: Vec4::new(0.02, 0.025, 0.04, 0.85),
            image: None,
            slice: 0.0,
            corner: 8.0,
            border: 0.0,
            border_color: Vec4::ONE,
        }
    }
}

#[derive(Component, Debug, Clone, PartialEq)]
#[require(UiElement)]
pub struct UiText {
    /// Lines are also broken where the element ends, if it has a width.
    pub text: String,
    pub size: f32,
    /// Linear color.
    pub color: Vec4,
    /// Which color each letter has, laid out like `text`: `0` to `9` and then
    /// `a` to `z` stand for the colors of the palette. All others get `color`.
    pub colors: String,
    /// Multiplied with `color`.
    pub palette: Vec<Vec4>,
    /// Where the text is inside the element.
    pub align: Anchor,
    /// The engine's own font if empty. `"monospace"` is there as well.
    pub font: Option<Handle<Font>>,
    /// Width of a line around the letters.
    pub outline: f32,
    pub outline_color: Vec4,
}

impl Default for UiText {
    fn default() -> Self {
        Self {
            text: "Text".into(),
            size: 28.0,
            color: Vec4::ONE,
            colors: String::new(),
            palette: Vec::new(),
            align: Anchor::Center,
            font: None,
            outline: 0.0,
            outline_color: Vec4::new(0.0, 0.0, 0.0, 1.0),
        }
    }
}

impl UiText {
    pub fn new(text: impl Into<String>, size: f32) -> Self {
        Self {
            text: text.into(),
            size,
            ..Self::default()
        }
    }
}

/// An icon, alone or in front of the element's [`UiText`].
#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[require(UiElement)]
#[serde(default)]
pub struct UiIcon {
    /// Such as "heart". All are shown on <https://phosphoricons.com>. Nothing is
    /// drawn if it is empty.
    pub name: String,
    pub filled: bool,
    pub size: f32,
    /// Linear color.
    pub color: Vec4,
    /// Between the icon and the text.
    pub gap: f32,
    /// Width of a line around the icon.
    pub outline: f32,
    pub outline_color: Vec4,
}

impl Default for UiIcon {
    fn default() -> Self {
        Self {
            name: "star".into(),
            filled: false,
            size: 32.0,
            color: Vec4::ONE,
            gap: 8.0,
            outline: 0.0,
            outline_color: Vec4::new(0.0, 0.0, 0.0, 1.0),
        }
    }
}

/// Makes an element clickable. Its looks come from a [`UiPanel`], a
/// [`UiText`] and a [`UiIcon`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(UiElement)]
#[serde(default)]
pub struct UiButton {
    pub enabled: bool,
    /// Can be chosen with the arrow keys and gamepads. Turn it off for buttons
    /// that are on screen while the game goes on.
    pub keyboard: bool,
    /// Drawn over the button under the mouse.
    pub hover_color: Vec4,
    /// Drawn over the button while it is held down.
    pub pressed_color: Vec4,
    /// The line around the button that was chosen with keys or a gamepad. Turn
    /// it off with an alpha of 0 if the game shows that in its own way.
    pub focus_color: Vec4,
}

impl Default for UiButton {
    fn default() -> Self {
        Self {
            enabled: true,
            keyboard: true,
            hover_color: Vec4::new(1.0, 1.0, 1.0, 0.12),
            pressed_color: Vec4::new(0.0, 0.0, 0.0, 0.3),
            focus_color: Vec4::ONE,
        }
    }
}

/// A health bar, a progress bar or a slider. A [`UiPanel`] is its background.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(UiElement)]
#[serde(default)]
pub struct UiBar {
    /// From 0 to 1.
    pub value: f32,
    /// Linear color.
    pub color: Vec4,
    /// Players can change the value.
    pub slider: bool,
    /// The knob of a slider.
    pub knob_color: Vec4,
    /// The line around a slider that was chosen with keys or a gamepad.
    pub focus_color: Vec4,
}

impl Default for UiBar {
    fn default() -> Self {
        Self {
            value: 0.5,
            color: Vec4::new(0.1, 0.6, 0.2, 1.0),
            slider: false,
            knob_color: Vec4::ONE,
            focus_color: Vec4::ONE,
        }
    }
}
