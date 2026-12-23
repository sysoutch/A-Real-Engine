//! What makes ready-made parts work: switches, lists of choices, text fields,
//! windows and everything that scrolls, fades or explains itself.

use real_engine::prelude::*;
use real_engine::writing::Writes;
use serde::{Deserialize, Serialize};

use crate::components::{Direction, UiButton, UiElement, UiText};

/// Switches on and off when its button is pressed: for switches, checkboxes and
/// tabs. What it looks like comes from the [`UiStyle`](crate::UiStyle)s inside.
#[derive(Component, Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[require(UiElement, UiButton)]
#[serde(default)]
pub struct UiToggle {
    pub on: bool,
    /// Switches off the others that belong to the same object. A tab is such
    /// one.
    pub one_of_many: bool,
    /// The name of an object that is only there while this is on, such as the
    /// page of a tab. The closest one with this name counts.
    pub shows: String,
}

/// One of several texts.
#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[require(UiElement, UiButton, UiText)]
#[serde(default)]
pub struct UiChoice {
    pub options: Vec<String>,
    /// Counted from 0.
    pub chosen: u32,
    /// Opens a list. Without it, an arrow on each side goes to the next one.
    pub list: bool,
}

impl Default for UiChoice {
    fn default() -> Self {
        Self {
            options: vec!["One".into(), "Two".into(), "Three".into()],
            chosen: 0,
            list: true,
        }
    }
}

impl UiChoice {
    pub fn text(&self) -> &str {
        let chosen = self.options.get(self.chosen as usize);
        chosen.map_or("", String::as_str)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum FieldKind {
    #[default]
    Text,
    /// Digits, a point and a minus.
    Number,
    /// Shown as dots.
    Secret,
}

impl From<FieldKind> for Writes {
    fn from(kind: FieldKind) -> Self {
        match kind {
            FieldKind::Text => Self::Text,
            FieldKind::Number => Self::Number,
            FieldKind::Secret => Self::Secret,
        }
    }
}

/// Lets players write in the element's [`UiText`].
#[derive(Component, Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[require(UiElement, UiButton, UiText)]
#[serde(default)]
pub struct UiField {
    /// Shown while nothing is written.
    pub hint: String,
    pub kind: FieldKind,
    /// The most letters it takes, or 0 for any number.
    pub longest: u32,
}

/// Shows a part of what is inside, and moves it with the wheel, a finger, keys
/// or a gamepad.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(UiElement)]
#[serde(default)]
pub struct UiScroll {
    pub direction: Direction,
    /// How many units it was moved.
    pub position: f32,
    /// Shows where it is, and can be dragged.
    pub bar: bool,
}

impl Default for UiScroll {
    fn default() -> Self {
        Self {
            direction: Direction::Down,
            position: 0.0,
            bar: true,
        }
    }
}

/// Something that opens on top of the rest and can be closed.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(UiElement)]
#[serde(default)]
pub struct UiWindow {
    /// Nothing behind it can be used until it is closed.
    pub blocks: bool,
    /// Drawn over everything behind it, if it blocks that.
    pub shade: Vec4,
    /// Escape and the right gamepad button (B) close it.
    pub escape: bool,
    /// Can be dragged somewhere else.
    pub moves: bool,
}

impl Default for UiWindow {
    fn default() -> Self {
        Self {
            blocks: true,
            shade: Vec4::new(0.0, 0.0, 0.0, 0.6),
            escape: true,
            moves: false,
        }
    }
}

/// What a button opens and closes, without a script.
#[derive(Component, Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[require(UiElement, UiButton)]
#[serde(default)]
pub struct UiOpen {
    /// The name of an object to show, or to hide if it is shown. The closest
    /// one with this name counts.
    pub opens: String,
    /// Closes the [`UiWindow`] that the button is in.
    pub closes: bool,
}

/// Lets an element fade in and out when `visible` changes.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(UiElement)]
#[serde(default)]
pub struct UiFade {
    pub seconds: f32,
    /// Where it comes from and goes to, in units from its place.
    pub from: Vec2,
}

impl Default for UiFade {
    fn default() -> Self {
        Self {
            seconds: 0.2,
            from: Vec2::new(0.0, 16.0),
        }
    }
}

/// Explains an element in a small bubble, when the mouse rests on it, keys
/// chose it, or a finger stays on it.
#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[require(UiElement)]
#[serde(default)]
pub struct UiHint {
    pub text: String,
}

impl Default for UiHint {
    fn default() -> Self {
        Self {
            text: "What this does".into(),
        }
    }
}
