//! Putting things into the scene, and replacing them with others.

use super::files::{file_label, safe_name};
use super::{Next, Tab, Workspace};
use crate::document::{Id, Node};
use crate::interface::is_interface;
use real_animation::AnimationPlayer;
use real_engine::prelude::*;
use real_props::FigureKind;
use real_runtime::{full_name, low_poly_name, AssetKind, MaterialFile, MATERIAL_END, PREFAB_END};
use real_scene::{Prefabs, RawValue, Registry, Scene, Value};
use real_ui::UiElement;
use std::collections::BTreeSet;
use std::sync::Arc;

impl Workspace {
    pub(super) fn unpack(&mut self, id: Id) {
        let prefabs = &self.live.app.world.resource::<Prefabs>().0;
        let node = self.document.get(id);
        let Some(prefab) = node.and_then(|node| prefabs.get(node.prefab.as_ref()?)) else {
            return;
        };
        let mut scene = prefab.clone();
        if scene.entities.is_empty() {
            return;
        }
        let root = scene.entities.remove(0);
        for entity in &mut scene.entities {
            entity.parent = entity.parent.and_then(|parent| parent.checked_sub(1));
        }
        self.document.insert(&scene, Some(id));
        self.document.edit(id, |node| {
            node.prefab = root.prefab;
            for (name, value) in root.components {
                node.components.entry(name).or_insert(value);
            }
        });
    }

    /// Every object made from the same prefab or model as this one, itself
    /// included, in the order of the scene.
    pub fn alike(&self, id: Id) -> Vec<Id> {
        let made_from = |id: Id| {
            let node = self.document.get(id)?;
            let numbers = NUMBERS.iter().find_map(|name| node.components.get(*name));
            let numbers = numbers.map(|text| text.get_ron());
            node.prefab.as_deref().or(numbers)
        };
        let Some(wanted) = made_from(id) else {
            return Vec::new();
        };
        let ids = self.document.ids().iter().copied();
        ids.filter(|&other| made_from(other) == Some(wanted))
            .collect()
    }

    /// The other version of a model, if the project has it: the low-poly one
    /// of a full model, or the full one of a low-poly model. The flag says
    /// whether it is the low-poly one.
    pub fn partner(&self, model: &str) -> Option<(String, bool)> {
        let known = |name: &String| {
            let mut models = self.assets.iter().filter(|a| a.0 == AssetKind::Model);
            models.any(|(_, other)| other == name)
        };
        let low = low_poly_name(model).filter(known).map(|name| (name, true));
        low.or_else(|| full_name(model).filter(known).map(|name| (name, false)))
    }

    /// The prefabs and models an object could be made from instead.
    pub fn replacements(&self, instead_of: &str) -> Vec<(AssetKind, String)> {
        let fits = |(kind, name): &&(AssetKind, String)| {
            matches!(kind, AssetKind::Prefab | AssetKind::Model)
                && name != instead_of
                && self.refusal(name).is_none()
        };
        self.assets.iter().filter(fits).cloned().collect()
    }

