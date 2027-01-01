//! The tab for nodes, which make scripts and models: a graph to draw on, a list
//! of what it holds, and the same as text. Models are also shown as they are
//! built.
//!
//! Every change is written to the file at once, like in the other lists of the
//! editor, and reaches a running game with it. So there is nothing to save, and
//! the tab has a history of its own.

mod canvas;
mod field;
mod language;
mod markdown;
mod model;
mod palette;
mod preview;
mod shape;
mod sheet;
mod side;
mod text;
mod tidy;
mod values;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use bevy_ecs::prelude::{Entity, World};
use egui::{Color32, Context, Event, Key, Modifiers, Rect, Ui, Vec2};
use real_runtime::AssetKind;
use real_script::nodes::{
    failure_of, Catalogue, Failure, Graph, Mistake, NodeId, NodeWatch, TextLanguage, Wire,
};
use real_script::{ScriptApi, ScriptFiles, Scripts};

use self::canvas::GROUND;
use self::language::{known_of, Kind, Known};
pub use self::markdown::{read_markdown, write_markdown};
pub use self::model::tidy_model;
pub use self::palette::Palette;
use self::preview::Preview;
pub use self::preview::VIEW as MODEL_VIEW;
use self::shape::Shape;
use self::sheet::{Language, Sheet};
use crate::icons;
use crate::live::Shows;
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::{file_label, Dialog, Tab, Workspace};

const UNDO_STEPS: usize = 200;
/// Typed changes reach the file after this many seconds without another one.
const TYPED_AFTER: f64 = 0.4;

/// Sizes that the graph can have. Only these, so that letters stay sharp and
/// are drawn once.
const ZOOMS: [f32; 16] = [
    0.1, 0.15, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.15, 1.3, 1.5, 1.75, 2.0,
];
const USUAL_ZOOM: usize = 10;
/// The least at which all can be read well.
const READABLE_ZOOM: usize = 6;

/// What the view shows next.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Fit {
    /// What the user looks at stays there.
    Keep,
    /// As much as can still be read, from its beginning.
    Begin,
    All,
}

pub fn color_of(kind: Kind) -> Color32 {
    match kind {
        Kind::Number => GREEN,
        Kind::Text => PINK,
        Kind::Flag => APRICOT,
        Kind::Place => YELLOW,
        Kind::Object => BLUE,
        Kind::List => PURPLE,
        Kind::Table => CYAN,
        Kind::Event => ERROR,
        Kind::Any => GRAY,
        Kind::Shape => CYAN,
        Kind::Curve => LIME,
        Kind::Points => PURPLE,
    }
}

pub fn icon_of_kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Number => icons::HASH,
        Kind::Text => icons::TEXT_T,
        Kind::Flag => icons::TOGGLE_RIGHT,
        Kind::Place => icons::MAP_PIN,
        Kind::Object => icons::CUBE,
        Kind::List => icons::LIST_BULLETS,
        Kind::Table => icons::TABLE,
        Kind::Event => icons::LIGHTNING,
        Kind::Any => icons::ASTERISK,
        Kind::Shape => icons::CUBE,
        Kind::Curve => icons::PATH,
        Kind::Points => icons::DOTS_NINE,
    }
}

/// How the groups of the list look.
pub fn of_group(group: &str) -> (&'static str, Color32) {
    match group {
        "Events" => (icons::FLAG_BANNER, ERROR),
        "Flow" => (icons::ARROWS_SPLIT, GRAY),
        "Logic" => (icons::QUESTION, APRICOT),
        "Maths" => (icons::MATH_OPERATIONS, GREEN),
        "Places" => (icons::MAP_PIN, YELLOW),
        "Text" => (icons::TEXT_T, PINK),
        "Lists" => (icons::LIST_BULLETS, PURPLE),
        "Values" => (icons::HASH, GREEN),
        "Variables" => (icons::ARCHIVE, LIME),
        "Functions" => (icons::FUNCTION, PURPLE),
        "Objects" => (icons::CUBE, BLUE),
        "Place and movement" => (icons::ARROWS_OUT_CARDINAL, BLUE),
        "Physics" => (icons::ATOM, GREEN),
        "Interface" => (icons::FRAME_CORNERS, PINK),
        "Animation" => (icons::PERSON_SIMPLE_RUN, PINK),
        "Sound" => (icons::SPEAKER_HIGH, PURPLE),
        "Particles" => (icons::SPARKLE, APRICOT),
        "Materials" => (icons::PALETTE, PINK),
        "Components" => (icons::PUZZLE_PIECE, CYAN),
        "Vehicles" => (icons::CAR, PINK),
        "Player's input" => (icons::GAME_CONTROLLER, CYAN),
        "Camera" => (icons::VIDEO_CAMERA, BLUE),
        "Scenes and saving" => (icons::FILM_SLATE, APRICOT),
        "Surroundings" => (icons::SUN, YELLOW),
        "Quality of the picture" => (icons::MONITOR, GRAY),
        "Time" => (icons::CLOCK, YELLOW),
        "Melting" => (icons::FIRE, APRICOT),
        "Ground" => (icons::MOUNTAINS, GREEN),
        "Tiles" => (icons::GRID_FOUR, LIME),
        "Finding a way" => (icons::PATH, APRICOT),
        "Shapes" | "Geometry nodes" => (icons::CUBE, CYAN),
        "Change a shape" => (icons::WRENCH, BLUE),
        "Curves" => (icons::PATH, LIME),
        "Points and copies" => (icons::DOTS_NINE, PURPLE),
        "For each place" => (icons::SHAPES, APRICOT),
        "Look" => (icons::PALETTE, PINK),
        _ => (icons::GEAR, GRAY),
    }
}

/// One end of a wire: a socket of a node, by its place among those of its side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum End {
    /// Where white wires lead in.
    Enter(NodeId),
    /// A way on.
    Leave(NodeId, usize),
    Input(NodeId, usize),
    Output(NodeId, usize),
}

impl End {
    pub fn node(self) -> NodeId {
        match self {
            Self::Enter(id) | Self::Leave(id, _) | Self::Input(id, _) | Self::Output(id, _) => id,
        }
    }

    fn is_left(self) -> bool {
        matches!(self, Self::Enter(_) | Self::Input(..))
    }
}

