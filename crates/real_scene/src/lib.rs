//! Scene files for Real Engine.
//!
//! A scene is a list of entities, each with named components stored as RON.
//! Components take part once they are registered in [`Registry`].

mod builtin;
mod registry;
mod save;
mod scene;

pub use registry::{LoadError, Registry};
pub use save::{SaveError, SaveStore};
pub use scene::{
    capture, spawn, unload, FromPrefab, Prefab, Prefabs, Scene, SceneEntity, SceneError, SceneId,
    UnknownComponents, VERSION,
};

use real_engine::prelude::App;

pub fn plugin(app: &mut App) {
    let mut registry = Registry::default();
    builtin::register(&mut registry);
    app.insert_resource(registry);
    app.insert_resource(Prefabs::default());
}
