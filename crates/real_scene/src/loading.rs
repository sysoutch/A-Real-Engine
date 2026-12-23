//! What of a game is still being loaded while it runs, by the names of files.
//! Whoever loads them, such as `real_runtime`, keeps this up to date.

use std::collections::{HashMap, HashSet};

use real_engine::prelude::*;

use crate::{SceneError, Scenes};

/// Without this resource, or for names it does not know, everything counts as
/// loaded.
#[derive(Resource)]
pub struct Loading {
    /// Files that are not loaded yet.
    waiting: HashSet<String>,
    /// The files that each scene, prefab and image needs before it can be
    /// shown in full.
    needs: HashMap<String, Vec<String>>,
    /// How many files there are.
    total: usize,
    /// What the game asked for, the latest first.
    wanted: Vec<String>,
    /// Is shown as soon as it is loaded.
    scene: Option<String>,
    hooks: LoadingHooks,
}

/// How the files are loaded.
#[derive(Clone, Copy)]
pub struct LoadingHooks {
    /// Loads everything that a scene needs, however long it takes.
    pub finish: fn(&mut World, &str),
    /// Whether a scene can be shown without a stop. Is asked in every frame
    /// while the game waits for the scene.
    pub is_ready: fn(&mut World, &str) -> bool,
}

impl Loading {
    pub fn new(
        waiting: impl IntoIterator<Item = String>,
        needs: HashMap<String, Vec<String>>,
        hooks: LoadingHooks,
    ) -> Self {
        let waiting: HashSet<String> = waiting.into_iter().collect();
        Self {
            total: waiting.len(),
            waiting,
            needs,
            wanted: Vec::new(),
            scene: None,
            hooks,
        }
    }

    /// Notes that a file is loaded, or cannot be.
    pub fn arrived(&mut self, file: &str) {
        self.waiting.remove(file);
    }

    /// Whether this file itself is not loaded yet, whatever belongs to it.
    pub fn is_waiting(&self, file: &str) -> bool {
        self.waiting.contains(file)
    }

    fn missing(&self, name: &str) -> impl Iterator<Item = &String> {
        let needs = self.needs.get(name).into_iter().flatten();
        needs.filter(|file| self.waiting.contains(*file))
    }

    /// Whether a file and everything in it is loaded.
    pub fn is_ready(&self, name: &str) -> bool {
        !self.waiting.contains(name) && self.missing(name).next().is_none()
    }

    /// Loads this before all others.
    pub fn hurry(&mut self, name: &str) {
        if !self.is_ready(name) {
            self.wanted.retain(|other| other != name);
            self.wanted.insert(0, name.into());
        }
    }

    /// The files to load first.
    pub fn urgent(&self) -> impl Iterator<Item = &str> {
        let scene = self.scene.iter();
        let names = scene.chain(&self.wanted);
        names.flat_map(|name| {
            let own = self.waiting.get(name);
            own.into_iter()
                .chain(self.missing(name))
                .map(String::as_str)
        })
    }

    /// Takes the names that were asked for and are loaded now.
    pub fn take_ready(&mut self) -> Vec<String> {
        let wanted = std::mem::take(&mut self.wanted);
        let (ready, wanted) = wanted.into_iter().partition(|name| self.is_ready(name));
        self.wanted = wanted;
        ready
    }

    /// From 0 to 1, how much of a file, or of the whole game, is loaded.
    pub fn progress(&self, name: Option<&str>) -> f32 {
        let (left, all) = match name {
            Some(name) => (
                self.missing(name).count(),
                self.needs.get(name).map_or(0, Vec::len),
            ),
            None => (self.waiting.len(), self.total),
        };
        match all {
            0 => 1.0,
            _ => 1.0 - left as f32 / all as f32,
        }
    }

    /// The scene that is shown once it is loaded.
    pub fn next_scene(&self) -> Option<&str> {
        self.scene.as_deref()
    }
}

/// Shows another of the [`Scenes`] like [`crate::change`], but only once it is
/// loaded. Until then the game goes on. If it is loaded already, that is now.
pub fn change_when_ready(world: &mut World, name: &str) -> Result<(), SceneError> {
    if !world.resource::<Scenes>().all.contains_key(name) {
        return Err(SceneError::MissingScene(name.into()));
    }
    if let Some(loading) = world.get_resource::<Loading>() {
        let hooks = loading.hooks;
        if !(hooks.is_ready)(world, name) {
            world.resource_mut::<Loading>().scene = Some(name.into());
            return Ok(());
        }
    }
    crate::change(world, name).map(|_| ())
}

/// Shows the scene the game waits for, if it is loaded now.
pub fn show_next_scene(world: &mut World) {
    let loading = world.get_resource::<Loading>();
    let Some(name) = loading.and_then(|loading| loading.scene.clone()) else {
        return;
    };
    if let Err(error) = change_when_ready(world, &name) {
        log::error!("could not show the scene: {error}");
    }
}

/// Before a scene is shown: loads what is left of it.
pub(crate) fn finish(world: &mut World, name: &str) {
    if let Some(mut loading) = world.get_resource_mut::<Loading>() {
        loading.scene = None;
        let hooks = loading.hooks;
        (hooks.finish)(world, name);
    }
}
