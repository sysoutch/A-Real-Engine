//! Turns model files into prefabs, and gives their meshes a solid shape.

use std::collections::BTreeMap;

use real_animation::AnimationPlayer;
use real_engine::model::Model;
use real_engine::prelude::*;
use real_physics::{Collider, ColliderShape, PhysicsSet};
use real_scene::{Prefabs, RawValue, Scene, SceneEntity, VERSION};
use serde::{Deserialize, Serialize};

/// Makes a model usable: as the prefab `name`, and its parts as the assets
/// "name#part". Doing it again replaces them.
pub fn add_model(world: &mut World, name: &str, bytes: &[u8]) -> Result<(), String> {
    insert_model(world, name, ReadModel::new(Model::from_bytes(bytes)?))
}

/// A model with all that takes time done, so that only its parts have to be
/// put in their places.
pub(crate) struct ReadModel {
    model: Model,
    /// For some meshes, how they look in the low-poly style. Painted corners
    /// blend into each other, which that does not want: there every triangle
    /// gets one color.
    flat: Vec<Option<Mesh>>,
}

impl ReadModel {
    pub fn new(model: Model) -> Self {
        let flat = model.meshes.iter().enumerate().map(|(index, (_, mesh))| {
            let has_picture = model.nodes.iter().any(|node| {
                let material = node.material.filter(|_| node.mesh == Some(index));
                material.is_some_and(|material| model.materials[material].1.texture.is_some())
            });
            (!has_picture && mesh.has_blended_colors()).then(|| mesh.faceted())
        });
        Self {
            flat: flat.collect(),
            model,
        }
    }
}

/// Does what [`add_model`] says.
pub(crate) fn insert_model(world: &mut World, name: &str, read: ReadModel) -> Result<(), String> {
    let ReadModel { model, flat } = read;
    let full = |part: &str| format!("{name}#{part}");

    let mut images = world.resource_mut::<Assets<Image>>();
    let mut handles = Vec::new();
    for (part, image) in model.images {
        handles.push(images.add_named(full(&part), image));
    }
    let mut materials = world.resource_mut::<Assets<Material>>();
    let mut material_names = Vec::new();
    for (part, read) in model.materials {
        let image = |index: Option<usize>| index.map(|index| handles[index]);
        let material = Material {
            texture: image(read.texture),
            normal_texture: image(read.normal_texture),
            height_texture: image(read.height_texture),
            surface_texture: image(read.surface_texture),
            emissive_texture: image(read.emissive_texture),
            ..read.material
        };
        materials.add_named(full(&part), material);
        material_names.push(full(&part));
    }
    let mut meshes = world.resource_mut::<Assets<Mesh>>();
    let mut mesh_names = Vec::new();
    let mut flat_meshes = Vec::new();
    for ((part, mesh), flat) in model.meshes.into_iter().zip(flat) {
        let flat = flat.map(|flat| meshes.add(flat));
        flat_meshes.push((meshes.add_named(full(&part), mesh), flat));
        mesh_names.push(full(&part));
    }
    let mut simple = world.resource_mut::<SimpleMeshes>();
    for (mesh, flat) in flat_meshes {
        match flat {
            Some(flat) => simple.insert(mesh, flat),
            None => simple.remove(mesh),
        }
    }

    let mut clips = world.resource_mut::<Assets<AnimationClip>>();
    let mut clip_names = Vec::new();
    for (part, clip) in model.animations {
        clips.add_named(full(&part), clip);
        clip_names.push(part);
    }

    let file = name.rsplit('/').next().unwrap_or(name);
    // Without a place of its own, the parts would not be placed either.
    let root = RawValue::from_rust(&Transform::default()).map_err(|error| error.to_string())?;
    let mut components = BTreeMap::from([("Transform".to_string(), root)]);
    // All parts are one thing. What moves its own parts keeps its edges.
    let blend = EdgeBlend {
        amount: if clip_names.is_empty() { 1.0 } else { 0.0 },
    };
    let blend = RawValue::from_rust(&blend).map_err(|error| error.to_string())?;
    components.insert("EdgeBlend".into(), blend);
    if !clip_names.is_empty() {
        let standing = |name: &&String| name.to_lowercase().contains("idle");
        let first = clip_names.iter().find(standing);
        let first = first.or(clip_names.first().filter(|_| clip_names.len() == 1));
        let player = AnimationPlayer {
            clip: first.cloned().unwrap_or_default(),
            model: name.into(),
            ..Default::default()
        };
        let player = RawValue::from_rust(&player).map_err(|error| error.to_string())?;
        components.insert("AnimationPlayer".into(), player);
    }
    let mut entities = vec![SceneEntity {
        name: Some(file.split('.').next().unwrap_or(file).into()),
        components,
        ..Default::default()
    }];
    for node in model.nodes {
        let mut components = BTreeMap::new();
        let place = RawValue::from_rust(&node.transform).map_err(|error| error.to_string())?;
        components.insert("Transform".to_string(), place);
        if let Some(mesh) = node.mesh {
            let mesh = &mesh_names[mesh];
            let material = node.material.map_or("default", |i| &material_names[i]);
            let text = format!("(mesh: {mesh:?}, material: {material:?})");
            let text = RawValue::from_ron(&text).map_err(|error| error.to_string())?;
            components.insert("MeshRenderer".to_string(), text.to_owned());
        }
        entities.push(SceneEntity {
            name: Some(node.name),
            parent: Some(node.parent.map_or(0, |parent| parent + 1)),
            prefab: None,
            components,
        });
    }
    let scene = Scene {
        version: VERSION,
        environment: None,
        entities,
    };
    world.resource_mut::<Prefabs>().0.insert(name.into(), scene);
    // Either half of a pair may arrive first.
    pair_low_poly(world, name)?;
    if let Some(full) = full_name(name) {
        pair_low_poly(world, &full)?;
    }
    Ok(())
}

