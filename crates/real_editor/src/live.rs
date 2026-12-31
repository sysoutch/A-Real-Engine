//! A world that follows a document.

use std::collections::{HashMap, HashSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;

use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::prelude::*;
use real_audio::{Audio, Sound};
use real_engine::prelude::*;
use real_engine::render::LightGrid;
use real_scene::{OfEditor, Prefabs, Registry, SceneEntity, Scenes};
use real_script::ScriptFiles;
use real_terrain::Volume;
use real_ui::{Created, Font, UiElement};

use crate::console::About;
use crate::document::{Document, Id, Node};

/// The document entity that a world entity shows.
#[derive(Component, Debug, Clone, Copy)]
pub struct Shows(pub Id);

pub struct Live {
    pub app: App,
    entities: HashMap<Id, Entity>,
    shown: Document,
}

impl Live {
    /// A world for editing, which never runs.
    pub fn new(setup: fn(&mut App)) -> Self {
        let mut app = App::new();
        app.insert_resource(Audio::silent());
        // Every object is about to be changed, and each one is asked for by itself.
        app.insert_resource(Culling {
            joined: false,
            ..Default::default()
        });
        Self::with(app, setup)
    }

    /// A second world with the same assets and entities, ready to play.
    /// `scene` is the document's file name.
    pub fn play(
        &self,
        setup: fn(&mut App),
        document: &Document,
        scene: &str,
        silent: bool,
    ) -> Self {
        let mut app = App::new();
        if silent {
            app.insert_resource(Audio::silent());
        }
        let mut live = Self::with(app, setup);
        // Both worlds ran the same setup, so built-in handles stay valid.
        let (from, to) = (&self.app.world, &mut live.app.world);
        to.insert_resource(from.resource::<Assets<Mesh>>().clone());
        to.insert_resource(from.resource::<Assets<Image>>().clone());
        if let Some(compression) = from.get_resource::<ImageCompression>() {
            to.insert_resource(compression.clone());
        }
        // Which images and meshes take the place of others in each style.
        to.insert_resource(from.resource::<PixelImages>().clone());
        to.insert_resource(from.resource::<NormalImages>().clone());
        to.insert_resource(from.resource::<SimpleMeshes>().clone());
        to.insert_resource(from.resource::<Assets<Material>>().clone());
        to.insert_resource(from.resource::<Assets<Shader>>().clone());
        to.insert_resource(from.resource::<Assets<Sound>>().clone());
        to.insert_resource(from.resource::<Assets<AnimationClip>>().clone());
        to.insert_resource(from.resource::<Assets<Font>>().clone());
        // The shapes of plants that grew already, by those same handles.
        to.insert_resource(from.resource::<real_plants::Garden>().clone());
        to.insert_resource(from.resource::<real_props::Store>().clone());
        to.insert_resource(from.resource::<real_runtime::GeometryModels>().clone());
        to.insert_resource(from.resource::<Assets<real_geometry::Graph>>().clone());
        to.insert_resource(from.resource::<Assets<Volume>>().clone());
        to.insert_resource(from.resource::<Assets<LightGrid>>().clone());
        to.insert_resource(from.resource::<Assets<real_tiles::TileMap>>().clone());
        to.insert_resource(from.resource::<Assets<real_tiles::Tileset>>().clone());
        to.insert_resource(from.resource::<real_ui::GameTheme>().clone());
        to.insert_resource(Prefabs(from.resource::<Prefabs>().0.clone()));
        to.insert_resource(from.resource::<ScriptFiles>().clone());
        let mut scenes = from.resource::<Scenes>().clone();
        // Going back to this scene shows it as it is now, not as it was saved.
        scenes.all.insert(scene.into(), document.to_scene(None));
        scenes.current = scene.into();
        to.insert_resource(scenes);
        // Nothing stops when something is switched on, as in the finished game.
        live.app
            .world
            .init_resource::<real_engine::render::Preload>();
        live.follow(document);
        live
    }

    fn with(mut app: App, setup: fn(&mut App)) -> Self {
        app.add_plugin(real_runtime::plugin);
        setup(&mut app);
        Self {
            app,
            entities: HashMap::new(),
            shown: Document::default(),
        }
    }

    pub fn entity(&self, id: Id) -> Option<Entity> {
        self.entities.get(&id).copied()
    }

    /// The document entity that `entity` belongs to. Parts of a prefab belong to
    /// the entity that uses the prefab.
    pub fn id_of(&self, mut entity: Entity) -> Option<Id> {
        let world = &self.app.world;
        loop {
            if let Some(shows) = world.get::<Shows>(entity) {
                return Some(shows.0);
            }
            entity = world.get::<ChildOf>(entity)?.parent();
        }
    }

    /// The object that a message in the console is about, in the scene or prefab `file`.
    pub fn about(&self, entity: Entity, file: &str) -> Option<About> {
        let name = |entity| Some(self.app.world.get::<Name>(entity)?.as_str().to_string());
        let id = self.id_of(entity);
        let shown = id.and_then(|id| self.shown.get(id));
        let name = shown.map(|node| node.name.clone()).or(name(entity));
        Some(About {
            name: name.filter(|name| !name.is_empty())?,
            id,
            file: file.into(),
        })
    }

    /// Makes entities that use this prefab appear again, after it changed.
    /// Also those that only have it inside of theirs.
    pub fn forget_prefab(&mut self, name: &str) {
        let prefabs = self.app.world.resource::<Prefabs>();
        let mut outdated: HashMap<&str, bool> = HashMap::new();
        let mut entities = Vec::new();
        for (&id, &entity) in &self.entities {
            let Some(used) = self.shown.get(id).and_then(|node| node.prefab.as_deref()) else {
                continue;
            };
            let shows = || used == name || prefabs.contains(used, name);
            if *outdated.entry(used).or_insert_with(shows) {
                entities.push(entity);
            }
        }
        for entity in entities {
            self.app.world.entity_mut(entity).insert(Outdated);
        }
    }

    /// Lights what is shown with a sun of the editor's own, as long as it is
    /// `wanted` and there is no other. A prefab alone would be in the dark.
    pub fn light(&mut self, wanted: bool) {
        let world = &mut self.app.world;
        let mut suns = world.query_filtered::<(), (With<DirectionalLight>, Without<Stage>)>();
        let wanted = wanted && suns.iter(world).next().is_none();
        let mut own = world.query_filtered::<Entity, With<Stage>>();
        let own: Vec<Entity> = own.iter(world).collect();
        if wanted && own.is_empty() {
            let place = Transform {
                rotation: STAGE_SUN.normalize(),
                ..Transform::default()
            };
            world.spawn((Stage, DirectionalLight::default(), place));
        } else if !wanted {
            for entity in own {
                world.despawn(entity);
            }
        }
    }

    /// Applies everything that changed since the last call.
    pub fn follow(&mut self, document: &Document) {
        let world = &mut self.app.world;
        for (name, file) in &document.materials {
            let known = self.shown.materials.get(name);
            if known.is_some_and(|known| Arc::ptr_eq(known, file)) {
                continue;
            }
            let material = file.to_material(world);
            world
                .resource_mut::<Assets<Material>>()
                .add_named(name.clone(), material);
        }
        for (name, ground) in &document.grounds {
            let known = self.shown.grounds.get(name);
            if !known.is_some_and(|known| Arc::ptr_eq(known, ground)) {
                let mut grounds = world.resource_mut::<Assets<Volume>>();
                grounds.add_named(name.clone(), (**ground).clone());
            }
        }
        document.levels.show(&self.shown.levels, world);
        world
            .resource_mut::<Environment>()
            .set_if_neq((*document.environment).clone());

        let registry = world.resource::<Registry>().clone();
        let outdated: HashSet<Entity> = world
            .query_filtered::<Entity, (With<Outdated>, Allow<Disabled>)>()
            .iter(world)
            .collect();
        let mut rebuild = Vec::new();
        let mut patch = Vec::new();
        for &id in document.ids() {
            let (Some(new), old) = (document.get(id), self.shown.get(id)) else {
                continue;
            };
            let is_outdated = self.entity(id).is_none_or(|e| outdated.contains(&e));
            match old {
                Some(old) if !is_outdated => {
                    if Arc::ptr_eq(old, new) {
                        continue;
                    }
                    // Without the override, the prefab's own value must come back.
                    let lost = |name: &String| !new.components.contains_key(name);
                    // It turned the sun and gave it another light, which come back too.
                    if lost(&"DayCycle".to_string()) && old.components.contains_key("DayCycle")
                        || old.prefab != new.prefab
                        || (new.prefab.is_some() && old.components.keys().any(lost))
                    {
                        rebuild.push(id);
                    } else {
                        patch.push(id);
                    }
                }
                _ => rebuild.push(id),
            }
        }

        let mut moved = !rebuild.is_empty() || document.ids() != self.shown.ids();

        // Despawning takes children along, so those that stay are taken off first.
        let gone: Vec<Id> = self
            .entities
            .keys()
            .copied()
            .filter(|&id| document.get(id).is_none())
            .chain(rebuild.iter().copied())
            .collect();
        let world = &mut self.app.world;
        for id in gone {
            let Some(entity) = self.entities.remove(&id) else {
                continue;
            };
            let children: Vec<Entity> = world
                .get::<Children>(entity)
                .map(|children| children.to_vec())
                .unwrap_or_default();
            for child in children {
                if world.get::<Shows>(child).is_some() {
                    world.entity_mut(child).remove::<ChildOf>();
                }
            }
            world.try_despawn(entity).ok();
        }

        for id in rebuild {
            let node = &document.get(id).expect("comes from the document");
            let entity = spawn(world, node);
            world.entity_mut(entity).insert((Shows(id), OfEditor));
            for (name, text) in &node.components {
                insert(world, &registry, entity, node, name, text);
            }
            self.entities.insert(id, entity);
        }
        for id in patch {
            let (Some(old), Some(new)) = (self.shown.get(id), document.get(id)) else {
                continue;
            };
            let entity = self.entities[&id];
            world.entity_mut(entity).insert(Name::new(new.name.clone()));
            for name in old.components.keys() {
                if !new.components.contains_key(name) {
                    registry.remove(world, entity, name);
                }
            }
            for (name, text) in &new.components {
                if old.components.get(name) != Some(text) {
                    insert(world, &registry, entity, new, name, text);
                }
            }
        }

        for &id in document.ids() {
            let (Some(node), Some(&entity)) = (document.get(id), self.entities.get(&id)) else {
                continue;
            };
            let wanted = node.parent.and_then(|id| self.entities.get(&id)).copied();
            let current = world.get::<ChildOf>(entity).map(ChildOf::parent);
            if wanted != current {
                moved = true;
                match wanted {
                    Some(parent) => world.entity_mut(entity).insert(ChildOf(parent)),
                    None => world.entity_mut(entity).remove::<ChildOf>(),
                };
            }
        }
        // Without any that are off, now and before, there is nothing to do.
        let off = |document: &Document| {
            let mut nodes = document.ids().iter().filter_map(|id| document.get(*id));
            nodes.any(|node| node.is_off())
        };
        if off(document) || off(&self.shown) {
            for id in document.ids() {
                let top = document.get(*id).is_some_and(|node| node.parent.is_none());
                if let (true, Some(&entity)) = (top, self.entities.get(id)) {
                    real_scene::show_active(world, entity);
                }
            }
        }
        if moved {
            self.sort(document);
        }
        self.shown = document.clone();
        real_runtime::show_day(&mut self.app.world);
    }

    /// Puts children and interface elements in the order of the document.
    fn sort(&mut self, document: &Document) {
        let world = &mut self.app.world;
        for (parent, ids) in document.tree() {
            let Some(parent) = parent.and_then(|id| self.entities.get(&id)).copied() else {
                continue;
            };
            let current = world.get::<Children>(parent).map(|all| all.to_vec());
            let current = current.unwrap_or_default();
            // Those of a prefab come first.
            let inner = current.iter().copied();
            let wanted: Vec<Entity> = inner
                .filter(|&child| world.get::<Shows>(child).is_none())
                .chain(ids.iter().filter_map(|id| self.entities.get(id)).copied())
                .collect();
            if wanted != current {
                world.entity_mut(parent).replace_children(&wanted);
            }
        }
        for (index, id) in document.ids().iter().enumerate() {
            if let Some(&entity) = self.entities.get(id) {
                if world.get::<UiElement>(entity).is_some() {
                    world.entity_mut(entity).insert(Created(index as u64));
                }
            }
        }
    }

    /// Runs one frame. A crash in the game becomes an error.
    pub fn tick(&mut self, delta: f32) -> Result<(), String> {
        catch_unwind(AssertUnwindSafe(|| self.app.tick(delta))).map_err(|panic| {
            panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(|text| text.to_string()))
                .unwrap_or_else(|| "unknown problem".into())
        })
    }
}

