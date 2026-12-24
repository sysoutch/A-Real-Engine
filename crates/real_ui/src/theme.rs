//! One set of colors, corners and fonts for all parts of a game.

use real_engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::text::Font;

/// The colors, corners and fonts of everything that has a [`UiStyle`]. On an
/// element, it counts for the element and all inside. [`GameTheme`] is for the
/// rest of the game.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct UiTheme {
    /// All colors are linear.
    pub text: Vec4,
    /// For what matters less.
    pub note: Vec4,
    /// Behind windows and panels.
    pub surface: Vec4,
    /// Buttons, and what lies on a panel.
    pub raised: Vec4,
    /// Text fields and the way of a slider.
    pub sunken: Vec4,
    pub line: Vec4,
    /// The most important button, and everything that is switched on.
    pub accent: Vec4,
    pub danger: Vec4,
    pub good: Vec4,
    /// How round buttons are. Everything else follows.
    pub corner: f32,
    pub border: f32,
    /// How thick buttons are. They sink in when they are pressed.
    pub depth: f32,
    /// How far the shadow of a window reaches.
    pub shadow: f32,
    /// The engine's own if empty.
    pub font: Option<Handle<Font>>,
    /// For titles. The same as `font` if empty.
    pub title_font: Option<Handle<Font>>,
    /// How many seconds a change takes, such as a button that lights up. 0 is
    /// at once.
    pub motion: f32,
}

/// The theme of the whole game.
#[derive(Resource, Debug, Clone, PartialEq, Default)]
pub struct GameTheme(pub UiTheme);

/// The names of the ready-made themes.
pub const THEMES: [&str; 6] = [
    "Midnight",
    "Daylight",
    "Candy",
    "Terminal",
    "Parchment",
    "Contrast",
];

fn hex(color: u32) -> Vec4 {
    let part = |shift: u32| ((color >> shift) & 0xff) as f32 / 255.0;
    srgb(part(16), part(8), part(0))
}

impl Default for UiTheme {
    fn default() -> Self {
        Self {
            text: hex(0xeef2fb),
            note: hex(0x9dabc7),
            surface: hex(0x161c2a),
            raised: hex(0x2b3650),
            sunken: hex(0x0b0f19),
            line: hex(0x3f4c6b),
            accent: hex(0x5b9bff),
            danger: hex(0xc93a41),
            good: hex(0x3cc47c),
            corner: 12.0,
            border: 1.5,
            depth: 0.0,
            shadow: 48.0,
            font: None,
            title_font: None,
            motion: 0.12,
        }
    }
}

impl UiTheme {
    /// One of [`THEMES`]. Upper and lower case are the same.
    pub fn ready_made(name: &str, fonts: &Assets<Font>) -> Option<Self> {
        let name = THEMES
            .iter()
            .find(|known| known.eq_ignore_ascii_case(name))?;
        let midnight = Self::default();
        Some(match *name {
            "Daylight" => Self {
                text: hex(0x1a2030),
                note: hex(0x566176),
                surface: hex(0xfbfcfe),
                raised: hex(0xe6eaf2),
                sunken: hex(0xeef1f6),
                line: hex(0xb9c2d2),
                accent: hex(0x1f62e0),
                danger: hex(0xc92a32),
                good: hex(0x1d8a4c),
                ..midnight
            },
            "Candy" => Self {
                text: hex(0xffffff),
                note: hex(0xdccaf5),
                surface: hex(0x4b2a7d),
                raised: hex(0x7448b8),
                sunken: hex(0x331a5c),
                line: hex(0x9670d6),
                accent: hex(0xffbe32),
                danger: hex(0xff5876),
                good: hex(0x55dd80),
                corner: 22.0,
                border: 0.0,
                depth: 7.0,
                shadow: 40.0,
                motion: 0.09,
                ..midnight
            },
            "Terminal" => Self {
                text: hex(0xc9ffe7),
                note: hex(0x76c4a5),
                surface: hex(0x05100c),
                raised: hex(0x0d2b20),
                sunken: hex(0x020705),
                line: hex(0x1f8f66),
                accent: hex(0x2ee6a0),
                danger: hex(0xff6161),
                good: hex(0x2ee6a0),
                corner: 0.0,
                border: 2.0,
                shadow: 0.0,
                font: fonts.find(crate::MONOSPACE),
                motion: 0.0,
                ..midnight
            },
            "Parchment" => Self {
                text: hex(0x38260f),
                note: hex(0x67502c),
                surface: hex(0xecdcb8),
                raised: hex(0xd8c093),
                sunken: hex(0xf6ebcf),
                line: hex(0x94733f),
                accent: hex(0x2c6153),
                danger: hex(0x9c2d1c),
                good: hex(0x4c7a2a),
                corner: 6.0,
                border: 2.0,
                depth: 4.0,
                shadow: 36.0,
                ..midnight
            },
            "Contrast" => Self {
                text: hex(0xffffff),
                note: hex(0xe2e2e2),
                surface: hex(0x000000),
                raised: hex(0x1e1e1e),
                sunken: hex(0x000000),
                line: hex(0xffffff),
                accent: hex(0xffd500),
                danger: hex(0xff7a7a),
                good: hex(0x62ff92),
                corner: 6.0,
                border: 3.0,
                shadow: 0.0,
                motion: 0.0,
                ..midnight
            },
            _ => midnight,
        })
    }
}

