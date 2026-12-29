use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::query::Allow;
use real_engine::prelude::*;
use ron::ser::PrettyConfig;
use ron::value::RawValue;
use serde::{Deserialize, Serialize};

use crate::registry::Registry;
use crate::Loading;

/// The file format this engine writes. Raise it when the format changes, and
/// convert older files in [`migrate`].
pub const VERSION: u32 = 1;

/// How deep prefabs may contain each other before it is treated as a loop.
const MAX_PREFAB_DEPTH: u32 = 16;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scene {
    pub version: u32,
    /// Sky, fog and shadows. `None` leaves the current ones, which suits scenes
    /// that are added to others. [`capture`] does not fill it in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<Environment>,
    #[serde(default)]
    pub entities: Vec<SceneEntity>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SceneEntity {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Position of the parent in [`Scene::entities`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<usize>,
    /// Start from this prefab. `components` then replace the prefab's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prefab: Option<String>,
    pub components: BTreeMap<String, Box<RawValue>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SceneError {
    /// The text is not a valid scene file.
    Syntax(String),
    /// The file was written by a newer engine.
    TooNew(u32),
    /// The entity at this position has a missing or looping parent.
    Parent(usize),
    MissingPrefab(String),
    MissingScene(String),
    PrefabLoop(String),
    Component {
        entity: String,
        component: String,
        problem: String,
    },
    File(String),
}

impl fmt::Display for SceneError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Syntax(problem) => write!(f, "the scene file is not valid: {problem}"),
            Self::TooNew(version) => write!(
                f,
                "the scene uses format {version}, but this engine only knows up to {VERSION}"
            ),
            Self::Parent(index) => write!(f, "entity {index} has a missing or looping parent"),
            Self::MissingPrefab(name) => write!(f, "there is no prefab named `{name}`"),
            Self::MissingScene(name) => write!(f, "there is no scene named `{name}`"),
            Self::PrefabLoop(name) => write!(f, "prefab `{name}` contains itself"),
            Self::Component {
                entity,
                component,
                problem,
            } => write!(f, "`{component}` on `{entity}`: {problem}"),
            Self::File(problem) => write!(f, "could not access the scene file: {problem}"),
        }
    }
}

impl std::error::Error for SceneError {}

/// Which loaded scene an entity belongs to.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SceneId(u64);

/// Position in the scene file. Entity IDs are reused in any order, so without
/// this every save would shuffle the file.
#[derive(Component, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct FileOrder(usize);

/// The order in which files list objects: which scene, and where in it. Those
/// that no file has come last.
pub fn place_in_file(world: &World, entity: Entity) -> (u64, usize) {
    let scene = world.get::<SceneId>(entity).map_or(u64::MAX, |id| id.0);
    let order = world.get::<FileOrder>(entity);
    (scene, order.map_or(usize::MAX, |order| order.0))
}

/// Scenes that others can include by name.
#[derive(Resource, Debug, Default)]
pub struct Prefabs(pub HashMap<String, Scene>);

impl Prefabs {
    /// Whether `inner` is somewhere inside of `outer`, also when a prefab in
    /// between brings it along. A prefab is not inside of itself, unless it
    /// is damaged.
    pub fn contains(&self, outer: &str, inner: &str) -> bool {
        let mut known = HashSet::new();
        let mut waiting = vec![outer];
        while let Some(name) = waiting.pop() {
            let parts = self.0.get(name).into_iter().flat_map(|s| &s.entities);
            for part in parts.filter_map(|part| part.prefab.as_deref()) {
                if part == inner {
                    return true;
                }
                if known.insert(part) {
                    waiting.push(part);
                }
            }
        }
        false
    }
}

/// The scenes a game can switch between with [`change`].
#[derive(Resource, Debug, Default, Clone)]
pub struct Scenes {
    pub all: HashMap<String, Scene>,
    pub current: String,
    /// What [`change`] showed last. It differs each time, also for the same scene.
    pub shown: Option<SceneId>,
}

/// Stays when the scene is changed, with everything that belongs to it.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Keep;