/// What the mouse is doing.
#[derive(Debug, Clone, Default, PartialEq)]
enum Drag {
    #[default]
    None,
    /// Selected nodes and frames, and where they were.
    Nodes {
        from: egui::Pos2,
        nodes: Vec<(NodeId, (f32, f32))>,
        frames: Vec<(usize, (f32, f32))>,
    },
    /// A wire from this end, and whether it was taken off a socket.
    Wire(End, bool),
    /// Selecting with a box. What was selected before stays.
    Box(egui::Pos2, BTreeSet<NodeId>),
    /// The lower right corner of a frame.
    Corner(usize),
}

/// A script or a model that is open.
pub struct Page {
    pub graph: Sheet,
    committed: Sheet,
    undo: Vec<Sheet>,
    redo: Vec<Sheet>,
    /// The file as it was read or written last.
    source: String,
    /// How far the middle is from that of the part that nothing covers.
    aside: egui::Vec2,
    /// When the file of a model was changed last.
    stamp: Option<crate::workspace::Stamp>,
    /// Why the file cannot be read.
    problem: Option<String>,
    /// The place in the graph that is in the middle of the view.
    pan: Vec2,
    zoom: usize,
    /// Everything should be in view, as soon as the size of that is known.
    fit: Fit,
    pub selection: BTreeSet<NodeId>,
    frame: Option<usize>,
    wire: Option<Wire>,
    /// A title of a frame that is being typed.
    naming: Option<usize>,
    /// Nodes that show all of their sockets.
    unfolded: BTreeSet<NodeId>,
    /// The variable or function whose settings are open on the side.
    chosen: Option<(bool, String)>,
    drag: Drag,
    /// When something was changed that is not in the file yet.
    touched: Option<f64>,

    // What follows from the graph.
    is_stale: bool,
    known: Known,
    /// Nodes whose values differ for each place of a shape.
    varying: BTreeSet<NodeId>,
    mistakes: Vec<Mistake>,
    shapes: BTreeMap<NodeId, Shape>,
    wires: Vec<Wire>,
    /// Both ends of each wire, with its color.
    ends: Vec<canvas::Line>,
}

impl Page {
    fn new(text: &str, language: Language) -> Self {
        let (graph, problem) = match model::read(text, language) {
            Ok(graph) => (graph, None),
            Err(problem) => (Sheet::empty(language), Some(problem)),
        };
        Self {
            committed: graph.clone(),
            graph,
            undo: Vec::new(),
            redo: Vec::new(),
            source: text.into(),
            aside: egui::Vec2::ZERO,
            stamp: None,
            problem,
            pan: Vec2::ZERO,
            zoom: USUAL_ZOOM,
            fit: Fit::Begin,
            selection: BTreeSet::new(),
            frame: None,
            wire: None,
            naming: None,
            unfolded: BTreeSet::new(),
            chosen: None,
            drag: Drag::None,
            touched: None,
            is_stale: true,
            known: BTreeMap::new(),
            varying: BTreeSet::new(),
            mistakes: Vec::new(),
            shapes: BTreeMap::new(),
            wires: Vec::new(),
            ends: Vec::new(),
        }
    }

    /// Something was changed. It becomes a step of the history once the mouse
    /// is up and nobody types.
    fn touch(&mut self) {
        self.is_stale = true;
        self.touched = Some(f64::MAX);
    }

    /// Something is somewhere else now, which changes nothing about the script.
    fn moved(&mut self) {
        self.touched = Some(f64::MAX);
    }

    /// Puts the selected nodes in order, or all if there is only one.
    fn tidy_up(&mut self) {
        let all = self.graph.nodes.keys().copied().collect();
        let is_part = self.selection.len() > 1;
        let ids = if is_part { &self.selection } else { &all };
        tidy::tidy(&mut self.graph, &self.known, &self.shapes, ids);
        if !is_part {
            self.fit = Fit::All;
        }
        self.moved();
    }

    fn scale(&self) -> f32 {
        ZOOMS[self.zoom]
    }

    /// Takes over what somebody else wrote into the file.
    fn follow(&mut self, text: &str) {
        if self.source == text {
            return;
        }
        self.source = text.into();
        match model::read(text, self.graph.language) {
            Ok(graph) if graph == self.committed => self.problem = None,
            Ok(graph) => {
                let before = std::mem::replace(&mut self.committed, graph.clone());
                self.undo.push(before);
                self.redo.clear();
                self.graph = graph;
                self.problem = None;
                self.touched = None;
                self.is_stale = true;
            }
            Err(problem) => self.problem = Some(problem),
        }
    }

    /// Forgets what is selected but no longer there.
    fn tidy(&mut self) {
        let graph = &self.graph;
        self.selection.retain(|id| graph.nodes.contains_key(id));
        self.unfolded.retain(|id| graph.nodes.contains_key(id));
        self.frame = self.frame.filter(|frame| *frame < graph.frames.len());
        self.naming = self.naming.filter(|frame| *frame < graph.frames.len());
        let wires = &self.wires;
        self.wire = self.wire.take().filter(|wire| wires.contains(wire));
        self.chosen = self
            .chosen
            .take()
            .filter(|(is_function, name)| match is_function {
                true => graph.function(name).is_some(),
                false => graph.has_variable(name),
            });
    }
}

/// What the editor keeps for all scripts and models made of nodes.
pub struct Nodes {
    catalogue: Option<Arc<Catalogue>>,
    /// The same nodes as the tab needs them, and those of models.
    scripts: Option<Arc<language::Catalogue>>,
    models: Option<Arc<language::Catalogue>>,
    /// The one that is shown.
    pub file: Option<String>,
    pages: BTreeMap<String, Page>,
    /// Of the files, when they were looked at last.
    version: u64,
    pub palette: Option<Palette>,
    /// Shows the script as text beside the graph.
    text: Option<text::View>,
    written: text::Written,
    /// The model as it is built.
    pub preview: Preview,
    draft: Option<markdown::Draft>,
    is_map_hidden: bool,
    is_side_hidden: bool,
    /// The object of the running game whose wires light up.
    watched: Option<Entity>,
    failure: Option<Failure>,
    /// A variable that was dropped on the graph, and waits for what to do.
    dropped: Option<(String, egui::Pos2)>,
    /// Parts of steps of the mouse wheel.
    wheel: f32,
    /// The tab was used last, so keys belong to it.
    has_keys: bool,
    /// Where the graph is in the window. Nothing while the tab is hidden.
    pub rect: Rect,
    was_shown: bool,
    /// This node is shown next.
    pub wanted: Option<NodeId>,
}

