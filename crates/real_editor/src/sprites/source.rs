//! What a sprite is made from: a model or a prefab of the project. An object of
//! the scene that is more than that is saved as a prefab beside the recipe, so
//! that its pictures can be made again. Also the way back: the sprite in the
//! place of the object.

use std::collections::HashSet;

use real_engine::prelude::*;
use real_runtime::{AssetKind, PREFAB_END, SPRITE_END};
use real_scene::{Prefabs, RawValue, Scene};
use real_sprites::{is_left_out, parts_of, Pictures, SpriteRecipe};

use super::{prefab_of, State};
use crate::document::Id;
use crate::workspace::{file_label, safe_name, Dialog, Workspace};

/// What the copy of an object has behind the name of its recipe.
const COPY: &str = " 3D";
/// What still makes sense on a flat picture, and so stays.
const STAYS: [&str; 2] = ["AudioSource", "Scripts"];

/// The prefab in which a recipe keeps an object of a scene.
pub fn copy_of(file: &str) -> String {
    let name = file.strip_suffix(SPRITE_END).unwrap_or(file);
    format!("{name}{COPY}{PREFAB_END}")
}

/// An object of the scene, as a source of pictures.
struct Stands {
    /// The model or prefab that shows exactly the same, if there is one.
    same: Option<String>,
    /// Around the upright axis, in degrees.
    turn: f32,
    /// The object with everything inside it.
    scene: Scene,
}

impl Workspace {
    /// The models and prefabs that sprites can be made from. Those that show
    /// sprites or belong to one are left out.
    pub fn sprite_sources(&self) -> Vec<(AssetKind, String)> {
        let recipes = self.known_sprites();
        let is_own = |name: &str| {
            let mut files = recipes.keys();
            files.any(|file| prefab_of(file) == name || copy_of(file) == name)
        };
        let prefabs = &self.live.app.world.resource::<Prefabs>().0;
        // Interfaces and sounds have no pictures.
        let is_seen = |name: &str| {
            let scene = prefabs.get(name);
            scene.is_some_and(|scene| {
                let mut parts = scene.entities.iter();
                parts.any(|part| {
                    let mut names = part.components.keys();
                    part.prefab.is_some()
                        || names.any(|name| name != "Transform" && !is_left_out(name))
                })
            })
        };
        let fits = |(kind, name): &&(AssetKind, String)| match kind {
            AssetKind::Model => true,
            AssetKind::Prefab => !is_own(name) && is_seen(name),
            _ => false,
        };
        self.assets.iter().filter(fits).cloned().collect()
    }

    /// Whether [`Self::sprite_of_object`] can do something with this object.
    pub fn can_be_flat(&self, id: Id) -> bool {
        self.play.is_none()
            && self.document.get(id).is_some()
            && !self.is_interface(id)
            && self.sprite_shown_by(id).is_none()
    }

    /// The recipe whose sprite an object of the scene shows, if any.
    pub fn sprite_shown_by(&self, id: Id) -> Option<String> {
        let prefab = self.document.get(id)?.prefab.as_ref()?;
        let mut files = self.known_sprites().keys();
        files.find(|file| prefab_of(file) == *prefab).cloned()
    }

    /// How an object stands in the scene.
    fn stands(&self, id: Id) -> Result<Stands, String> {
        let node = self.document.get(id).ok_or("The object is gone.")?;
        let prefabs = &self.live.app.world.resource::<Prefabs>().0;
        let first = node.prefab.as_ref().and_then(|name| prefabs.get(name));
        let first = first.and_then(|scene| scene.entities.first());
        let given = first.and_then(|first| first.components.get("Transform"));
        let given: Option<Transform> = given.and_then(|text| text.into_rust().ok());
        // Without a place of its own, it has that of its prefab.
        let matrix = match (node.components.contains_key("Transform"), given) {
            (false, Some(given)) => self.document.parent_matrix(id) * given.matrix(),
            _ => self.document.world_matrix(id),
        };
        let (scale, rotation, _) = matrix.to_scale_rotation_translation();
        let is_upright = (rotation * Vec3::Y).y > 0.9999;
        let front = rotation * Vec3::Z;
        let turn = match is_upright {
            true => front.x.atan2(front.z).to_degrees(),
            false => 0.0,
        };
        let is_plain = |scale: Vec3| (scale - Vec3::ONE).abs().max_element() < 1e-3;
        let given_plain = given.is_none_or(|given| {
            is_plain(given.scale) && given.rotation.angle_between(Quat::IDENTITY) < 1e-3
        });
        let has_more = self.document.tree().contains_key(&Some(id));
        let mut own = node.components.keys();
        let changed = own.any(|name| name != "Transform" && !is_left_out(name));
        let is_same = !has_more && !changed && is_upright && is_plain(scale) && given_plain;

        let mut scene = self.document.to_scene(Some(&[id]));
        for entity in &mut scene.entities {
            entity.components.retain(|name, _| !is_left_out(name));
        }
        let place = Transform {
            translation: Vec3::ZERO,
            rotation: match is_upright {
                true => Quat::IDENTITY,
                false => rotation,
            },
            scale,
        };
        let place = RawValue::from_rust(&place).map_err(|error| error.to_string())?;
        let root = scene.entities.first_mut().ok_or("The object is gone.")?;
        root.components.insert("Transform".into(), place);
        Ok(Stands {
            same: node.prefab.clone().filter(|_| is_same),
            // Without the noise of calculating with angles.
            turn: (turn * 100.0).round() / 100.0,
            scene,
        })
    }

