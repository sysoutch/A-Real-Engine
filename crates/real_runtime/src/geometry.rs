//! Shows models that are built by geometry nodes, see `real_geometry`.
//!
//! A model is built at once when its object appears, so that nobody falls
//! through a bridge that is still on its way. When its values change later, it
//! is built in the background, and the old one stays until then.

use std::sync::{Arc, Mutex, PoisonError, TryLockError};

use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::world::DeferredWorld;
use real_engine::background::{Task, Worker};
use real_engine::prelude::*;
use real_engine::render::Uploads;
use real_geometry::{Cache, Catalogue, Graph, Mistake, Part, Settings};
use real_scene::{Hint, Registry};
use real_script::ScriptApi;
use serde::{Deserialize, Serialize};

use crate::MeshCollider;

/// So many models are kept before unused ones go. Pulling a slider makes a new
/// one with every step.
const SPARE: usize = 24;
/// How long building may take in each frame, in milliseconds. Only browsers do
/// it between frames, and always finish the model they began.
const BUILD_FOR: f32 = 4.0;
/// So many models wait to be built at once. With more, they would be out of
/// date when it is their turn.
const MOST_WAITING: usize = 4;
/// What no node gave a material, on an object that has none either.
const PLAIN: &str = "default";

/// Shows the model that a graph of geometry nodes builds.
#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[component(on_insert = appeared, on_remove = went)]
#[serde(default)]
pub struct GeometryNodes {
    /// The file with the graph, which ends in `.geometry.ron`.
    pub file: String,
    /// For all parts that no node gave a material.
    pub material: String,
    /// What this object gives to the variables of the graph. The others have
    /// the values of the file.
    pub settings: Settings,
}

impl Default for GeometryNodes {
    fn default() -> Self {
        Self {
            file: String::new(),
            material: PLAIN.into(),
            settings: Settings::new(),
        }
    }
}

/// A part of a model that was built: everything with the same material.
#[derive(Component, Debug, Clone, Copy)]
pub struct GeometryPart;

/// What a model is built from. The same leads to the same model.
#[derive(Debug, Clone, PartialEq)]
struct Recipe {
    graph: Handle<Graph>,
    /// Another one after the file changed.
    version: Option<u64>,
    settings: Settings,
}

struct Model {
    recipe: Recipe,
    /// `None` if the graph has a mistake.
    parts: Option<Vec<Piece>>,
}

/// Everything of a model with the same material.
struct Piece {
    material: String,
    mesh: Handle<Mesh>,
    /// For the low-poly look, if it has fewer triangles there.
    simple: Option<Handle<Mesh>>,
}

impl Model {
    fn meshes(&self) -> impl Iterator<Item = Handle<Mesh>> + '_ {
        let pieces = self.parts.iter().flatten();
        pieces.flat_map(|piece| [Some(piece.mesh), piece.simple].into_iter().flatten())
    }
}

/// The models that were built. Objects with the same values share one.
#[derive(Resource, Default, Clone)]
pub struct GeometryModels {
    known: Vec<Arc<Model>>,
    /// Meshes that nothing shows any more, to be written over.
    spare: Vec<Handle<Mesh>>,
}

/// Each part, and the same one for the low-poly look.
type Built = Result<Vec<(Part, Option<Mesh>)>, String>;

/// A model that is built in the background.
struct Job {
    entity: Entity,
    recipe: Recipe,
    file: String,
    graph: Arc<Graph>,
    cache: Arc<Mutex<Cache>>,
    built: Option<Built>,
}

impl Task for Job {
    fn step(&mut self) -> bool {
        let built = build(&self.cache, &self.file, &self.graph, &self.recipe.settings);
        self.built = Some(built);
        true
    }
}

/// Only the functions here use the worker. The lock is for its
/// tasks, which cannot be shared.
#[derive(Resource, Default)]
struct Builder {
    worker: Mutex<Worker<Job>>,
    /// What is on its way, and for which objects.
    waiting: Vec<(Entity, Recipe)>,
    /// The object whose turn was last. The ones after it come first, so that
    /// one that changes all the time does not keep the others from theirs.
    last: Option<Entity>,
    cache: Arc<Mutex<Cache>>,
}

/// What an object shows now.
#[derive(Component)]
struct Shown {
    /// `None` while there is no such file.
    model: Option<Arc<Model>>,
    material: String,
    /// Materials that were not there. They may still come.
    missing: Vec<String>,
    /// It was there when a frame was drawn.
    was_drawn: bool,
}