impl Nodes {
    /// The node that was chosen last, which is the newest after adding one.
    pub fn newest(&self) -> Option<NodeId> {
        let page = self.pages.get(self.file.as_ref()?)?;
        page.selection.last().copied()
    }
}

impl Default for Nodes {
    fn default() -> Self {
        Self {
            catalogue: None,
            scripts: None,
            models: None,
            file: None,
            pages: BTreeMap::new(),
            version: 0,
            palette: None,
            text: None,
            written: Default::default(),
            preview: Default::default(),
            draft: None,
            is_map_hidden: false,
            is_side_hidden: false,
            watched: None,
            failure: None,
            dropped: None,
            wheel: 0.0,
            has_keys: false,
            rect: Rect::ZERO,
            was_shown: false,
            wanted: None,
        }
    }
}

impl Nodes {
    pub fn catalogue(&mut self, workspace: &Workspace) -> Arc<Catalogue> {
        let api = || workspace.live.app.world.resource::<ScriptApi>();
        self.catalogue
            .get_or_insert_with(|| Arc::new(Catalogue::new(api())))
            .clone()
    }

    /// The nodes that fit into a file.
    fn all(&mut self, workspace: &Workspace, language: Language) -> Arc<language::Catalogue> {
        let make = || Arc::new(language::Catalogue::of_models());
        if language == Language::Model {
            return self.models.get_or_insert_with(make).clone();
        }
        let scripts = self.catalogue(workspace);
        let make = || Arc::new(language::Catalogue::of_scripts(scripts));
        self.scripts.get_or_insert_with(make).clone()
    }

    /// Whether keys belong to the graph and not to the scene.
    pub fn takes_keys(&self) -> bool {
        self.has_keys && self.file.is_some()
    }

    fn page(&mut self, workspace: &Workspace, file: &str) -> Option<&mut Page> {
        if !self.pages.contains_key(file) {
            let language = Language::of(file);
            let page = match language {
                Language::Script => {
                    let files = workspace.live.app.world.resource::<ScriptFiles>();
                    Page::new(files.text(file)?, language)
                }
                Language::Model => {
                    let text = std::fs::read_to_string(workspace.project.path(file)).ok()?;
                    let mut page = Page::new(&text, language);
                    page.stamp = workspace.stamps.get(file).copied();
                    page
                }
            };
            self.pages.insert(file.into(), page);
        }
        self.pages.get_mut(file)
    }

    /// Takes over what other programs and assistants changed.
    fn look(&mut self, workspace: &Workspace) {
        self.look_at_models(workspace);
        let files = workspace.live.app.world.resource::<ScriptFiles>();
        if files.version() == self.version {
            return;
        }
        self.version = files.version();
        let is_there =
            |name: &str| Language::of(name) == Language::Model || files.text(name).is_some();
        self.pages.retain(|name, _| is_there(name));
        for (name, page) in &mut self.pages {
            if let Some(text) = files.text(name) {
                page.follow(text);
            }
        }
        self.file = self.file.take().filter(|file| is_there(file));
    }

    /// Makes what was changed a step of the history, and writes the file.
    fn commit(&mut self, workspace: &mut Workspace, file: &str) {
        let Some(page) = self.pages.get_mut(file) else {
            return;
        };
        page.touched = None;
        if page.graph == page.committed || page.problem.is_some() {
            return;
        }
        let before = std::mem::replace(&mut page.committed, page.graph.clone());
        page.undo.push(before);
        if page.undo.len() > UNDO_STEPS {
            page.undo.remove(0);
        }
        page.redo.clear();
        self.write(workspace, file);
    }

    pub fn step_back(&mut self, workspace: &mut Workspace, forward: bool) {
        let Some(file) = self.file.clone() else {
            return;
        };
        self.commit(workspace, &file);
        let Some(page) = self.pages.get_mut(&file) else {
            return;
        };
        let (from, to) = match forward {
            true => (&mut page.redo, &mut page.undo),
            false => (&mut page.undo, &mut page.redo),
        };
        let Some(graph) = from.pop() else {
            return;
        };
        to.push(std::mem::replace(&mut page.committed, graph.clone()));
        page.graph = graph;
        page.is_stale = true;
        self.write(workspace, &file);
    }

    /// Brings an open page into its file, and the file into the editor.
    fn write(&mut self, workspace: &mut Workspace, file: &str) {
        let Some(page) = self.pages.get_mut(file) else {
            return;
        };
        let text = page.graph.write();
        match page.graph.language {
            Language::Script => workspace.write_nodes(file, &text),
            Language::Model => workspace.write_model(file, &text),
        }
        page.source = text;
    }

    /// Changes a script from outside of the tab, as one step of its history.
    pub fn change<R>(
        &mut self,
        workspace: &mut Workspace,
        file: &str,
        change: impl FnOnce(&mut Graph) -> Result<R, String>,
    ) -> Result<R, String> {
        self.change_sheet(workspace, file, |sheet| change(sheet.script_mut()))
    }

    fn change_sheet<R>(
        &mut self,
        workspace: &mut Workspace,
        file: &str,
        change: impl FnOnce(&mut Sheet) -> Result<R, String>,
    ) -> Result<R, String> {
        self.look(workspace);
        self.commit(workspace, file);
        let page = self
            .page(workspace, file)
            .ok_or_else(|| format!("there is no file made of nodes named {file}"))?;
        if let Some(problem) = &page.problem {
            return Err(format!("{file} cannot be read: {problem}"));
        }
        let mut graph = page.graph.clone();
        let result = change(&mut graph)?;
        page.graph = graph;
        page.is_stale = true;
        self.commit(workspace, file);
        Ok(result)
    }

    // --------------------------------------------------------------------- keys

    fn copy(&mut self) -> Option<String> {
        let page = self.pages.get(self.file.as_ref()?)?;
        let ids: Vec<NodeId> = page.selection.iter().copied().collect();
        let mut part = page.graph.part(&ids);
        if let Some(frame) = page.frame {
            part.frames.push(page.graph.frames[frame].clone());
        }
        let is_empty = part.nodes.is_empty() && part.frames.is_empty();
        (!is_empty).then(|| part.write())
    }

