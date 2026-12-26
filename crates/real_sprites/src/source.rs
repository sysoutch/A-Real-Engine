//! What is photographed: a model, or a prefab with everything it needs. A
//! prefab can hold anything that a scene can show, also objects made from code,
//! so no kind of object is known here.

use std::collections::{BTreeMap, HashSet, VecDeque};

use real_animation::AnimationPlayer;
use real_engine::prelude::*;
use real_runtime::{AssetKind, MaterialFile, Project, ProjectSettings};
use real_scene::{Prefabs, Scene, SceneEntity};

use crate::palette::{read_palette, ready_made, Color, Palette};
use crate::{fingerprint, SpriteRecipe};

/// How something of the user's own is made known to a world: the components of
/// a game with its own Rust.
pub type Setup = fn(&mut App);

/// Takes of these names move the object itself, instead of playing one of its
/// animations.
pub const AHEAD: &str = "Moving ahead";
pub const WAITING: &str = "Swaying";
/// How long they take, in seconds.
pub(crate) const AHEAD_TAKES: f32 = 0.5;
pub(crate) const WAITING_TAKES: f32 = 3.0;

/// Components that a picture of an object leaves out, besides all of the
/// interface: they light it differently, are not there to be seen, or only do
/// something while a game runs.
const LEFT_OUT: [&str; 34] = [
    "AnimationStates",
    "AudioListener",
    "AudioSource",
    "Camera",
    "CarPhysics",
    "CharacterController",
    "Climbable",
    "Climbing",
    "Collider",
    "Dimension",
    "DirectionalLight",
    "ExternalForces",
    "Footsteps",
    "Light2d",
    "Limbs",
    "MeltWeapon",
    "MeshCollider",
    "Mount",
    "NavAgent",
    "NavLink",
    "NavObstacle",
    "ParticleEmitter",
    "PlanePhysics",
    "PointLight",
    "Presence",
    "RigidBody",
    "Scripts",
    "Shadow2d",
    "SnowTrail",
    "SpotCone",
    "Swimming",
    "Text2d",
    "TireMarks",
    "Velocity",
];

/// Whether pictures show nothing of this component.
pub fn is_left_out(component: &str) -> bool {
    component.starts_with("Ui") || LEFT_OUT.contains(&component)
}

struct File {
    kind: AssetKind,
    name: String,
    bytes: Vec<u8>,
}

/// An object with the files it is made of, ready to be photographed.
pub struct Source {
    /// The model or prefab.
    pub(crate) name: String,
    files: Vec<File>,
    /// Own colors for the pixel art, with what was in their file.
    palette: Option<(Vec<Color>, Vec<u8>)>,
    settings: ProjectSettings,
    setup: Option<Setup>,
}

impl Source {
    /// A model alone, by what is in its file.
    pub fn model(bytes: &[u8]) -> Self {
        Self {
            name: "model".into(),
            files: vec![File {
                kind: AssetKind::Model,
                name: "model".into(),
                bytes: bytes.into(),
            }],
            palette: None,
            settings: ProjectSettings::default(),
            setup: None,
        }
    }

    /// Reads everything that a recipe needs from its project.
    pub fn read(
        project: &Project,
        recipe: &SpriteRecipe,
        setup: Option<Setup>,
    ) -> Result<Self, String> {
        let name = &recipe.model;
        let read = |name: &str| {
            let bytes = project.read(name);
            bytes.map_err(|error| format!("{name} cannot be read: {error}. Choose another one."))
        };
        let mut source = match AssetKind::of(name) {
            Some(AssetKind::Model) => Self::model(&read(name)?),
            Some(AssetKind::Prefab) => Self {
                name: name.clone(),
                files: files_of(project, name)?,
                palette: None,
                settings: project.settings.clone(),
                setup: None,
            },
            _ => return Err(format!("{name} is neither a model nor a prefab.")),
        };
        source.setup = setup;
        if let Palette::File(file) = &recipe.pixel_art.palette {
            let bytes = std::fs::read(project.path(file))
                .map_err(|error| format!("The palette {file} cannot be read: {error}."))?;
            let colors = read_palette(&bytes).map_err(|error| format!("{file}: {error}"))?;
            source.palette = Some((colors, bytes));
        }
        Ok(source)
    }

