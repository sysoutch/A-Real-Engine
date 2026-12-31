//! The files of the project: finding, importing and saving them, and what survives a crash.

use super::frame::PORTRAIT_AFTER;
use super::{Dialog, Recovery, Workspace};
use crate::document::Document;
use crate::inspector::Names;
use real_audio::Sound;
use real_engine::prelude::*;
use real_runtime::{
    pack_file, read_materials, AssetKind, BUILTIN_MATERIALS, BUILTIN_TERRAIN, BUILTIN_TILEMAP,
};
use real_scene::Scene;
use real_terrain::Volume;
use real_ui::Font;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

const AUTOSAVE_AFTER: Duration = Duration::from_secs(30);

const RECOVERY: &str = ".editor/recovery.ron";

impl Workspace {
    /// A file name in `folder` that is not used yet.
    pub fn free_name(&self, folder: &str, base: &str, end: &str) -> String {
        (1..)
            .map(|number| match number {
                1 => format!("{folder}/{base}{end}"),
                _ => format!("{folder}/{base} {number}{end}"),
            })
            .find(|name| {
                !self.project.path(name).exists()
                    && !self.document.materials.contains_key(name)
                    && !self.document.grounds.contains_key(name)
                    && !self.document.levels.has(name)
            })
            .expect("numbers never run out")
    }

    /// Looks for files that were added or changed outside the editor.
    pub fn refresh(&mut self) {
        self.looked = Instant::now();
        self.assets = self.project.assets();
        self.forget_scripts();
        let mut materials = None;
        let mut new_images = false;
        for (kind, name) in self.assets.clone() {
            let stamp = stamp(&self.project.path(&name));
            if self.stamps.get(&name).copied() == stamp {
                continue;
            }
            if let Some(stamp) = stamp {
                self.stamps.insert(name.clone(), stamp);
            }
            if kind == AssetKind::Script {
                self.javascript = None;
            }
            // What is open here counts, not its file.
            if kind == AssetKind::Terrain && self.document.grounds.contains_key(&name) {
                self.renew_thumbs();
                continue;
            }
            if matches!(kind, AssetKind::Tilemap | AssetKind::Tileset) {
                self.read_level(kind, &name);
                self.renew_thumbs();
                continue;
            }
            if let Err(error) = self
                .project
                .load_asset(&mut self.live.app.world, kind, &name)
            {
                log::error!("{name}: {error}");
            }
            if matches!(kind, AssetKind::Image | AssetKind::Model) {
                new_images = true;
            }
            // Changed scripts and shaders take effect in the running game.
            let runs = matches!(kind, AssetKind::Script | AssetKind::Shader);
            if let (true, Some(play)) = (runs, &mut self.play) {
                let world = &mut play.live.app.world;
                self.project.load_asset(world, kind, &name).ok();
            }
            self.renew_thumbs();
            if kind == AssetKind::Shader {
                self.forget_thumbs();
            }
            if matches!(kind, AssetKind::Prefab | AssetKind::Model) {
                self.live.forget_prefab(&name);
            }
            if kind == AssetKind::Terrain {
                let known = self.live.app.world.resource::<Assets<Volume>>();
                let ground = known.find(&name).and_then(|ground| known.get(ground));
                if let Some(ground) = ground.cloned().map(Arc::new) {
                    self.everywhere(|document| {
                        document.grounds.insert(name.clone(), ground.clone());
                    });
                }
            }
            if kind == AssetKind::Material && !self.document.materials.contains_key(&name) {
                let all = materials.get_or_insert_with(|| read_materials(&self.project));
                let Some(file) = all.remove(&name).map(Arc::new) else {
                    continue;
                };
                self.everywhere(|document| {
                    document.materials.insert(name.clone(), file.clone());
                });
            }
        }
        if new_images {
            self.show_image_settings();
        }
        self.look_at_sprites();
    }

