//! An open project: what is being edited, and everything that can be done to it.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use egui::Context;
use real_animation::AnimationPlayer;
use real_audio::Sound;
use real_engine::prelude::*;
use real_engine::render::{Eye, Renderer};
use real_props::FigureKind;
use real_runtime::{
    full_name, low_poly_name, pack_file, read_materials, AssetKind, MaterialFile, OnLayers,
    Project, BUILTIN_MATERIALS, BUILTIN_TERRAIN, BUILTIN_TILEMAP, MATERIAL_END, PREFAB_END,
    SCENE_END,
};
use real_scene::{Prefabs, RawValue, Registry, SaveStore, Scene, Value};
use real_script::Saves;
use real_terrain::Volume;
use real_ui::{Font, UiElement};
use serde::{Deserialize, Serialize};
use winit::event::{ElementState, WindowEvent};

use crate::camera::EditorCamera;
use crate::document::{Document, Id, Node};
use crate::gizmo::{Gizmo, Snap, Tool};
use crate::ground::shape_of;
use crate::inspector::{Angles, Names};
use crate::interface::{is_interface, Drag};
use crate::live::Live;
use crate::objects;
use crate::overlay::Picker;
use crate::scripts::ScriptLanguage;
use crate::templates;
use crate::tiles::Levels;
use crate::walking::Walking;

mod prefab;

pub use prefab::Opened;

/// Frames until a scene that was just opened or saved is pictured for the hub,
/// so that opening stays quick and water and sky have settled.
const PORTRAIT_AFTER: u32 = 30;
const UNDO_STEPS: usize = 300;
const AUTOSAVE_AFTER: Duration = Duration::from_secs(30);
/// How often to look for files that were changed by other programs.
const LOOK_AFTER: Duration = Duration::from_secs(1);
const RECOVERY: &str = ".editor/recovery.ron";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    Scene,
    Game,
    /// Scripts made of nodes.
    Nodes,
    Hierarchy,
    Inspector,
    Assets,
    /// Free things to add, see `library`.
    Library,
    /// Ready-made parts of interfaces, and their theme.
    Interface,
    Console,
}

/// Something to do once unsaved changes are dealt with.
#[derive(Debug, Clone, PartialEq)]
pub enum Next {
    Quit,
    /// Installs a new version of the engine, which closes the editor.
    Update,
    CloseProject,
    Scene(String),
    NewScene(String),
    /// From a prefab back to what was open before it.
    Back,
}

pub enum Dialog {
    Unsaved(Next),
    /// Asks for the name of a new scene.
    NewScene(String),
    /// Asks for the name of a new script, for this object if there is one, and
    /// in which language it is written.
    NewScript(String, Option<Id>, ScriptLanguage),
    /// Asks for the name of a new shader file, for this material if there is
    /// one.
    NewShader(String, Option<String>),
    Recover(Box<Recovery>),
    /// Asks what to export the game for.
    Export,
    /// Shows what an export wrote, or why it did not work.
    Exported(Box<Result<crate::export::Export, String>>),
    /// Worlds made from text.
    Worlds,
    /// Pictures of a model, for 2D games.
    Sprite,
    /// Models made by another program.
    NewModel,
    /// Takes out what is too much in a model or in objects.
    CleanUp(Box<crate::clean::Cleaning>),
    /// What the tiles of an image do.
    Tileset(crate::tiles::SetWindow),
}

/// Where the hierarchy's list is.
#[derive(Default)]
pub struct Listed {
    /// The newest selected object it has seen.
    pub selection: Option<Id>,
    /// The rows it drew last.
    pub rows: std::ops::Range<usize>,
}

