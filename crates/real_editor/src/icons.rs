//! The icons of the editor, from Phosphor. They are letters of a font, so they
//! can be part of any text.

pub use egui_phosphor::regular::*;
use real_runtime::AssetKind;

use crate::document::Node;
use crate::gizmo::Tool;

pub fn add_to(context: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    context.set_fonts(fonts);
}

/// An icon in front of a text.
pub fn with(icon: &str, text: &str) -> String {
    format!("{icon} {text}")
}

pub fn of_asset(kind: AssetKind) -> &'static str {
    match kind {
        AssetKind::Scene => FILM_SLATE,
        AssetKind::Prefab => PACKAGE,
        AssetKind::Model => CUBE,
        AssetKind::Material => PALETTE,
        AssetKind::Image => IMAGE,
        AssetKind::Sound => SPEAKER_HIGH,
        AssetKind::Script => CODE,
        AssetKind::Font => TEXT_AA,
    }
}

pub fn of_tool(tool: Tool) -> &'static str {
    match tool {
        Tool::Select => CURSOR,
        Tool::Move => ARROWS_OUT_CARDINAL,
        Tool::Rotate => ARROWS_CLOCKWISE,
        Tool::Scale => RESIZE,
    }
}

/// What an object mainly is.
pub fn of_node(node: &Node) -> &'static str {
    if node.prefab.is_some() {
        return PACKAGE;
    }
    // The most telling one first.
    let icons = [
        ("Camera", VIDEO_CAMERA),
        ("DirectionalLight", SUN),
        ("PointLight", LIGHTBULB),
        ("ParticleEmitter", SPARKLE),
        ("AudioSource", SPEAKER_HIGH),
        ("UiButton", CURSOR_CLICK),
        ("UiBar", SLIDERS_HORIZONTAL),
        ("UiList", LIST),
        ("UiText", TEXT_T),
        ("UiIcon", SHAPES),
        ("UiElement", FRAME_CORNERS),
        ("Sprite", IMAGE),
        ("MeshRenderer", CUBE),
    ];
    let has = |name: &str| node.components.contains_key(name);
    let found = icons.iter().find(|(name, _)| has(name));
    found.map_or(CIRCLE_DASHED, |(_, icon)| icon)
}

use crate::templates::{Angle, Camera, Game, Kind, Platform};

pub fn of_kind(kind: Kind) -> &'static str {
    match kind {
        Kind::TwoD => STACK,
        Kind::ThreeD => CUBE,
    }
}

pub fn of_platform(platform: Platform) -> &'static str {
    match platform {
        Platform::Desktop => DESKTOP,
        Platform::Web => GLOBE,
        Platform::Mobile => DEVICE_MOBILE,
    }
}

pub fn of_game(game: Game) -> &'static str {
    match game {
        Game::Empty => SELECTION,
        Game::Platformer => PERSON_SIMPLE_RUN,
        Game::Shooter => CROSSHAIR,
        Game::Kart => STEERING_WHEEL,
        Game::Blocks => WALL,
        Game::Adventure => COMPASS,
        Game::Puzzle => PUZZLE_PIECE,
    }
}

pub fn of_camera(camera: Camera) -> &'static str {
    match camera {
        Camera::FirstPerson => EYE,
        Camera::ThirdPerson => USER_FOCUS,
        Camera::Both => SWAP,
    }
}

pub fn of_angle(angle: Angle) -> &'static str {
    match angle {
        Angle::Free => ARROWS_CLOCKWISE,
        Angle::Side => ARROWS_HORIZONTAL,
        Angle::TopDown => ARROW_LINE_DOWN,
        Angle::Isometric => PERSPECTIVE,
    }
}
