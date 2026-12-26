//! A Real Engine: a 2D and 3D game engine.

pub mod animation;
pub mod app;
pub mod assets;
pub mod background;
pub mod cells;
pub mod clean;
pub mod dice;
pub mod input;
mod logging;
pub mod model;
mod model_file;
pub mod pace;
pub mod render;
#[cfg(not(target_arch = "wasm32"))]
mod starting;
pub mod time;
pub mod transform;
mod window;
pub mod writing;

pub use bevy_ecs;
pub use glam;
pub use logging::show_log;
#[cfg(not(target_arch = "wasm32"))]
pub use starting::{end_with, start_safely};

pub use window::{refresh_rate, set_cursor_lock, Gamepads};

pub mod prelude {
    pub use crate::animation::AnimationClip;
    pub use crate::app::{App, AppExit, EngineSet, Stage};
    pub use crate::assets::{Assets, Handle};
    pub use crate::input::{GamepadAxis, GamepadButton, Input, KeyCode, MouseButton};
    pub use crate::pace::FrameRate;
    pub use crate::render::{
        srgb, AllTriangles, ArtStyle, Ascii, Billboard, Billboards, Camera, Culling, Detail,
        DirectionalLight, DrawOrder, Drawing, EdgeBlend, Environment, FineGround, FogShape,
        FrameStats, FullShadow, Image, ImageCompression, Layers, Light2d, Light2dKind, Line, Lines,
        Look, LookPreset, LowPoly, Material, Mesh, MeshRenderer, NoShadow, NormalImages,
        OnlyShadow, Overlay, OverlayQuad, OwnLight, PathEdge, PathPlaces, PathShape, PictureCamera,
        PixelImages, PlainLight, PointLight, Presence, Projection, Quality, QualityLevel,
        QualityPart, Road, ShadePattern, Shader, ShaderField, ShaderKind, ShaderProgram,
        ShaderValue, ShaderValues, Shades2d, Shadow2d, SimpleMeshes, SkyPreset, Skybox, SnowTrail,
        SnowTrails, SpareMaterials, SpotCone, Sprite, SpriteFoot, Standing, Surface, TextureSize,
        TileBlock, Tint, TrailKind, Transparency, Uploads, ViewMode,
    };
    pub use crate::time::Time;
    pub use crate::transform::{FixedMatrix, Generated, GlobalTransform, Transform};
    pub use crate::window::{WindowConfig, WindowState};
    pub use bevy_ecs::entity_disabling::Disabled;
    pub use bevy_ecs::prelude::*;
    pub use glam::{Affine2, EulerRot, Mat4, Quat, Vec2, Vec3, Vec4};
}