/// What marks the lighter version of a model: "tree_low.glb" belongs to
/// "tree.glb".
const LOW_POLY_ENDING: &str = "_low";

/// The name of the lighter version of a model file.
pub fn low_poly_name(name: &str) -> Option<String> {
    let (stem, ending) = name.rsplit_once('.')?;
    (!stem.ends_with(LOW_POLY_ENDING)).then(|| format!("{stem}{LOW_POLY_ENDING}.{ending}"))
}

/// The name of the model that a lighter version belongs to.
pub fn full_name(name: &str) -> Option<String> {
    let (stem, ending) = name.rsplit_once('.')?;
    let stem = stem.strip_suffix(LOW_POLY_ENDING)?;
    Some(format!("{stem}.{ending}"))
}

/// Gives the parts of a model their lighter versions, when a model with the
/// same name and "_low" at the end exists. The parts are matched in order, so
/// both files need the same number of them.
fn pair_low_poly(world: &mut World, name: &str) -> Result<(), String> {
    let Some(low_name) = low_poly_name(name) else {
        return Ok(());
    };
    let prefabs = &world.resource::<Prefabs>().0;
    let (Some(full), Some(low)) = (prefabs.get(name), prefabs.get(&low_name)) else {
        return Ok(());
    };
    let shown = |scene: &Scene| -> Vec<usize> {
        let entities = scene.entities.iter().enumerate();
        let shown = entities.filter(|(_, entity)| entity.components.contains_key("MeshRenderer"));
        shown.map(|(index, _)| index).collect()
    };
    let (full_parts, low_parts) = (shown(full), shown(low));
    if full_parts.len() != low_parts.len() {
        log::warn!(
            "`{low_name}` has {} parts and `{name}` has {}, so it is not used as its low-poly version",
            low_parts.len(),
            full_parts.len()
        );
        return Ok(());
    }
    // A mesh renderer and a low-poly version are written the same way, apart
    // from the distance, which stays automatic.
    let versions: Vec<_> = low_parts
        .iter()
        .map(|part| low.entities[*part].components["MeshRenderer"].clone())
        .collect();
    let prefabs = &mut world.resource_mut::<Prefabs>().0;
    let full = prefabs.get_mut(name).expect("found above");
    for (part, version) in full_parts.into_iter().zip(versions) {
        full.entities[part]
            .components
            .insert("LowPoly".into(), version);
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum MeshShape {
    /// Every triangle, for scenery. Hollow, so avoid it on moving bodies.
    #[default]
    Exact,
    /// Each part wrapped tightly without dents, for things that move.
    Wrapped,
}

/// Makes everything that is shown solid: the mesh of this entity and those
/// below it, except where there is a [`Collider`] already.
#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct MeshCollider {
    pub shape: MeshShape,
    pub friction: f32,
    /// Bounciness: 0 stops dead, 1 keeps all speed.
    pub restitution: f32,
    /// Reports overlaps without blocking anything.
    pub sensor: bool,
}

impl Default for MeshCollider {
    fn default() -> Self {
        let collider = Collider::default();
        Self {
            shape: MeshShape::Exact,
            friction: collider.friction,
            restitution: collider.restitution,
            sensor: collider.sensor,
        }
    }
}

/// The collider was made for a [`MeshCollider`].
#[derive(Component)]
struct Made;

/// Some meshes of a [`MeshCollider`] are not loaded yet.
#[derive(Component)]
struct Unfinished;

/// Its meshes were looked at. One that starts switched off gets this once it is on.
#[derive(Component)]
struct Seen;

type IsToDo = Or<(Changed<MeshCollider>, With<Unfinished>, Without<Seen>)>;

/// Colliders that were added by hand stay as they are.
type CanBeSolid = (Or<(Without<Collider>, With<Made>)>, Allow<Disabled>);

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(Stage::FixedPost, make_solid.before(PhysicsSet::Step));
}

