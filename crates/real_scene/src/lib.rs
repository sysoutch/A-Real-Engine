//! Scene files for Real Engine.
//!
//! A scene is a list of entities, each with named components stored as RON.
//! Components take part once they are registered in [`Registry`].

mod builtin;
mod loading;
mod off;
mod registry;
mod save;
mod scene;
mod value;

pub use builtin::{camera_image, find, name_of, CAMERA_IMAGE};
pub use loading::{change_when_ready, show_next_scene, Loading, LoadingHooks};
pub use off::{is_active, is_resting, set_active, show_active, Off, OFF};
pub use registry::{Hint, LoadError, Registry};
pub use save::{SaveError, SaveStore};
pub use scene::{
    add, capture, change, copy, match_name, place_in_file, spawn, spawn_one, unload, FromPrefab,
    Keep, OfEditor, Prefab, Prefabs, Scene, SceneEntity, SceneError, SceneId, Scenes,
    UnknownComponents, VERSION,
};
pub use value::{Choices, Problem, Value};

/// Component data as it is written in scene files.
pub use ron::value::RawValue;

use real_engine::prelude::App;

pub fn plugin(app: &mut App) {
    let mut registry = Registry::default();
    builtin::register(&mut registry);
    app.insert_resource(registry);
    app.insert_resource(Prefabs::default());
    app.insert_resource(Scenes::default());
}
