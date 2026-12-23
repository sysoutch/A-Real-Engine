//! Pictures of 3D models for 2D games: the model goes in, and out come its
//! colors, a normal map for 2D lights, and both once more in pixel art.
//!
//! What to do is written down in a [`SpriteRecipe`], a file of the project, so
//! that the pictures can be made again after every change. A [`Studio`] makes
//! them with a renderer of its own. The editor and the demos use this crate.
//! Finished games only contain the pictures.
#![cfg(not(target_arch = "wasm32"))]

pub mod cutout;
pub mod pixels;
mod recipe;
mod shrink;
mod studio;

pub use recipe::{fingerprint, Looks, Made, PixelArt, Show, SpriteRecipe, Take, MOST_PICTURES};
pub use studio::{Look, Pictures, Studio};