/// What an element is for, which decides its colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum UiLook {
    #[default]
    Text,
    Title,
    /// Text that matters less.
    Note,
    /// A box for what belongs together.
    Panel,
    /// A panel with a shadow, on top of others.
    Window,
    /// A quiet area inside a panel.
    Inset,
    /// The button that most players want.
    Primary,
    Secondary,
    /// Only a line around it.
    Outlined,
    /// Nothing around it until the mouse is there.
    Plain,
    /// Deletes or ends something.
    Danger,
    /// One of several, with a line below the one that is on.
    Tab,
    /// A row of a list.
    Item,
    /// Something to write or choose in.
    Field,
    /// The square of a checkbox.
    Box,
    /// The way that a switch's knob goes.
    Switch,
    /// Moves from left to right when the switch is on.
    Knob,
    /// Only there when it is on, such as a check mark.
    Mark,
    Bar,
    /// A bar that turns red when it is low, and shows for a moment what was
    /// lost.
    Health,
    Slider,
}

impl UiLook {
    /// Whether its words are those of a button, which stay on one line.
    pub(crate) fn is_control(self) -> bool {
        use UiLook::*;
        matches!(
            self,
            Primary | Secondary | Outlined | Plain | Danger | Tab | Item | Field
        )
    }
}

/// A state that is shown all the time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Showing {
    /// What it is really in.
    #[default]
    Own,
    Hovered,
    Pressed,
    /// By keys or a gamepad.
    Chosen,
}

/// Takes the looks of an element from the [`UiTheme`]. Without this, its other
/// components decide them. Things inside a button follow the button.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(crate::UiElement)]
#[serde(default)]
pub struct UiStyle {
    pub look: UiLook,
    /// Turn these off to use what the other components say.
    pub colors: bool,
    pub corners: bool,
    pub font: bool,
    /// Looks as if it was in this state, for a tutorial that points at a button.
    pub showing: Showing,
}

impl Default for UiStyle {
    fn default() -> Self {
        Self {
            look: UiLook::Text,
            colors: true,
            corners: true,
            font: true,
            showing: Showing::Own,
        }
    }
}

impl UiStyle {
    pub fn new(look: UiLook) -> Self {
        Self {
            look,
            ..Self::default()
        }
    }
}

/// How far something is in each state, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Motion {
    pub hover: f32,
    pub press: f32,
    pub focus: f32,
    pub on: f32,
}

/// How to draw a box, in units.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Paint {
    pub fill: Vec4,
    pub line: Vec4,
    pub border: f32,
    pub corner: f32,
    /// Letters and icons on it.
    pub ink: Vec4,
    /// Below the face of a thick button.
    pub depth: f32,
    pub side: Vec4,
    pub shadow: f32,
}

const CLEAR: Vec4 = Vec4::ZERO;

/// The colors people see are not linear, so steps between them are only even
/// this way.
fn seen(color: Vec4) -> Vec4 {
    let part = |c: f32| match c <= 0.0031308 {
        true => c * 12.92,
        false => 1.055 * c.powf(1.0 / 2.4) - 0.055,
    };
    Vec4::new(part(color.x), part(color.y), part(color.z), color.w)
}

pub(crate) fn mix(from: Vec4, to: Vec4, part: f32) -> Vec4 {
    if part <= 0.0 {
        return from;
    }
    let (a, b) = (seen(from), seen(to));
    // Something clear has no color of its own to bring in.
    let a = if from.w == 0.0 { b.with_w(0.0) } else { a };
    let b = if to.w == 0.0 { a.with_w(0.0) } else { b };
    let mixed = a.lerp(b, part.min(1.0));
    srgb(mixed.x, mixed.y, mixed.z).with_w(mixed.w)
}

fn brightness(color: Vec4) -> f32 {
    color.x * 0.2126 + color.y * 0.7152 + color.z * 0.0722
}