    fn paste(&mut self, workspace: &mut Workspace, text: &str, at: Option<Vec2>) {
        let Some(page) = self.file.as_ref().and_then(|file| self.pages.get_mut(file)) else {
            return;
        };
        let is_full = |part: &Sheet| !(part.nodes.is_empty() && part.frames.is_empty());
        let language = page.graph.language;
        let part = match Sheet::read(text, language).ok().filter(is_full) {
            Some(part) if page.graph.understands(&part) => part,
            _ => {
                return workspace.say(match (language, other_language(text, language)) {
                    (_, false) => "The clipboard does not contain nodes",
                    (Language::Script, true) => "These are nodes of a model, not of a script",
                    (Language::Model, true) => "These are nodes of a script, not of a model",
                })
            }
        };
        let places = part.nodes.values().map(|node| node.at);
        let places = places.chain(part.frames.iter().map(|frame| frame.at));
        let corner = places.fold((f32::MAX, f32::MAX), |low, at| {
            (low.0.min(at.0), low.1.min(at.1))
        });
        let by = match at {
            Some(at) => (grid(at.x - corner.0), grid(at.y - corner.1)),
            None => (30.0, 30.0),
        };
        page.selection = page.graph.insert(&part, by).into_iter().collect();
        page.frame = None;
        page.touch();
    }

    fn duplicate(&mut self, workspace: &mut Workspace) {
        if let Some(text) = self.copy() {
            self.paste(workspace, &text, None);
        }
    }

    /// Takes away what is selected.
    fn delete(&mut self) {
        let Some(page) = self.file.as_ref().and_then(|file| self.pages.get_mut(file)) else {
            return;
        };
        if let Some(wire) = page.wire.take() {
            page.graph.cut(&wire);
            page.touch();
        } else if !page.selection.is_empty() || page.frame.is_some() {
            let ids: Vec<NodeId> = std::mem::take(&mut page.selection).into_iter().collect();
            // A frame goes with the last node that stands in it.
            let gone: Vec<bool> = (0..page.graph.frames.len())
                .map(|index| {
                    let inside = page.inside(&page.graph.frames[index]);
                    let is_empty = !inside.is_empty() && inside.iter().all(|id| ids.contains(id));
                    is_empty || page.frame == Some(index)
                })
                .collect();
            page.frame = None;
            page.graph.remove(&ids);
            let mut gone = gone.into_iter();
            page.graph.frames.retain(|_| gone.next() != Some(true));
            if page.graph.nodes.is_empty() {
                page.zoom = USUAL_ZOOM;
            }
            page.touch();
        }
    }

    /// The keys of the graph. The caller made sure that nobody types.
    fn keys(&mut self, workspace: &mut Workspace, context: &Context) {
        let pressed = |modifiers: Modifiers, key: Key| {
            context.input_mut(|input| input.consume_key(modifiers, key))
        };
        let command = Modifiers::COMMAND;
        if pressed(command | Modifiers::SHIFT, Key::Z) || pressed(command, Key::Y) {
            self.step_back(workspace, true);
        } else if pressed(command, Key::Z) {
            self.step_back(workspace, false);
        }
        if pressed(command, Key::D) {
            self.duplicate(workspace);
        }
        let file = self.file.clone().unwrap_or_default();
        if pressed(command, Key::A) {
            if let Some(page) = self.pages.get_mut(&file) {
                page.selection = page.graph.nodes.keys().copied().collect();
            }
        }
        let pointer = context.pointer_latest_pos();
        let over = pointer.filter(|pointer| self.rect.contains(*pointer));
        let at = over.map(|over| self.place_at(over));
        for event in context.input(|input| input.events.clone()) {
            match event {
                Event::Copy | Event::Cut => {
                    if let Some(text) = self.copy() {
                        context.copy_text(text);
                        if matches!(event, Event::Cut) {
                            self.delete();
                        }
                    }
                }
                Event::Paste(text) => self.paste(workspace, &text, at),
                _ => {}
            }
        }
        let plain = context.input(|input| input.modifiers.is_none());
        if !plain {
            return;
        }
        let key = |key| context.input(|input| input.key_pressed(key));
        if key(Key::Delete) || key(Key::Backspace) {
            self.delete();
        }
        if key(Key::Space) || key(Key::Tab) {
            let middle = self.rect.center();
            self.open_palette(over.unwrap_or(middle), None);
        }
        let Some(page) = self.pages.get_mut(&file) else {
            return;
        };
        if key(Key::F) {
            page.fit = Fit::All;
        }
        if key(Key::T) {
            page.tidy_up();
        }
        if key(Key::C) && !page.selection.is_empty() {
            page.frame_selection();
        }
        if key(Key::Escape) {
            page.selection.clear();
            page.frame = None;
            page.wire = None;
            page.drag = Drag::None;
        }
        let steps = [
            (Key::ArrowLeft, (-10.0, 0.0)),
            (Key::ArrowRight, (10.0, 0.0)),
            (Key::ArrowUp, (0.0, -10.0)),
            (Key::ArrowDown, (0.0, 10.0)),
        ];
        for (arrow, by) in steps {
            if key(arrow) && !page.selection.is_empty() {
                for id in &page.selection {
                    let at = &mut page.graph.nodes.get_mut(id).expect("tidied").at;
                    *at = (at.0 + by.0, at.1 + by.1);
                }
                page.moved();
            }
        }
    }

    // --------------------------------------------------------------------- play

    /// Tells the running game whose nodes to report, and hears how it goes.
    fn watch(&mut self, workspace: &mut Workspace, file: &str) -> Vec<(Entity, String)> {
        let play = workspace.play.as_mut();
        let players = play.map(|play| players(&mut play.live.app.world, file));
        let players = players.unwrap_or_default();
        let is_there = |entity: Entity| players.iter().any(|(one, _)| *one == entity);
        if !self.watched.is_some_and(is_there) {
            // The selected object, or the first there is.
            let selected = workspace.selection.last().copied();
            let of_selected = |entity: &Entity| {
                let play = workspace.play.as_ref()?;
                let shows = play.live.app.world.get::<Shows>(*entity)?;
                (Some(shows.0) == selected).then_some(())
            };
            let entities = || players.iter().map(|(entity, _)| *entity);
            let found = entities().find(|entity| of_selected(entity).is_some());
            self.watched = found.or_else(|| entities().next());
        }
        self.failure = None;
        if let Some(play) = &mut workspace.play {
            let world = &mut play.live.app.world;
            if let Some(mut watch) = world.get_resource_mut::<NodeWatch>() {
                watch.follow(self.watched, file);
            }
            self.failure = self
                .watched
                .and_then(|watched| failure_of(world, watched, file));
        }
        players
    }

    // ---------------------------------------------------------------------- tab