pub(crate) fn plugin(app: &mut App) {
    app.world.init_resource::<Assets<Graph>>();
    app.world.init_resource::<GeometryModels>();
    app.world.init_resource::<Builder>();
    app.world
        .resource_mut::<Registry>()
        .register::<GeometryNodes>("GeometryNodes")
        .hint("GeometryNodes.file", Hint::Geometry)
        .hint("GeometryNodes.material", Hint::Material);
    values::register(&mut app.world.resource_mut::<ScriptApi>());
    app.add_systems(Stage::PostUpdate, follow.before(EngineSet::Transforms));
}

fn follow(world: &mut World) {
    // Tools and tests have no window, and want the same in every run.
    let at_once = !world.contains_resource::<Uploads>();
    refresh_geometry(world, at_once);
}

/// Builds every model whose file or values changed. Games do this by
/// themselves, tools call it before they draw. Gives whether some are still
/// being built, which never happens with `at_once`.
pub fn refresh_geometry(world: &mut World, at_once: bool) -> bool {
    collect(world);
    let mut all = world
        .query_filtered::<(Entity, &GeometryNodes, Option<&Shown>), Or<(With<Disabled>, Without<Disabled>)>>();
    let mut outdated: Vec<Entity> = all
        .iter(world)
        .filter(|(_, nodes, shown)| !shown.is_some_and(|shown| shown.is_current(world, nodes)))
        .map(|(entity, ..)| entity)
        .collect();
    outdated.sort_unstable();
    let last = world.resource::<Builder>().last;
    let next = outdated.partition_point(|entity| Some(*entity) <= last);
    outdated.rotate_left(next);
    let mut is_waiting = false;
    for entity in outdated {
        is_waiting |= !bring(world, entity, at_once);
    }
    let mut all = world.query_filtered::<&mut Shown, Allow<Disabled>>();
    for mut shown in all.iter_mut(world) {
        if !shown.was_drawn {
            shown.was_drawn = true;
        }
    }
    is_waiting
}

impl Shown {
    fn is_current(&self, world: &World, nodes: &GeometryNodes) -> bool {
        let graphs = world.resource::<Assets<Graph>>();
        let is_same = match (graphs.find(&nodes.file), &self.model) {
            (Some(graph), Some(model)) => {
                let recipe = &model.recipe;
                recipe.graph == graph
                    && recipe.version == graphs.version(graph)
                    && recipe.settings == nodes.settings
            }
            (None, None) => true,
            _ => false,
        };
        let materials = world.resource::<Assets<Material>>();
        let mut missing = self.missing.iter();
        is_same
            && self.material == nodes.material
            && missing.all(|name| materials.find(name).is_none())
    }
}

fn appeared(mut world: DeferredWorld, context: HookContext) {
    let entity = context.entity;
    world.commands().queue(move |world: &mut World| {
        let Some(nodes) = world.get::<GeometryNodes>(entity) else {
            return;
        };
        let is_known = world
            .resource::<Assets<Graph>>()
            .find(&nodes.file)
            .is_some();
        if !is_known && !nodes.file.is_empty() {
            log::error!("there is no file `{}` with geometry nodes", nodes.file);
        }
        // What is shown already can wait for its turn.
        if world.get::<Shown>(entity).is_none() {
            bring(world, entity, true);
        }
    });
}

fn went(mut world: DeferredWorld, context: HookContext) {
    let entity = context.entity;
    world.commands().queue(move |world: &mut World| {
        let is_gone = world.get_entity(entity).is_err();
        if is_gone || world.get::<GeometryNodes>(entity).is_some() {
            return;
        }
        remove_parts(world, entity);
        world.entity_mut(entity).remove::<Shown>();
    });
}