/// How well one color can be read on another, from 1 to 21.
pub fn contrast(a: Vec4, b: Vec4) -> f32 {
    let (a, b) = (brightness(a), brightness(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// White or nearly black, whichever can be read on this color.
pub fn ink_on(color: Vec4) -> Vec4 {
    let (light, dark) = (Vec4::ONE, hex(0x10131a));
    match contrast(light, color) >= contrast(dark, color) {
        true => light,
        false => dark,
    }
}

impl UiTheme {
    pub(crate) fn corner_of(&self, look: UiLook) -> f32 {
        match look {
            UiLook::Window | UiLook::Panel => self.corner * 1.4,
            UiLook::Inset => self.corner,
            UiLook::Box | UiLook::Item => self.corner * 0.6,
            // They are round as soon as buttons are a little.
            UiLook::Switch
            | UiLook::Knob
            | UiLook::Mark
            | UiLook::Bar
            | UiLook::Health
            | UiLook::Slider => match self.corner {
                corner if corner >= 5.0 => 999.0,
                corner => corner,
            },
            UiLook::Tab => 0.0,
            _ => self.corner,
        }
    }

    /// Towards the text's color, which is lighter on dark themes and darker on
    /// light ones.
    fn lit(&self, color: Vec4, part: f32) -> Vec4 {
        mix(color, self.text.with_w(color.w), part)
    }

    pub(crate) fn paint(&self, look: UiLook, now: &Motion) -> Paint {
        let bright = now.hover.max(now.focus);
        let dark = |color: Vec4, part: f32| mix(color, Vec4::new(0.0, 0.0, 0.0, color.w), part);
        let plain = Paint {
            corner: self.corner_of(look),
            ink: self.text,
            ..Paint::default()
        };
        // A button that is full of one color.
        let solid = |color: Vec4, ink: Vec4, line: Vec4| {
            // Away from the ink, so that the words get easier to read.
            let away = match brightness(ink) > brightness(color) {
                true => Vec4::new(0.0, 0.0, 0.0, color.w),
                false => Vec4::new(1.0, 1.0, 1.0, color.w),
            };
            let (hover, press) = match self.depth > 0.0 {
                true => (0.1, 0.02),
                // Dark words need a color that stays light enough.
                false if brightness(ink) < brightness(color) => (0.14, 0.14),
                false => (0.14, 0.3),
            };
            let lit = mix(color, away, bright * hover * (1.0 - now.press));
            Paint {
                // Held down, it is darker on every theme.
                fill: mix(lit, dark(color, press), now.press),
                line,
                border: self.border,
                ink,
                depth: self.depth,
                side: dark(color, 0.42),
                ..plain
            }
        };
        match look {
            UiLook::Text | UiLook::Title => plain,
            UiLook::Note => Paint {
                ink: self.note,
                ..plain
            },
            UiLook::Panel => Paint {
                fill: self.surface,
                line: self.line,
                border: self.border,
                ..plain
            },
            UiLook::Window => Paint {
                fill: self.surface,
                line: self.line,
                border: self.border,
                shadow: self.shadow,
                ..plain
            },
            UiLook::Inset => Paint {
                fill: mix(self.surface.with_w(1.0), self.raised, 0.4),
                ..plain
            },
            UiLook::Primary => solid(self.accent, ink_on(self.accent), self.accent),
            UiLook::Danger => solid(self.danger, ink_on(self.danger), self.danger),
            UiLook::Secondary => Paint {
                fill: self.lit(self.raised, bright * 0.12 * (1.0 - now.press)),
                line: self.lit(self.line, bright * 0.3),
                border: self.border,
                depth: self.depth,
                side: dark(self.raised, 0.55),
                ..plain
            }
            .pressed(self, now, self.raised),
            UiLook::Outlined => Paint {
                fill: self.text.with_w(bright * 0.09 + now.press * 0.09),
                line: mix(self.line, self.accent, bright),
                border: self.border.max(2.0),
                ..plain
            },
            UiLook::Plain => Paint {
                fill: self.text.with_w(bright * 0.1 + now.press * 0.1),
                ..plain
            },
            UiLook::Tab => Paint {
                fill: self
                    .text
                    .with_w((bright * 0.07 + now.press * 0.07) * (1.0 - now.on)),
                ink: mix(self.note, self.text, now.on.max(bright)),
                ..plain
            },
            UiLook::Item => {
                let lit = bright * 0.08 + now.press * 0.06;
                Paint {
                    fill: mix(
                        self.text.with_w(lit),
                        self.accent.with_w(0.24 + lit * 1.6),
                        now.on,
                    ),
                    ..plain
                }
            }
            UiLook::Field => Paint {
                fill: self.lit(self.sunken, now.hover * 0.05 * (1.0 - now.on)),
                line: mix(self.lit(self.line, bright * 0.3), self.accent, now.on),
                border: self.border.max(1.5) + now.on * 0.5,
                ..plain
            },
            UiLook::Box | UiLook::Switch => {
                let off = self.lit(self.sunken, bright * 0.16);
                let on = self.lit(self.accent, bright * 0.12);
                Paint {
                    fill: mix(off, on, now.on),
                    line: mix(self.lit(self.line, 0.25 + bright * 0.35), on, now.on),
                    border: self.border.max(2.0),
                    ink: ink_on(self.accent),
                    ..plain
                }
            }
            UiLook::Knob => Paint {
                fill: mix(self.lit(self.note, bright), ink_on(self.accent), now.on),
                ..plain
            },
            UiLook::Mark => Paint {
                fill: ink_on(self.accent),
                ink: ink_on(self.accent),
                ..plain
            },
            UiLook::Bar | UiLook::Health | UiLook::Slider => Paint {
                fill: self.sunken,
                line: self.line,
                border: self.border.clamp(1.0, 1.5),
                ..plain
            },
        }
    }

    /// The colors of a bar: what is full, and what was just lost.
    pub(crate) fn bar(&self, look: UiLook, value: f32) -> (Vec4, Vec4) {
        /// Below this, health is worrying.
        const LOW: f32 = 0.3;
        match look {
            UiLook::Health => {
                let part = ((value - LOW + 0.05) / 0.1).clamp(0.0, 1.0);
                (mix(self.danger, self.good, part), self.text.with_w(0.75))
            }
            _ => (self.accent, CLEAR),
        }
    }
}

impl Paint {
    /// What cannot be used has no strong color, which words could not be read
    /// on once they are pale.
    pub fn fade_out(&mut self, look: UiLook, theme: &UiTheme) {
        // The side would shine through.
        self.depth = 0.0;
        if matches!(look, UiLook::Primary | UiLook::Danger) {
            self.fill.w *= 0.45;
            self.line = CLEAR;
            self.ink = theme.text;
        }
    }

    /// A quiet button that is held down goes back into the panel.
    fn pressed(self, theme: &UiTheme, now: &Motion, color: Vec4) -> Self {
        // Always darker, also where the panel is lighter than the button.
        let light = brightness(theme.text) < brightness(color);
        let below = match light {
            true => Vec4::new(0.0, 0.0, 0.0, color.w),
            false => theme.sunken.with_w(color.w),
        };
        let sunk = mix(color, below, if light { 0.13 } else { 0.45 });
        Self {
            fill: mix(self.fill, sunk, now.press),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 4.5 is what guidelines ask for texts.
    #[test]
    fn every_theme_can_be_read() {
        let mut fonts = Assets::<Font>::default();
        let bytes = epaint_default_fonts::HACK_REGULAR.to_vec();
        fonts.add_named(crate::MONOSPACE, Font::from_bytes(bytes).unwrap());
        for name in THEMES {
            let theme = UiTheme::ready_made(&name.to_lowercase(), &fonts).unwrap();
            let inset = theme.paint(UiLook::Inset, &Motion::default()).fill;
            let mut pairs = vec![
                ("text on panels", theme.text, theme.surface),
                ("text on buttons", theme.text, theme.raised),
                ("text in fields", theme.text, theme.sunken),
                ("text on insets", theme.text, inset),
                ("notes on panels", theme.note, theme.surface),
                ("notes on insets", theme.note, inset),
                ("hints in fields", theme.note, theme.sunken),
            ];
            for look in [
                UiLook::Primary,
                UiLook::Danger,
                UiLook::Secondary,
                UiLook::Field,
            ] {
                for part in [0.0, 1.0] {
                    for press in [0.0, 1.0] {
                        let now = Motion {
                            hover: part,
                            press,
                            ..Default::default()
                        };
                        let paint = theme.paint(look, &now);
                        pairs.push(("a button's words", paint.ink, paint.fill));
                    }
                }
            }
            for (what, ink, behind) in pairs {
                let found = contrast(ink, behind);
                assert!(found >= 4.5, "{name}: {what} have {found:.1}");
            }
            for (what, color) in [("accent", theme.accent), ("danger", theme.danger)] {
                let found = contrast(color, theme.surface);
                assert!(found >= 3.0, "{name}: {what} on panels has {found:.1}");
            }
        }
        assert!(UiTheme::ready_made("nothing", &fonts).is_none());
    }
}