    /// Makes objects use another prefab or model. Things and figures made from
    /// numbers become it as well.
    ///
    /// Each object stays the same object: its place in the hierarchy, its
    /// transform and the objects inside it stay. It keeps its name, unless
    /// that was the name of the old prefab, then it gets the new one. It keeps
    /// the components that were added to it. Components that changed one of
    /// the old prefab's own are left out, so that the new prefab shows as it
    /// was made.
    ///
    /// Returns what it says in the bar, or `None` if nothing changed.
    pub fn replace(&mut self, ids: &[Id], with: &str) -> Option<String> {
        let prefabs = &self.live.app.world.resource::<Prefabs>().0;
        if !prefabs.contains_key(with) {
            self.say(format!("{with} could not be read, see the console"));
            return None;
        }
        if let Some(problem) = self.refusal(with) {
            self.say(problem);
            return None;
        }
        let mut replaced = 0;
        let mut left_out = BTreeSet::new();
        for &id in ids {
            let node = self.document.get(id);
            let Some(node) = node.filter(|node| can_be_replaced(node)) else {
                continue;
            };
            let old = node.prefab.clone().unwrap_or_default();
            if old == with {
                continue;
            }
            // What the old prefab brought along itself.
            let first = prefabs.get(&old).and_then(|scene| scene.entities.first());
            let own = first.map(|first| &first.components);
            let is_own = |name: &str| own.is_some_and(|own| own.contains_key(name));
            self.document.edit(id, |node| {
                if node.name == file_label(&old) {
                    node.name = file_label(with);
                }
                // The place it had without one of its own.
                if let Some(place) = own.and_then(|own| own.get("Transform")) {
                    let place = place.clone();
                    node.components.entry("Transform".into()).or_insert(place);
                }
                node.components.retain(|name, _| {
                    let stays = name == "Transform" || !is_own(name);
                    if !stays {
                        left_out.insert(name.clone());
                    }
                    stays
                });
                // The numbers it was made from, and the movements that came with them.
                if NUMBERS
                    .iter()
                    .any(|name| node.components.remove(*name).is_some())
                {
                    let player = node.components.get("AnimationPlayer");
                    let player = player.and_then(|text| text.into_rust::<AnimationPlayer>().ok());
                    let own = |player: AnimationPlayer| {
                        let model = player.model;
                        FigureKind::ALL
                            .iter()
                            .any(|kind| format!("{kind:?}") == model)
                    };
                    if player.is_some_and(own) {
                        node.components.remove("AnimationPlayer");
                    }
                }
                node.prefab = Some(with.into());
            });
            replaced += 1;
        }
        if replaced == 0 {
            return None;
        }
        let objects = match replaced {
            1 => "1 object".to_string(),
            count => format!("{count} objects"),
        };
        let mut text = format!("{objects} now made from {}", file_label(with));
        if !left_out.is_empty() {
            let names: Vec<&str> = left_out.iter().map(String::as_str).collect();
            text += &format!(", without the changed {}", names.join(", "));
        }
        self.say(text.clone());
        Some(text)
    }

    /// Adds an object where the camera looks, or at its parent.
    pub fn place(&mut self, mut node: Node, parent: Option<Id>) -> Id {
        node.parent = parent;
        if is_interface(&node) {
            self.show = Some(Tab::Game);
        } else if parent.is_none() {
            let mut focus = self.camera.focus();
            if !self.camera.two_d {
                focus = focus.round();
            }
            self.move_to(&mut node, focus);
        }
        let id = self.document.add(node);
        self.select(id, false);
        id
    }

    fn move_to(&self, node: &mut Node, position: Vec3) {
        let mut transform = node.transform().unwrap_or_default();
        transform.translation = position;
        node.set_transform(&transform);
    }

    /// The selected entities as text, for the clipboard.
    pub fn copy(&self) -> Option<String> {
        let roots = self.document.topmost(&self.selection);
        if roots.is_empty() {
            return None;
        }
        self.document.to_scene(Some(&roots)).to_ron().ok()
    }

    pub fn paste(&mut self, text: &str) {
        match Scene::from_ron(text) {
            Ok(scene) => {
                let mut prefabs = scene.entities.iter().filter_map(|e| e.prefab.as_deref());
                match prefabs.find_map(|prefab| self.refusal(prefab)) {
                    Some(problem) => self.say(problem),
                    None => self.selection = self.document.insert(&scene, None),
                }
            }
            Err(_) => self.say("The clipboard does not contain objects"),
        }
    }

    /// Puts a model into the scene, standing on the ground in front of the camera.
    pub fn put_model(&mut self, file: &str) {
        let at = self.free_ground();
        self.drop_asset(AssetKind::Model, file, at, None);
    }

