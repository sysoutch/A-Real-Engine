//! Rendering for 2D and 3D. Only uses features available in WebGL2.

mod ahead;
mod around;
mod arrive;
mod aside;
mod blocks;
mod bounce;
mod compress;
#[cfg(not(target_arch = "wasm32"))]
mod crew;
mod culling;
mod day;
mod decode;
mod features;
mod filled;
#[cfg(not(target_arch = "wasm32"))]
mod film;
mod fur;
mod gpu;
pub(crate) mod joined;
mod lamps;
mod light_2d;
mod mesh;
mod mirror;
mod mood;
mod on_ground;
mod overlay;
mod own_shader;
mod packed;
mod path_edge;
mod picture;
mod pipelines;
mod plants;
mod rock;
mod scene;
mod shaders;
mod shadow;
mod skin;
mod sky;
mod standing;
mod stencil;
mod steps;
mod terrain;
#[cfg(test)]
mod tests;
mod texture;
mod tiles;
mod trail;
mod tune;
mod views;
mod water;

pub use ahead::{ShaderList, ShadersAhead, UsedShaders};
pub use arrive::{Preload, Upload, Uploads};
pub use bounce::{Bake, BounceScene, BouncedLight, LightGrid, Progress};
pub use compress::ImageCompression;
pub use day::{Air, DaySky, DayTime, Season, Weather};
pub use decode::ImageReader;
#[cfg(not(target_arch = "wasm32"))]
pub use film::{Film, FILM_RATE};
pub use fur::Fur;
pub use gpu::{Eye, Ready, Renderer, WindowSurface};
pub use joined::show_mesh;
pub use light_2d::{Light2d, Light2dKind, NormalImages, Shade2d, Shades2d, Shadow2d};
pub use mesh::{Mesh, Vertex};
pub use mood::Mood;
pub use on_ground::{FineGround, PathPlaces, PathsNear};
pub use overlay::{Overlay, OverlayQuad};
pub use own_shader::{
    Shader, ShaderField, ShaderImage, ShaderKind, ShaderProblem, ShaderProgram, ShaderValue,
    ShaderValues, MAX_IMAGES, MAX_VALUES,
};
pub use path_edge::{PathEdge, PathShape};
pub use picture::{DrawOrder, DrawTurn, Drawing, Layers, PictureCamera, ScreenCopy};
pub use scene::*;
pub(crate) use skin::find_bones;
pub use skin::{Bone, BoneWeights, Skin};
pub use sky::{SkyPreset, Skybox};
pub(crate) use standing::{dress_standing_sprites, StandingParts};
pub use standing::{Standing, StandingLook};
pub use stencil::*;
pub use steps::simpler_versions;
pub use tiles::TileBlock;
pub(crate) use trail::leave_trails;
pub use trail::{SnowTrail, SnowTrails, TrailKind};
pub(crate) use tune::tune_quality;
pub use views::{Fake3dShown, SpriteViews};
pub use water::water_height;
