//! What only graphs of models do in the tab: reading and making their files,
//! putting them into the scene, and a few ways to begin.

use std::collections::BTreeSet;

use egui::{vec2, Ui};
use real_geometry::{Graph as Model, GEOMETRY_END, RESULT};
use real_runtime::AssetKind;
use real_script::nodes::{Node, NodeId};

use super::language::Catalogue;
use super::sheet::{Language, Sheet};
use super::{shape, shapes, tidy, End, Fit, Nodes, Page};
use crate::document::Id;
use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::{file_label, safe_name, Dialog, Workspace};

const FOLDER: &str = "models";
/// Below this width the bar has one menu instead of three buttons.
const ROOM_FOR_ALL: f32 = 620.0;

/// Something that an empty graph offers.
pub struct Begin {
    pub icon: &'static str,
    pub text: &'static str,
    /// As Markdown, without the heading.
    steps: &'static str,
}

/// Each one shows another idea of what nodes can do.
pub const BEGINS: [Begin; 4] = [
    Begin {
        icon: icons::CUBE,
        text: "A box",
        steps: "- result(shape: box())",
    },
    Begin {
        icon: icons::CYLINDER,
        text: "A cylinder or cone",
        steps: "- result(shape: cylinder())",
    },
    Begin {
        icon: icons::PATH,
        text: "A tube along a curve",
        steps: "- result(shape: tube(curve: curve(point_1: [0, 0, 0], point_2: [1, 0.5, 0], point_3: [2, 0, 1], soft: true), radius: 0.1))",
    },
    Begin {
        icon: icons::DOTS_NINE,
        text: "Copies in a row",
        steps: "- result(shape: place copies(points: row(count: 5, step: [1, 0, 0]), shape_1: box(size: [0.5, 1, 0.5])))",
    },
];

impl Begin {
    fn graph(&self) -> Option<Model> {
        let text = format!("## Steps\n{}", self.steps);
        let made = real_geometry::from_markdown(&text);
        made.ok().map(|made| tidy_model(made.graph))
    }
}

/// Reads a file. Nodes that somebody wrote without places get some.
pub fn read(text: &str, language: Language) -> Result<Sheet, String> {
    let mut sheet = Sheet::read(text, language)?;
    let mut places = sheet.nodes.values().map(|node| node.at);
    let first = places.next();
    let is_pile = sheet.nodes.len() > 1 && places.all(|at| Some(at) == first);
    if is_pile && language == Language::Model {
        put_in_order(&mut sheet);
    }
    Ok(sheet)
}

fn put_in_order(sheet: &mut Sheet) {
    let known = Catalogue::of_models().definitions(sheet);
    let measure = shape::Measure::about();
    let shapes = shapes(sheet, &known, &BTreeSet::new(), &measure);
    let all = sheet.nodes.keys().copied().collect();
    tidy::tidy(sheet, &known, &shapes, &all);
}

/// Gives all nodes of a model places, without a window.
pub fn tidy_model(model: Model) -> Model {
    let mut sheet = Sheet::from(model);
    put_in_order(&mut sheet);
    sheet.model()
}

impl Page {
    pub(super) fn result(&self) -> Option<NodeId> {
        let mut nodes = self.graph.nodes.iter();
        nodes
            .find(|(_, node)| node.kind == RESULT)
            .map(|(id, _)| *id)
    }

    /// Adds the node for the finished model, and connects the last shape that
    /// nothing uses.
    pub(super) fn add_result(&mut self, catalogue: &Catalogue) {
        let is_used = |id: NodeId| self.wires.iter().any(|wire| wire.from.0 == id);
        let loose = self.graph.nodes.keys().rev().find_map(|id| {
            let outputs = &self.known.get(id)?.outputs;
            let shape = outputs
                .iter()
                .position(|one| one.kind == super::Kind::Shape)?;
            (!is_used(*id)).then_some(End::Output(*id, shape))
        });
        let node = Node {
            kind: RESULT.into(),
            ..Node::default()
        };
        let bounds = self.bounds();
        let right = bounds.map_or(egui::Vec2::ZERO, |all| {
            vec2(all.right() + 60.0, all.center().y - 30.0)
        });
        let kind = loose.and_then(|end| self.kind_of(end));
        let id = self.add(node, right, loose, kind, catalogue);
        self.selection = [id].into();
        self.fit = Fit::All;
    }
}