    /// Changes every state of what is open. A new file is not an edit that undo
    /// should take back.
    pub(crate) fn everywhere(&mut self, mut change: impl FnMut(&mut Document)) {
        let others = [&mut self.document, &mut self.committed, &mut self.saved];
        let steps = self.undo.iter_mut().chain(&mut self.redo);
        others.into_iter().chain(steps).for_each(&mut change);
        self.waiting().for_each(change);
    }

    /// Updates the lists of names that fields can refer to.
    pub fn collect_names(&mut self) {
        fn names<T: Send + Sync + 'static>(world: &World) -> Vec<String> {
            let names = world.resource::<Assets<T>>().names();
            names.into_iter().map(String::from).collect()
        }
        let world = &self.live.app.world;
        let own = self.document.materials.keys().cloned();
        self.names = Names {
            meshes: names::<Mesh>(world),
            images: names::<Image>(world),
            sounds: names::<Sound>(world),
            fonts: names::<Font>(world),
            grounds: std::iter::once(BUILTIN_TERRAIN.to_string())
                .chain(self.document.grounds.keys().cloned())
                .collect(),
            tilemaps: std::iter::once(BUILTIN_TILEMAP.to_string())
                .chain(self.document.levels.maps.keys().cloned())
                .collect(),
            geometry: names::<real_geometry::Graph>(world),
            animations: std::iter::once(String::new())
                .chain(names::<AnimationClip>(world))
                .collect(),
            materials: BUILTIN_MATERIALS
                .map(String::from)
                .into_iter()
                .chain(own)
                // Those that are part of a model.
                .chain(
                    names::<Material>(world)
                        .into_iter()
                        .filter(|name| name.contains('#')),
                )
                .collect(),
        };
    }

    /// Copies files into the project. Never replaces an existing one.
    pub fn import(&mut self, files: Vec<PathBuf>) {
        for file in &files {
            let full = file.file_name().unwrap_or_default().to_string_lossy();
            // The data of a model that comes in several files.
            if full.to_ascii_lowercase().ends_with(".bin") {
                continue;
            }
            let folder = match AssetKind::of(&full) {
                Some(AssetKind::Image) => "images",
                Some(AssetKind::Model) => "models",
                Some(AssetKind::Sound) => "sounds",
                Some(AssetKind::Script) => "scripts",
                Some(AssetKind::Font) => "fonts",
                Some(AssetKind::Shader) => "shaders",
                Some(AssetKind::Geometry) => "geometry",
                Some(AssetKind::Terrain) => "terrain",
                Some(AssetKind::Tilemap) => "levels",
                Some(AssetKind::Tileset) => "tiles",
                _ => {
                    log::warn!(
                        "{full}: only models, images, sounds, fonts, scripts and shaders can be imported so far"
                    );
                    continue;
                }
            };
            let (base, end) = full.rsplit_once('.').unwrap_or((&full, ""));
            let split = end.eq_ignore_ascii_case("gltf");
            let end = if split { "glb" } else { end };
            let name = self.free_name(folder, base, &format!(".{end}"));
            let copy = || {
                let target = self.project.path(&name);
                std::fs::create_dir_all(self.project.path(folder))
                    .and_then(|()| match split {
                        true => std::fs::read(file),
                        false => std::fs::copy(file, &target).map(|_| Vec::new()),
                    })
                    .map_err(|error| error.to_string())
                    .and_then(|bytes| match split {
                        true => pack_file(file, &bytes).and_then(|packed| {
                            std::fs::write(&target, packed).map_err(|error| error.to_string())
                        }),
                        false => Ok(()),
                    })
            };
            match copy() {
                Ok(_) => log::info!("imported {name}"),
                Err(error) => log::error!("could not import {}: {error}", file.display()),
            }
        }
        self.refresh();
    }

    /// Saves what is being edited: the scene, or a prefab.
    pub fn save(&mut self) -> bool {
        self.commit();
        let prefab = self.prefab().map(|open| open.name.clone());
        let result = match &prefab {
            Some(name) => self.save_prefab(name),
            None => self.write_scene(),
        };
        match result {
            Ok(()) => {
                self.saved = self.document.clone();
                self.renew_recovery();
                self.refresh();
                self.portrait_in.get_or_insert(PORTRAIT_AFTER);
                self.say(format!("Saved {}", self.open_name()));
                true
            }
            Err(error) => {
                log::error!("could not save: {error}");
                self.say("Could not save, see the console");
                false
            }
        }
    }

    fn write_scene(&self) -> Result<(), String> {
        let text = self.document.to_scene(None).to_ron();
        let text = text.map_err(|error| error.to_string())?;
        self.write_materials(&text)?;
        self.write_grounds(&text)?;
        self.write_levels(&text)?;
        self.project.write(&self.scene_name, &text)
    }

    /// The same for ground, as [`Self::write_materials`].
    pub(super) fn write_grounds(&self, text: &str) -> Result<Vec<String>, String> {
        let mut written = Vec::new();
        for (name, ground) in &self.document.grounds {
            let known = self.saved.grounds.get(name);
            let is_new = !self.project.path(name).exists();
            // One that was made and taken away again needs no file.
            let wanted = match is_new {
                true => text.contains(name.as_str()),
                false => known.is_none_or(|old| !Arc::ptr_eq(old, ground) && old != ground),
            };
            if wanted {
                self.project.write(name, ground.to_bytes())?;
                written.push(name.clone());
            }
        }
        Ok(written)
    }

    /// Writes the materials that changed, and those without a file that `text`
    /// uses. Returns their names.
    pub(super) fn write_materials(&self, text: &str) -> Result<Vec<String>, String> {
        let mut written = Vec::new();
        for (name, file) in &self.document.materials {
            let known = self.saved.materials.get(name);
            let changed = known.is_none_or(|old| old != file);
            let missing = || text.contains(name) && !self.project.path(name).exists();
            if !changed && !missing() {
                continue;
            }
            let text = ron::ser::to_string_pretty(&**file, Default::default())
                .map_err(|error| error.to_string())?;
            self.project.write(name, &text)?;
            written.push(name.clone());
        }
        Ok(written)
    }

    pub(super) fn look_for_recovery(&mut self) {
        let Ok(text) = std::fs::read_to_string(self.project.path(RECOVERY)) else {
            return;
        };
        match ron::from_str(&text) {
            Ok(recovery) => self.dialog = Some(Dialog::Recover(Box::new(recovery))),
            Err(error) => log::warn!("could not read the recovery file: {error}"),
        }
    }

    pub fn recover(&mut self, recovery: Recovery) {
        let mut materials = self.saved.materials.clone();
        let recovered = recovery.materials.into_iter();
        materials.extend(recovered.map(|(name, file)| (name, Arc::new(file))));
        // The file on disk stays what undoing everything leads back to.
        if recovery.scene_name != self.scene_name {
            match Scene::read(self.project.path(&recovery.scene_name)) {
                Ok(scene) => self.replace_scene(recovery.scene_name, &scene),
                Err(_) => self.replace_scene(recovery.scene_name, &recovery.scene),
            }
        }
        self.document = Document::from_scene(&recovery.scene, materials);
        self.document.grounds = self.saved.grounds.clone();
        self.document.levels = self.saved.levels.clone();
        for (name, text) in recovery.grounds {
            match Volume::from_text(&text) {
                Ok(ground) => {
                    self.document.grounds.insert(name, Arc::new(ground));
                }
                Err(error) => log::error!("{name}: {error}"),
            }
        }
        for (name, text) in recovery.levels {
            if let Err(error) = self.document.levels.read(&name, &text) {
                log::error!("{name}: {error}");
            }
        }
        self.commit();
        for (name, scene) in recovery.prefabs {
            if let Err(problem) = self.recover_prefab(&name, scene) {
                log::error!("{name}: {problem}");
                break;
            }
        }
        self.write_recovery();
        self.say("Recovered. Save to keep it.");
    }

    pub fn forget_recovery(&mut self) {
        // Only ever written by the editor. Missing is fine.
        std::fs::remove_file(self.project.path(RECOVERY)).ok();
        self.autosaved = (Instant::now(), self.document.clone());
    }

    /// Writes the recovery file anew when other things are open or saved, or
    /// removes it if there is nothing left to lose.
    pub(super) fn renew_recovery(&mut self) {
        if self.recovery_is_undecided() {
            return;
        }
        match self.is_any_changed() {
            true => self.write_recovery(),
            false => self.forget_recovery(),
        }
    }

    /// The graphics card is gone. What is not saved goes into the recovery file, in
    /// case the editor has to start again.
    pub fn lose_graphics(&mut self) {
        self.thumbs.forget();
        if !self.recovery_is_undecided() && self.is_any_changed() {
            self.write_recovery();
        }
    }

    /// A recovery file that nobody decided about yet must survive.
    pub(super) fn recovery_is_undecided(&self) -> bool {
        matches!(self.dialog, Some(Dialog::Recover(_)))
    }

    pub(super) fn autosave(&mut self) {
        if self.recovery_is_undecided()
            || self.autosaved.0.elapsed() < AUTOSAVE_AFTER
            || self.document.is_same(&self.autosaved.1)
        {
            return;
        }
        self.write_recovery();
    }

    pub fn write_recovery(&mut self) {
        self.autosaved = (Instant::now(), self.document.clone());
        let materials = self.document.materials.iter();
        let is_changed = |(name, ground): &(&String, &Arc<Volume>)| {
            let saved = self.saved.grounds.get(*name);
            !saved.is_some_and(|saved| Arc::ptr_eq(saved, ground))
        };
        let grounds = self.document.grounds.iter().filter(is_changed);
        let recovery = Recovery {
            grounds: grounds
                .map(|(name, ground)| (name.clone(), ground.to_text()))
                .collect(),
            levels: self.document.levels.changed(&self.saved.levels),
            scene_name: self.scene_name.clone(),
            scene: self.scene_document().to_scene(None),
            prefabs: self.open_prefabs(),
            materials: materials
                .map(|(name, file)| (name.clone(), (**file).clone()))
                .collect(),
        };
        let written = ron::to_string(&recovery)
            .map_err(|error| error.to_string())
            .and_then(|text| self.project.write(RECOVERY, &text));
        if let Err(error) = written {
            log::warn!("could not write the recovery file: {error}");
        }
    }
}