    /// A place on the ground in front of the camera where nothing stands yet.
    pub fn free_ground(&mut self) -> Vec3 {
        /// Things this large are ground, water or sky.
        const GROUND: f32 = 12.0;
        const GAP: f32 = 1.25;
        const RINGS: i32 = 6;
        let mut middle = self.camera.focus();
        // The camera looks at a point a little above the ground.
        if middle.y.abs() <= 2.0 {
            middle.y = 0.0;
        }
        let flat = self.camera.two_d;
        let seen = move |at: Vec3| Vec2::new(at.x, if flat { at.y } else { at.z });
        let mut taken = Vec::new();
        for &id in self.document.ids() {
            let Some(entity) = self.live.entity(id) else {
                continue;
            };
            let world = &self.live.app.world;
            let place = world.get::<GlobalTransform>(entity).map(|place| place.0);
            let bounds = self.picker.whole(world, entity);
            if let (Some(place), Some(bounds)) = (place, bounds) {
                let corners = bounds.corners(place).map(seen);
                let low = corners.into_iter().reduce(Vec2::min).unwrap_or_default();
                let high = corners.into_iter().reduce(Vec2::max).unwrap_or_default();
                if (high - low).max_element() < GROUND {
                    taken.push((low - GAP, high + GAP));
                }
            }
        }
        let places = (0..=RINGS).flat_map(|ring| {
            let count = (ring * 8).max(1);
            (0..count).map(move |step| {
                let turn = std::f32::consts::TAU * step as f32 / count as f32;
                let way = Vec2::from_angle(turn) * ring as f32 * GAP;
                match flat {
                    true => middle + way.extend(0.0),
                    false => middle + Vec3::new(way.x, 0.0, way.y),
                }
            })
        });
        let is_free = |at: &Vec3| {
            let at = seen(*at);
            !taken
                .iter()
                .any(|(low, high)| at.cmpgt(*low).all() && at.cmplt(*high).all())
        };
        let mut at = places.into_iter().find(is_free).unwrap_or(middle);
        if !flat {
            let above = crate::camera::Ray {
                origin: at + Vec3::Y * 30.0,
                direction: Vec3::NEG_Y,
            };
            if let Some((_, ground, _)) = self.ground_at(&above) {
                at.y = ground.y;
            }
        }
        at
    }

    /// A project file dropped into the scene view.
    pub fn drop_asset(&mut self, kind: AssetKind, name: &str, at: Vec3, onto: Option<Id>) {
        if let Some(problem) = self.refusal(name) {
            self.say(problem);
            return;
        }
        let registry = self.registry();
        let label = file_label(name);
        let node = match kind {
            AssetKind::Material => {
                if let Some(id) = onto {
                    self.set_name(id, "MeshRenderer", "material", name);
                }
                return;
            }
            AssetKind::Scene => {
                self.go(Next::Scene(name.into()));
                return;
            }
            AssetKind::Texture => {
                let material = crate::textures::material_of(name);
                if let Some(id) = onto {
                    self.set_name(id, "MeshRenderer", "material", &material);
                }
                return;
            }
            AssetKind::Sprite => {
                self.place_sprite(name, Some(at));
                return;
            }
            AssetKind::Input => {
                self.open_input(name);
                return;
            }
            AssetKind::Prefab | AssetKind::Model => Node {
                prefab: Some(name.into()),
                ..Default::default()
            },
            AssetKind::Image => {
                let images = self.live.app.world.resource::<Assets<Image>>();
                let shape = images.find(name).and_then(|image| images.get(image));
                let aspect = shape.map_or(1.0, |i| i.width as f32 / i.height.max(1) as f32);
                let text = format!("(image: Some({name:?}), size: ({aspect:?}, 1.0))");
                component_node(&registry, "Sprite", &text)
            }
            AssetKind::Terrain => {
                let ground = component_node(&registry, "Terrain", &format!("(ground: {name:?})"));
                Node {
                    name: label.clone(),
                    ..ground
                }
            }
            AssetKind::Geometry => {
                component_node(&registry, "GeometryNodes", &format!("(file: {name:?})"))
            }
            AssetKind::Light => component_node(
                &registry,
                "BouncedLight",
                &format!("(light: Some({name:?}))"),
            ),
            AssetKind::Tilemap => component_node(&registry, "Tilemap", &format!("(map: {name:?})")),
            AssetKind::Tileset => {
                self.make_tilemap(None, Some(name));
                return;
            }
            AssetKind::Sound => {
                component_node(&registry, "AudioSource", &format!("(sound: {name:?})"))
            }
            AssetKind::Font => {
                match onto {
                    Some(id) => self.set_name(id, "UiText", "font", name),
                    None => self.say("Drop a font onto a text in the game view"),
                }
                return;
            }
            AssetKind::Script => {
                match onto {
                    Some(id) => {
                        self.add_script(id, name);
                        self.select(id, false);
                    }
                    None => self.say("Drop a script onto an object"),
                }
                return;
            }
            AssetKind::Shader => {
                self.drop_shader(name, onto);
                return;
            }
        };
        let mut node = Node {
            name: label,
            ..node
        };
        self.move_to(&mut node, at);
        let id = self.document.add(node);
        self.select(id, false);
    }