/// Lets an object show its model. Gives `false` if that has to be built first
/// and is on its way.
fn bring(world: &mut World, entity: Entity, at_once: bool) -> bool {
    let Some(nodes) = world.get::<GeometryNodes>(entity).cloned() else {
        return true;
    };
    let graphs = world.resource::<Assets<Graph>>();
    let Some(handle) = graphs.find(&nodes.file) else {
        remove_parts(world, entity);
        world.entity_mut(entity).insert(Shown {
            model: None,
            material: nodes.material,
            missing: Vec::new(),
            was_drawn: false,
        });
        return true;
    };
    let recipe = Recipe {
        graph: handle,
        version: graphs.version(handle),
        settings: nodes.settings,
    };
    let graph = graphs.get_shared(handle).expect("it was just found");
    let known = &world.resource::<GeometryModels>().known;
    if let Some(model) = known.iter().find(|model| model.recipe == recipe).cloned() {
        show(world, entity, model, nodes.material);
        return true;
    }
    let shown = world.get::<Shown>(entity);
    // A script may set its values right after it made the object. Nobody should
    // see it with the usual ones first.
    let can_wait = shown.is_some_and(|shown| shown.model.is_some() && shown.was_drawn);
    let mut builder = world.resource_mut::<Builder>();
    if at_once || !can_wait {
        let built = build(&builder.cache, &nodes.file, &graph, &recipe.settings);
        let model = keep(world, recipe, built);
        show(world, entity, model, nodes.material);
        return true;
    }
    let cache = builder.cache.clone();
    // One for each object: until it is done, the values may have changed again.
    let mut waiting = builder.waiting.iter();
    let is_coming = waiting.any(|(other, same)| *other == entity || *same == recipe);
    if !is_coming && builder.waiting.len() < MOST_WAITING {
        builder.waiting.push((entity, recipe.clone()));
        builder.last = Some(entity);
        let worker = builder.worker.get_mut();
        let worker = worker.unwrap_or_else(PoisonError::into_inner);
        worker.add(Job {
            entity,
            recipe,
            file: nodes.file,
            graph,
            cache,
            built: None,
        });
    }
    false
}

/// Takes what was built in the background.
fn collect(world: &mut World) {
    let mut builder = world.resource_mut::<Builder>();
    let worker = builder.worker.get_mut();
    let worker = worker.unwrap_or_else(PoisonError::into_inner);
    if worker.waiting() == 0 {
        return;
    }
    for done in worker.collect(BUILD_FOR) {
        let job = done.task;
        let mut builder = world.resource_mut::<Builder>();
        builder.waiting.retain(|(entity, _)| *entity != job.entity);
        let broken = || Err(format!("{}: the model could not be built", job.file));
        let built = job.built.unwrap_or_else(broken);
        let model = keep(world, job.recipe, built);
        // Values that change in every frame are always ahead of what is built.
        // So the newest there is shows, and not only the one that is wanted.
        let Some(nodes) = world.get::<GeometryNodes>(job.entity) else {
            continue;
        };
        let shown = world.get::<Shown>(job.entity);
        let is_current = shown.is_some_and(|shown| shown.is_current(world, nodes));
        let graphs = world.resource::<Assets<Graph>>();
        if !is_current && graphs.find(&nodes.file) == Some(model.recipe.graph) {
            let material = nodes.material.clone();
            show(world, job.entity, model, material);
        }
    }
}

fn build(cache: &Mutex<Cache>, file: &str, graph: &Graph, settings: &Settings) -> Built {
    let make = |cache: &mut Cache| {
        let full = cache.build(graph, settings)?;
        // Without anything round, it would be the same model twice.
        let simple = cache.build_simple(graph, settings);
        let fewer = simple.filter(|simple| simple.triangle_count() < full.triangle_count());
        Ok((full.parts(), fewer))
    };
    let made = match cache.try_lock() {
        Ok(mut cache) => make(&mut cache),
        // It broke in the middle of something, which may be half done.
        Err(TryLockError::Poisoned(broken)) => {
            let mut cache = broken.into_inner();
            cache.clear();
            make(&mut cache)
        }
        // Another model is being built. This one does not wait for it.
        Err(TryLockError::WouldBlock) => make(&mut Cache::default()),
    };
    match made {
        Ok((full, simple)) => {
            let mut simple = simple.map(|shape| shape.parts()).unwrap_or_default();
            let with_simple = |part: Part| {
                let same = simple.iter().position(|one| one.material == part.material);
                let simple = same.map(|index| simple.swap_remove(index).mesh);
                (part, simple)
            };
            Ok(full.into_iter().map(with_simple).collect())
        }
        Err(mistakes) => {
            let mistakes: Vec<Mistake> = mistakes;
            let lines = mistakes.iter().map(|one| in_words(file, graph, one));
            Err(lines.collect::<Vec<_>>().join("\n"))
        }
    }
}