    /// Writes the materials, grounds and levels that an object uses and that
    /// are not in their files like this.
    fn write_parts(&self, scene: &Scene, text: &str) -> Result<(), String> {
        let project = &self.project;
        let prefabs = scene.entities.iter().filter_map(|e| e.prefab.as_deref());
        let prefabs: HashSet<&str> = prefabs.collect();
        let inside = prefabs.into_iter().flat_map(|name| parts_of(project, name));
        let inside: HashSet<String> = inside.collect();
        let is_used = |name: &str| inside.contains(name) || text.contains(&format!("\"{name}\""));
        let differs = |name: &str, new: &[u8]| {
            std::fs::read(project.path(name)).map_or(true, |old| old != new)
        };
        for (name, file) in &self.document.materials {
            let known = std::fs::read(project.path(name)).ok();
            let known = known.and_then(|bytes| ron::de::from_bytes(&bytes).ok());
            if is_used(name) && known.as_ref() != Some(&**file) {
                let text = ron::ser::to_string_pretty(&**file, Default::default());
                project.write(name, text.map_err(|error| error.to_string())?)?;
            }
        }
        for (name, ground) in &self.document.grounds {
            let bytes = ground.to_bytes();
            if is_used(name) && differs(name, &bytes) {
                project.write(name, bytes)?;
            }
        }
        let levels = &self.document.levels;
        for (name, map) in &levels.maps {
            if !is_used(name) {
                continue;
            }
            for name in [name, &map.tileset] {
                if let Some(text) = levels.text(name) {
                    if differs(name, text.as_bytes()) {
                        project.write(name, &text)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn write_copy(&self, file: &str, scene: &Scene) -> Result<String, String> {
        let text = scene.to_ron().map_err(|error| error.to_string())?;
        self.write_parts(scene, &text)?;
        let copy = copy_of(file);
        self.project.write(&copy, &text)?;
        Ok(copy)
    }

    /// The recipe for an object of the scene: a new one, or the one that shows
    /// just this already. Nothing of the scene changes. Returns its file.
    pub fn sprite_of_object(&mut self, id: Id, named: Option<&str>) -> Result<String, String> {
        if self.play.is_some() {
            return Err("Stop the game first".into());
        }
        let name = self.document.get(id).map(|node| node.name.clone());
        let name = name.ok_or("The object is gone.")?;
        if self.is_interface(id) {
            return Err(format!(
                "{name} is part of the interface, which is flat already"
            ));
        }
        let entity = self.live.entity(id);
        let world = &self.live.app.world;
        let seen = entity.and_then(|entity| self.picker.whole(world, entity));
        if seen.is_none() {
            return Err(format!("There is nothing to see of {name}"));
        }
        if self.sprite_shown_by(id).is_some() {
            return Err(format!("{name} is a sprite already"));
        }
        let stands = self.stands(id)?;
        let name = match (name.trim(), &stands.same) {
            ("", Some(same)) => file_label(same),
            _ => name,
        };
        let base = safe_name(named.unwrap_or(&name), "sprite");
        let copied = stands.scene.to_ron().map_err(|error| error.to_string())?;
        let shows_it = |file: &str, recipe: &SpriteRecipe| match &stands.same {
            Some(same) => recipe.model == *same && (recipe.turn - stands.turn).abs() < 0.5,
            None => {
                let copy = copy_of(file);
                let text = || std::fs::read_to_string(self.project.path(&copy)).ok();
                recipe.model == copy && text().is_some_and(|text| text == copied)
            }
        };
        let known = self.known_sprites().iter().find(|(file, known)| {
            let recipe = known.recipe.as_ref();
            recipe.is_ok_and(|recipe| shows_it(file, recipe))
        });
        if let (Some((file, _)), None) = (known, named) {
            let file = file.clone();
            // Its materials may have changed since.
            self.write_parts(&stands.scene, &copied)?;
            self.refresh();
            return Ok(file);
        }
        let file = self.free_sprite(&base);
        let model = match &stands.same {
            Some(same) => {
                self.write_parts(&stands.scene, &copied)?;
                same.clone()
            }
            None => self.write_copy(&file, &stands.scene)?,
        };
        self.refresh();
        let recipe = SpriteRecipe {
            turn: stands.turn,
            ..self.first_recipe(&model)?
        };
        self.project.write(&file, recipe.to_ron()?)?;
        self.refresh();
        Ok(file)
    }

    /// Takes an object as it is now for a recipe that has an older copy of it.
    pub fn copy_again(&mut self, file: &str, id: Id) -> Result<(), String> {
        if self.sprite_shown_by(id).is_some() {
            return Err("The object is a sprite already".into());
        }
        let stands = self.stands(id)?;
        self.write_copy(file, &stands.scene)?;
        // Two writes within one tick of the clock look like one.
        self.stamps.remove(&copy_of(file));
        self.refresh();
        Ok(())
    }

    /// Opens the window for an object of the scene.
    pub fn open_sprite_of(&mut self, id: Id) {
        match self.sprite_of_object(id, None) {
            Ok(file) => {
                self.open_sprite(Some(&file));
                let name = self.document.get(id).map(|node| node.name.clone());
                if let (Some(open), Some(name)) = (&mut self.sprites.open, name) {
                    open.object = Some((id, name));
                }
                self.dialog = Some(Dialog::Sprite);
            }
            Err(problem) => {
                log::error!("{problem}");
                self.say(problem);
            }
        }
    }

    /// Lets the sprite stand where the object is, as large as it is. The object
    /// becomes the sprite, so its name and its place among the others stay.
    /// Returns what there is to say.
    pub fn put_sprite_in_place(
        &mut self,
        file: &str,
        id: Id,
        pictures: &Pictures,
    ) -> Result<String, String> {
        if self.play.is_some() {
            return Err("Stop the game to change the scene".into());
        }
        let node = self.document.get(id).cloned();
        let node = node.ok_or("The object is not in the scene any more")?;
        if self.is_root(id) {
            return Err(
                "The object is the prefab that is being edited. Go back to the scene first".into(),
            );
        }
        let prefab = prefab_of(file);
        if let Some(problem) = self.refusal(&prefab) {
            return Err(problem);
        }
        if self
            .sprite_state(file)
            .is_none_or(|state| *state == State::New)
        {
            return Err("Its images have to be made first".into());
        }
        let matrix = self.document.world_matrix(id);
        let at = matrix.w_axis.truncate() - pictures.origin.extend(0.0);
        let local = self.document.parent_matrix(id).inverse() * Mat4::from_translation(at);
        let (scale, rotation, translation) = local.to_scale_rotation_translation();
        if !local.is_finite() || !scale.is_finite() {
            return Err("The object is inside of one that has no size".into());
        }
        // What does something in 3D and cannot on a flat picture.
        let inside = self.document.to_scene(Some(&[id])).entities;
        let prefabs = &self.live.app.world.resource::<Prefabs>().0;
        let within = node.prefab.as_ref().and_then(|name| prefabs.get(name));
        let within = within.into_iter().flat_map(|scene| &scene.entities);
        let mut gone: Vec<&str> = inside
            .iter()
            .chain(within)
            .enumerate()
            .flat_map(|(index, part)| part.components.keys().map(move |name| (index, name)))
            .filter(|(index, name)| {
                is_left_out(name) && !(*index == 0 && STAYS.contains(&name.as_str()))
            })
            .map(|(_, name)| name.as_str())
            .collect();
        gone.sort_unstable();
        gone.dedup();
        let without = match gone.is_empty() {
            true => String::new(),
            false => format!(", without its {}", gone.join(", ")),
        };
        let inner = self.document.tree().remove(&Some(id)).unwrap_or_default();
        self.document.remove(&inner);
        self.document.edit(id, |node| {
            node.prefab = Some(prefab);
            node.components
                .retain(|name, _| STAYS.contains(&name.as_str()));
            node.set_transform(&Transform {
                translation,
                rotation,
                scale,
            });
        });
        self.select(id, false);
        let name = match node.name.as_str() {
            "" => file_label(file),
            name => name.to_string(),
        };
        Ok(format!(
            "{name} is a sprite now{without}. Undo brings the object back."
        ))
    }
}
