//! Rendering for 2D and 3D. Only uses features available in WebGL2.

mod gpu;
mod mesh;
mod scene;

pub use gpu::{Eye, Renderer, WindowSurface};
pub use mesh::{Mesh, Vertex};
pub use scene::*;