impl Nodes {
    /// Takes over what other programs and assistants changed in models.
    pub(super) fn look_at_models(&mut self, workspace: &Workspace) {
        let is_there = |name: &str| {
            let mut all = workspace.assets.iter();
            all.any(|(kind, one)| *kind == AssetKind::Geometry && one == name)
        };
        self.pages
            .retain(|name, page| page.graph.language == Language::Script || is_there(name));
        for (name, page) in &mut self.pages {
            if page.graph.language == Language::Script {
                continue;
            }
            let stamp = workspace.stamps.get(name).copied();
            if page.stamp == stamp {
                continue;
            }
            page.stamp = stamp;
            if let Ok(text) = std::fs::read_to_string(workspace.project.path(name)) {
                page.follow(&text);
            }
        }
        let is_known = |file: &String| Language::of(file) == Language::Script || is_there(file);
        self.file = self.file.take().filter(is_known);
    }

    /// Fills an empty graph.
    pub(super) fn begin_model(&mut self, file: &str, begin: &Begin) {
        let (Some(page), Some(graph)) = (self.pages.get_mut(file), begin.graph()) else {
            return;
        };
        let sheet = Sheet::from(graph);
        page.graph.insert(&sheet, (0.0, 0.0));
        page.fit = Fit::All;
        page.touch();
    }

    /// What the bar has for models only.
    pub(super) fn model_tools(
        &mut self,
        workspace: &mut Workspace,
        ui: &mut Ui,
        file: &str,
        width: f32,
    ) {
        if width < ROOM_FOR_ALL {
            let button = Tool::new(icons::CUBE_FOCUS, "The model and its values");
            let button = button.menu(ui, |ui| {
                if width < super::NARROW {
                    self.view_entries(ui, file);
                }
                let is_hidden = self.preview.is_hidden;
                if !is_hidden && self.preview_place(self.rect).is_none() {
                    ui.weak("Make the tab larger to see the model");
                } else {
                    let words = match is_hidden {
                        true => "Show the model",
                        false => "Hide the model",
                    };
                    if widgets::entry(ui, icons::CUBE_FOCUS, CYAN, words) {
                        self.preview.is_hidden = !is_hidden;
                    }
                }
                let words = match self.preview.shows_values {
                    true => "Values of selected nodes only",
                    false => "Values of all nodes",
                };
                if widgets::entry(ui, icons::HASH, LIME, words) {
                    self.preview.shows_values = !self.preview.shows_values;
                }
                if widgets::entry(ui, icons::DOWNLOAD_SIMPLE, GOOD, "Put into the scene") {
                    self.commit(workspace, file);
                    workspace.place_geometry(file);
                }
            });
            workspace.spots.push(("model menu".into(), button.rect));
            return;
        }
        let hint = "Show the model beside the graph";
        let button = Tool::new(icons::CUBE_FOCUS, hint).on(!self.preview.is_hidden);
        let button = button.show(ui);
        workspace.spots.push(("model preview".into(), button.rect));
        if button.clicked() {
            self.preview.is_hidden = !self.preview.is_hidden;
        }
        let hint = "Show what comes out of every node. Selected nodes always show it";
        let button = Tool::new(icons::HASH, hint).on(self.preview.shows_values);
        let button = button.show(ui);
        workspace.spots.push(("node values".into(), button.rect));
        if button.clicked() {
            self.preview.shows_values = !self.preview.shows_values;
        }
        let hint = "Put an object with this model into the scene";
        let button = Tool::new(icons::DOWNLOAD_SIMPLE, hint);
        let button = button.text(if width >= 900.0 { "To the scene" } else { "" });
        let button = button.show(ui);
        workspace.spots.push(("model to scene".into(), button.rect));
        if button.clicked() {
            self.commit(workspace, file);
            workspace.place_geometry(file);
        }
        ui.add_space(4.0);
    }
}

impl Workspace {
    /// Asks for the name of a new model. It can be for an object.
    pub fn ask_for_geometry(&mut self, owner: Option<Id>) {
        let object = owner.and_then(|id| self.document.get(id));
        let name = object.map_or("new model".into(), |node| node.name.to_lowercase());
        self.dialog = Some(Dialog::NewGeometry(name, owner));
    }

    /// Makes an empty graph and opens it.
    pub fn new_geometry(&mut self, name: &str, owner: Option<Id>) -> Option<String> {
        let name = safe_name(name, "model");
        let file = self.free_name(FOLDER, &name, GEOMETRY_END);
        if let Err(error) = self.project.write(&file, Model::default().write()) {
            log::error!("{error}");
            self.say("The file could not be written, see the console");
            return None;
        }
        self.refresh();
        if let Some(id) = owner {
            self.set_name(id, "GeometryNodes", "file", &file);
        }
        self.open_nodes(&file);
        Some(file)
    }

    /// Stands an object with a model in front of the camera.
    pub fn place_geometry(&mut self, file: &str) {
        if self.play.is_some() {
            return self.say("Stop the game to change the scene");
        }
        let at = self.free_ground();
        self.drop_asset(AssetKind::Geometry, file, at, None);
        self.say(format!("{} is in the scene", file_label(file)));
    }

