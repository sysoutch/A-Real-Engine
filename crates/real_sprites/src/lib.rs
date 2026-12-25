//! Pictures of 3D objects for 2D games: a model or a prefab goes in, and out come its
//! colors, a normal map for 2D lights, and both once more in pixel art.
//!
//! What to do is written down in a [`SpriteRecipe`], a file of the project, so
//! that the pictures can be made again after every change. A [`Studio`] makes
//! them with a renderer of its own. The editor and the demos use this crate.
//! Finished games only contain the pictures.
#![cfg(not(target_arch = "wasm32"))]

pub mod cutout;
mod palette;
pub mod pixels;
mod recipe;
mod shrink;
mod source;
mod studio;

pub use palette::{
    palette_text, read_palette, ready_made, Color, Palette, PALETTES, PALETTE_END, READY,
};
pub use recipe::{
    fingerprint, Directions, Dither, Looks, Made, PixelArt, Show, SpriteRecipe, Take,
    MOST_PICTURES, WAYS,
};
pub use source::{animations_of, is_left_out, parts_of, Setup, Source, AHEAD, WAITING};
pub use studio::{Look, Pictures, Studio};