    fn ui(&mut self, workspace: &mut Workspace, ui: &mut Ui) {
        self.look(workspace);
        let Some(file) = self.file.clone() else {
            self.nothing_open(workspace, ui);
            return;
        };
        let language = Language::of(&file);
        let catalogue = self.all(workspace, language);
        if self.page(workspace, &file).is_none() {
            self.file = None;
            return;
        }
        let is_model = language == Language::Model;
        let players = match is_model {
            true => Vec::new(),
            false => self.watch(workspace, &file),
        };
        if is_model {
            self.failure = None;
            self.build(workspace, ui.ctx(), &file);
        }
        self.bar(workspace, ui, &file, &players);
        if let Some(problem) = &self.pages[&file].problem {
            let words = format!("This file cannot be read.\n{problem}");
            widgets::nothing(ui, icons::WARNING, &words);
            return;
        }
        let room = ui.available_rect_before_wrap();
        let mut middle = room;
        if !self.is_side_hidden && room.width() > 520.0 {
            let side = room.with_max_x(room.left() + side::WIDTH);
            middle.min.x = side.right() + 1.0;
            self.side(ui, side, &file, workspace);
        }
        if let Some(view) = self.text {
            let width = (middle.width() * 0.45).clamp(330.0, 620.0);
            let width = width.min(middle.width() - 36.0);
            let place = middle.with_min_x(middle.right() - width);
            middle.max.x = place.left() - 1.0;
            let view = match is_model {
                true => text::View::Markdown,
                false => view,
            };
            self.text_ui(workspace, ui, place, &file, &catalogue, view);
        }
        self.rect = middle;
        self.canvas(workspace, ui, middle, &file, &catalogue);
        self.palette_ui(workspace, ui.ctx(), &file, &catalogue);

        // Whoever was clicked last gets the keys.
        let context = ui.ctx().clone();
        if let Some(at) = context.input(|input| {
            let pressed = input.pointer.any_pressed();
            pressed.then(|| input.pointer.interact_pos()).flatten()
        }) {
            let layer = context.layer_id_at(at);
            let is_here = layer.is_none_or(|layer| layer == ui.layer_id());
            if is_here {
                self.has_keys = room.contains(at) || ui.min_rect().contains(at);
            }
        }
        let is_free = !context.text_edit_focused()
            && !workspace.game_focus
            && workspace.dialog.is_none()
            && self.palette.is_none();
        if self.has_keys && is_free {
            self.keys(workspace, &context);
        }

        let (now, is_down) = context.input(|input| (input.time, input.pointer.any_down()));
        let typing = context.text_edit_focused();
        if let Some(page) = self.pages.get_mut(&file) {
            page.tidy();
            match page.touched {
                Some(f64::MAX) => page.touched = Some(now),
                Some(_) if is_down => {}
                Some(since) if typing && now - since < TYPED_AFTER => {
                    context.request_repaint_after_secs(TYPED_AFTER as f32);
                }
                Some(_) => self.commit(workspace, &file),
                None => {}
            }
            if self.pages[&file].touched.is_some() {
                context.request_repaint();
            }
        }
    }

    /// The scripts and models made of nodes that the project has.
    fn files(workspace: &Workspace) -> Vec<String> {
        let assets = workspace.assets.iter();
        let nodes = assets.filter(|(kind, name)| match kind {
            AssetKind::Script => real_script::is_nodes(name),
            kind => *kind == AssetKind::Geometry,
        });
        nodes.map(|(_, name)| name.clone()).collect()
    }

    fn ask_for_script(workspace: &mut Workspace, owner: Option<crate::document::Id>) {
        let name = owner
            .and_then(|id| workspace.document.get(id))
            .map_or("new script".into(), |node| node.name.to_lowercase());
        let language = crate::scripts::ScriptLanguage::Nodes;
        workspace.dialog = Some(Dialog::NewScript(name, owner, language));
    }

    fn nothing_open(&mut self, workspace: &mut Workspace, ui: &mut Ui) {
        let room = ui.available_rect_before_wrap();
        ui.painter().rect_filled(room, 0.0, canvas::GROUND);
        let width = room.width().min(470.0) - 24.0;
        let files = Self::files(workspace);
        let height = 236.0 + files.len().min(6) as f32 * 32.0;
        let place = Rect::from_center_size(room.center(), egui::vec2(width, height));
        let place = place.intersect(room);
        let column = egui::Layout::top_down(egui::Align::Center);
        let builder = egui::UiBuilder::new().max_rect(place).layout(column);
        ui.scope_builder(builder, |ui| {
            ui.label(
                egui::RichText::new(icons::GRAPH)
                    .font(solid(44.0))
                    .color(YELLOW),
            );
            ui.add_space(4.0);
            ui.label(egui::RichText::new("Scripts and models made of nodes").font(medium(17.0)));
            ui.add_space(2.0);
            let words = "Connect with the mouse what happens in the game, or how a model is built.";
            ui.label(egui::RichText::new(words).color(WEAK));
            ui.add_space(12.0);
            let button = widgets::primary(ui, icons::PLUS_CIRCLE, "New node script", true);
            workspace.spots.push(("new nodes".into(), button.rect));
            if button.clicked() {
                let owner = workspace.selection.last().copied();
                Self::ask_for_script(workspace, owner);
            }
            ui.add_space(4.0);
            let button = widgets::secondary(ui, icons::CUBE, "New geometry nodes");
            let button = button.on_hover_text("A model that is built by nodes");
            workspace.spots.push(("new geometry".into(), button.rect));
            if button.clicked() {
                workspace.ask_for_geometry(None);
            }
            ui.add_space(10.0);
            egui::ScrollArea::vertical().show(ui, |ui| {
                for file in files {
                    let (icon, color) = look_of(&file);
                    let words = widgets::label(icon, color, &file_label(&file));
                    let button = egui::Button::new(words).min_size(egui::vec2(width, 28.0));
                    if ui.add(button).on_hover_text(&file).clicked() {
                        self.file = Some(file);
                    }
                }
            });
        });
    }