/// The prefab an entity was created from.
#[derive(Component, Debug, Clone)]
pub struct Prefab(pub String);

/// Marks the inner entities of a prefab. They come from the prefab's own file,
/// so scenes do not save them again.
#[derive(Component, Debug, Clone, Copy)]
pub struct FromPrefab;

/// Marks objects that an editor put into the world one by one, without the [`SceneId`]
/// that those of a file have.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct OfEditor;

/// Components from the file that are not registered. They are kept, so saving
/// a scene never loses data that this program does not know.
#[derive(Component, Debug, Clone, Default)]
pub struct UnknownComponents(BTreeMap<String, Box<RawValue>>);

impl Scene {
    pub fn from_ron(text: &str) -> Result<Self, SceneError> {
        let scene: Self =
            ron::from_str(text).map_err(|error| SceneError::Syntax(error.to_string()))?;
        if scene.version > VERSION {
            return Err(SceneError::TooNew(scene.version));
        }
        Ok(migrate(scene))
    }

    pub fn to_ron(&self) -> Result<String, SceneError> {
        ron::ser::to_string_pretty(self, PrettyConfig::default().new_line("\n"))
            .map_err(|error| SceneError::Syntax(error.to_string()))
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn read(path: impl AsRef<std::path::Path>) -> Result<Self, SceneError> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path)
            .map_err(|error| SceneError::File(format!("{}: {error}", path.display())))?;
        Self::from_ron(&text)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn write(&self, path: impl AsRef<std::path::Path>) -> Result<(), SceneError> {
        let path = path.as_ref();
        crate::save::write_safely(path, &self.to_ron()?)
            .map_err(|error| SceneError::File(format!("{}: {error}", path.display())))
    }
}

/// Brings scenes from older formats up to date.
fn migrate(mut scene: Scene) -> Scene {
    // Version 1 is the first format, so there is nothing to convert yet.
    scene.version = VERSION;
    scene
}

/// Adds a scene to the world, next to what is already there. If anything is
/// wrong, the world is left without any of the scene's entities.
pub fn spawn(world: &mut World, scene: &Scene) -> Result<SceneId, SceneError> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let id = SceneId(NEXT.fetch_add(1, Ordering::Relaxed));
    if let Some(mut loading) = world.get_resource_mut::<Loading>() {
        let prefabs = scene.entities.iter();
        for name in prefabs.filter_map(|entity| entity.prefab.as_ref()) {
            loading.hurry(name);
        }
    }
    let registry = world.resource::<Registry>().clone();
    let mut spawned = Vec::new();
    let result = spawn_entities(world, &registry, scene, id, 0, None, &mut spawned);
    if let Err(error) = result {
        for entity in spawned {
            world.try_despawn(entity).ok();
        }
        return Err(error);
    }
    // Only now everything is inside of what it belongs to.
    for entity in spawned {
        if !crate::is_active(world, entity) {
            crate::show_active(world, entity);
        }
    }
    if let Some(environment) = &scene.environment {
        world.insert_resource(environment.clone());
    }
    Ok(id)
}

/// Adds a single entity, with everything its prefab contains. Ignores
/// `parent`.
pub fn spawn_one(world: &mut World, description: &SceneEntity) -> Result<Entity, SceneError> {
    let scene = Scene {
        version: VERSION,
        environment: None,
        entities: vec![SceneEntity {
            parent: None,
            ..description.clone()
        }],
    };
    let id = spawn(world, &scene)?;
    let entity = world
        .query_filtered::<(Entity, &SceneId), With<FileOrder>>()
        .iter(world)
        .find(|(_, member)| **member == id)
        .map(|(entity, _)| entity);
    Ok(entity.expect("the scene has one entity"))
}

