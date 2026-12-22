//! Colors and sizes of the hub. They continue those of the editor (`style` in
//! `editor.rs`), with one accent color for what is chosen.

use egui::{Color32, FontId};

pub const BACKGROUND: Color32 = Color32::from_rgb(33, 35, 41);
pub const SIDEBAR: Color32 = Color32::from_rgb(26, 28, 33);
pub const CARD: Color32 = Color32::from_rgb(42, 45, 53);
pub const CARD_HOVER: Color32 = Color32::from_rgb(51, 55, 64);
pub const LINE: Color32 = Color32::from_rgb(58, 62, 72);
/// Outlines and icons of what is chosen.
pub const ACCENT: Color32 = Color32::from_rgb(92, 156, 232);
/// The one button that goes on.
pub const ACCENT_FILL: Color32 = Color32::from_rgb(44, 100, 172);
pub const ACCENT_FILL_HOVER: Color32 = Color32::from_rgb(56, 118, 196);
/// Behind what is chosen.
pub const CHOSEN: Color32 = Color32::from_rgb(37, 56, 86);
pub const TEXT: Color32 = Color32::from_rgb(224, 227, 234);
pub const WEAK: Color32 = Color32::from_rgb(150, 155, 167);
pub const FAINT: Color32 = Color32::from_rgb(104, 109, 121);
pub const WARNING: Color32 = Color32::from_rgb(240, 195, 90);
pub const ERROR: Color32 = Color32::from_rgb(255, 128, 116);

pub const TITLE: f32 = 26.0;
pub const HEADING: f32 = 15.0;
pub const BODY: f32 = 13.5;
pub const SMALL: f32 = 12.5;

pub const RADIUS: f32 = 8.0;
pub const GAP: f32 = 12.0;
/// What cannot be chosen is this much paler.
pub const DISABLED: f32 = 0.38;

pub fn font(size: f32) -> FontId {
    FontId::proportional(size)
}

/// A color between two others.
pub fn mix(from: Color32, to: Color32, part: f32) -> Color32 {
    let channel = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * part).round() as u8;
    Color32::from_rgb(
        channel(from.r(), to.r()),
        channel(from.g(), to.g()),
        channel(from.b(), to.b()),
    )
}