fn make_solid(
    mut commands: Commands,
    changed: Query<(Entity, Ref<MeshCollider>), (IsToDo, Allow<Disabled>)>,
    children: Query<&Children, Allow<Disabled>>,
    shown: Query<(&MeshRenderer, Has<Made>), CanBeSolid>,
    meshes: Res<Assets<Mesh>>,
) {
    for (root, settings) in &changed {
        commands.entity(root).insert(Seen);
        let mut unfinished = false;
        for entity in std::iter::once(root).chain(children.iter_descendants(root)) {
            let Ok((renderer, is_made)) = shown.get(entity) else {
                continue;
            };
            let Some(mesh) = meshes.get(renderer.mesh) else {
                continue;
            };
            if mesh.indices.is_empty() {
                unfinished = true;
                continue;
            }
            if is_made && !settings.is_changed() {
                continue;
            }
            let points = mesh.vertices.iter().map(|vertex| vertex.position.into());
            let points: Vec<Vec3> = points.collect();
            let shape = match settings.shape {
                MeshShape::Exact => ColliderShape::Mesh {
                    vertices: points,
                    indices: mesh.indices.as_chunks::<3>().0.to_vec(),
                },
                MeshShape::Wrapped => ColliderShape::Convex { points },
            };
            let mut collider = Collider::new(shape)
                .with_friction(settings.friction)
                .with_restitution(settings.restitution);
            collider.sensor = settings.sensor;
            commands.entity(entity).insert((collider, Made));
        }
        match unfinished {
            true => commands.entity(root).insert(Unfinished),
            false => commands.entity(root).remove::<Unfinished>(),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use real_physics::RigidBody;

    /// A `.gltf` with its data inside: a square floor below the middle.
    const FLOOR: &str = r#"{
        "asset": {"version": "2.0"}, "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "Slab", "mesh": 0, "translation": [0, -2, 0], "scale": [9, 1, 9]}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "mode": 5, "material": 0}]}],
        "materials": [{"name": "Stone"}],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3",
            "min": [-1, 0, -1], "max": [1, 0, 1]}],
        "bufferViews": [{"buffer": 0, "byteLength": 48}],
        "buffers": [{"byteLength": 48, "uri": "data:application/octet-stream;base64,AACAvwAAAAAAAIC/AACAvwAAAAAAAIA/AACAPwAAAAAAAIC/AACAPwAAAAAAAIA/"}]
    }"#;

    #[test]
    fn models_are_prefabs_that_can_be_solid() {
        real_engine::show_log();
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        let scene = r#"(version: 1, entities: [
            (prefab: Some("models/floor.gltf"), components: {"MeshCollider": ()}),
            (name: Some("Ball"), components: {
                "RigidBody": (), "Collider": (shape: Sphere(radius: 0.5)),
            }),
        ])"#;
        let files = [
            ("project.ron", "(main_scene: \"a.scene.ron\")"),
            ("models/floor.gltf", FLOOR),
            ("a.scene.ron", scene),
        ];
        let files = files.map(|(name, text)| (name.to_string(), text.into()));
        crate::add_files(&mut app, files.into()).unwrap();
        for _ in 0..180 {
            app.tick(1.0 / 60.0);
        }
        let mut ball = app.world.query_filtered::<&Transform, With<RigidBody>>();
        let height = ball.single(&app.world).unwrap().translation.y;
        assert!((height + 1.5).abs() < 0.05, "{height}");
        let materials = app.world.resource::<Assets<Material>>();
        assert!(materials.find("models/floor.gltf#Stone").is_some());
    }

    #[test]
    fn a_model_finds_its_low_poly_version_by_name() {
        assert_eq!(
            low_poly_name("models/tree.glb").as_deref(),
            Some("models/tree_low.glb")
        );
        assert_eq!(
            full_name("models/tree_low.glb").as_deref(),
            Some("models/tree.glb")
        );
        assert_eq!(low_poly_name("models/tree_low.glb"), None);
        assert_eq!(full_name("models/tree.glb"), None);

        // In either order of loading.
        for names in [
            ["models/slab.gltf", "models/slab_low.gltf"],
            ["models/slab_low.gltf", "models/slab.gltf"],
        ] {
            let mut app = App::new();
            app.insert_resource(real_audio::Audio::silent());
            let scene = r#"(version: 1, entities: [(prefab: Some("models/slab.gltf"))])"#;
            let mut files = vec![
                (
                    "project.ron".to_string(),
                    "(main_scene: \"a.scene.ron\")".into(),
                ),
                ("a.scene.ron".to_string(), scene.into()),
            ];
            files.extend(names.map(|name| (name.to_string(), FLOOR.into())));
            crate::add_files(&mut app, files.into_iter().collect()).unwrap();
            app.tick(0.0);
            let mut shown = app.world.query::<(&MeshRenderer, &LowPoly)>();
            let (renderer, low_poly) = shown.single(&app.world).unwrap();
            let meshes = app.world.resource::<Assets<Mesh>>();
            let name = |mesh| meshes.name(mesh).unwrap_or_default().to_string();
            assert!(
                name(renderer.mesh).starts_with("models/slab.gltf#"),
                "{names:?}"
            );
            assert!(
                name(low_poly.mesh).starts_with("models/slab_low.gltf#"),
                "{names:?}"
            );
        }
    }
}
