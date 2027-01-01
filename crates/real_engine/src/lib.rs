//! A Real Engine: a 2D and 3D game engine.

pub mod animation;
pub mod app;
pub mod assets;
pub mod background;
pub mod cells;
pub mod clock;
mod comeback;
pub mod dice;
mod drawing;
pub mod graphics_choice;
pub mod input;
mod logging;
#[cfg(target_arch = "wasm32")]
mod memory;
pub mod model;
mod model_file;
pub mod names;
pub mod pace;
pub mod remembered;
pub mod render;
#[cfg(not(target_arch = "wasm32"))]
mod starting;
pub mod time;
pub mod transform;
mod window;
pub mod writing;

pub use bevy_ecs;
pub use comeback::{Comeback, Step};
pub use glam;
pub use logging::show_log;
#[cfg(not(target_arch = "wasm32"))]
pub use logging::show_own_log;
#[cfg(not(target_arch = "wasm32"))]
pub use starting::{ask, end_with, start_safely};

#[cfg(target_os = "linux")]
pub use window::front;
pub use window::{refresh_rate, set_cursor_lock, Gamepads};

pub mod prelude {
    pub use crate::animation::AnimationClip;
    pub use crate::app::{App, AppExit, EngineSet, Stage};
    pub use crate::assets::{Assets, Handle};
    pub use crate::clock::LocalTime;
    pub use crate::graphics_choice::GraphicsChoice;
    pub use crate::input::{GamepadAxis, GamepadButton, Input, KeyCode, MouseButton};
    pub use crate::pace::FrameRate;
    pub use crate::render::{
        show_mesh, srgb, AllTriangles, AlwaysDrawn, ArtStyle, Ascii, Billboard, Billboards, Camera,
        Culling, DayTime, Detail, DirectionalLight, DrawOrder, DrawTurn, Drawing, EdgeBlend,
        Environment, Fake3dShown, FineGround, FogShape, FrameStats, FullShadow, Fur, Image,
        ImageCompression, Layers, Light2d, Light2dKind, Line, Lines, Look, LookPreset, LowPoly,
        Material, Mesh, MeshRenderer, MirroredColors, MirroredPicture, NoShadow, NormalImages,
        OnlyShadow, Overlay, OverlayQuad, OwnLight, PathEdge, PathPlaces, PathShape, PictureCamera,
        PixelImages, PlainLight, PointLight, Presence, Projection, Quality, QualityLevel,
        QualityPart, Road, ScreenCopy, Season, ShadePattern, Shader, ShaderField, ShaderKind,
        ShaderList, ShaderProgram, ShaderValue, ShaderValues, ShadersAhead, Shades2d, Shadow2d,
        SimpleMeshes, SkyPreset, Skybox, SnowTrail, SnowTrails, SpareMaterials, SpotCone, Sprite,
        SpriteFoot, SpriteViews, Standing, Stencil, StencilChange, StencilTest, Surface,
        TextureSize, TileBlock, Tint, TrailKind, Transparency, Unshown, Uploads, UsedShaders,
        ViewMode, Weather,
    };
    pub use crate::time::Time;
    pub use crate::transform::{FixedMatrix, Generated, GlobalTransform, Transform};
    pub use crate::window::{WindowConfig, WindowState};
    pub use bevy_ecs::entity_disabling::Disabled;
    pub use bevy_ecs::prelude::*;
    pub use glam::{Affine2, EulerRot, Mat4, Quat, Vec2, Vec3, Vec4};
}