/// Removes all objects except those marked with [`Keep`] and what belongs to
/// them, and shows another of the [`Scenes`]. Nothing changes if there is no
/// such scene.
pub fn change(world: &mut World, name: &str) -> Result<SceneId, SceneError> {
    let mut scenes = world.resource_mut::<Scenes>();
    let Some(scene) = scenes.all.get(name).cloned() else {
        return Err(SceneError::MissingScene(name.into()));
    };
    scenes.current = name.into();
    crate::loading::finish(world, name);
    type Object = Or<(With<Transform>, With<Name>, With<SceneId>)>;
    let old: Vec<Entity> = world
        .query_filtered::<Entity, (Object, Without<Generated>, Allow<Disabled>)>()
        .iter(world)
        .filter(|&entity| !is_kept(world, entity))
        .collect();
    for entity in old {
        // It may be gone already, together with its parent.
        world.try_despawn(entity).ok();
    }
    let id = spawn(world, &scene)?;
    world.resource_mut::<Scenes>().shown = Some(id);
    Ok(id)
}

/// Adds the objects of one of the [`Scenes`] to those that are there, and gives back the
/// ones that are in no other. The sky and the light around everything stay as they are.
pub fn add(world: &mut World, name: &str) -> Result<Vec<Entity>, SceneError> {
    let Some(scene) = world.resource::<Scenes>().all.get(name) else {
        return Err(SceneError::MissingScene(name.into()));
    };
    let scene = Scene {
        environment: None,
        ..scene.clone()
    };
    let id = spawn(world, &scene)?;
    let mut tops: Vec<(usize, Entity)> = world
        .query_filtered::<(Entity, &SceneId, &FileOrder), (Without<ChildOf>, Allow<Disabled>)>()
        .iter(world)
        .filter(|(_, member, _)| **member == id)
        .map(|(entity, _, order)| (order.0, entity))
        .collect();
    tops.sort();
    Ok(tops.into_iter().map(|(_, entity)| entity).collect())
}

fn is_kept(world: &World, entity: Entity) -> bool {
    let above = |entity: &Entity| world.get::<ChildOf>(*entity).map(ChildOf::parent);
    std::iter::successors(Some(entity), above).any(|entity| world.get::<Keep>(entity).is_some())
}

/// Finds a file by its whole name, or by the part that people see:
/// "level 1" for "scenes/level 1.scene.ron".
pub fn match_name<'a>(
    names: impl Iterator<Item = &'a str> + Clone,
    wanted: &str,
) -> Option<&'a str> {
    let label = |name: &'a str| {
        let file = name.rsplit('/').next().unwrap_or(name);
        file.split('.').next().unwrap_or(file)
    };
    let exact = names.clone().find(|name| *name == wanted);
    exact.or_else(|| names.clone().find(|name| label(name) == wanted))
}

/// Removes everything a scene added.
pub fn unload(world: &mut World, id: SceneId) {
    let members: Vec<Entity> = world
        .query_filtered::<(Entity, &SceneId), Allow<Disabled>>()
        .iter(world)
        .filter(|(_, member)| **member == id)
        .map(|(entity, _)| entity)
        .collect();
    for entity in members {
        // Children may already be gone together with their parent.
        world.try_despawn(entity).ok();
    }
}

/// Where something went that older versions of the engine had.
fn moved(component: &str) -> Option<&'static str> {
    match component {
        "MeltWeapon" => Some(". The Melt Gun is in the library now: add it from there"),
        _ => None,
    }
}