/// Unsaved work, written regularly in case the editor crashes.
#[derive(Serialize, Deserialize)]
pub struct Recovery {
    scene_name: String,
    scene: Scene,
    materials: BTreeMap<String, MaterialFile>,
    /// The prefabs that were being edited, each opened from the one before.
    #[serde(default)]
    prefabs: Vec<(String, Scene)>,
    /// Ground that was changed, as text.
    #[serde(default)]
    grounds: BTreeMap<String, String>,
    /// The same for levels made of tiles and for tilesets.
    #[serde(default)]
    levels: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
pub enum Action {
    Create(&'static str, Option<Id>),
    Effect(&'static str, Option<Id>),
    /// A ready-made part of an interface.
    Part(&'static str, Option<Id>),
    Rename(Id),
    /// Takes objects out of the game, or brings them back.
    Switch(Id),
    Duplicate,
    Delete,
    Focus,
    MakePrefab(Id),
    /// Writes a thing made from numbers as a `.glb` file.
    SaveModel(Id),
    /// Opens the window that makes a sprite of an object.
    MakeFlat(Id),
    /// Opens the recipe of a sprite.
    EditSprite(String),
    /// Makes the parts of a prefab or model ordinary objects.
    Unpack(Id),
    /// Opens a prefab to change its own objects.
    EditPrefab(String),
    /// Makes an object use another prefab or model. With `true`, every object
    /// made from the same one does.
    Replace(Id, String, bool),
    /// Opens the window that cleans up the selected objects.
    CleanUp,
    SelectAll,
}

pub struct Play {
    pub live: Live,
    pub paused: bool,
    pub step: bool,
    pub pace: Pace,
}

/// How long the newest pictures of a running game took.
#[derive(Debug, Default)]
pub struct Pace {
    /// Seconds from one picture to the next, and milliseconds that the game
    /// itself worked on it.
    pictures: VecDeque<(f32, f32)>,
}

/// Times in milliseconds.
#[derive(Debug, Clone, Copy)]
pub struct PaceSummary {
    /// Pictures a second.
    pub rate: f32,
    pub longest: f32,
    /// Everything but drawing: on average, and at most.
    pub work: f32,
    pub most_work: f32,
}

impl Pace {
    /// A few seconds.
    const MOST: usize = 240;
    /// Fewer say nothing.
    const LEAST: usize = 20;

    fn add(&mut self, delta: f32, work: f32) {
        if self.pictures.len() == Self::MOST {
            self.pictures.pop_front();
        }
        self.pictures.push_back((delta, work));
    }

    pub fn summary(&self) -> Option<PaceSummary> {
        let count = self.pictures.len();
        let seconds: f32 = self.pictures.iter().map(|(delta, _)| delta).sum();
        if count < Self::LEAST || seconds <= 0.0 {
            return None;
        }
        let most = |(a, b): (f32, f32), &(delta, work): &(f32, f32)| (a.max(delta), b.max(work));
        let (longest, most_work) = self.pictures.iter().fold((0.0, 0.0), most);
        let work: f32 = self.pictures.iter().map(|(_, work)| work).sum();
        Some(PaceSummary {
            rate: count as f32 / seconds,
            longest: longest * 1000.0,
            work: work / count as f32,
            most_work,
        })
    }
}

/// A picture inside the editor's window.
#[derive(Debug, Clone, Copy, Default)]
pub struct View {
    pub texture: egui::TextureId,
    /// Wanted size in pixels. Zero while hidden.
    pub size: (u32, u32),
}

pub struct Workspace {
    pub project: Project,
    pub worlds: crate::via::Worlds,
    pub sprites: crate::sprites::Sprites,
    pub urage: crate::urage::Urage,
    pub new_model: crate::new_model::NewModel,
    /// New versions of the engine. The hub has the same one.
    pub updates: crate::updates::Shared,
    pub scene_name: String,
    pub setup: fn(&mut App),
    /// Play without sound, for tests and pictures.
    pub silent: bool,

    pub document: Document,
    /// The state the next undo step starts from.
    committed: Document,
    saved: Document,
    undo: Vec<Document>,
    redo: Vec<Document>,
    /// Prefabs that are being edited instead of the scene, each opened from
    /// the one before it.
    opened: Vec<Opened>,

    pub live: Live,
    pub play: Option<Play>,
    /// The game gets keyboard and mouse.
    pub game_focus: bool,
    pub game_rect: egui::Rect,
    /// Where the scene view is in the window.
    pub view_rect: egui::Rect,

    pub assets: Vec<(AssetKind, String)>,
    pub stamps: HashMap<String, Stamp>,
    looked: Instant,
    pub names: Names,

    /// The last one is the main one.
    pub selection: Vec<Id>,
    /// Shown in the inspector instead of the selection.
    pub material: Option<String>,

    pub camera: EditorCamera,
    pub tool: Tool,
    pub local: bool,
    pub snap: Snap,
    pub grid: bool,
    /// Where figures can walk.
    pub walking: Walking,
    /// Whether models move while editing.
    pub animate: bool,
    was_animated: bool,
    pub gizmo: Gizmo,
    pub path_points: crate::path_points::PathPoints,
    pub brush: crate::ground::GroundBrush,
    pub tiles: crate::tiles::TilePaint,
    pub element_drag: Option<Drag>,
    pub picker: Picker,
    pub lines: Vec<Line>,
    pub views: [View; 2],

    pub angles: Angles,
    pub rename: Option<(Id, String)>,
    pub collapsed: HashSet<Id>,
    /// What the hierarchy last scrolled to, and where its list is.
    pub listed: Listed,
    pub filter: String,
    /// What is typed into the search field of a "Replace with…" menu, and
    /// which menu that is.
    pub replace_search: (Option<(Id, bool)>, String),
    /// How much the picture may cost. A setting of the player's computer, so
    /// it is kept for this session only and never saved with a scene.
    pub quality: Quality,
    /// Where some things were drawn in the last frame, for tests and pictures.
    pub spots: Vec<(String, egui::Rect)>,

    /// What the assets show, and their small pictures.
    pub content: crate::content::Content,
    pub thumbs: crate::thumbs::Thumbs,
    /// What the ready-made interface parts show.
    pub parts: crate::parts::PartsPanel,
    pub library: crate::library::Library,
    pub nodes: crate::nodes::Nodes,

    pub dialog: Option<Dialog>,
    pub message: Option<(String, Instant)>,
    /// Brings a panel to the front.
    pub show: Option<Tab>,
    /// Set once unsaved changes were dealt with.
    pub leave: Option<Next>,
    /// Frames until the hub gets a new picture of the scene. `None` if it has
    /// one of the scene as it is saved.
    pub portrait_in: Option<u32>,
    /// There is a renderer that takes it.
    pub is_drawn: bool,
    left_pictured: bool,
    autosaved: (Instant, Document),
}

impl Workspace {
    pub fn open(folder: &Path, setup: fn(&mut App), silent: bool) -> Result<Self, String> {
        let project = Project::load(folder)?;
        let mut live = Live::new(setup);
        project.load_assets(&mut live.app.world);
        Self::with(project, live, setup, silent)
    }

    /// Opens a project whose files are loaded into `live`.
    pub fn with(
        project: Project,
        live: Live,
        setup: fn(&mut App),
        silent: bool,
    ) -> Result<Self, String> {
        let materials: BTreeMap<_, _> = read_materials(&project)
            .into_iter()
            .map(|(name, file)| (name, Arc::new(file)))
            .collect();
        let scene_name = project.settings.main_scene.clone();
        let mut document = if project.path(&scene_name).exists() {
            let scene = Scene::read(project.path(&scene_name))
                .map_err(|error| format!("{scene_name}: {error}"))?;
            Document::from_scene(&scene, materials)
        } else {
            let mut document = Document::default();
            document.materials = materials;
            document
        };
        document.grounds = loaded_grounds(&live.app.world);
        document.levels = Levels::loaded(&live.app.world);
        let mut camera = EditorCamera::default();
        camera.two_d = project.settings.two_d;
        let mut workspace = Self {
            project,
            worlds: Default::default(),
            sprites: Default::default(),
            updates: crate::updates::Updates::shared(true),
            new_model: Default::default(),
            urage: match silent {
                // Tests and pictures do not look for other programs.
                true => Default::default(),
                false => crate::urage::Urage::new(),
            },
            scene_name,
            setup,
            silent,
            committed: document.clone(),
            saved: document.clone(),
            autosaved: (Instant::now(), document.clone()),
            document,
            undo: Vec::new(),
            redo: Vec::new(),
            opened: Vec::new(),
            live,
            play: None,
            game_focus: false,
            game_rect: egui::Rect::ZERO,
            view_rect: egui::Rect::ZERO,
            assets: Vec::new(),
            stamps: HashMap::new(),
            looked: Instant::now(),
            names: Names::default(),
            selection: Vec::new(),
            material: None,
            camera,
            tool: Tool::Move,
            local: false,
            snap: Snap::default(),
            grid: true,
            walking: Walking::default(),
            animate: true,
            was_animated: false,
            gizmo: Gizmo::default(),
            path_points: Default::default(),
            brush: Default::default(),
            tiles: Default::default(),
            element_drag: None,
            picker: Picker::default(),
            lines: Vec::new(),
            views: [View::default(); 2],
            angles: Angles::default(),
            rename: None,
            collapsed: HashSet::new(),
            listed: Listed::default(),
            filter: String::new(),
            replace_search: (None, String::new()),
            quality: Quality::default(),
            spots: Vec::new(),
            content: Default::default(),
            thumbs: Default::default(),
            parts: Default::default(),
            library: crate::library::Library::new(silent),
            nodes: Default::default(),
            dialog: None,
            message: None,
            show: None,
            leave: None,
            portrait_in: Some(PORTRAIT_AFTER),
            is_drawn: false,
            left_pictured: false,
        };
        workspace.assets = workspace.project.assets();
        for (_, name) in &workspace.assets {
            if let Some(stamp) = stamp(&workspace.project.path(name)) {
                workspace.stamps.insert(name.clone(), stamp);
            }
        }
        workspace.prepare_scripts();
        workspace.look_at_sprites();
        workspace.collect_names();
        workspace.look_for_recovery();
        workspace.live.follow(&workspace.document);
        real_terrain::refresh(&mut workspace.live.app.world, None);
        real_paths::refresh(&mut workspace.live.app.world);
        real_tiles::refresh(&mut workspace.live.app.world);
        workspace.live.app.update_transforms();
        Ok(workspace)
    }

    pub fn say(&mut self, text: impl Into<String>) {
        self.message = Some((text.into(), Instant::now()));
    }

    pub fn registry(&self) -> Registry {
        self.live.app.world.resource::<Registry>().clone()
    }

    /// The world that is on screen.
    pub fn shown(&mut self) -> &mut Live {
        match &mut self.play {
            Some(play) => &mut play.live,
            None => &mut self.live,
        }
    }

    /// Where something was drawn in the last frame.
    pub fn spot(&self, name: &str) -> Option<egui::Rect> {
        let found = self.spots.iter().find(|(known, _)| known == name);
        found.map(|(_, rect)| *rect)
    }

    /// The quality of the world that is on screen. A running game may have
    /// changed its own.
    pub fn quality_shown(&mut self) -> Quality {
        *self.shown().app.world.resource::<Quality>()
    }

    /// Shows the scene and the running game as a computer with this setting
    /// would.
    pub fn set_quality(&mut self, quality: Quality) {
        self.quality = quality;
        self.live.app.world.insert_resource(quality);
        if let Some(play) = &mut self.play {
            play.live.app.world.insert_resource(quality);
        }
    }

    // ------------------------------------------------------------------ history

    pub fn is_changed(&self) -> bool {
        !self.document.is_same(&self.saved)
    }

    /// The maps and tilesets as they are in their files.
    pub(crate) fn saved_levels(&self) -> &Levels {
        &self.saved.levels
    }

    /// Makes everything since the last call one undo step.
    pub fn commit(&mut self) {
        self.settle();
        if self.document.is_same(&self.committed) {
            return;
        }
        let before = std::mem::replace(&mut self.committed, self.document.clone());
        self.undo.push(before);
        if self.undo.len() > UNDO_STEPS {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty() || !self.document.is_same(&self.committed)
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        self.commit();
        if let Some(before) = self.undo.pop() {
            self.redo
                .push(std::mem::replace(&mut self.document, before));
            self.committed = self.document.clone();
        }
    }

    pub fn redo(&mut self) {
        self.commit();
        if let Some(after) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.document, after));
            self.committed = self.document.clone();
        }
    }

    // ------------------------------------------------------------------ editing

    pub fn select(&mut self, id: Id, add: bool) {
        self.material = None;
        if !add {
            self.selection = vec![id];
        } else if let Some(index) = self.selection.iter().position(|&other| other == id) {
            self.selection.remove(index);
        } else {
            self.selection.push(id);
        }
    }

    pub fn run(&mut self, action: Action) {
        // The game has its own copy of the scene, so nothing would seem to happen.
        if self.play.is_some() && !matches!(action, Action::Focus | Action::SelectAll) {
            self.say("Stop the game to change the scene");
            return;
        }
        match action {
            Action::Create(name, parent) if shape_of(name).is_some() => {
                let start = real_terrain::Start {
                    shape: shape_of(name).unwrap_or_default(),
                    ..Default::default()
                };
                self.make_ground(&start, parent, name);
            }
            Action::Create("Tilemap", parent) => {
                self.make_tilemap(parent, None);
            }
            Action::Create(name, parent) => {
                let node = objects::find(name).node(&self.registry());
                // Weapons belong into a hand.
                let is_weapon = node.components.contains_key("MeltWeapon");
                let parent = parent.or_else(|| self.eyes().filter(|_| is_weapon));
                let id = self.place(node, parent);
                // The camera looks at a point a little above the ground, and
                // what grows there or covers it should not float.
                let on_ground = ["Plane", "Water", "Grass", "Grass tufts"].contains(&name)
                    || name == "Meltable rock"
                    || [
                        objects::PLANTS,
                        objects::THINGS,
                        objects::FIGURES,
                        objects::PATHS,
                        objects::PATH_TILES,
                        objects::PATH_EDGES,
                    ]
                    .contains(&objects::find(name).group);
                if on_ground && parent.is_none() {
                    self.document.edit(id, |node| {
                        let mut transform = node.transform().unwrap_or_default();
                        if transform.translation.y.abs() <= 2.0 {
                            transform.translation.y = 0.0;
                            node.set_transform(&transform);
                        }
                    });
                }
            }
            Action::Effect(name, parent) => {
                let two_d = self.camera.two_d;
                if let Some(node) = objects::effect(&self.registry(), name, two_d) {
                    self.place(node, parent);
                }
            }
            Action::Switch(id) => self.switch(id),
            Action::Rename(id) => {
                if let Some(node) = self.document.get(id) {
                    self.rename = Some((id, node.name.clone()));
                }
            }
            Action::Duplicate | Action::Delete if self.keeps_root(&self.selection.clone()) => {}
            Action::Duplicate => {
                self.selection = self.document.duplicate(&self.selection);
            }
            Action::Delete => {
                self.document.remove(&self.selection);
                self.selection.clear();
            }
            Action::Part(name, parent) => {
                self.place_part(name, parent, None);
            }
            Action::Focus => self.focus(),
            Action::MakePrefab(id) => {
                if let Err(error) = self.make_prefab(id, None) {
                    log::error!("could not save the prefab: {error}");
                }
            }
            Action::SaveModel(id) => {
                if let Err(problem) = self.save_model(id, None) {
                    log::error!("could not save the model: {problem}");
                    self.say(format!("Not saved: {problem}"));
                }
            }
            Action::EditSprite(file) => self.open_sprite(Some(&file)),
            Action::MakeFlat(id) => self.open_sprite_of(id),
            Action::Unpack(id) => self.unpack(id),
            Action::EditPrefab(name) => {
                if let Err(problem) = self.open_prefab(&name) {
                    log::warn!("{problem}");
                    self.say(problem);
                }
            }
            Action::Replace(id, with, all) => {
                let ids = if all { self.alike(id) } else { vec![id] };
                self.replace(&ids, &with);
            }
            Action::CleanUp => {
                self.open_clean_up(crate::clean::Target::Objects(self.selection.clone()));
            }
            Action::SelectAll => self.selection = self.document.ids().to_vec(),
        }
    }

    fn unpack(&mut self, id: Id) {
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

    /// The first camera of the scene that players look through in 3D.
    pub fn eyes(&self) -> Option<Id> {
        let ids = self.document.ids().iter().copied();
        ids.into_iter().find(|id| {
            let node = self.document.get(*id);
            let camera = node.and_then(|node| node.components.get("Camera"));
            camera.is_some_and(|camera| !camera.get_ron().contains("Orthographic"))
        })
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

    fn focus(&mut self) {
        self.look_at_objects(&self.selection.clone());
    }

    fn look_at_objects(&mut self, ids: &[Id]) {
        let mut around: Option<(Vec3, Vec3)> = None;
        for &id in ids {
            let matrix = self.document.world_matrix(id);
            let live = match &self.play {
                Some(play) => &play.live,
                None => &self.live,
            };
            let bounds = live
                .entity(id)
                .and_then(|entity| self.picker.whole(&live.app.world, entity));
            let (low, high) = bounds.map_or((Vec3::ZERO, Vec3::ZERO), |b| (b.min, b.max));
            let center = matrix.transform_point3((low + high) * 0.5);
            let reach = matrix.transform_vector3((high - low) * 0.5).length();
            let (low, high) = (center - reach, center + reach);
            around = Some(match around {
                Some((min, max)) => (min.min(low), max.max(high)),
                None => (low, high),
            });
        }
        if let Some((low, high)) = around {
            let radius = (high - low).length() * 0.35;
            self.camera.look_at((low + high) * 0.5, radius);
        }
    }

    /// Takes an object out of the game or brings it back, and with it all others
    /// that are selected.
    pub fn switch(&mut self, id: Id) {
        let Some(off) = self.document.get(id).map(|node| !node.is_off()) else {
            return;
        };
        let ids = match self.selection.contains(&id) {
            true => self.selection.clone(),
            false => vec![id],
        };
        for id in ids {
            self.document.edit(id, |node| node.set_off(off));
        }
    }

    pub fn add_component(&mut self, id: Id, name: &str) {
        let registry = self.registry();
        let text = match registry.close(name, &real_scene::Value::Default) {
            Ok(text) => text,
            Err(error) => {
                log::error!("could not add `{name}`: {error}");
                return;
            }
        };
        let flat = self.camera.two_d && matches!(name, "RigidBody" | "Collider");
        self.document.edit(id, |node| {
            node.components.insert(name.into(), text);
            if flat && !node.components.contains_key("Dimension") {
                if let Ok(text) = RawValue::from_rust(&real_physics::Dimension::D2) {
                    node.components.insert("Dimension".into(), text);
                }
            }
        });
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
            AssetKind::Sprite => {
                self.place_sprite(name, Some(at));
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

    /// Writes a thing or a figure that is made from numbers as a model, and its
    /// simple shapes for the low-poly look beside it. The file is named after the
    /// object, or `named`. Returns its name.
    pub fn save_model(&mut self, id: Id, named: Option<&str>) -> Result<String, String> {
        let node = self.document.get(id).ok_or("the object is gone")?;
        let model: Box<dyn Fn(bool) -> real_engine::model::Model> = if let Some(prop) =
            node.components.get("Prop")
        {
            let prop: real_props::Prop = prop.into_rust().map_err(|error| error.to_string())?;
            Box::new(move |low| prop.model(low))
        } else if let Some(figure) = node.components.get("Figure") {
            let figure: real_props::Figure =
                figure.into_rust().map_err(|error| error.to_string())?;
            Box::new(move |low| figure.model(low))
        } else {
            return Err("only things and figures made from numbers can be saved as models".into());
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

    // -------------------------------------------------------------------- files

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

    /// Another world with the project's assets that shows this document.
    pub fn live_for(&self, document: &Document) -> Live {
        self.live.play(self.setup, document, "", true)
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
    fn write_grounds(&self, text: &str) -> Result<Vec<String>, String> {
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
    fn write_materials(&self, text: &str) -> Result<Vec<String>, String> {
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

    /// Leaves the current scene or prefab, after asking about unsaved changes.
    /// What waits below a prefab is asked about on its own.
    pub fn go(&mut self, next: Next) {
        if self.is_changed() {
            self.dialog = Some(Dialog::Unsaved(next));
        } else {
            self.go_without_saving(next);
        }
    }

    /// The answer to that question, or what follows when there is nothing to
    /// ask.
    pub fn go_without_saving(&mut self, next: Next) {
        match (self.prefab().is_some(), next) {
            (_, Next::Back) => self.close_prefab(),
            (true, next) => {
                self.close_prefab();
                self.go(next);
            }
            (false, next) => self.go_now(next),
        }
    }

    /// Leaves everything that is open without asking. Unsaved changes are lost.
    pub fn go_now(&mut self, next: Next) {
        self.stop();
        while self.prefab().is_some() {
            self.close_prefab();
        }
        if !self.recovery_is_undecided() {
            self.forget_recovery();
        }
        match &next {
            Next::Scene(name) => match Scene::read(self.project.path(name)) {
                Ok(scene) => self.replace_scene(name.clone(), &scene),
                Err(error) => log::error!("{name}: {error}"),
            },
            Next::NewScene(name) => {
                let name = self.free_name("scenes", name, SCENE_END);
                match templates::starter_scene(self.project.settings.two_d) {
                    Ok(start) => {
                        self.replace_scene(name, &start);
                        self.save();
                    }
                    Err(error) => log::error!("{name}: {error}"),
                }
            }
            Next::Quit | Next::Update | Next::CloseProject => self.leave = Some(next),
            // The prefabs are closed already.
            Next::Back => {}
        }
    }

    fn replace_scene(&mut self, name: String, scene: &Scene) {
        // Materials belong to the project, but unsaved changes to them were
        // discarded together with the scene.
        self.document = Document::from_scene(scene, self.saved.materials.clone());
        self.document.grounds = self.saved.grounds.clone();
        self.document.levels = self.saved.levels.clone();
        self.scene_name = name;
        self.committed = self.document.clone();
        self.saved = self.document.clone();
        self.autosaved = (Instant::now(), self.document.clone());
        self.undo.clear();
        self.redo.clear();
        self.selection.clear();
        self.material = None;
        self.rename = None;
        self.portrait_in = Some(PORTRAIT_AFTER);
    }

    // ----------------------------------------------------------------- recovery

    fn look_for_recovery(&mut self) {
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
    fn renew_recovery(&mut self) {
        if self.recovery_is_undecided() {
            return;
        }
        match self.is_any_changed() {
            true => self.write_recovery(),
            false => self.forget_recovery(),
        }
    }

    /// A recovery file that nobody decided about yet must survive.
    fn recovery_is_undecided(&self) -> bool {
        matches!(self.dialog, Some(Dialog::Recover(_)))
    }

    fn autosave(&mut self) {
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

    // --------------------------------------------------------------------- play

    pub fn start(&mut self) {
        if self.prefab().is_some() {
            self.say("Go back to the scene to play it");
            return;
        }
        self.commit();
        self.live.follow(&self.document);
        let mut live = self
            .live
            .play(self.setup, &self.document, &self.scene_name, self.silent);
        // Trying the game out does not touch what a player of it has saved.
        let store = SaveStore::new(self.project.path(".editor/saves"));
        live.app.insert_resource(Saves::new(Some(store)));
        live.app.insert_resource(self.project.settings.frame_rate());
        self.play = Some(Play {
            live,
            paused: false,
            step: false,
            pace: Pace::default(),
        });
        self.set_quality(self.quality);
        self.gizmo.release();
        self.rename = None;
        self.game_focus = true;
        self.show = Some(Tab::Game);
    }

    pub fn stop(&mut self) {
        if self.play.take().is_some() {
            self.game_focus = false;
            self.show = Some(Tab::Scene);
        }
    }

    /// Whether the game wants to hide and hold the mouse.
    pub fn holds_mouse(&self) -> bool {
        self.game_focus
            && self.play.as_ref().is_some_and(|play| {
                let state = play.live.app.world.resource::<WindowState>();
                state.cursor_locked && !play.paused
            })
    }

    /// Passes input on to the running game.
    pub fn window_event(&mut self, event: &WindowEvent, pixels_per_point: f32) {
        let (focus, rect) = (self.game_focus, self.game_rect);
        let Some(play) = &mut self.play else {
            return;
        };
        let mut input = play.live.app.world.resource_mut::<Input>();
        // Releases always arrive, so that no key stays down forever.
        let released = match event {
            WindowEvent::KeyboardInput { event, .. } => event.state == ElementState::Released,
            WindowEvent::MouseInput { state, .. } => *state == ElementState::Released,
            WindowEvent::Focused(_) => true,
            _ => false,
        };
        if focus || released {
            input.window_event(event);
        }
        let moves = matches!(
            event,
            WindowEvent::CursorMoved { .. } | WindowEvent::Touch(_)
        );
        if moves && focus {
            let corner = rect.min.to_vec2() * pixels_per_point;
            input.cursor -= Vec2::new(corner.x, corner.y);
        }
    }

    // -------------------------------------------------------------------- frame

    /// Everything that happens after the panels were shown.
    pub fn finish_frame(&mut self, context: &Context, delta: f32) {
        let busy = context.egui_is_using_pointer() || context.text_edit_focused();
        if !busy {
            self.commit();
            self.save_theme();
        }
        self.work_on_library(context, delta);
        self.finish_nodes();
        self.settle();
        let document = &self.document;
        self.selection.retain(|&id| document.get(id).is_some());
        if let Some(name) = &self.material {
            let known = BUILTIN_MATERIALS.contains(&name.as_str());
            let known = known || name.contains('#');
            if !known && !document.materials.contains_key(name) {
                self.material = None;
            }
        }
        self.live.follow(document);
        self.live.light(!self.opened.is_empty());
        if self.play.is_none() {
            let world = &mut self.live.app.world;
            if self.was_animated && !self.animate {
                real_animation::reset(world);
            }
            self.was_animated = self.animate;
            real_animation::preview(world, self.animate.then_some(delta));
            let eye = self.camera.transform().w_axis.truncate();
            if real_terrain::refresh(world, Some(eye)) {
                context.request_repaint();
            }
            real_paths::refresh(world);
            real_tiles::refresh(world);
            if real_runtime::refresh_pictures(world, delta) {
                self.collect_names();
            }
        }
        self.live.app.update_transforms();

        let pixels = context.pixels_per_point();
        let (width, height) = (self.game_rect.width(), self.game_rect.height());
        let world = &mut self.shown().app.world;
        let mut state = world.resource_mut::<WindowState>();
        state.width = (width * pixels).round() as u32;
        state.height = (height * pixels).round() as u32;
        state.scale_factor = pixels;
        if let Some(play) = &mut self.play {
            let world = &mut play.live.app.world;
            let mut state = world.resource_mut::<WindowState>();
            state.focused = self.game_focus;
            state.cursor_held = state.cursor_locked && state.focused && !play.paused;
            let step = std::mem::take(&mut play.step);
            let result = match (play.paused, step) {
                (false, _) => {
                    let start = Instant::now();
                    let result = play.live.tick(delta);
                    let work = start.elapsed().as_secs_f32() * 1000.0;
                    play.pace.add(delta, work);
                    result
                }
                (true, true) => play.live.tick(1.0 / 60.0),
                (true, false) => Ok(()),
            };
            let ended = play.live.app.should_exit();
            if let Err(problem) = result {
                log::error!("the game crashed: {problem}");
                self.say("The game crashed, see the console");
                self.stop();
            } else if ended {
                self.stop();
            }
        } else {
            let world = &mut self.live.app.world;
            // Water and grass move while editing.
            world.resource_mut::<Time>().elapsed += delta as f64;
            real_particles::preview(world, delta);
            real_ui::arrange(world);
        }
        self.show_walking(context);
        self.autosave();
        if self.looked.elapsed() > LOOK_AFTER {
            self.refresh();
        }
    }

    /// Whether something moves in the views although nobody touches anything.
    pub fn moves(&mut self) -> bool {
        if self.play.as_ref().is_some_and(|play| !play.paused) {
            return true;
        }
        if self.views.iter().all(|view| view.size.0 == 0) {
            return false;
        }
        let animate = self.animate;
        let world = &mut self.shown().app.world;
        let sky = &world.resource::<Environment>().skybox;
        if sky.clouds > 0.0 && sky.cloud_speed != 0.0 || sky.stars > 0.0 || sky.aurora > 0.0 {
            return true;
        }
        let mut particles = world.query::<&real_particles::ParticleEmitter>();
        if particles.iter(world).next().is_some() {
            return true;
        }
        let mut figures = world.query::<&real_animation::AnimationPlayer>();
        let mut sprites = world.query::<&real_animation::SpriteAnimation>();
        if animate && (figures.iter(world).next().is_some() || sprites.iter(world).next().is_some())
        {
            return true;
        }
        let mut shapes = world.query::<&MeshRenderer>();
        let materials = world.resource::<Assets<Material>>();
        shapes.iter(world).any(|shape| {
            materials.get(shape.material).is_some_and(|material| {
                matches!(material.surface, Surface::Water | Surface::Grass)
                    || material.shader.is_some()
            })
        })
    }

    /// Brings the layer that shows where figures can walk up to date.
    fn show_walking(&mut self, context: &Context) {
        let (editing, two_d) = (self.play.is_none(), self.camera.two_d);
        let eye = self.camera.transform().w_axis.truncate();
        let live = match &mut self.play {
            Some(play) => &mut play.live,
            None => &mut self.live,
        };
        let is_agent = |id: &Id| {
            let entity = live.entity(*id)?;
            live.app.world.get::<real_nav::NavAgent>(entity)?;
            Some(entity)
        };
        let chosen = self.selection.iter().find_map(is_agent);
        if self.walking.refresh(live, editing, chosen, eye, two_d) {
            context.request_repaint();
        }
    }

    /// Asks for a last picture before the scene is left, if it is worth one.
    /// Changes that were not saved do not belong into it, nor does a prefab.
    pub fn wants_last_portrait(&mut self) -> bool {
        let wanted = self.is_drawn
            && self.prefab().is_none()
            && !self.left_pictured
            && (self.portrait_in.is_some() || !self.is_changed());
        if wanted {
            self.left_pictured = true;
            self.portrait_in = Some(0);
        }
        wanted
    }

    /// Draws the scene for the hub, as the editor showed it last. In 2D the
    /// game's own camera frames it better.
    pub fn render_portrait(
        &mut self,
        renderer: &mut Renderer,
        target: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        self.live.follow(&self.document);
        let eye = self.camera.transform().w_axis.truncate();
        real_terrain::refresh(&mut self.live.app.world, Some(eye));
        real_paths::refresh(&mut self.live.app.world);
        real_tiles::refresh(&mut self.live.app.world);
        real_runtime::refresh_pictures(&mut self.live.app.world, 0.0);
        self.live.app.update_transforms();
        let world = &mut self.live.app.world;
        let mut cameras = world.query::<(&Camera, &GlobalTransform)>();
        let two_d = self.camera.two_d;
        let first = cameras
            .iter(world)
            .filter(|_| two_d)
            .min_by_key(|(camera, _)| camera.order)
            .map(|(camera, transform)| (*camera, transform.0));
        let (camera, transform) = first.unwrap_or((self.camera.camera(), self.camera.transform()));
        let eye = Eye {
            camera,
            transform,
            lines: &[],
            surroundings: false,
            layers: Layers::FIRST,
        };
        write_letters(world, &eye, size);
        renderer.render_eye(world, target, size, &eye);
    }

    /// Draws the game as a window of `size` pixels would show it, with the
    /// interface laid out for that size.
    pub fn render_game_as(
        &mut self,
        renderer: &mut Renderer,
        target: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        let before = self.arrange_game_for(size, 1.0);
        self.render(1, renderer, target, size);
        self.arrange_game_for((before.0, before.1), before.2);
    }

    /// Lays the interface out for a window, and says what the window was.
    pub fn arrange_game_for(&mut self, size: (u32, u32), scale: f32) -> (u32, u32, f32) {
        let world = &mut self.shown().app.world;
        let mut state = world.resource_mut::<WindowState>();
        let before = (state.width, state.height, state.scale_factor);
        (state.width, state.height, state.scale_factor) = (size.0, size.1, scale);
        real_ui::arrange(world);
        before
    }

    /// Draws one of [`Self::views`].
    pub fn render(
        &mut self,
        view: usize,
        renderer: &mut Renderer,
        target: &wgpu::TextureView,
        size: (u32, u32),
    ) {
        let eye = Eye {
            camera: self.camera.camera(),
            transform: self.camera.transform(),
            lines: &self.lines,
            surroundings: true,
            layers: OnLayers::ALL | crate::walking::LAYER,
        };
        let live = match &mut self.play {
            Some(play) => &mut play.live,
            None => &mut self.live,
        };
        let world = &mut live.app.world;
        if view == 0 {
            write_letters(world, &eye, size);
            renderer.render_eye(world, target, size, &eye);
        } else {
            real_ui::write(world);
            renderer.render(world, target, size);
        }
    }
}

fn loaded_grounds(world: &World) -> BTreeMap<String, Arc<Volume>> {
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

/// Texts in the world are painted for the camera that looks at them.
fn write_letters(world: &mut World, eye: &Eye, size: (u32, u32)) {
    let screen = Vec2::new(size.0 as f32, size.1 as f32);
    real_ui::write_for(world, Some((eye.camera, eye.transform)), screen);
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