    fn bar(
        &mut self,
        workspace: &mut Workspace,
        ui: &mut Ui,
        file: &str,
        players: &[(Entity, String)],
    ) {
        let width = ui.available_width();
        // Words where there is room for them.
        let words = |text: &'static str, from: f32| if width >= from { text } else { "" };
        let frame = egui::Frame::new()
            .fill(BACKGROUND)
            .inner_margin(egui::Margin::symmetric(6, 4));
        frame.show(ui, |ui| {
            ui.set_width(width - 12.0);
            ui.horizontal(|ui| {
                ui.set_height(widgets::SMALLER);
                ui.spacing_mut().item_spacing.x = 2.0;
                let room = ui.available_rect_before_wrap();
                let is_model = Language::of(file) == Language::Model;
                let hint = match is_model {
                    true => "Variables of this model",
                    false => "Variables and functions of this script",
                };
                let button = Tool::new(icons::SIDEBAR_SIMPLE, hint).on(!self.is_side_hidden);
                if button.show(ui).clicked() {
                    self.is_side_hidden = !self.is_side_hidden;
                }
                let name = file_label(file);
                let (icon, color) = look_of(file);
                let shown = match name.char_indices().nth(SHORT_NAME) {
                    Some((end, _)) if width < NARROW => format!("{}…", &name[..end]),
                    _ => name,
                };
                let button = Tool::new(icon, file).color(color).text(&shown);
                let mut open = None;
                let button = button.menu(ui, |ui| {
                    for other in Self::files(workspace) {
                        let (icon, color) = look_of(&other);
                        if widgets::entry(ui, icon, color, &file_label(&other)) {
                            open = Some(other);
                        }
                    }
                    ui.separator();
                    if widgets::entry(ui, icons::PLUS_CIRCLE, GOOD, "New node script…") {
                        Self::ask_for_script(workspace, None);
                    }
                    if widgets::entry(ui, icons::PLUS_CIRCLE, GOOD, "New geometry nodes…") {
                        workspace.ask_for_geometry(None);
                    }
                });
                workspace.spots.push(("node files".into(), button.rect));
                if let Some(open) = open {
                    self.commit(workspace, file);
                    self.file = Some(open);
                }
                widgets::divider(ui, widgets::SMALLER);
                let mut spot = |name: &str, rect| workspace.spots.push((name.into(), rect));
                let button = Tool::new(icons::PLUS, "Add a node (Space, or a right click)");
                let button = button
                    .color(GOOD)
                    .text(words("Add", 560.0))
                    .raised()
                    .show(ui);
                spot("add node", button.rect);
                if button.clicked() {
                    self.open_palette(self.rect.center() - egui::vec2(120.0, 60.0), None);
                }
                ui.add_space(4.0);
                let page = &self.pages[file];
                let (undo, redo) = (page.undo.len(), page.redo.len());
                let has_changes = page.touched.is_some();
                let undo = Tool::new(icons::ARROW_U_UP_LEFT, "Undo (Ctrl+Z)")
                    .enabled(undo > 0 || has_changes);
                if undo.show(ui).clicked() {
                    self.step_back(workspace, false);
                }
                let redo = Tool::new(icons::ARROW_U_UP_RIGHT, "Redo (Ctrl+Y)").enabled(redo > 0);
                if redo.show(ui).clicked() {
                    self.step_back(workspace, true);
                }
                let page = self.pages.get_mut(file).expect("it is open");
                if width >= NARROW {
                    widgets::divider(ui, widgets::SMALLER);
                    if Tool::new(icons::CORNERS_OUT, "Show everything (F)")
                        .show(ui)
                        .clicked()
                    {
                        page.fit = Fit::All;
                    }
                    let hint = "Put the selected nodes in order, or all of them (T)";
                    let button = Tool::new(icons::BROOM, hint).show(ui);
                    workspace.spots.push(("tidy nodes".into(), button.rect));
                    if button.clicked() {
                        page.tidy_up();
                    }
                }
                if width >= 480.0 {
                    let many = page.selection.len() > 1;
                    let button = Tool::new(icons::ALIGN_LEFT, "Align the selected nodes");
                    button.enabled(many).menu(ui, |ui| page.align_menu(ui));
                    let some = !page.selection.is_empty();
                    let hint = "Put a frame with a title around the selected nodes (C)";
                    let button = Tool::new(icons::SELECTION_PLUS, hint).enabled(some);
                    if button.show(ui).clicked() {
                        page.frame_selection();
                    }
                    let button = Tool::new(icons::MAP_TRIFOLD, "Show the overview");
                    if button.on(!self.is_map_hidden).show(ui).clicked() {
                        self.is_map_hidden = !self.is_map_hidden;
                    }
                }
                let row = room.with_min_x(ui.min_rect().right() + 8.0);
                widgets::at_right(ui, "nodes right", row, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    match is_model {
                        true => self.model_tools(workspace, ui, file, width),
                        false => {
                            self.play_state(workspace, ui, players, width);
                            if width < NARROW {
                                let button = Tool::new(icons::CORNERS_OUT, "View and order");
                                let button = button.menu(ui, |ui| self.view_entries(ui, file));
                                workspace.spots.push(("view menu".into(), button.rect));
                            }
                        }
                    }
                    self.mistakes_pill(workspace, ui, file, width);
                    let hint = match is_model {
                        true => "See the same model as Markdown, or let an AI write it",
                        false => {
                            "See the same script as Lua or JavaScript, or let an AI write it as Markdown"
                        }
                    };
                    let button = Tool::new(icons::CODE, hint).text(words("As text", 700.0));
                    let button = button.on(self.text.is_some()).show(ui);
                    workspace.spots.push(("nodes as text".into(), button.rect));
                    if button.clicked() {
                        self.text = match self.text {
                            Some(_) => None,
                            None => Some(text::View::Code(TextLanguage::Lua)),
                        };
                    }
                });
            });
        });
    }

    /// What the bar has no room for in narrow windows.
    fn view_entries(&mut self, ui: &mut Ui, file: &str) {
        let page = self.pages.get_mut(file).expect("it is open");
        if widgets::entry(ui, icons::CORNERS_OUT, BLUE, "Show everything") {
            page.fit = Fit::All;
        }
        if widgets::entry(ui, icons::BROOM, APRICOT, "Put in order") {
            page.tidy_up();
        }
    }

    /// Which object of the running game is watched.
    fn play_state(
        &mut self,
        workspace: &Workspace,
        ui: &mut Ui,
        players: &[(Entity, String)],
        width: f32,
    ) {
        if workspace.play.is_none() {
            return;
        }
        let current = players.iter().find(|(one, _)| Some(*one) == self.watched);
        let name = current.map_or("Not in the game", |(_, name)| name);
        let color = if current.is_some() { GOOD } else { FAINT };
        let button = Tool::new(icons::EYE, "Whose script lights up while the game plays")
            .color(color)
            .text(if width >= 620.0 { name } else { "" });
        button.menu(ui, |ui| {
            egui::ScrollArea::vertical()
                .max_height(300.0)
                .show(ui, |ui| {
                    if players.is_empty() {
                        ui.weak("No object of the running game has this script");
                    }
                    for (entity, name) in players {
                        if widgets::entry(ui, icons::CUBE, BLUE, name) {
                            self.watched = Some(*entity);
                        }
                    }
                });
        });
        ui.add_space(4.0);
    }

    fn mistakes_pill(&mut self, workspace: &mut Workspace, ui: &mut Ui, file: &str, width: f32) {
        let page = self.pages.get_mut(file).expect("it is open");
        let serious: Vec<&Mistake> = page.mistakes.iter().filter(|one| one.is_serious).collect();
        let failed = self.failure.as_ref();
        let (icon, color, text, hint) = match (failed, serious.first()) {
            (Some(failure), _) => (
                icons::WARNING_OCTAGON,
                ERROR,
                "Stopped".to_string(),
                failure.text.clone(),
            ),
            (None, Some(first)) => {
                let title = page.known.get(&first.node);
                let title = title.map_or("A node", |known| &known.title);
                (
                    icons::WARNING,
                    WARN,
                    match serious.len() {
                        1 => "1 mistake".into(),
                        count => format!("{count} mistakes"),
                    },
                    format!("{title}: {}", first.text),
                )
            }
            (None, None) if page.problem.is_some() => (
                icons::WARNING,
                WARN,
                "Not readable".into(),
                "This file cannot be read".into(),
            ),
            (None, None) => (
                icons::CHECK_CIRCLE,
                GOOD,
                "Fine".into(),
                "No mistakes".into(),
            ),
        };
        let button = Tool::new(icon, &hint).color(color);
        let button = button
            .text(if width >= 760.0 { &text } else { "" })
            .show(ui);
        workspace.spots.push(("node mistakes".into(), button.rect));
        if button.clicked() {
            // One after the other.
            let nodes: Vec<NodeId> = match failed {
                Some(failure) => vec![failure.node],
                None => serious.iter().map(|one| one.node).collect(),
            };
            let current = page.selection.iter().next().copied();
            let place = nodes.iter().position(|id| Some(*id) == current);
            let next = place.map_or(0, |place| place + 1);
            if let Some(id) = nodes.get(next).or(nodes.first()) {
                page.selection = BTreeSet::from([*id]);
                page.show(*id);
            }
        }
        ui.add_space(4.0);
    }
}

