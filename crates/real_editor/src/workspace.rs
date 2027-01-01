//! An open project: what is being edited, and everything that can be done to it.

mod files;
mod frame;
mod geometry_model;
mod place;
mod prefab;

use files::loaded_grounds;
pub use files::{file_label, safe_name, stamp, Stamp};
use frame::PORTRAIT_AFTER;
pub use place::can_be_replaced;

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use real_engine::prelude::*;
use real_runtime::{read_materials, AssetKind, MaterialFile, Project, SCENE_END};
use real_scene::{Prefabs, RawValue, Registry, Scene};
use serde::{Deserialize, Serialize};

use crate::camera::EditorCamera;
use crate::choosing::Chooser;
use crate::document::{Document, Id};
use crate::export::{Exporting, Target};
use crate::gizmo::{Gizmo, Snap, Tool};
use crate::ground::shape_of;
use crate::inspector::{Angles, Names};
use crate::interface::Drag;
use crate::live::Live;
use crate::objects;
use crate::overlay::Picker;
use crate::scripts::ScriptLanguage;
use crate::templates;
use crate::tiles::Levels;
use crate::walking::Walking;

pub use prefab::Opened;

const UNDO_STEPS: usize = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    Scene,
    Game,
    /// Scripts made of nodes.
    Nodes,
    /// Actions of the game and their keys.
    Input,
    Hierarchy,
    Inspector,
    Assets,
    /// Free things to add, see `library`.
    Library,
    /// Ready-made parts of interfaces, and their theme.
    Interface,
    Console,
}

impl Tab {
    pub const ALL: [Self; 10] = [
        Self::Scene,
        Self::Game,
        Self::Nodes,
        Self::Input,
        Self::Hierarchy,
        Self::Inspector,
        Self::Assets,
        Self::Library,
        Self::Interface,
        Self::Console,
    ];
}

/// Something to do once unsaved changes are dealt with.
#[derive(Debug, Clone, PartialEq)]
pub enum Next {
    Quit,
    /// Installs a new version of the engine, which closes the editor.
    Update,
    CloseProject,
    Scene(String),
    /// By its name, and the scene that it begins as a copy of.
    NewScene(String, Option<String>),
    /// From a prefab back to what was open before it.
    Back,
}

pub enum Dialog {
    Unsaved(Next),
    /// Asks for the name of a new scene, which can be a copy of another.
    NewScene(String, Option<String>),
    /// Asks for the name of a new script, for this object if there is one, and
    /// in which language it is written.
    NewScript(String, Option<Id>, ScriptLanguage),
    /// Asks for the name of a new shader file, for this material if there is
    /// one.
    NewShader(String, Option<String>),
    /// Asks for the name of new geometry nodes, for this object if there is one.
    NewGeometry(String, Option<Id>),
    Recover(Box<Recovery>),
    /// Asks what to export the game for.
    Export,
    /// Shows what an export wrote, or why it did not work.
    Exported(Box<Result<crate::export::Export, String>>),
    /// Worlds made from text.
    Worlds,
    /// Pictures of a model, for 2D games.
    Sprite,
    /// The whole scene as fake 3D.
    FakeScene,
    /// The texture generator.
    Texture,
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
    /// A row that lights up for a moment, and since when. None until it was drawn.
    pub ping: Option<(Id, Option<f64>)>,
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
    /// A file or folder that the user chooses in a window of the system.
    pub choosing: Chooser<Chosen>,
    /// A game that is being written.
    pub exporting: Option<Exporting>,
    pub worlds: crate::via::Worlds,
    pub sprites: crate::sprites::Sprites,
    pub textures: crate::textures::Textures,
    pub urage: crate::urage::Urage,
    /// Bounced light that is being found out.
    pub baking: Option<crate::light::Baking>,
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
    /// More players in windows of their own.
    pub company: crate::company::Company,
    /// The game gets keyboard and mouse.
    pub game_focus: bool,
    pub game_rect: egui::Rect,
    /// Where the scene view is in the window.
    pub view_rect: egui::Rect,

    pub assets: Vec<(AssetKind, String)>,
    /// What JavaScript there is among them, once somebody asked.
    pub javascript: Option<crate::export::JavaScript>,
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
    /// Whether the scene view shows the interface. `None` until the user chooses.
    pub interface_shown: Option<bool>,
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
    /// The scene, the game, and the model of the open geometry nodes.
    pub views: [View; 3],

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
    pub input: crate::input::InputPage,

    pub dialog: Option<Dialog>,
    pub message: Option<(String, Instant)>,
    /// A tab that has more room than its panel.
    pub alone: crate::alone::Alone,
    /// Brings a panel to the front.
    pub show: Option<Tab>,
    /// Set once unsaved changes were dealt with.
    pub leave: Option<Next>,
    /// Frames until the hub gets a new picture of the scene. `None` if it has
    /// one of the scene as it is saved.
    pub portrait_in: Option<u32>,
    /// There is a renderer that takes it.
    pub is_drawn: bool,
    pub left_pictured: bool,
    autosaved: (Instant, Document),
}

/// What a file or folder is for that the user chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chosen {
    /// Files to take into the project.
    Import,
    /// The folder a game is exported to.
    Export(Target),
    /// A palette for the sprite in the window.
    Palette,
    /// A picture to make a model from.
    Picture,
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
            choosing: Default::default(),
            exporting: None,
            worlds: Default::default(),
            sprites: Default::default(),
            textures: Default::default(),
            updates: crate::updates::Updates::shared(true),
            new_model: Default::default(),
            baking: None,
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
            javascript: None,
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
            interface_shown: None,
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
            views: [View::default(); 3],
            angles: Angles::default(),
            rename: None,
            collapsed: HashSet::new(),
            listed: Listed::default(),
            filter: String::new(),
            replace_search: (None, String::new()),
            quality: Quality::default(),
            company: Default::default(),
            spots: Vec::new(),
            content: Default::default(),
            thumbs: Default::default(),
            parts: Default::default(),
            library: crate::library::Library::new(silent),
            nodes: Default::default(),
            input: Default::default(),
            dialog: None,
            message: None,
            alone: Default::default(),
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
        crate::fields::follow(&self.committed, &mut self.document);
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

    fn focus(&mut self) {
        self.look_at_objects(&self.selection.clone());
    }

    fn look_at_objects(&mut self, ids: &[Id]) {
        let mut around: Option<(Vec3, Vec3)> = None;
        for &id in ids {
            if self.is_interface(id) {
                if let Some((center, reach)) = self.element_in_world(id) {
                    let (low, high) = (center - reach, center + reach);
                    around = Some(match around {
                        Some((min, max)) => (min.min(low), max.max(high)),
                        None => (low, high),
                    });
                }
                continue;
            }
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

    /// Another world with the project's assets that shows this document.
    pub fn live_for(&self, document: &Document) -> Live {
        self.live.play(self.setup, document, "", true)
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
            Next::NewScene(name, from) => {
                let name = self.free_name("scenes", name, SCENE_END);
                let start = match from {
                    Some(from) => Scene::read(self.project.path(from)).map_err(|e| e.to_string()),
                    None => templates::starter_scene(self.project.settings.two_d),
                };
                match start {
                    Ok(start) => {
                        self.replace_scene(name, &start);
                        if from.is_none() && !self.project.settings.two_d {
                            // As light as it is outside the window right now.
                            self.document.set_day(Some(real_runtime::DayCycle::now()));
                        }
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
}