    /// Writes a model, and shows it on all objects that have it.
    pub(super) fn write_model(&mut self, file: &str, text: &str) {
        if let Err(problem) = self.project.write(file, text) {
            log::error!("{problem}");
            return self.say("The model could not be written, see the console");
        }
        let play = self.play.as_mut().map(|play| &mut play.live);
        for live in play.into_iter().chain([&mut self.live]) {
            let world = &mut live.app.world;
            if let Err(problem) = self.project.load_asset(world, AssetKind::Geometry, file) {
                log::error!("{file}: {problem}");
            }
        }
    }

    /// Gives a model another graph, as one step of its history in the tab.
    pub fn change_model(&mut self, file: &str, model: Model) -> Result<(), String> {
        let mut nodes = std::mem::take(&mut self.nodes);
        nodes.look(self);
        if let Some(page) = nodes.page(self, file) {
            // Nothing of the old one is kept, so it does not have to be readable.
            page.problem = None;
        }
        let result = nodes.change_sheet(self, file, |sheet| {
            *sheet = Sheet::from(model);
            Ok(())
        });
        // Somebody else may have changed the file since the tab looked at it.
        let now = std::fs::read_to_string(self.project.path(file)).ok();
        let wanted = nodes.pages.get(file).map(|page| page.graph.write());
        if result.is_ok() && now != wanted {
            nodes.write(self, file);
        }
        self.nodes = nodes;
        result
    }
}

/// How a typed value looks as words.
pub fn rounded(value: f64) -> String {
    format!("{}", (value * 1000.0).round() / 1000.0 + 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every beginning builds something, without a mistake.
    #[test]
    fn beginnings_build_models() {
        for begin in &BEGINS {
            let graph = begin.graph().unwrap_or_else(|| panic!("{}", begin.text));
            assert_eq!(real_geometry::mistakes(&graph), [], "{}", begin.text);
            let built = real_geometry::Cache::default().build(&graph, &Default::default());
            assert!(built.unwrap().triangle_count() > 0, "{}", begin.text);
        }
    }

    /// Nothing is lost between the file and the tab.
    #[test]
    fn sheets_keep_everything_of_a_model() {
        let made = real_geometry::from_markdown(real_geometry::EXAMPLE).unwrap();
        let mut model = tidy_model(made.graph);
        model.frames.push(real_geometry::Frame {
            text: "Posts".into(),
            at: (1.0, 2.0),
            size: (300.0, 200.0),
            color: 3,
        });
        let sheet = Sheet::read(&model.write(), Language::Model).unwrap();
        assert_eq!(sheet.model(), model);
        assert_eq!(sheet.write(), model.write());
        let places: BTreeSet<(i32, i32)> = model
            .nodes
            .values()
            .map(|node| (node.at.0 as i32, node.at.1 as i32))
            .collect();
        assert_eq!(places.len(), model.nodes.len(), "no two at the same place");
    }

    /// All nodes of models are in the list, with the same sockets.
    #[test]
    fn nodes_of_models_are_known_to_the_tab() {
        let all = Catalogue::of_models();
        for one in real_geometry::Catalogue::get().iter() {
            let node = Node {
                kind: one.kind.to_string(),
                ..Node::default()
            };
            let known = all.define(&Sheet::empty(Language::Model), &node).unwrap();
            assert!(known.is_value() && known.inputs.len() >= one.inputs.len());
            let (icon, _) = super::super::of_group(&known.group);
            assert_ne!(icon, icons::GEAR, "{} has no sign", known.group);
        }
    }

    /// Parts can be copied with their variables, and names stay unique.
    #[test]
    fn parts_of_models_bring_their_variables() {
        let made = real_geometry::from_markdown(real_geometry::EXAMPLE).unwrap();
        let mut sheet = Sheet::from(made.graph);
        let ids: Vec<NodeId> = sheet.nodes.keys().copied().collect();
        let part = sheet.part(&ids);
        let mut other = Sheet::empty(Language::Model);
        other.insert(&part, (10.0, 0.0));
        assert_eq!(other.values, sheet.values);
        assert_eq!(other.nodes.len(), sheet.nodes.len());
        assert_eq!(sheet.free_name("height", false), "height 2");
        sheet.rename("height", "how high", false);
        assert!(sheet.has_variable("how high") && !sheet.has_variable("height"));
        assert_eq!(real_geometry::mistakes(&sheet.model()), []);
        let text = real_geometry::to_markdown(&sheet.model(), "a").unwrap();
        let again = real_geometry::from_markdown(&text).unwrap_or_else(|p| panic!("{p:?}\n{text}"));
        assert_eq!(again.graph.variables.len(), sheet.values.len());
    }
}