    /// The files that it was read from. When none of them changed, it is still
    /// the same.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(|file| file.name.as_str())
    }

    /// Stands for the object, as a number. The same one gives the same pictures.
    pub(crate) fn object(&self) -> u64 {
        if let [File { bytes, kind, .. }] = self.files.as_slice() {
            // Older recipes know models by this.
            if *kind == AssetKind::Model {
                return fingerprint(&[bytes]);
            }
        }
        let parts = self.files.iter();
        let numbers: Vec<[u8; 8]> = parts
            .flat_map(|file| {
                [
                    fingerprint(&[file.name.as_bytes()]),
                    fingerprint(&[&file.bytes]),
                ]
            })
            .map(u64::to_le_bytes)
            .collect();
        fingerprint(&[numbers.as_flattened()])
    }

    /// The same for everything that was read, for
    /// [`SpriteRecipe::fingerprint`].
    pub fn number(&self) -> u64 {
        match &self.palette {
            Some((_, bytes)) => fingerprint(&[&self.object().to_le_bytes(), bytes]),
            None => self.object(),
        }
    }

    /// The colors that the pixel art may use, or `None` for any.
    pub(crate) fn colors(&self, recipe: &SpriteRecipe) -> Result<Option<Vec<Color>>, String> {
        match &recipe.pixel_art.palette {
            Palette::Automatic => Ok(None),
            Palette::Ready(name) => match ready_made(name) {
                Some(colors) => Ok(Some(colors)),
                None => Err(format!("There is no ready-made palette named {name}.")),
            },
            Palette::File(file) => match &self.palette {
                Some((colors, _)) => Ok(Some(colors.clone())),
                None => Err(format!("The palette {file} was not read.")),
            },
        }
    }

    /// A world with everything in it that the object is made of.
    pub(crate) fn world(&self) -> Result<App, String> {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(real_runtime::plugin);
        if let Some(setup) = self.setup {
            setup(&mut app);
        }
        let world = &mut app.world;
        if !self.is_model() {
            // The pictures are taken of the images as they are.
            let mut compression = ImageCompression::default();
            compression.on = false;
            world.insert_resource(compression);
        }
        let project = Project {
            folder: Default::default(),
            settings: self.settings.clone(),
        };
        let mut materials = Vec::new();
        for File { kind, name, bytes } in &self.files {
            match kind {
                AssetKind::Material => materials.push((name, bytes)),
                AssetKind::Prefab => {
                    let mut scene = read_scene(name, bytes)?;
                    leave_out(&mut scene);
                    world
                        .resource_mut::<Prefabs>()
                        .0
                        .insert(name.clone(), scene);
                }
                kind => {
                    let known = match self.is_model() {
                        true => real_runtime::add_model(world, name, bytes),
                        false => project.load_content(world, *kind, name, bytes.clone()),
                    };
                    known.map_err(|error| match self.is_model() {
                        true => error,
                        false => format!("{name}: {error}"),
                    })?;
                }
            }
        }
        // Only now, because they can use any image.
        for (name, bytes) in materials {
            let file: MaterialFile = ron::de::from_bytes(bytes)
                .map_err(|error| format!("The material {name} cannot be read: {error}"))?;
            let material = file.to_material(world);
            world
                .resource_mut::<Assets<Material>>()
                .add_named(name.clone(), material);
        }
        Ok(app)
    }

    fn is_model(&self) -> bool {
        matches!(self.files.as_slice(), [file] if file.kind == AssetKind::Model)
    }

    /// Whether [`AHEAD`] and [`WAITING`] can be shown.
    pub(crate) fn can_move(&self) -> bool {
        !self.is_model()
    }
}

fn read_scene(name: &str, bytes: &[u8]) -> Result<Scene, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| format!("{name} is not a text file."))?;
    Scene::from_ron(text).map_err(|error| format!("{name}: {error}"))
}

fn leave_out(scene: &mut Scene) {
    for entity in &mut scene.entities {
        entity.components.retain(|name, _| !is_left_out(name));
    }
}

