//! The open scene as data. The editor only ever changes this; the world on
//! screen is rebuilt from it. Copies are cheap, so undo keeps whole documents.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use real_engine::prelude::*;
use real_runtime::{DayCycle, MaterialFile};
use real_scene::{Off, RawValue, Scene, SceneEntity, OFF, VERSION};
use real_terrain::Volume;

/// Stays the same through undo and redo, unlike an `Entity`.
pub type Id = u64;

/// The component with the time of the day.
const DAY: &str = "DayCycle";

fn new_id() -> Id {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Node {
    pub name: String,
    pub parent: Option<Id>,
    pub prefab: Option<String>,
    pub components: BTreeMap<String, Box<RawValue>>,
}

impl Node {
    /// `None` when the text is damaged.
    pub fn transform(&self) -> Option<Transform> {
        match self.components.get("Transform") {
            Some(text) => text.into_rust().ok(),
            None => Some(Transform::default()),
        }
    }

    pub fn set_transform(&mut self, transform: &Transform) {
        if let Ok(text) = RawValue::from_rust(transform) {
            self.components.insert("Transform".into(), text);
        }
    }

    /// Whether the game starts without it.
    pub fn is_off(&self) -> bool {
        self.components.contains_key(OFF)
    }

    pub fn set_off(&mut self, off: bool) {
        match off {
            false => drop(self.components.remove(OFF)),
            true => {
                if let Ok(text) = RawValue::from_rust(&Off {}) {
                    self.components.insert(OFF.into(), text);
                }
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Document {
    nodes: BTreeMap<Id, Arc<Node>>,
    /// Decides the order of siblings and of the file.
    order: Arc<Vec<Id>>,
    pub environment: Arc<Environment>,
    pub materials: BTreeMap<String, Arc<MaterialFile>>,
    /// Ground made of volume, by its file. Copies share what is the same.
    pub grounds: BTreeMap<String, Arc<Volume>>,
    /// Levels made of tiles, and their tilesets.
    pub levels: crate::tiles::Levels,
}

fn same<T: PartialEq>(a: &Arc<T>, b: &Arc<T>) -> bool {
    Arc::ptr_eq(a, b) || a == b
}

pub fn same_maps<K: PartialEq, T: PartialEq>(
    a: &BTreeMap<K, Arc<T>>,
    b: &BTreeMap<K, Arc<T>>,
) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.0 == b.0 && same(a.1, b.1))
}

impl Document {
    pub fn is_same(&self, other: &Self) -> bool {
        same(&self.order, &other.order)
            && same(&self.environment, &other.environment)
            && same_maps(&self.nodes, &other.nodes)
            && same_maps(&self.materials, &other.materials)
            && same_maps(&self.grounds, &other.grounds)
            && self.levels.is_same(&other.levels)
    }

    pub fn from_scene(scene: &Scene, materials: BTreeMap<String, Arc<MaterialFile>>) -> Self {
        let mut document = Self {
            environment: Arc::new(scene.environment.clone().unwrap_or_default()),
            materials,
            ..Self::default()
        };
        document.insert(scene, None);
        document
    }

    /// `roots` limits the scene to these entities and everything below them.
    /// They come first, because a prefab is known by its first entity.
    pub fn to_scene(&self, roots: Option<&[Id]>) -> Scene {
        let mut ids: Vec<Id> = self
            .order
            .iter()
            .copied()
            .filter(|&id| roots.is_none_or(|roots| self.is_within(id, roots)))
            .collect();
        if let Some(roots) = roots {
            ids.sort_by_key(|id| !roots.contains(id));
        }
        let positions: HashMap<Id, usize> =
            ids.iter().enumerate().map(|(i, &id)| (id, i)).collect();
        let entities = ids.iter().map(|id| {
            let node = &self.nodes[id];
            SceneEntity {
                name: (!node.name.is_empty()).then(|| node.name.clone()),
                parent: node.parent.and_then(|id| positions.get(&id).copied()),
                prefab: node.prefab.clone(),
                components: node.components.clone(),
            }
        });
        Scene {
            version: VERSION,
            environment: roots.is_none().then(|| (*self.environment).clone()),
            entities: entities.collect(),
        }
    }

    /// Adds the entities of a scene and returns the topmost new ones.
    pub fn insert(&mut self, scene: &Scene, parent: Option<Id>) -> Vec<Id> {
        let ids: Vec<Id> = scene.entities.iter().map(|_| new_id()).collect();
        let mut roots = Vec::new();
        for (entity, &id) in scene.entities.iter().zip(&ids) {
            // A missing or looping parent would make the entity unreachable.
            let own = entity
                .parent
                .filter(|_| reaches_root(scene, entity))
                .and_then(|index| ids.get(index).copied());
            if own.is_none() {
                roots.push(id);
            }
            let node = Node {
                name: entity.name.clone().unwrap_or_default(),
                parent: own.or(parent),
                prefab: entity.prefab.clone(),
                components: entity.components.clone(),
            };
            self.nodes.insert(id, Arc::new(node));
        }
        Arc::make_mut(&mut self.order).extend(ids);
        roots
    }

    pub fn add(&mut self, node: Node) -> Id {
        let id = new_id();
        self.nodes.insert(id, Arc::new(node));
        Arc::make_mut(&mut self.order).push(id);
        id
    }

    pub fn get(&self, id: Id) -> Option<&Arc<Node>> {
        self.nodes.get(&id)
    }

    /// Whether neither an object nor anything it is inside of is off.
    pub fn takes_part(&self, id: Id) -> bool {
        let above = |node: &Arc<Node>| self.nodes.get(&node.parent?).cloned();
        let mut nodes = std::iter::successors(self.nodes.get(&id).cloned(), above);
        nodes.all(|node| !node.is_off())
    }

    pub fn edit(&mut self, id: Id, change: impl FnOnce(&mut Node)) {
        if let Some(node) = self.nodes.get_mut(&id) {
            change(Arc::make_mut(node));
        }
    }

    /// The first object with this component, or at least one that can have it.
    fn first_with(&self, component: &str) -> Option<Id> {
        self.ids().iter().copied().find(|id| {
            self.get(*id)
                .is_some_and(|node| node.components.contains_key(component))
        })
    }

    /// The time of the day and the weather, if the scene has them.
    pub fn day(&self) -> Option<DayCycle> {
        let node = self.get(self.first_with(DAY)?)?;
        node.components.get(DAY)?.into_rust().ok()
    }

    /// Gives the scene a time of the day and weather, or takes them away. They belong to
    /// its sun, which it gets if it has none.
    pub fn set_day(&mut self, day: Option<DayCycle>) {
        let Some(day) = day else {
            while let Some(id) = self.first_with(DAY) {
                self.edit(id, |node| drop(node.components.remove(DAY)));
            }
            return;
        };
        let sun = self
            .first_with(DAY)
            .or_else(|| self.first_with("DirectionalLight"));
        let sun = sun.unwrap_or_else(|| {
            let mut node = Node {
                name: "Sun".into(),
                ..Node::default()
            };
            if let Ok(light) = RawValue::from_rust(&DirectionalLight::default()) {
                node.components.insert("DirectionalLight".into(), light);
            }
            node.set_transform(&Transform::default());
            self.add(node)
        });
        if let Ok(text) = RawValue::from_rust(&day) {
            self.edit(sun, |node| {
                node.components.insert(DAY.into(), text);
            });
        }
    }

    /// Gives the scene a ready-made sky instead of a time of the day, and its first sun the light and the
    /// height that belong to it. Says whether there is a sun.
    pub fn set_sky(&mut self, sky: SkyPreset) -> bool {
        sky.change(Arc::make_mut(&mut self.environment));
        self.set_day(None);
        let Some(sun) = self.first_with("DirectionalLight") else {
            return false;
        };
        self.edit(sun, |node| {
            let light = node.components.get("DirectionalLight");
            let light = light.and_then(|text| text.into_rust().ok());
            if let Ok(text) = RawValue::from_rust(&sky.light(light.unwrap_or_default())) {
                node.components.insert("DirectionalLight".into(), text);
            }
            if let Some(mut transform) = node.transform() {
                transform.rotation = sky.turn(transform.rotation);
                node.set_transform(&transform);
            }
        });
        true
    }

    pub fn ids(&self) -> &[Id] {
        &self.order
    }

    /// Children of every entity, and the topmost entities under `None`.
    pub fn tree(&self) -> HashMap<Option<Id>, Vec<Id>> {
        let mut tree: HashMap<_, Vec<Id>> = HashMap::new();
        for &id in self.order.iter() {
            tree.entry(self.nodes[&id].parent).or_default().push(id);
        }
        tree
    }

    /// Whether `id` is one of `roots` or somewhere below one.
    pub fn is_within(&self, id: Id, roots: &[Id]) -> bool {
        let mut current = Some(id);
        while let Some(id) = current {
            if roots.contains(&id) {
                return true;
            }
            current = self.nodes.get(&id).and_then(|node| node.parent);
        }
        false
    }

    /// Leaves out everything that is below another one of `ids`.
    pub fn topmost(&self, ids: &[Id]) -> Vec<Id> {
        let below = |id: Id| {
            let parent = self.nodes.get(&id).and_then(|node| node.parent);
            parent.is_some_and(|parent| self.is_within(parent, ids))
        };
        let known = ids.iter().copied().filter(|id| self.nodes.contains_key(id));
        known.filter(|&id| !below(id)).collect()
    }

    pub fn remove(&mut self, roots: &[Id]) {
        let gone: HashSet<Id> = self
            .order
            .iter()
            .copied()
            .filter(|&id| self.is_within(id, roots))
            .collect();
        self.nodes.retain(|id, _| !gone.contains(id));
        Arc::make_mut(&mut self.order).retain(|id| !gone.contains(id));
    }

    pub fn duplicate(&mut self, roots: &[Id]) -> Vec<Id> {
        let mut copies = Vec::new();
        for root in self.topmost(roots) {
            let scene = self.to_scene(Some(&[root]));
            let parent = self.nodes[&root].parent;
            copies.extend(self.insert(&scene, parent));
        }
        copies
    }

    /// Puts everything that is at the top level into `root`.
    pub fn gather_below(&mut self, root: Id) {
        let is_top = |id: &Id| *id != root && self.nodes[id].parent.is_none();
        let tops: Vec<Id> = self.order.iter().copied().filter(is_top).collect();
        if !tops.is_empty() {
            self.reparent(&tops, Some(root), None);
        }
    }

    pub fn world_matrix(&self, id: Id) -> Mat4 {
        let mut matrix = Mat4::IDENTITY;
        let mut current = Some(id);
        while let Some(node) = current.and_then(|id| self.nodes.get(&id)) {
            matrix = node.transform().unwrap_or_default().matrix() * matrix;
            current = node.parent;
        }
        matrix
    }

    pub fn parent_matrix(&self, id: Id) -> Mat4 {
        let parent = self.nodes.get(&id).and_then(|node| node.parent);
        parent.map_or(Mat4::IDENTITY, |parent| self.world_matrix(parent))
    }

    /// Moves entities below `parent`, in front of `before` or to the end, and
    /// keeps them where they are in the world.
    pub fn reparent(&mut self, ids: &[Id], parent: Option<Id>, before: Option<Id>) {
        let ids = self.topmost(ids);
        if parent.is_some_and(|parent| self.is_within(parent, &ids)) {
            return;
        }
        let space = parent.map_or(Mat4::IDENTITY, |parent| self.world_matrix(parent));
        for &id in &ids {
            if self.nodes[&id].parent == parent {
                continue;
            }
            let local = space.inverse() * self.world_matrix(id);
            self.edit(id, |node| {
                node.parent = parent;
                if local.is_finite() && !crate::interface::is_interface(node) {
                    let (scale, rotation, translation) = local.to_scale_rotation_translation();
                    node.set_transform(&Transform {
                        translation,
                        rotation,
                        scale,
                    });
                }
            });
        }
        let order = Arc::make_mut(&mut self.order);
        order.retain(|id| !ids.contains(id));
        let place = before.and_then(|before| order.iter().position(|&id| id == before));
        let place = place.unwrap_or(order.len());
        order.splice(place..place, ids);
    }
}

fn reaches_root(scene: &Scene, entity: &SceneEntity) -> bool {
    let mut parent = entity.parent;
    for _ in 0..scene.entities.len() {
        match parent.map(|index| scene.entities.get(index)) {
            None => return true,
            Some(None) => return false,
            Some(Some(entity)) => parent = entity.parent,
        }
    }
    parent.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(name: &str, parent: Option<Id>, x: f32) -> Node {
        let mut node = Node {
            name: name.into(),
            parent,
            ..Default::default()
        };
        node.set_transform(&Transform::from_xyz(x, 0.0, 0.0));
        node
    }

    #[test]
    fn reparenting_keeps_places_and_refuses_loops() {
        let mut document = Document::default();
        let a = document.add(node("a", None, 5.0));
        let b = document.add(node("b", None, 7.0));
        document.reparent(&[b], Some(a), None);
        assert_eq!(document.get(b).unwrap().parent, Some(a));
        assert_eq!(document.world_matrix(b).w_axis.x, 7.0);
        document.reparent(&[a], Some(b), None);
        assert_eq!(document.get(a).unwrap().parent, None);

        let copies = document.duplicate(&[a, b]);
        assert_eq!(copies.len(), 1);
        assert_eq!(document.ids().len(), 4);
        document.remove(&copies);
        assert_eq!(document.ids(), [a, b]);
    }

    #[test]
    fn entities_with_broken_parents_stay_reachable() {
        let text =
            "(version: 1, entities: [(parent: Some(1)), (parent: Some(0)), (parent: Some(9))])";
        let document = Document::from_scene(&Scene::from_ron(text).unwrap(), BTreeMap::new());
        assert_eq!(document.tree()[&None].len(), 3);
    }
}