pub fn grid(value: f32) -> f32 {
    (value / 10.0).round() * 10.0
}

impl Workspace {
    /// Shows a script or a model made of nodes.
    pub fn open_nodes(&mut self, file: &str) {
        self.nodes.file = Some(file.into());
        self.nodes.watched = None;
        self.nodes.has_keys = true;
        self.show = Some(Tab::Nodes);
    }

    pub fn nodes_tab(&mut self, ui: &mut Ui) {
        // Both are needed at the same time.
        let mut nodes = std::mem::take(&mut self.nodes);
        nodes.was_shown = true;
        nodes.ui(self, ui);
        // Something may have opened another file meanwhile.
        let wanted = self.nodes.file.take();
        nodes.file = wanted.or(nodes.file);
        self.nodes = nodes;
    }

    /// Like [`Nodes::change`], for assistants.
    pub fn change_nodes<R>(
        &mut self,
        file: &str,
        change: impl FnOnce(&mut Graph) -> Result<R, String>,
    ) -> Result<R, String> {
        let mut nodes = std::mem::take(&mut self.nodes);
        let result = nodes.change(self, file, change);
        self.nodes = nodes;
        result
    }

    /// The nodes there are, those of the game included.
    pub fn node_catalogue(&mut self) -> Arc<Catalogue> {
        let mut nodes = std::mem::take(&mut self.nodes);
        let catalogue = nodes.catalogue(self);
        self.nodes = nodes;
        catalogue
    }

    /// Brings everything that is not in its file yet there, before the tab is
    /// gone. Also tells whether the tab is still on screen.
    pub fn finish_nodes(&mut self) {
        let mut nodes = std::mem::take(&mut self.nodes);
        if !std::mem::take(&mut nodes.was_shown) {
            // A file that was just opened is on screen in the next frame.
            nodes.has_keys &= self.show == Some(Tab::Nodes);
            if let Some(file) = nodes.file.clone() {
                if nodes
                    .pages
                    .get(&file)
                    .is_some_and(|page| page.touched.is_some())
                {
                    nodes.commit(self, &file);
                }
            }
            if let Some(play) = &mut self.play {
                let world = &mut play.live.app.world;
                if let Some(mut watch) = world.get_resource_mut::<NodeWatch>() {
                    watch.follow(None, "");
                }
            }
        }
        self.nodes = nodes;
    }

    fn write_nodes(&mut self, file: &str, text: &str) {
        if let Err(problem) = self.project.write(file, text) {
            log::error!("{problem}");
            self.say("The script could not be written, see the console");
        }
        let play = self.play.as_mut().map(|play| &mut play.live);
        for live in play.into_iter().chain([&mut self.live]) {
            let mut files = live.app.world.resource_mut::<ScriptFiles>();
            files.set(file, text);
        }
    }
}

/// Below this width the bar keeps some of its buttons in a menu, and names
/// that are longer than this are cut.
const NARROW: f32 = 400.0;
const SHORT_NAME: usize = 9;

/// The sign of a file.
fn look_of(file: &str) -> (&'static str, Color32) {
    match Language::of(file) {
        Language::Script => (icons::GRAPH, YELLOW),
        Language::Model => (icons::CUBE, CYAN),
    }
}

/// Whether a text has the nodes of the other language.
fn other_language(text: &str, language: Language) -> bool {
    let other = match language {
        Language::Script => Language::Model,
        Language::Model => Language::Script,
    };
    Sheet::read(text, other).is_ok_and(|part| !part.nodes.is_empty())
}

fn shapes(
    graph: &Graph,
    known: &Known,
    unfolded: &BTreeSet<NodeId>,
    measure: &shape::Measure,
) -> BTreeMap<NodeId, Shape> {
    let nodes = graph.nodes.iter();
    let shapes = nodes.map(|(id, node)| {
        let known = known.get(id).map(|known| &**known);
        (*id, Shape::of(node, known, unfolded.contains(id), measure))
    });
    shapes.collect()
}