    /// Makes a component use another asset.
    pub fn set_name(&mut self, id: Id, component: &str, field: &str, name: &str) {
        let registry = self.registry();
        let Some(node) = self.document.get(id) else {
            return;
        };
        let Some(text) = node.components.get(component) else {
            self.say(match component {
                "UiText" => "Only a text can have a font",
                _ => "Only objects with a mesh can have a material",
            });
            return;
        };
        let Ok((mut value, _)) = registry.open(component, text) else {
            return;
        };
        if let Value::Struct(_, fields) = &mut value {
            for (known, value) in fields {
                if *known == field {
                    let name = Value::Text(name.into());
                    *value = match value {
                        Value::Text(_) => name,
                        _ => Value::Some(Box::new(name)),
                    };
                }
            }
        }
        if let Ok(text) = registry.close(component, &value) {
            self.document.edit(id, |node| {
                node.components.insert(component.into(), text);
            });
        }
    }

    /// A project file dropped into the game view, onto the interface.
    pub fn drop_on_interface(&mut self, kind: AssetKind, name: &str, at: Vec2, onto: Option<Id>) {
        if kind != AssetKind::Image {
            if matches!(kind, AssetKind::Font | AssetKind::Script) {
                self.drop_asset(kind, name, Vec3::ZERO, onto);
            } else {
                self.say("Only images, fonts and scripts can be dropped onto the interface");
            }
            return;
        }
        let text = format!("(image: Some({name:?}), color: (1.0, 1.0, 1.0, 1.0), corner: 0.0)");
        let node = Node {
            name: file_label(name),
            ..component_node(&self.registry(), "UiPanel", &text)
        };
        let id = self.place(node, None);
        let element = UiElement {
            position: at,
            ..Default::default()
        };
        self.set_element(id, &element);
    }

    /// Creates a material, as a copy of `from` if given, and shows it.
    pub fn new_material(&mut self, from: Option<&str>) -> String {
        let file = from
            .and_then(|from| match self.document.materials.get(from) {
                Some(file) => Some((**file).clone()),
                None => {
                    let world = &self.live.app.world;
                    let materials = world.resource::<Assets<Material>>();
                    let material = materials.get(materials.find(from)?)?;
                    Some(MaterialFile::describe(
                        material,
                        world.resource(),
                        world.resource(),
                    ))
                }
            })
            .unwrap_or_default();
        let base = safe_name(&from.map_or("material".into(), file_label), "material");
        let name = self.free_name("materials", &base, MATERIAL_END);
        self.document.materials.insert(name.clone(), Arc::new(file));
        self.material = Some(name.clone());
        name
    }