/// Spawns `scene`. For a prefab, its first entity is merged into `root`.
fn spawn_entities(
    world: &mut World,
    registry: &Registry,
    scene: &Scene,
    id: SceneId,
    depth: u32,
    root: Option<Entity>,
    spawned: &mut Vec<Entity>,
) -> Result<(), SceneError> {
    check_parents(scene)?;
    let entities: Vec<Entity> = (0..scene.entities.len())
        .map(|index| match root {
            Some(root) if index == 0 => root,
            Some(_) => world.spawn((id, FromPrefab)).id(),
            None => world.spawn((id, FileOrder(index))).id(),
        })
        .collect();
    let new = root.is_some() as usize;
    spawned.extend(entities.iter().skip(new));

    for (index, (description, &entity)) in scene.entities.iter().zip(&entities).enumerate() {
        match description.parent {
            Some(parent) => {
                world.entity_mut(entity).insert(ChildOf(entities[parent]));
            }
            // Everything in a prefab hangs below its first entity.
            None if index > 0 => {
                if let Some(root) = root {
                    world.entity_mut(entity).insert(ChildOf(root));
                }
            }
            None => {}
        }

        if let Some(name) = &description.prefab {
            if depth >= MAX_PREFAB_DEPTH {
                return Err(SceneError::PrefabLoop(name.clone()));
            }
            let prefab = world
                .resource::<Prefabs>()
                .0
                .get(name)
                .cloned()
                .ok_or_else(|| SceneError::MissingPrefab(name.clone()))?;
            spawn_entities(
                world,
                registry,
                &prefab,
                id,
                depth + 1,
                Some(entity),
                spawned,
            )?;
            world.entity_mut(entity).insert(Prefab(name.clone()));
        }

        if let Some(name) = &description.name {
            world.entity_mut(entity).insert(Name::new(name.clone()));
        }
        let mut unknown = BTreeMap::new();
        for (name, value) in &description.components {
            let Some(entry) = registry.entries.get(name) else {
                let more = moved(name).unwrap_or_default();
                log::warn!("scene contains an unknown component `{name}`{more}");
                unknown.insert(name.clone(), value.clone());
                continue;
            };
            (entry.load)(world, entity, value).map_err(|problem| SceneError::Component {
                entity: description
                    .name
                    .clone()
                    .unwrap_or_else(|| format!("entity {index}")),
                component: name.clone(),
                problem,
            })?;
        }
        if !unknown.is_empty() {
            world.entity_mut(entity).insert(UnknownComponents(unknown));
        }
    }
    Ok(())
}

fn check_parents(scene: &Scene) -> Result<(), SceneError> {
    let count = scene.entities.len();
    for start in 0..count {
        let mut current = start;
        // A valid chain reaches a root within `count` steps.
        for step in 0.. {
            match scene.entities[current].parent {
                None => break,
                Some(parent) if parent < count && step < count => current = parent,
                Some(_) => return Err(SceneError::Parent(start)),
            }
        }
    }
    Ok(())
}

/// One entity as it is written in a scene, without its parent.
fn describe(
    world: &mut World,
    registry: &Registry,
    entity: Entity,
) -> Result<SceneEntity, SceneError> {
    let name = world.get::<Name>(entity).map(|name| name.to_string());
    let prefab = world.get::<Prefab>(entity).map(|prefab| prefab.0.clone());
    let mut components = world
        .get::<UnknownComponents>(entity)
        .map(|unknown| unknown.0.clone())
        .unwrap_or_default();
    for (component, entry) in &registry.entries {
        let value = (entry.save)(world, entity).map_err(|problem| SceneError::Component {
            entity: name.clone().unwrap_or_else(|| entity.to_string()),
            component: component.clone(),
            problem,
        })?;
        if let Some(value) = value {
            components.insert(component.clone(), value);
        }
    }
    Ok(SceneEntity {
        name,
        parent: None,
        prefab,
        components,
    })
}

/// Adds an entity like another one, with everything inside of it as it is now.
/// What a prefab brought along comes from the prefab again. Gives each entity
/// that was copied with its copy, beginning with `entity`.
pub fn copy(world: &mut World, entity: Entity) -> Result<Vec<(Entity, Entity)>, SceneError> {
    let registry = world.resource::<Registry>().clone();
    let mut scene = Scene {
        version: VERSION,
        environment: None,
        entities: Vec::new(),
    };
    let mut originals = Vec::new();
    let mut open = vec![(entity, None, false)];
    while let Some((entity, parent, in_prefab)) = open.pop() {
        if world.get::<Generated>(entity).is_some() {
            continue;
        }
        let mut inside = (parent, in_prefab);
        if !in_prefab || world.get::<FromPrefab>(entity).is_none() {
            let mut description = describe(world, &registry, entity)?;
            description.parent = parent;
            inside = (Some(originals.len()), description.prefab.is_some());
            originals.push(entity);
            scene.entities.push(description);
        }
        let children = world.get::<Children>(entity);
        let children = children.into_iter().flatten().rev();
        open.extend(children.map(|child| (*child, inside.0, inside.1)));
    }
    let id = spawn(world, &scene)?;
    let mut copies: Vec<(usize, Entity)> = world
        .query_filtered::<(Entity, &SceneId, &FileOrder), Allow<Disabled>>()
        .iter(world)
        .filter(|(_, member, _)| **member == id)
        .map(|(entity, _, order)| (order.0, entity))
        .collect();
    copies.sort();
    let copies = copies.into_iter().map(|(_, copy)| copy);
    Ok(originals.into_iter().zip(copies).collect())
}

