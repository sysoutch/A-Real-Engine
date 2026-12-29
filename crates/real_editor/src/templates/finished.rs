//! Finished games to start from: complete copies of the demos in `games`, which come from
//! the internet when someone chooses one, see `starters.rs`.

use super::options::{Kind, Language};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finished {
    Landscape,
    GemDigger,
    Meltdown,
    CoinRush,
    GlyphMine,
    CrateCrash,
    Race,
    CoinParty,
    SkyGarden,
    CustomShaders,
    InterfaceParts,
}

impl Finished {
    pub const ALL: [Self; 11] = [
        Self::Landscape,
        Self::GemDigger,
        Self::Meltdown,
        Self::CoinRush,
        Self::GlyphMine,
        Self::CrateCrash,
        Self::Race,
        Self::CoinParty,
        Self::SkyGarden,
        Self::CustomShaders,
        Self::InterfaceParts,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Landscape => "Landscape",
            Self::GemDigger => "Gem digger",
            Self::Meltdown => "Meltdown",
            Self::CoinRush => "Coin rush",
            Self::GlyphMine => "Glyph Mine",
            Self::CrateCrash => "Crate crash",
            Self::Race => "Race",
            Self::CoinParty => "Coin party",
            Self::SkyGarden => "Sky garden",
            Self::CustomShaders => "Custom shaders",
            Self::InterfaceParts => "Interface parts",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Self::Landscape => "An island with a lake, grass that bends and trails in snow",
            Self::GemDigger => "Dig tunnels into cliffs and find the crystals in the rock",
            Self::Meltdown => "Melt rock with a gun until the crystals are free",
            Self::CoinRush => "Run and jump through levels, with a menu and enemies",
            Self::GlyphMine => "A mine made of ASCII letters, with torches and traps",
            Self::CrateCrash => "Two players at one computer, and keys that can be changed",
            Self::Race => "Three laps against others, as sprites or as models",
            Self::CoinParty => "Collect coins together over the network",
            Self::SkyGarden => "Islands in the sky, written with three.js",
            Self::CustomShaders => "Glass, liquid and bullet holes from your own shader files",
            Self::InterfaceParts => "Every ready-made button and menu, to copy from",
        }
    }

    pub fn kind(self) -> Kind {
        match self {
            Self::GlyphMine | Self::InterfaceParts => Kind::TwoD,
            _ => Kind::ThreeD,
        }
    }

    /// What its scripts are written in.
    pub fn language(self) -> Language {
        match self {
            Self::SkyGarden => Language::JavaScript,
            _ => Language::Lua,
        }
    }

    /// The name of its folder in `games`.
    pub fn folder(self) -> &'static str {
        match self {
            Self::Landscape => "landscape",
            Self::GemDigger => "gem_digger",
            Self::Meltdown => "meltdown",
            Self::CoinRush => "coin_rush",
            Self::GlyphMine => "glyph_mine",
            Self::CrateCrash => "crate_crash",
            Self::Race => "race",
            Self::CoinParty => "coin_party",
            Self::SkyGarden => "three_js",
            Self::CustomShaders => "custom_shaders",
            Self::InterfaceParts => "interface_parts",
        }
    }
}