    /// Saves an object with everything inside it as a prefab, and makes the
    /// object its first use. The file is named after the object, or `named`.
    /// Returns the file's name.
    pub fn make_prefab(&mut self, id: Id, named: Option<&str>) -> Result<String, String> {
        let node = self.document.get(id).cloned();
        let node = node.ok_or("the object is gone")?;
        let mut scene = self.document.to_scene(Some(&[id]));
        // Every use has its own place, so the original starts at the center.
        if let Some(root) = scene.entities.first_mut() {
            root.components.remove("Transform");
        }
        let base = safe_name(named.unwrap_or(&node.name), "prefab");
        let name = self.free_name("prefabs", &base, PREFAB_END);
        let text = scene.to_ron().map_err(|error| error.to_string())?;
        self.project.write(&name, &text)?;
        self.live
            .app
            .world
            .resource_mut::<Prefabs>()
            .0
            .insert(name.clone(), scene);
        // The object becomes the first use of the new prefab.
        let inner: Vec<Id> = self.document.tree().remove(&Some(id)).unwrap_or_default();
        self.document.remove(&inner);
        self.document.edit(id, |node| {
            node.prefab = Some(name.clone());
            node.components.retain(|name, _| name == "Transform");
        });
        self.refresh();
        self.say(format!("Saved {name}"));
        Ok(name)
    }

    /// Writes a built-in thing, a figure or what geometry nodes build as a model, and its
    /// simple shapes for the low-poly look beside it. The file is named after the
    /// object, or `named`. Returns its name.
    pub fn save_model(&mut self, id: Id, named: Option<&str>) -> Result<String, String> {
        let node = self.document.get(id).cloned().ok_or("the object is gone")?;
        let model: Box<dyn Fn(bool) -> real_engine::model::Model> = if let Some(prop) =
            node.components.get("Prop")
        {
            let prop: real_props::Prop = prop.into_rust().map_err(|error| error.to_string())?;
            Box::new(move |low| prop.model(low))
        } else if let Some(figure) = node.components.get("Figure") {
            let figure: real_props::Figure =
                figure.into_rust().map_err(|error| error.to_string())?;
            Box::new(move |low| figure.model(low))
        } else if node.components.contains_key("GeometryNodes") {
            let [full, simple] = self.geometry_models(id)?;
            Box::new(move |low| if low { simple.clone() } else { full.clone() })
        } else {
            return Err(
                "only built-in things, figures and geometry nodes can be saved as models".into(),
            );
        };
        let base = safe_name(named.unwrap_or(&node.name), "thing");
        let name = self.free_name("models", &base, ".glb");
        let low = name.replace(".glb", "_low.glb");
        // All of it or nothing.
        let files = [(&name, model(false)), (&low, model(true))];
        for (name, model) in files {
            let path = self.project.path(name);
            if let Some(folder) = path.parent() {
                std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
            }
            std::fs::write(&path, model.to_bytes()?).map_err(|error| error.to_string())?;
        }
        self.refresh();
        self.say(format!("Saved {name}"));
        Ok(name)
    }
}

fn component_node(registry: &Registry, name: &str, text: &str) -> Node {
    let mut node = Node::default();
    let part = RawValue::from_ron(text)
        .map_err(|error| error.to_string())
        .and_then(|text| registry.open(name, text))
        .and_then(|(value, _)| registry.close(name, &value));
    match part {
        Ok(part) => {
            node.components.insert(name.into(), part);
        }
        Err(error) => log::error!("`{name}`: {error}"),
    }
    node
}

/// What makes a thing or a figure from numbers.
const NUMBERS: [&str; 2] = ["Prop", "Figure"];

/// Whether an object is made from a prefab, a model or numbers, so that another
/// can take its place.
pub fn can_be_replaced(node: &Node) -> bool {
    node.prefab.is_some()
        || NUMBERS
            .iter()
            .any(|name| node.components.contains_key(*name))
}