/// A prefab and everything that it is made of, however deep inside.
fn files_of(project: &Project, prefab: &str) -> Result<Vec<File>, String> {
    let assets = project.assets();
    let mut known = HashSet::from([prefab.to_string()]);
    let mut open = VecDeque::from([(AssetKind::Prefab, prefab.to_string())]);
    let mut files = Vec::new();
    while let Some((kind, name)) = open.pop_front() {
        let bytes = project.read(&name);
        let bytes = bytes.map_err(|error| format!("{name} cannot be read: {error}."))?;
        // What names other files.
        let text = match kind {
            AssetKind::Prefab => {
                let mut scene = read_scene(&name, &bytes)?;
                leave_out(&mut scene);
                scene.to_ron().map_err(|error| error.to_string())?
            }
            AssetKind::Material | AssetKind::Tilemap | AssetKind::Tileset => {
                String::from_utf8_lossy(&bytes).into_owned()
            }
            _ => String::new(),
        };
        for (kind, other) in &assets {
            let is_part = matches!(
                kind,
                AssetKind::Prefab
                    | AssetKind::Material
                    | AssetKind::Image
                    | AssetKind::Model
                    | AssetKind::Shader
                    | AssetKind::Terrain
                    | AssetKind::Tilemap
                    | AssetKind::Tileset
            );
            // A part of a model is written as "models/x.glb#part".
            let is_named = || {
                let start = format!("\"{other}");
                text.match_indices(&start)
                    .any(|(at, _)| text[at + start.len()..].starts_with(['"', '#']))
            };
            if is_part && !text.is_empty() && !known.contains(other) && is_named() {
                known.insert(other.clone());
                open.push_back((*kind, other.clone()));
            }
        }
        files.push(File { kind, name, bytes });
    }
    Ok(files)
}

/// The files that a prefab is made of, itself included. Empty if it cannot be
/// read.
pub fn parts_of(project: &Project, prefab: &str) -> Vec<String> {
    let files = files_of(project, prefab).unwrap_or_default();
    files.into_iter().map(|file| file.name).collect()
}

/// The names and seconds of the animations that pictures of this model or
/// prefab can show, in a world that knows it. Those of its models come first.
pub fn animations_of(world: &World, name: &str) -> Vec<(String, f32)> {
    let prefabs = &world.resource::<Prefabs>().0;
    let mut models = Vec::new();
    let mut open = vec![name.to_string()];
    let mut known = HashSet::new();
    let mut look = |entity: &SceneEntity, open: &mut Vec<String>| {
        open.extend(entity.prefab.clone());
        let player = entity.components.get("AnimationPlayer");
        let player = player.and_then(|text| text.into_rust::<AnimationPlayer>().ok());
        if let Some(player) = player.filter(|player| !player.model.is_empty()) {
            if !models.contains(&player.model) {
                models.push(player.model);
            }
        }
    };
    while let Some(next) = open.pop() {
        if !known.insert(next.clone()) {
            continue;
        }
        let scene = prefabs.get(&next);
        for entity in scene.into_iter().flat_map(|scene| &scene.entities) {
            look(entity, &mut open);
        }
    }
    let clips = world.resource::<Assets<AnimationClip>>();
    let mut found: BTreeMap<String, f32> = BTreeMap::new();
    let mut order = Vec::new();
    for model in models {
        let start = format!("{model}#");
        for full in clips.names() {
            let clip = clips.find(full).and_then(|clip| clips.get(clip));
            if let (Some(name), Some(clip)) = (full.strip_prefix(&start), clip) {
                if found.insert(name.into(), clip.duration).is_none() {
                    order.push(name.to_string());
                }
            }
        }
    }
    let mut all: Vec<(String, f32)> = order
        .into_iter()
        .map(|name| (name.clone(), found[&name]))
        .collect();
    if AssetKind::of(name) == Some(AssetKind::Prefab) {
        all.push((AHEAD.into(), AHEAD_TAKES));
        all.push((WAITING.into(), WAITING_TAKES));
    }
    all
}
