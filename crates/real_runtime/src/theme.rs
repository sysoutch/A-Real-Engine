//! The theme of a game as it is saved, in a scene or in the project's settings.

use real_engine::prelude::*;
use real_scene::{find, name_of, Hint, RawValue, Registry};
use real_ui::{Font, GameTheme, UiTheme, THEMES};
use serde::{Deserialize, Serialize};

/// A [`UiTheme`] with the names of its fonts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeFile {
    pub text: Vec4,
    pub note: Vec4,
    pub surface: Vec4,
    pub raised: Vec4,
    pub sunken: Vec4,
    pub line: Vec4,
    pub accent: Vec4,
    pub danger: Vec4,
    pub good: Vec4,
    pub corner: f32,
    pub border: f32,
    pub depth: f32,
    pub shadow: f32,
    pub font: Option<String>,
    pub title_font: Option<String>,
    pub motion: f32,
}

impl Default for ThemeFile {
    fn default() -> Self {
        Self::with_fonts(&UiTheme::default(), None, None)
    }
}

impl ThemeFile {
    fn with_fonts(theme: &UiTheme, font: Option<String>, title_font: Option<String>) -> Self {
        Self {
            text: theme.text,
            note: theme.note,
            surface: theme.surface,
            raised: theme.raised,
            sunken: theme.sunken,
            line: theme.line,
            accent: theme.accent,
            danger: theme.danger,
            good: theme.good,
            corner: theme.corner,
            border: theme.border,
            depth: theme.depth,
            shadow: theme.shadow,
            font,
            title_font,
            motion: theme.motion,
        }
    }

    pub fn of(world: &World, theme: &UiTheme) -> Result<Self, String> {
        let name = |font: Option<Handle<Font>>| {
            let name = font.map(|font| name_of(world, font, "font"));
            name.transpose()
        };
        let (font, title_font) = (name(theme.font)?, name(theme.title_font)?);
        Ok(Self::with_fonts(theme, font, title_font))
    }

    pub fn open(&self, world: &World) -> Result<UiTheme, String> {
        let find = |name: &Option<String>| {
            let font = name.as_ref().filter(|name| !name.is_empty());
            let font = font.map(|name| find::<Font>(world, name, "font"));
            font.transpose()
        };
        Ok(UiTheme {
            text: self.text,
            note: self.note,
            surface: self.surface,
            raised: self.raised,
            sunken: self.sunken,
            line: self.line,
            accent: self.accent,
            danger: self.danger,
            good: self.good,
            corner: self.corner,
            border: self.border,
            depth: self.depth,
            shadow: self.shadow,
            font: find(&self.font)?,
            title_font: find(&self.title_font)?,
            motion: self.motion,
        })
    }

    /// One of [`THEMES`].
    pub fn ready_made(name: &str) -> Option<Self> {
        let mut fonts = Assets::<Font>::default();
        // Only the font that comes with the engine is used by them.
        let monospace = Font::monospace();
        let monospace = fonts.add_named(real_ui::MONOSPACE, monospace);
        let theme = UiTheme::ready_made(name, &fonts)?;
        let font = (theme.font == Some(monospace)).then(|| real_ui::MONOSPACE.to_string());
        Some(Self::with_fonts(&theme, font, None))
    }

    /// The name of the ready-made theme that this is, if nothing was changed.
    pub fn name(&self) -> Option<&'static str> {
        let mut names = THEMES.iter();
        names
            .find(|name| Self::ready_made(name).as_ref() == Some(self))
            .copied()
    }
}

/// Gives the whole game a theme. A font that is missing is left out.
pub fn use_theme(world: &mut World, theme: &ThemeFile) {
    let theme = theme.open(world).or_else(|error| {
        log::error!("the theme of the interface: {error}");
        ThemeFile {
            font: None,
            title_font: None,
            ..theme.clone()
        }
        .open(world)
    });
    if let Ok(theme) = theme {
        world.insert_resource(GameTheme(theme));
    }
}

/// Changes some of what the game's theme says, given as scripts write it.
pub(crate) fn change_theme(
    world: &mut World,
    theme: ThemeFile,
    changes: &real_script::Data,
) -> Result<(), String> {
    let registry = world.resource::<Registry>().clone();
    let text = RawValue::from_rust(&theme).map_err(|error| error.to_string())?;
    let text = real_script::merge(&registry, "UiTheme", text, changes)?;
    let theme: ThemeFile = text.into_rust().map_err(|error| error.to_string())?;
    let theme = theme.open(world)?;
    world.insert_resource(GameTheme(theme));
    Ok(())
}

pub(crate) fn register(registry: &mut Registry) {
    registry.register_as::<UiTheme, ThemeFile>("UiTheme", ThemeFile::of, |world, file| {
        file.open(world)
    });
    for color in [
        "text", "note", "surface", "raised", "sunken", "line", "accent", "danger", "good",
    ] {
        registry.hint(&format!("UiTheme.{color}"), Hint::Color);
    }
    registry
        .hint("UiTheme.font", Hint::Font)
        .hint("UiTheme.title_font", Hint::Font)
        .hint("UiTheme.corner", Hint::Range(0.0, 40.0))
        .hint("UiTheme.border", Hint::Range(0.0, 8.0))
        .hint("UiTheme.depth", Hint::Range(0.0, 14.0))
        .hint("UiTheme.shadow", Hint::Range(0.0, 100.0))
        .hint("UiTheme.motion", Hint::Range(0.0, 0.5));
}