/// In the form of scripts made of nodes, such as
/// `models/fence.geometry.ron: Box (node 3): there is no socket`.
fn in_words(file: &str, graph: &Graph, mistake: &Mistake) -> String {
    let node = graph.nodes.get(&mistake.node);
    let known = node.map(|node| match Catalogue::get().define(graph, node) {
        Ok(definition) => definition.title.clone(),
        Err(_) => node.kind.clone(),
    });
    match known {
        Some(title) => format!("{file}: {title} (node {}): {}", mistake.node, mistake.text),
        None => format!("{file}: {}", mistake.text),
    }
}

/// Remembers a model, and says what is wrong with it if there is none.
fn keep(world: &mut World, recipe: Recipe, built: Built) -> Arc<Model> {
    world.resource_scope(|world, mut models: Mut<GeometryModels>| {
        let models = &mut *models;
        if models.known.len() >= SPARE {
            let spare = &mut models.spare;
            models.known.retain(|model| {
                // Every object that shows it holds it too.
                let is_used = Arc::strong_count(model) > 1;
                if !is_used {
                    spare.extend(model.meshes());
                }
                is_used
            });
        }
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let mut put = |mesh: Mesh| match models.spare.pop() {
            Some(old) => {
                meshes.set(old, mesh);
                old
            }
            None => meshes.add(mesh),
        };
        let parts = built.map(|parts| {
            let parts = parts.into_iter();
            let piece = |(part, simple): (Part, Option<Mesh>)| Piece {
                material: part.material,
                mesh: put(part.mesh),
                simple: simple.map(&mut put),
            };
            parts.map(piece).collect()
        });
        let parts = parts.inspect_err(|error| log::error!("{error}")).ok();
        let model = Arc::new(Model { recipe, parts });
        models.known.push(model.clone());
        model
    })
}

fn remove_parts(world: &mut World, entity: Entity) {
    let children = world.get::<Children>(entity);
    let parts: Vec<Entity> = children
        .into_iter()
        .flatten()
        .copied()
        .filter(|child| world.get::<GeometryPart>(*child).is_some())
        .collect();
    for part in parts {
        world.despawn(part);
    }
}

fn show(world: &mut World, entity: Entity, model: Arc<Model>, material: String) {
    let mut missing = Vec::new();
    // With a mistake in its graph, it stays as it was before.
    if let Some(parts) = &model.parts {
        remove_parts(world, entity);
        let is_off = world.get::<Disabled>(entity).is_some();
        for piece in parts {
            let name = match piece.material.is_empty() {
                true => &material,
                false => &piece.material,
            };
            let materials = world.resource::<Assets<Material>>();
            let found = materials.find(name);
            if found.is_none() && !missing.contains(name) {
                log::warn!("there is no material `{name}` for geometry nodes");
                missing.push(name.clone());
            }
            let plain = || materials.find(PLAIN).expect("it comes with the engine");
            let renderer = MeshRenderer {
                mesh: piece.mesh,
                material: found.unwrap_or_else(plain),
            };
            let part = (
                Generated,
                GeometryPart,
                Name::new(name.clone()),
                renderer,
                ChildOf(entity),
            );
            let part = world.spawn(part).id();
            if let Some(mesh) = piece.simple {
                world.entity_mut(part).insert(LowPoly {
                    mesh,
                    material: renderer.material,
                    distance: 0.0,
                });
            }
            if is_off {
                world.entity_mut(part).insert(Disabled);
            }
        }
        make_solid_again(world, entity);
    }
    let was_drawn = world
        .get::<Shown>(entity)
        .is_some_and(|shown| shown.was_drawn);
    if was_drawn {
        // The one before is gone already.
        Uploads::hurry(world, model.meshes());
    }
    world.entity_mut(entity).insert(Shown {
        model: Some(model),
        material,
        missing,
        was_drawn,
    });
}

/// A [`MeshCollider`] looks at its meshes only once.
fn make_solid_again(world: &mut World, entity: Entity) {
    let mut above = Some(entity);
    while let Some(entity) = above {
        if let Some(mut solid) = world.get_mut::<MeshCollider>(entity) {
            solid.set_changed();
        }
        above = world.get::<ChildOf>(entity).map(ChildOf::parent);
    }
}

#[cfg(test)]
mod tests;
mod values;