/// Puts nodes in order without a window. Nothing stands for all of them.
pub fn tidy_graph(graph: &mut Graph, catalogue: &Catalogue, ids: Option<&BTreeSet<NodeId>>) {
    let known = known_of(graph, catalogue);
    let shapes = shapes(graph, &known, &BTreeSet::new(), &shape::Measure::about());
    let all = graph.nodes.keys().copied().collect();
    tidy::tidy(graph, &known, &shapes, ids.unwrap_or(&all));
}

/// The nodes that the engine brings, where no project is open that could have
/// more.
pub fn usual_catalogue() -> Arc<Catalogue> {
    thread_local! {
        static USUAL: std::cell::OnceCell<Arc<Catalogue>> = const { std::cell::OnceCell::new() };
    }
    let make = || {
        let mut app = real_engine::app::App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(real_runtime::plugin);
        Arc::new(Catalogue::new(app.world.resource::<ScriptApi>()))
    };
    USUAL.with(|usual| usual.get_or_init(make).clone())
}

/// A script that is written by hand, with places for all of its nodes.
pub fn in_order(text: &str, catalogue: &Catalogue) -> String {
    let Ok(mut graph) = Graph::read(text) else {
        return text.into();
    };
    tidy_graph(&mut graph, catalogue, None);
    graph.write()
}

/// Puts a frame around these nodes, without a window.
pub fn frame_around(
    graph: &mut Graph,
    catalogue: &Catalogue,
    index: usize,
    ids: &BTreeSet<NodeId>,
) {
    let known = known_of(graph, catalogue);
    let measure = shape::Measure::about();
    let shapes = shapes(graph, &known, &BTreeSet::new(), &measure);
    let rects = ids.iter().filter_map(|id| {
        let at = graph.nodes.get(id)?.at;
        Some(Rect::from_min_size(at.into(), shapes.get(id)?.size))
    });
    if let Some(all) = rects.reduce(|a, b| a.union(b)) {
        tidy::fit_frame(graph, index, all);
    }
}

/// The objects of a running game that have this script, with their names.
pub fn players(world: &mut World, file: &str) -> Vec<(Entity, String)> {
    let mut all = world.query::<(Entity, &Scripts, Option<&real_engine::prelude::Name>)>();
    let has = |scripts: &Scripts| scripts.0.iter().any(|one| one.enabled && one.file == file);
    let found = all.iter(world).filter(|(_, scripts, _)| has(scripts));
    found
        .map(|(entity, _, name)| {
            let name = name.map_or("Object", |name| name.as_str());
            (entity, name.into())
        })
        .collect()
}

/// What follows from a graph that was changed.
fn derive(page: &mut Page, catalogue: &language::Catalogue, context: &Context) {
    if !std::mem::take(&mut page.is_stale) {
        return;
    }
    page.known = catalogue.definitions(&page.graph);
    page.mistakes = catalogue.mistakes(&page.graph);
    page.varying = catalogue.varying(&page.graph);
    page.wires = page.graph.wires();
    let measure = shape::Measure::new(context);
    page.shapes = shapes(&page.graph, &page.known, &page.unfolded, &measure);
    page.ends = canvas::lines(page);
}

#[cfg(test)]
mod tests {
    use real_script::nodes::{from_markdown, to_markdown, to_text, Kind, Section};

    use super::*;

    /// Steps are named after the number of their node, and Markdown counts nodes anew.
    fn without_step_numbers(line: &str) -> String {
        let mut parts = line.split("step");
        let mut text = parts.next().unwrap_or_default().to_string();
        for part in parts {
            let part = part.strip_prefix('_').unwrap_or(part);
            text += "step";
            text += part.trim_start_matches(|letter: char| letter.is_ascii_digit());
        }
        text
    }

    /// All scripts of the presets say the same after they were Markdown.
    #[test]
    fn scripts_of_presets_go_to_markdown_and_back() {
        let catalogue = usual_catalogue();
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/templates/scripts/nodes");
        let mut count = 0;
        for file in std::fs::read_dir(folder).unwrap() {
            let path = file.unwrap().path();
            let mut graph = Graph::read(&std::fs::read_to_string(&path).unwrap()).unwrap();
            let sections = graph.frames.iter().map(|frame| Section {
                title: frame.text.clone(),
                color: frame.color,
                nodes: graph.nodes.keys().copied().collect(),
            });
            let sections: Vec<Section> = sections.take(1).collect();
            graph.frames.clear();
            let text = to_markdown(&graph, &catalogue, "a", &sections);
            if std::env::var_os("SHOW").is_some() {
                println!("{text}");
            }
            let made = from_markdown(&text, &catalogue);
            let made = made.unwrap_or_else(|problems| panic!("{path:?}: {problems:#?}\n{text}"));
            let again = to_markdown(&made.graph, &catalogue, "a", &made.sections);
            assert_eq!(again, text, "{path:?}");
            for language in TextLanguage::ALL {
                let lines = |graph: &Graph| {
                    let text = to_text(graph, &catalogue, "a", language);
                    text.lines().map(without_step_numbers).collect::<Vec<_>>()
                };
                assert_eq!(lines(&made.graph), lines(&graph), "{path:?}\n{text}");
            }
            count += 1;
        }
        assert!(count > 5);
    }

    /// An assistant can name every node there is, and all of its sockets.
    #[test]
    fn every_node_can_be_written_as_markdown() {
        let catalogue = usual_catalogue();
        for one in catalogue.iter() {
            let mut graph = Graph::default();
            let mut node = real_script::nodes::Node {
                kind: one.kind.clone(),
                ..Default::default()
            };
            for socket in &one.inputs {
                use real_script::nodes::Input;
                let value = match socket.kind {
                    Kind::Number => Input::Number(-2.5),
                    Kind::Flag => Input::Flag(true),
                    Kind::Place => Input::Place(1.0, -0.1, 3.0),
                    Kind::Text | Kind::Any => Input::Text("a \"b\", (c: [d".into()),
                    _ => continue,
                };
                node.inputs.insert(socket.name.clone(), value);
            }
            let id = graph.add(node);
            let text = to_markdown(&graph, &catalogue, "a", &[]);
            let made = from_markdown(&text, &catalogue);
            let made = made.unwrap_or_else(|problems| panic!("{problems:?}\n{text}"));
            let same = made.graph.nodes.values().any(|one| {
                (&one.kind, &one.inputs) == (&graph.nodes[&id].kind, &graph.nodes[&id].inputs)
            });
            assert!(same, "{text}\n{:?}", made.graph);
        }
    }
}