/// Belongs to the editor and not to what is edited.
#[derive(Component)]
pub struct Stage;

/// From the front left, and high.
const STAGE_SUN: Quat = Quat::from_xyzw(-0.42, 0.34, 0.17, 0.82);

/// The entity's prefab changed.
#[derive(Component)]
struct Outdated;

fn spawn(world: &mut World, node: &Node) -> Entity {
    if node.prefab.is_some() {
        let description = SceneEntity {
            prefab: node.prefab.clone(),
            ..Default::default()
        };
        match real_scene::spawn_one(world, &description) {
            Ok(entity) => {
                // A prefab that is only a group may come without a place.
                world
                    .entity_mut(entity)
                    .insert(Name::new(node.name.clone()))
                    .insert_if_new(Transform::default());
                return entity;
            }
            Err(error) => log::error!("{}: {error}", node.name),
        }
    }
    world
        .spawn((Name::new(node.name.clone()), Transform::default()))
        .id()
}

fn insert(
    world: &mut World,
    registry: &Registry,
    entity: Entity,
    node: &Node,
    name: &str,
    text: &real_scene::RawValue,
) {
    if let Err(problem) = registry.insert(world, entity, name, text) {
        log::error!("`{name}` on `{}`: {problem}", node.name);
        registry.remove(world, entity, name);
    }
    if name == "Transform" {
        real_animation::placed(world, entity);
    }
}