pub(super) fn loaded_grounds(world: &World) -> BTreeMap<String, Arc<Volume>> {
    let known = world.resource::<Assets<Volume>>();
    let names = known
        .names()
        .into_iter()
        .filter(|name| *name != BUILTIN_TERRAIN);
    names
        .filter_map(|name| {
            let ground = known.get(known.find(name)?)?;
            Some((name.to_string(), Arc::new(ground.clone())))
        })
        .collect()
}

/// What is left of a name that is fine for a file.
pub fn safe_name(name: &str, other: &str) -> String {
    let safe: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || " -_".contains(*c))
        .collect();
    let safe = safe.trim();
    if safe.is_empty() { other } else { safe }.into()
}

/// "images/big tree.png" becomes "big tree", and "models/tree.glb#Leaves"
/// becomes "Leaves".
pub fn file_label(name: &str) -> String {
    if let Some((_, part)) = name.split_once('#') {
        return part.into();
    }
    let file = name.rsplit('/').next().unwrap_or(name);
    file.split('.').next().unwrap_or(file).into()
}

/// When a file was written, and its size: two quick changes can have the same time.
pub type Stamp = (SystemTime, u64);

pub fn stamp(path: &Path) -> Option<Stamp> {
    let data = std::fs::metadata(path).ok()?;
    Some((data.modified().ok()?, data.len()))
}