/// Turns the entities of a loaded scene back into a file. Pass `None` to save
/// every named or registered entity in the world.
pub fn capture(world: &mut World, id: Option<SceneId>) -> Result<Scene, SceneError> {
    let registry = world.resource::<Registry>().clone();
    let mut entities: Vec<_> = world
        .query_filtered::<(Entity, Option<&SceneId>, Option<&FileOrder>), (Without<FromPrefab>, Without<Generated>, Allow<Disabled>)>()
        .iter(world)
        .filter(|(_, member, _)| id.is_none() || member.copied() == id)
        .map(|(entity, member, order)| {
            // New entities have no order yet and go to the end.
            let order = order.map_or(usize::MAX, |order| order.0);
            (member.copied(), order, entity)
        })
        .collect();
    entities.sort();

    let mut kept = Vec::new();
    for (_, _, entity) in entities {
        let description = describe(world, &registry, entity)?;
        if description.name.is_some()
            || description.prefab.is_some()
            || !description.components.is_empty()
        {
            kept.push((entity, description));
        }
    }

    let positions: HashMap<Entity, usize> = kept
        .iter()
        .enumerate()
        .map(|(index, (entity, _))| (*entity, index))
        .collect();
    let entities = kept
        .into_iter()
        .map(|(entity, mut description)| {
            description.parent = world
                .get::<ChildOf>(entity)
                .and_then(|child| positions.get(&child.parent()).copied());
            description
        })
        .collect();
    Ok(Scene {
        version: VERSION,
        environment: None,
        entities,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugin(crate::plugin);
        app
    }

    fn position(app: &mut App, name: &str) -> Vec3 {
        app.world
            .query::<(&Name, &GlobalTransform)>()
            .iter(&app.world)
            .find(|(found, _)| found.as_str() == name)
            .map(|(_, transform)| transform.translation())
            .unwrap()
    }

    #[test]
    fn scenes_survive_saving_and_loading() {
        let mut first = app();
        let mesh = Mesh::plane(1.0, 1);
        let renderer = MeshRenderer {
            mesh: first
                .world
                .resource_mut::<Assets<Mesh>>()
                .add_named("floor", mesh.clone()),
            material: first
                .world
                .resource_mut::<Assets<Material>>()
                .add_named("snow", Material::snow_ice()),
        };
        let parent = first
            .world
            .spawn((Name::new("parent"), Transform::from_xyz(1.0, 0.0, 0.0)))
            .id();
        first.world.spawn((
            Name::new("child"),
            Transform::from_xyz(0.0, 2.0, 0.0),
            renderer,
            ChildOf(parent),
        ));
        first.world.spawn(Camera::orthographic(9.0));
        let text = capture(&mut first.world, None).unwrap().to_ron().unwrap();

        let mut second = app();
        let scene = Scene::from_ron(&text).unwrap();
        // The assets are missing, so nothing at all may be left behind.
        let before = second
            .world
            .query::<&Transform>()
            .iter(&second.world)
            .count();
        assert!(spawn(&mut second.world, &scene).is_err());
        assert_eq!(
            second
                .world
                .query::<&Transform>()
                .iter(&second.world)
                .count(),
            before
        );

        second
            .world
            .resource_mut::<Assets<Mesh>>()
            .add_named("floor", mesh);
        second
            .world
            .resource_mut::<Assets<Material>>()
            .add_named("snow", Material::snow_ice());
        let id = spawn(&mut second.world, &scene).unwrap();
        second.tick(0.0);
        assert_eq!(position(&mut second, "child"), Vec3::new(1.0, 2.0, 0.0));
        let again = capture(&mut second.world, Some(id)).unwrap();
        assert_eq!(again.to_ron().unwrap(), text);

        unload(&mut second.world, id);
        assert_eq!(
            second.world.query::<&SceneId>().iter(&second.world).count(),
            0
        );
    }

    #[test]
    fn prefabs_can_be_overridden_and_unknown_components_are_kept() {
        let mut app = app();
        let tree = r#"(version: 1, entities: [
            (name: Some("tree"), components: {"Transform": (translation: (9, 9, 9))}),
            (name: Some("leaves"), parent: Some(0), components: {"Transform": (translation: (0, 3, 0))}),
        ])"#;
        app.world
            .resource_mut::<Prefabs>()
            .0
            .insert("tree".into(), Scene::from_ron(tree).unwrap());
        let scene = Scene::from_ron(
            r#"(version: 1, entities: [(prefab: Some("tree"), components: {
                "Transform": (translation: (5, 0, 0)),
                "FromTheFuture": (speed: 3),
            })])"#,
        )
        .unwrap();
        let id = spawn(&mut app.world, &scene).unwrap();
        app.tick(0.0);
        assert_eq!(position(&mut app, "leaves"), Vec3::new(5.0, 3.0, 0.0));

        let saved = capture(&mut app.world, Some(id)).unwrap();
        assert_eq!(saved.entities.len(), 1);
        assert_eq!(saved.entities[0].prefab.as_deref(), Some("tree"));
        assert!(saved.entities[0].components.contains_key("FromTheFuture"));
    }

    #[test]
    fn prefabs_know_what_is_inside_them() {
        let made_from = |names: &[&str]| {
            let parts = names
                .iter()
                .map(|name| format!("(prefab: Some({name:?})),"));
            let parts: String = parts.collect();
            Scene::from_ron(&format!("(version: 1, entities: [{parts}])")).unwrap()
        };
        let mut prefabs = Prefabs::default();
        for (name, inside) in [
            ("street", vec!["lamp", "lamp", "tree"]),
            ("lamp", vec!["bulb"]),
            ("bulb", vec![]),
            // Damaged, which must not go on forever.
            ("a", vec!["b"]),
            ("b", vec!["a"]),
        ] {
            prefabs.0.insert(name.into(), made_from(&inside));
        }
        assert!(prefabs.contains("street", "bulb"));
        assert!(!prefabs.contains("bulb", "street"));
        assert!(!prefabs.contains("street", "street"));
        assert!(prefabs.contains("a", "a"));
        assert!(!prefabs.contains("a", "lamp"));
    }

    #[test]
    fn kept_objects_stay_with_everything_inside() {
        let mut app = app();
        let scene = Scene::from_ron(
            r#"(version: 1, entities: [
                (name: Some("menu")), (name: Some("title"), parent: Some(0)),
                (name: Some("floor")),
            ])"#,
        );
        let mut scenes = Scenes::default();
        scenes.all.insert("first".into(), scene.unwrap());
        scenes
            .all
            .insert("second".into(), Scene::from_ron("(version: 1)").unwrap());
        app.world.insert_resource(scenes);
        change(&mut app.world, "first").unwrap();
        let mut names = app.world.query::<(Entity, &Name)>();
        let menu = names
            .iter(&app.world)
            .find(|(_, name)| name.as_str() == "menu");
        let menu = menu.unwrap().0;
        app.world.entity_mut(menu).insert(Keep);
        change(&mut app.world, "second").unwrap();
        let left = names.iter(&app.world).map(|(_, name)| name.as_str());
        let left: std::collections::BTreeSet<&str> = left.collect();
        assert!(left.into_iter().eq(["menu", "title"]));
    }

    #[test]
    fn broken_files_are_reported() {
        let mut app = app();
        let looped =
            Scene::from_ron("(version: 1, entities: [(parent: Some(1)), (parent: Some(0))])")
                .unwrap();
        assert_eq!(
            spawn(&mut app.world, &looped).unwrap_err(),
            SceneError::Parent(0)
        );
        assert_eq!(
            Scene::from_ron("(version: 999)").unwrap_err(),
            SceneError::TooNew(999)
        );
    }
}
