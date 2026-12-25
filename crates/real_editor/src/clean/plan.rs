//! Finds out what of a thing can be cleaned up together. What moves by itself
//! or is known by its name stays an object of its own.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use real_engine::clean::{clean_up, Amount, CleanUp, Part, Report};
use real_engine::prelude::*;
use real_engine::render::Surface;
use real_scene::{Prefabs, RawValue, Scene, SceneEntity, VERSION};
use serde::{Deserialize, Serialize};

use crate::workspace::file_label;

/// What only says how something looks and where it is.
const PLAIN: [&str; 4] = ["Transform", "MeshRenderer", "LowPoly", "EdgeBlend"];
/// Makes something solid where it is, without moving it. The object stays for
/// that, but its mesh can become a part of another one.
const SOLID: &str = "Collider";
/// These work with the mesh of their own object, so it has to stay.
const OWN_MESH: [&str; 2] = ["Meltable", "ShaderValues"];
/// How deep prefabs can be in each other.
const DEEPEST: usize = 16;

/// How a scene file writes the components of the same names.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Renderer {
    mesh: String,
    material: String,
}

impl Default for Renderer {
    fn default() -> Self {
        Self {
            mesh: "cube".into(),
            material: "default".into(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Low {
    mesh: String,
    material: String,
    distance: f32,
}

/// An object, after what is above it.
struct Object {
    name: String,
    parent: Option<usize>,
    /// Only if it stays one of these as a whole.
    prefab: Option<String>,
    components: BTreeMap<String, Box<RawValue>>,
}

/// What says that a name is needed, and what to call it.
pub struct Mention {
    pub text: String,
    pub by: String,
}

/// Meshes that become one.
struct Group {
    /// The object it belongs to.
    home: usize,
    /// Those that are cleaned together have the same number.
    set: usize,
    material: String,
    low: Option<(String, f32)>,
}

struct Piece {
    group: usize,
    full: Shape,
    low: Option<Shape>,
}

struct Shape {
    mesh: Arc<Mesh>,
    /// Without its mesh, which only the thread that works needs.
    part: Part,
}

impl Shape {
    fn part(&self, group: usize) -> Part {
        Part {
            mesh: Mesh::clone(&self.mesh),
            material: group as u32,
            ..self.part.clone()
        }
    }
}

pub struct Plan {
    objects: Vec<Object>,
    /// Whether the object still is there afterwards.
    kept: Vec<bool>,
    /// Whether the mesh of the object went into a group.
    taken: Vec<bool>,
    groups: Vec<Group>,
    pieces: Vec<Piece>,
    /// For each set, the first one that is made of the same. Four wheels stay
    /// one mesh, which is drawn once for all of them.
    sets: Vec<usize>,
    /// What is not touched, but belongs to it.
    others: Amount,
    /// Meshes that are drawn together, because they and their materials are
    /// the same, count once.
    draws: usize,
    low_draws: usize,
    /// The names of what stays an object of its own, and why.
    pub stays: Vec<(String, String)>,
    /// How many objects stay only because they are solid.
    pub solid: usize,
    /// Many copies of few meshes, which take more memory as one.
    pub copies: bool,
}

/// What came out, before anything is written.
#[derive(Clone)]
pub struct Cleaned {
    /// For each group, if anything of it shows.
    meshes: Vec<Option<(Mesh, Option<Mesh>)>>,
    pub full: Report,
    pub low: Option<Report>,
}

fn read<T: serde::de::DeserializeOwned>(object: &SceneEntity, name: &str) -> Option<T> {
    object.components.get(name)?.into_rust().ok()
}

fn is_plain(name: &str) -> bool {
    PLAIN.contains(&name) || name == SOLID
}

/// Puts what prefabs contain in the place of each use.
struct Unpacked<'a> {
    prefabs: &'a Prefabs,
    objects: Vec<Object>,
    /// The prefabs and models it is made from.
    used: BTreeSet<String>,
}

impl Unpacked<'_> {
    fn scene(&mut self, scene: &Scene, index: usize, parent: Option<usize>, depth: usize) {
        self.entity(scene, index, scene.entities[index].clone(), parent, depth);
    }

    fn entity(
        &mut self,
        scene: &Scene,
        index: usize,
        own: SceneEntity,
        parent: Option<usize>,
        depth: usize,
    ) {
        let at = self.objects.len();
        let source = own
            .prefab
            .as_ref()
            .and_then(|name| self.prefabs.0.get(name));
        let source = source.filter(|source| !source.entities.is_empty() && depth < DEEPEST);
        // Something with a life of its own stays what it is.
        let opens = parent.is_none() || self.is_plain(&own, depth);
        match source.filter(|_| opens) {
            Some(source) => {
                self.used.extend(own.prefab.clone());
                let first = &source.entities[0];
                let mut components = first.components.clone();
                components.extend(own.components);
                let merged = SceneEntity {
                    name: own.name.or_else(|| first.name.clone()),
                    parent: None,
                    prefab: first.prefab.clone(),
                    components,
                };
                self.entity(source, 0, merged, parent, depth + 1);
            }
            None => self.objects.push(Object {
                name: own.name.unwrap_or_default(),
                parent,
                prefab: own.prefab,
                components: own.components,
            }),
        }
        // In a prefab, everything is below its first entity.
        let is_inside = |entity: &SceneEntity| match entity.parent {
            Some(parent) => parent == index,
            None => index == 0,
        };
        for (inner, entity) in scene.entities.iter().enumerate() {
            if inner != index && inner != 0 && is_inside(entity) && self.objects.len() < 100_000 {
                self.scene(scene, inner, Some(at), depth);
            }
        }
    }

    /// Whether it only shows meshes, with everything inside it.
    fn is_plain(&self, entity: &SceneEntity, depth: usize) -> bool {
        let source = entity.prefab.as_ref().map(|name| self.prefabs.0.get(name));
        entity.components.keys().all(|name| is_plain(name))
            && match source {
                None => true,
                Some(None) => false,
                Some(Some(scene)) => {
                    let mut inside = scene.entities.iter();
                    depth < DEEPEST && inside.all(|entity| self.is_plain(entity, depth + 1))
                }
            }
    }
}

/// Makes a plan for the first entity of a scene and everything below it. Its
/// assets have to be in `world`. `mentions` are texts that can name parts, such
/// as scripts. Without `join`, every mesh stays one of its own.
pub fn plan(
    scene: &Scene,
    world: &World,
    mentions: &[Mention],
    join: bool,
) -> Result<Plan, String> {
    if scene.entities.is_empty() {
        return Err("There is nothing to clean up.".into());
    }
    let mut unpacked = Unpacked {
        prefabs: world.resource::<Prefabs>(),
        objects: Vec::new(),
        used: BTreeSet::new(),
    };
    unpacked.scene(scene, 0, None, 0);
    let Unpacked { objects, used, .. } = unpacked;
    let meshes = world.resource::<Assets<Mesh>>();
    let materials = world.resource::<Assets<Material>>();
    let moved = moved(&objects, &used, world);

    // What an object does can name another one too.
    let own_mentions = objects.iter().flat_map(|object| {
        let says = |name: &String, text: &RawValue| Mention {
            text: text.get_ron().into(),
            by: format!("the component {name} of {}", object.name),
        };
        let all = object.components.iter();
        all.filter(|(name, _)| !is_plain(name))
            .map(move |(name, text)| says(name, text))
    });
    let own_mentions: Vec<Mention> = own_mentions.collect();

    // A home is what everything below it is put together in.
    let mut plan = Plan {
        kept: vec![false; objects.len()],
        taken: vec![false; objects.len()],
        groups: Vec::new(),
        pieces: Vec::new(),
        sets: Vec::new(),
        others: Amount::default(),
        draws: 0,
        low_draws: 0,
        stays: Vec::new(),
        solid: 0,
        copies: false,
        objects,
    };
    let mut whole_because = BTreeSet::new();
    let mut homes = Vec::new();
    let mut places = Vec::new();
    let (mut drawn, mut low_drawn) = (HashSet::new(), HashSet::new());
    let mut shown = HashSet::new();
    let mut sets: BTreeMap<(usize, bool), usize> = BTreeMap::new();
    for index in 0..plan.objects.len() {
        let object = &plan.objects[index];
        let entity = SceneEntity {
            components: object.components.clone(),
            ..Default::default()
        };
        let renderer = read::<Renderer>(&entity, "MeshRenderer");
        let low = read::<Low>(&entity, "LowPoly");
        let shape = |mesh: &str, material: &str| {
            let mesh = meshes.get_shared(meshes.find(mesh)?)?;
            let material = materials.get(materials.find(material)?)?;
            Some((mesh, material))
        };
        let full = renderer.as_ref().map(|own| shape(&own.mesh, &own.material));
        let low_shape = low.as_ref().map(|own| shape(&own.mesh, &own.material));
        let whole = [&full, &low_shape]
            .into_iter()
            .flatten()
            .find_map(|shape| stays_whole(shape.as_ref()));
        let whole = whole.or_else(|| {
            let mut own = OWN_MESH.iter();
            let own = own.find(|name| object.components.contains_key(**name))?;
            full.is_some().then(|| format!("{own} works with its mesh"))
        });
        let why = if object.prefab.is_some() {
            Some("it does more than to show a shape".to_string())
        } else if let Some(name) = object.components.keys().find(|name| !is_plain(name)) {
            Some(format!("it has the component {name}"))
        } else if let Some(why) = &whole {
            Some(why.clone())
        } else if moved.contains(&object.name) {
            Some("an animation moves it".into())
        } else {
            mentioned(&object.name, mentions).or_else(|| mentioned(&object.name, &own_mentions))
        };
        let transform = read::<Transform>(&entity, "Transform").unwrap_or_default();
        let home = match (object.parent, &why) {
            (Some(parent), None) => {
                places.push(places[parent] * transform.matrix());
                homes[parent]
            }
            _ => {
                places.push(Mat4::IDENTITY);
                index
            }
        };
        homes.push(home);
        let is_solid = plan.objects[index].components.contains_key(SOLID);
        plan.solid += (is_solid && home != index) as usize;
        if home == index || is_solid {
            // Those above it hold it where it is.
            let mut above = Some(index);
            while let Some(index) = above.filter(|index| !plan.kept[*index]) {
                plan.kept[index] = true;
                above = plan.objects[index].parent;
            }
            if let (Some(why), Some(_)) = (why, plan.objects[index].parent) {
                let name = match plan.objects[index].name.as_str() {
                    "" => "(no name)",
                    name => name,
                };
                plan.stays.push((name.into(), why));
            }
        }
        let (Some(renderer), Some(full)) = (renderer, full) else {
            continue;
        };
        if drawn.insert((renderer.mesh.clone(), renderer.material.clone())) {
            plan.draws += 1;
        }
        let Some((mesh, material)) = full.filter(|_| whole.is_none()) else {
            let mesh = meshes
                .find(&renderer.mesh)
                .and_then(|mesh| meshes.get(mesh));
            plan.others.triangles += mesh.map_or(0, |mesh| mesh.indices.len() / 3);
            plan.others.vertices += mesh.map_or(0, |mesh| mesh.vertices.len());
            if shown.insert((renderer.mesh, renderer.material)) {
                plan.others.draws += 1;
            }
            whole_because.extend(whole);
            continue;
        };
        let shape = |mesh: Arc<Mesh>, material: &Material| Shape {
            mesh,
            part: Part::new(Mesh::default(), 0)
                .at(places[index])
                .covered_with(material),
        };
        let low = low.zip(low_shape.flatten());
        if let Some((low, _)) = &low {
            low_drawn.insert((low.mesh.clone(), low.material.clone()));
        }
        // In the low-poly style, only what has such a version looks different,
        // so nothing else may rely on what it hides.
        let count = sets.len();
        let set = *sets.entry((home, low.is_some())).or_insert(count);
        let kind = low
            .as_ref()
            .map(|(low, _)| (low.material.clone(), low.distance));
        let known = plan.groups.iter().position(|group| {
            join && group.set == set && group.material == renderer.material && group.low == kind
        });
        let group = known.unwrap_or_else(|| {
            plan.groups.push(Group {
                home,
                set,
                material: renderer.material,
                low: kind,
            });
            plan.groups.len() - 1
        });
        plan.taken[index] = true;
        plan.pieces.push(Piece {
            group,
            full: shape(mesh, material),
            low: low.map(|(_, (mesh, material))| shape(mesh, material)),
        });
    }
    plan.low_draws = low_drawn.len();
    plan.sets = plan.alike(sets.len());
    if plan.pieces.is_empty() {
        return Err(match plan.others.draws {
            0 => "It shows no mesh that could be cleaned up. Trees, cars, ships and grounds are \
                  made from numbers while the game runs."
                .into(),
            _ => format!(
                "This has to stay as it is: {}.",
                Vec::from_iter(whole_because).join(", ")
            ),
        });
    }
    plan.copies = plan.pieces.len() >= 4 * plan.draws.max(1);
    Ok(plan)
}

/// Why a mesh cannot be changed, if there is a reason.
fn stays_whole(shape: Option<&(Arc<Mesh>, &Material)>) -> Option<String> {
    let Some((mesh, material)) = shape else {
        return Some("its mesh or material is missing".into());
    };
    let why = if mesh.skin.is_some() {
        "bones move its mesh"
    } else if !mesh.heat.is_empty() {
        "its mesh melts"
    } else if material.shader.is_some() {
        "its material has a shader of its own"
    } else if matches!(material.surface, Surface::Water | Surface::Grass) {
        "waves and wind move its mesh"
    } else if mesh.indices.is_empty() {
        "its mesh is empty or not loaded yet"
    } else {
        return None;
    };
    Some(why.into())
}

/// The names that animations and bones look for.
fn moved(objects: &[Object], used: &BTreeSet<String>, world: &World) -> HashSet<String> {
    let clips = world.resource::<Assets<AnimationClip>>();
    let is_used = |model: &str| {
        used.contains(model) || {
            let quoted = format!("\"{model}\"");
            let mut all = objects.iter().flat_map(|object| object.components.values());
            all.any(|text| text.get_ron().contains(&quoted))
        }
    };
    let mut known: BTreeMap<&str, bool> = BTreeMap::new();
    let mut names = HashSet::new();
    for clip in clips.names() {
        let model = clip.split('#').next().unwrap_or(clip);
        if !*known.entry(model).or_insert_with(|| is_used(model)) {
            continue;
        }
        let clip = clips.find(clip).and_then(|clip| clips.get(clip));
        let tracks = clip.into_iter().flat_map(|clip| &clip.tracks);
        names.extend(tracks.map(|track| track.node.clone()));
    }
    let meshes = world.resource::<Assets<Mesh>>();
    for object in objects {
        let renderer = object.components.get("MeshRenderer");
        let renderer = renderer.and_then(|text| text.into_rust::<Renderer>().ok());
        let mesh = renderer.and_then(|own| meshes.get(meshes.find(&own.mesh)?));
        if let Some(skin) = mesh.and_then(|mesh| mesh.skin.as_ref()) {
            names.extend(skin.bones.iter().map(|bone| bone.name.clone()));
        }
    }
    names
}

/// Who writes this name in quotes.
fn mentioned(name: &str, mentions: &[Mention]) -> Option<String> {
    if name.trim().is_empty() {
        return None;
    }
    let quoted = ['"', '\'', '`'].map(|quote| format!("{quote}{name}{quote}"));
    let by = mentions
        .iter()
        .find(|mention| quoted.iter().any(|quoted| mention.text.contains(quoted)))?;
    Some(format!("{} names it", by.by))
}

impl Plan {
    /// For each set, the first with the same meshes in the same places.
    fn alike(&self, count: usize) -> Vec<usize> {
        let mut known = HashMap::new();
        let all = (0..count).map(|set| {
            let own = self.groups.iter().filter(|group| group.set == set);
            let looks = own.map(|group| {
                let low = group.low.as_ref();
                let low = low.map(|(material, far)| (material, far.to_bits()));
                (&group.material, low)
            });
            let pieces = self
                .pieces
                .iter()
                .map(|piece| (piece, &self.groups[piece.group]));
            let first = self.groups.iter().position(|group| group.set == set);
            let pieces = pieces
                .filter(|(_, group)| group.set == set)
                .map(|(piece, _)| {
                    let mesh = |shape: &Shape| Arc::as_ptr(&shape.mesh) as usize;
                    let place = piece.full.part.place.to_cols_array().map(f32::to_bits);
                    let number = piece.group - first.unwrap_or(0);
                    (
                        number,
                        mesh(&piece.full),
                        piece.low.as_ref().map(mesh),
                        place,
                    )
                });
            let what = (looks.collect::<Vec<_>>(), pieces.collect::<Vec<_>>());
            *known.entry(what).or_insert(set)
        });
        all.collect()
    }

    /// The group that has the meshes of this one: itself, or its twin in the
    /// first of the sets that are alike.
    fn source(&self, group: usize) -> usize {
        let of = |set: usize| {
            let all = self.groups.iter().enumerate();
            all.filter(move |(_, group)| group.set == set)
                .map(|(index, _)| index)
        };
        let set = self.groups[group].set;
        let place = of(set).position(|other| other == group);
        let twin = place.and_then(|place| of(self.sets[set]).nth(place));
        twin.unwrap_or(group)
    }

    /// Does the work, which can take seconds.
    pub fn clean(&self, options: &CleanUp) -> Cleaned {
        let mut meshes = vec![None; self.groups.len()];
        let mut reports = vec![(Report::default(), None); self.sets.len()];
        for set in 0..self.sets.len() {
            if self.sets[set] != set {
                reports[set] = reports[self.sets[set]];
                continue;
            }
            let (full, low) = &mut reports[set];
            let is_here = |piece: &&Piece| self.groups[piece.group].set == set;
            let pieces: Vec<&Piece> = self.pieces.iter().filter(is_here).collect();
            let has_low = pieces.iter().any(|piece| piece.low.is_some());
            let get = |piece: &&Piece, is_low: bool| {
                let shape = if is_low {
                    piece.low.as_ref()?
                } else {
                    &piece.full
                };
                Some(shape.part(piece.group))
            };
            let mut found: [BTreeMap<u32, Mesh>; 2] = Default::default();
            for is_low in [false, true] {
                if is_low && !has_low {
                    continue;
                }
                let parts: Vec<Part> = pieces.iter().filter_map(|p| get(p, is_low)).collect();
                // What becomes one was told by the numbers already.
                let own = CleanUp {
                    join: true,
                    ..*options
                };
                let (cleaned, report) = clean_up(&parts, &own);
                match is_low {
                    true => add(low.get_or_insert_default(), &report),
                    false => add(full, &report),
                }
                let cleaned = cleaned.into_iter().map(|one| (one.material, one.mesh));
                found[is_low as usize] = cleaned.collect();
            }
            // If only one of both versions still shows, the other keeps what it
            // had: a renderer always needs both.
            for (index, group) in self.groups.iter().enumerate() {
                if group.set != set {
                    continue;
                }
                let number = index as u32;
                let [own, other] = &mut found;
                let (own, other) = (own.remove(&number), other.remove(&number));
                let untouched = |is_low: bool| {
                    let parts = pieces.iter().filter(|piece| piece.group == index);
                    let parts: Vec<Part> = parts.filter_map(|p| get(p, is_low)).collect();
                    let welded = CleanUp {
                        inner: false,
                        cut: false,
                        edges: false,
                        join: true,
                        ..*options
                    };
                    let mesh = clean_up(&parts, &welded).0.pop();
                    mesh.map(|mesh| mesh.mesh)
                };
                meshes[index] = match (own, other, has_low) {
                    (None, None, _) => None,
                    (Some(own), other, false) => Some((own, other)),
                    (own, other, _) => {
                        let own = own.or_else(|| untouched(false));
                        own.map(|own| (own, other.or_else(|| untouched(true))))
                    }
                };
            }
        }
        let (mut full, mut low) = (Report::default(), None);
        for (own, own_low) in &reports {
            add(&mut full, own);
            if let Some(own) = own_low {
                add(low.get_or_insert_default(), own);
            }
        }
        // What is really there afterwards, also if a version was kept.
        let count = |is_low: bool| {
            let all = (0..self.groups.len()).map(|group| (group, self.source(group)));
            let all = all.filter_map(|(group, source)| {
                let (own, low) = meshes[source].as_ref()?;
                let mesh = if is_low { low.as_ref()? } else { own };
                Some((mesh, group == source))
            });
            all.fold(Amount::default(), |sum, (mesh, is_first)| Amount {
                triangles: sum.triangles + mesh.indices.len() / 3,
                vertices: sum.vertices + mesh.vertices.len(),
                draws: sum.draws + is_first as usize,
            })
        };
        full.after = sum(count(false), self.others);
        full.before = Amount {
            draws: self.draws,
            ..sum(full.before, self.others)
        };
        if let Some(low) = &mut low {
            low.after = count(true);
            low.before.draws = self.low_draws;
        }
        Cleaned { meshes, full, low }
    }

    /// The finished scene, which shows the meshes of [`Self::file`].
    pub fn scene(&self, cleaned: &Cleaned, file: &str) -> Result<Scene, String> {
        let mut entities = Vec::new();
        let mut places = vec![None; self.objects.len()];
        let names = self.names();
        for (index, object) in self.objects.iter().enumerate() {
            if !self.kept[index] {
                continue;
            }
            let place = entities.len();
            places[index] = Some(place);
            let mut components = object.components.clone();
            let own = components.get("MeshRenderer").cloned();
            let own = own.and_then(|text| text.into_rust::<Renderer>().ok());
            let here = |group: &usize| {
                self.groups[*group].home == index && cleaned.meshes[self.source(*group)].is_some()
            };
            let mut groups: Vec<usize> = (0..self.groups.len()).filter(here).collect();
            if self.taken[index] {
                components.remove("MeshRenderer");
                components.remove("LowPoly");
            }
            // An object that showed something still does.
            let same = groups.iter().position(|group| {
                own.as_ref()
                    .is_some_and(|own| own.material == self.groups[*group].material)
            });
            let free = !components.contains_key("MeshRenderer");
            let same = same.or((groups.len() == 1).then_some(0)).filter(|_| free);
            if let Some(same) = same {
                let group = groups.remove(same);
                self.show(&mut components, group, cleaned, &names, file)?;
            }
            entities.push(SceneEntity {
                name: (!object.name.is_empty()).then(|| object.name.clone()),
                parent: object.parent.and_then(|parent| places[parent]),
                prefab: object.prefab.clone(),
                components,
            });
            for group in groups {
                let mut components = BTreeMap::new();
                let still = RawValue::from_rust(&Transform::default());
                let still = still.map_err(|error| error.to_string())?;
                components.insert("Transform".to_string(), still);
                self.show(&mut components, group, cleaned, &names, file)?;
                entities.push(SceneEntity {
                    name: Some(names[group].0.clone()),
                    parent: Some(place),
                    prefab: None,
                    components,
                });
            }
        }
        Ok(Scene {
            version: VERSION,
            environment: None,
            entities,
        })
    }

    fn show(
        &self,
        components: &mut BTreeMap<String, Box<RawValue>>,
        group: usize,
        cleaned: &Cleaned,
        names: &[(String, String)],
        file: &str,
    ) -> Result<(), String> {
        let source = self.source(group);
        let (own, low) = &names[source];
        let text = RawValue::from_rust(&Renderer {
            mesh: format!("{file}#{own}"),
            material: self.groups[group].material.clone(),
        });
        let text = text.map_err(|error| error.to_string())?;
        components.insert("MeshRenderer".into(), text);
        let has_low = matches!(&cleaned.meshes[source], Some((_, Some(_))));
        if let (Some((material, distance)), true) = (&self.groups[group].low, has_low) {
            let text = RawValue::from_rust(&Low {
                mesh: format!("{file}#{low}"),
                material: material.clone(),
                distance: *distance,
            });
            let text = text.map_err(|error| error.to_string())?;
            components.insert("LowPoly".into(), text);
        }
        Ok(())
    }

    /// What the meshes of each group and their low-poly versions are called.
    fn names(&self) -> Vec<(String, String)> {
        let mut taken = HashSet::new();
        let mut free = |name: String| {
            let mut number = 1;
            let mut full = name.clone();
            while !taken.insert(full.clone()) {
                number += 1;
                full = format!("{name} {number}");
            }
            full
        };
        let names = self.groups.iter().map(|group| {
            let material = group.material.rsplit('#').next().unwrap_or_default();
            let own = free(file_label(material));
            let low = free(format!("{own} low"));
            (own, low)
        });
        names.collect()
    }

    /// The meshes as a model file.
    pub fn file(&self, cleaned: &Cleaned, world: &World) -> Result<Vec<u8>, String> {
        let names = self.names();
        let materials = world.resource::<Assets<Material>>();
        let find = |name: &str| materials.find(name).and_then(|found| materials.get(found));
        let mut meshes = Vec::new();
        for (index, group) in self.groups.iter().enumerate() {
            let Some((own, low)) = &cleaned.meshes[index] else {
                continue;
            };
            meshes.push((names[index].0.clone(), own, find(&group.material)));
            if let (Some(low), Some((material, _))) = (low, &group.low) {
                meshes.push((names[index].1.clone(), low, find(material)));
            }
        }
        real_engine::model::write_meshes(&meshes)
    }
}

fn sum(a: Amount, b: Amount) -> Amount {
    Amount {
        triangles: a.triangles + b.triangles,
        vertices: a.vertices + b.vertices,
        draws: a.draws + b.draws,
    }
}

fn add(to: &mut Report, other: &Report) {
    to.before = sum(to.before, other.before);
    to.after = sum(to.after, other.after);
    to.useless += other.useless;
    to.buried += other.buried;
    to.cut += other.cut;
    to.shortened += other.shortened;
    to.left_whole |= other.left_whole;
    to.joints += other.joints;
    to.turned += other.turned;
    to.open_edges += other.open_edges;
}
