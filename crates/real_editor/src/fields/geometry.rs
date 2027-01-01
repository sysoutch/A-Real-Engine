//! The component `GeometryNodes`: its file, and a field for each variable that
//! the graph shows.

use real_geometry::{Curve, Graph, Names, Property, Variable};
use real_runtime::GeometryNodes;

use super::*;

const COMPONENT: &str = "GeometryNodes";
/// So many places of a curve are seen at once. Soft lines have many more.
const PLACES: usize = 8;
/// A curve needs a start and an end.
const FEWEST_PLACES: usize = 2;
/// How far away the second place of a curve is when it is added.
const STEP: Vec3 = Vec3::X;

/// What a new place at the end of a curve is: as far on as the last one.
fn next_place(places: &[Vec3]) -> Vec3 {
    match places {
        [] => Vec3::ZERO,
        [only] => *only + STEP,
        [.., before, last] => *last + (*last - *before),
    }
}

fn is_curve(variable: &Variable) -> bool {
    variable.kind == real_geometry::Kind::Curve
}

fn note(ui: &mut Ui, words: &str) {
    let words = RichText::new(words).size(12.0).color(WEAK);
    ui.add(egui::Label::new(words).wrap());
}

pub(crate) fn color_field(ui: &mut Ui, text: &mut String) {
    let known = Color32::from_hex(text).ok();
    let color = known.unwrap_or(Color32::WHITE);
    let mut parts = [color.r(), color.g(), color.b()];
    if ui.color_edit_button_srgb(&mut parts).changed() {
        let [r, g, b] = parts;
        *text = format!("#{r:02x}{g:02x}{b:02x}");
    }
    let mut field = egui::TextEdit::singleline(text).desired_width(74.0);
    if known.is_none() {
        field = field.text_color(ERROR);
    }
    let field = ui.add(field);
    if known.is_none() {
        field.on_hover_text("This is not a color. Write it as #8a5a2b");
    }
}

impl Workspace {
    fn geometry_of(&self, id: Id) -> Option<(GeometryNodes, std::sync::Arc<Graph>)> {
        let text = self.document.get(id)?.components.get(COMPONENT)?;
        let nodes: GeometryNodes = text.into_rust().ok()?;
        let graphs = self.live.app.world.resource::<Assets<Graph>>();
        let graph = graphs.get_shared(graphs.find(&nodes.file)?)?;
        Some((nodes, graph))
    }

    /// The curves of an object that the Inspector shows too, by their names.
    pub fn geometry_curves(&self, id: Id) -> Vec<(String, Curve)> {
        let Some((nodes, graph)) = self.geometry_of(id) else {
            return Vec::new();
        };
        let curves = graph.variables.iter().filter(|variable| is_curve(variable));
        curves
            .filter_map(|variable| match value_of(variable, &nodes)? {
                (_, Property::Curve(curve), is_own) if variable.shown || is_own => {
                    Some((variable.name.clone(), curve))
                }
                _ => None,
            })
            .collect()
    }

    /// Changes one of them for this object.
    pub fn change_geometry_curve(&mut self, id: Id, name: &str, change: impl FnOnce(&mut Curve)) {
        let Some((mut nodes, graph)) = self.geometry_of(id) else {
            return;
        };
        let Some(variable) = graph.variable(name) else {
            return;
        };
        let Some((usual, Property::Curve(mut curve), _)) = value_of(variable, &nodes) else {
            return;
        };
        change(&mut curve);
        store(variable, &mut nodes, &usual, Property::Curve(curve));
        self.set_geometry(id, &nodes);
    }

    fn set_geometry(&mut self, id: Id, nodes: &GeometryNodes) {
        match RawValue::from_rust(nodes) {
            Ok(text) => self.document.edit(id, |node| {
                node.components.insert(COMPONENT.into(), text);
            }),
            Err(error) => log::error!("`{COMPONENT}`: {error}"),
        }
    }

    pub fn geometry_inspector(&mut self, ui: &mut Ui, id: Id, text: &RawValue) {
        let before: GeometryNodes = match text.into_rust() {
            Ok(nodes) => nodes,
            Err(problem) => {
                ui.colored_label(ui.visuals().warn_fg_color, problem.to_string());
                return;
            }
        };
        let mut nodes = before.clone();
        inspector::grid(ui, "geometry", |ui| {
            let label = inspector::name(ui, "File");
            label.on_hover_text("The graph of nodes that builds the model");
            inspector::pick_name(ui, "geometry file", &self.names.geometry, &mut nodes.file);
            ui.end_row();
            let label = inspector::name(ui, "Material");
            label.on_hover_text("For all parts that no node gives a material");
            let materials = &self.names.materials;
            inspector::pick_name(ui, "geometry material", materials, &mut nodes.material);
            ui.end_row();
        });
        ui.horizontal_wrapped(|ui| {
            self.material_link(ui, id, COMPONENT);
            let has_file = self.names.geometry.contains(&nodes.file);
            let (icon, color, words) = match has_file {
                true => (icons::GRAPH, CYAN, "Edit nodes"),
                false => (icons::PLUS, GOOD, "New geometry nodes"),
            };
            let button = ui.button(widgets::label(icon, color, words));
            self.spots.push(("edit geometry".into(), button.rect));
            if button.clicked() {
                match has_file {
                    true => self.open_nodes(&nodes.file),
                    false => self.ask_for_geometry(Some(id)),
                }
            }
            if has_file {
                let hint = "Write it with its values as a .glb file into the project's models, for other programs too. This object keeps its nodes.";
                let words = widgets::label(icons::FLOPPY_DISK, BLUE, "Save as model");
                let save = ui.button(words).on_hover_text(hint);
                self.spots.push(("save as model".into(), save.rect));
                if save.clicked() {
                    self.run(crate::workspace::Action::SaveModel(id));
                }
            }
        });
        let graphs = self.live.app.world.resource::<Assets<Graph>>();
        let graph = graphs.find(&nodes.file);
        match graph.and_then(|graph| graphs.get_shared(graph)) {
            Some(graph) => self.variables(ui, id, &graph, &mut nodes),
            None if !nodes.file.is_empty() => {
                let words = format!("{} is missing. Choose another file.", nodes.file);
                ui.add(egui::Label::new(RichText::new(words).color(ERROR)).wrap());
            }
            None if self.names.geometry.is_empty() => {
                note(
                    ui,
                    "This project has no geometry nodes yet. Make the first ones above.",
                );
            }
            None => note(ui, "Choose the file that builds the model."),
        }
        if nodes != before {
            self.set_geometry(id, &nodes);
        }
    }

    /// The fields of all variables that are shown, and of those that the object
    /// sets anyway.
    fn variables(&mut self, ui: &mut Ui, id: Id, graph: &Graph, nodes: &mut GeometryNodes) {
        let is_own = |variable: &Variable| {
            let own = nodes.settings.get(&variable.name);
            own.is_some_and(|own| own.kind() == variable.kind)
        };
        let shown = graph.variables.iter();
        let shown = shown.filter(|variable| variable.shown || is_own(variable));
        let shown: Vec<&Variable> = shown.collect();
        // They do nothing, for example after a variable got another name.
        let lost: Vec<String> = nodes
            .settings
            .iter()
            .filter(|(name, own)| {
                let variable = graph.variable(name);
                variable.is_none_or(|variable| variable.kind != own.kind())
            })
            .map(|(name, _)| name.clone())
            .collect();
        if shown.is_empty() && lost.is_empty() {
            note(ui, "This graph shows no values to change.");
        }
        let kinds = shown.chunk_by(|a, b| is_curve(a) == is_curve(b));
        for (index, variables) in kinds.enumerate() {
            if is_curve(variables[0]) {
                for variable in variables {
                    ui.push_id(&variable.name, |ui| self.curve(ui, id, variable, nodes));
                }
                continue;
            }
            inspector::grid(ui, &format!("geometry {id} {index}"), |ui| {
                for variable in variables {
                    self.variable(ui, graph, variable, nodes);
                    ui.end_row();
                }
            });
        }
        for name in lost {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let button = Tool::new(icons::TRASH, "Remove this value").color(WEAK);
                    let button = button.slim().show(ui);
                    self.spots.push((format!("remove {name}"), button.rect));
                    if button.clicked() {
                        nodes.settings.remove(&name);
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let words = format!("{} is not in the graph any more", readable(&name));
                        let words = widgets::label(icons::WARNING, YELLOW, &words);
                        ui.add(egui::Label::new(words).truncate());
                    });
                });
            });
        }
    }

    /// Only values that differ from the file's own are stored, so changing the
    /// file still reaches all other objects.
    fn variable(
        &mut self,
        ui: &mut Ui,
        graph: &Graph,
        variable: &Variable,
        nodes: &mut GeometryNodes,
    ) {
        let Some((usual, mut value, is_own)) = value_of(variable, nodes) else {
            return;
        };
        let name = &variable.name;
        self.field_label(ui, name, &variable.about, is_own);
        ui.horizontal(|ui| {
            let field = ui.scope(|ui| match &mut value {
                Property::Bool(value) => {
                    widgets::check(ui, value);
                }
                Property::Number(value) => number_field(ui, value),
                Property::Vector(value) => place_field(ui, value),
                Property::Text(value) => match graph.names_of(name) {
                    Names::Color => color_field(ui, value),
                    Names::Material => {
                        inspector::pick_name(ui, name, &self.names.materials, value);
                    }
                    Names::Choices(all) => {
                        inspector::pick_name(ui, name, &all, value);
                    }
                    Names::None => text_field(ui, value),
                },
                Property::Curve(_) => {}
            });
            self.spots
                .push((format!("value {name}"), field.response.rect));
            if is_own && self.reset_button(ui, name) {
                value = usual.clone();
            }
        });
        store(variable, nodes, &usual, value);
    }

    /// A curve: its places below each other.
    fn curve(&mut self, ui: &mut Ui, id: Id, variable: &Variable, nodes: &mut GeometryNodes) {
        let Some((usual, value, is_own)) = value_of(variable, nodes) else {
            return;
        };
        let Property::Curve(mut curve) = value else {
            return;
        };
        let name = &variable.name;
        let mut reset = false;
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let add = Tool::new(icons::PLUS, "Add a place at the end").color(GOOD);
                let add = add.show(ui);
                self.spots.push((format!("add to {name}"), add.rect));
                if add.clicked() {
                    curve.points.push(next_place(&curve.points));
                }
                let around = Tool::new(icons::POLYGON, "Lead back to the start");
                let around = around.on(curve.closed).show(ui);
                self.spots.push((format!("close {name}"), around.rect));
                if around.clicked() {
                    curve.closed = !curve.closed;
                }
                reset = is_own && self.reset_button(ui, name);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let color = if is_own { BLUE } else { TEXT };
                    ui.label(RichText::new(icons::PATH).font(solid(15.0)).color(APRICOT));
                    ui.add_space(4.0);
                    let label = RichText::new(readable(name)).color(color);
                    let label = ui.add(egui::Label::new(label).truncate());
                    self.spots.push((format!("field {name}"), label.rect));
                    if !variable.about.is_empty() {
                        label.on_hover_text(&variable.about);
                    }
                    if curve.points.len() > PLACES {
                        ui.add_space(6.0);
                        note(ui, &format!("{} places", curve.points.len()));
                    }
                });
            });
        });
        let chosen = self.path_points.chosen_in(id, name);
        self.places(ui, name, chosen, &mut curve);
        ui.add_space(3.0);
        let value = match reset {
            true => usual.clone(),
            false => Property::Curve(curve),
        };
        store(variable, nodes, &usual, value);
    }

    /// `chosen` is the place whose point is chosen in the scene.
    fn places(&mut self, ui: &mut Ui, name: &str, chosen: Option<usize>, curve: &mut Curve) {
        if curve.points.is_empty() {
            note(ui, "No places yet. Add some with +");
            return;
        }
        let mut gone = None;
        let can_go = curve.points.len() > FEWEST_PLACES;
        let gap = 4.0;
        ui.spacing_mut().item_spacing.y = gap;
        let row = ui.spacing().interact_size.y;
        let mut area = egui::ScrollArea::vertical();
        if let Some(index) = chosen.filter(|_| self.path_points.take_new()) {
            let above = index.saturating_sub(PLACES / 2);
            area = area.vertical_scroll_offset((row + gap) * above as f32);
        }
        area.max_height((row + gap) * PLACES as f32)
            .auto_shrink([false, true])
            .show_rows(ui, row, curve.points.len(), |ui, range| {
                for index in range {
                    ui.push_id(index, |ui| {
                        let row = egui::Layout::right_to_left(egui::Align::Center);
                        let size = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
                        ui.allocate_ui_with_layout(size, row, |ui| {
                            let hint = match can_go {
                                true => "Remove this place",
                                false => "A curve needs two places",
                            };
                            let button = Tool::new(icons::TRASH, hint).color(WEAK).slim();
                            let button = button.enabled(can_go).show(ui);
                            self.spots
                                .push((format!("remove {name} {index}"), button.rect));
                            if button.clicked() {
                                gone = Some(index);
                            }
                            let row = egui::Layout::left_to_right(egui::Align::Center);
                            let field = ui.with_layout(row, |ui| {
                                place_field(ui, &mut curve.points[index]);
                            });
                            let rect = field.response.rect;
                            if chosen == Some(index) {
                                let line = egui::Stroke::new(1.5, YELLOW);
                                let inside = egui::StrokeKind::Inside;
                                ui.painter().rect_stroke(rect, 4.0, line, inside);
                            }
                            self.spots.push((format!("place {name} {index}"), rect));
                        });
                    });
                }
            });
        if let Some(index) = gone {
            curve.points.remove(index);
        }
    }
}

/// What the file says, what the object has, and whether that is its own.
fn value_of(variable: &Variable, nodes: &GeometryNodes) -> Option<(Property, Property, bool)> {
    let usual = variable.usual.clone();
    let usual = usual.or_else(|| Property::usual_of(variable.kind))?;
    let own = nodes.settings.get(&variable.name);
    let own = own.filter(|own| own.kind() == variable.kind);
    let value = own.unwrap_or(&usual).clone();
    Some((usual, value, own.is_some()))
}

fn store(variable: &Variable, nodes: &mut GeometryNodes, usual: &Property, value: Property) {
    let is_known = nodes.settings.get(&variable.name);
    if is_known.is_some_and(|own| own.kind() != variable.kind) && value == *usual {
        // It is listed as one that does nothing, until somebody removes it.
        return;
    }
    if value == *usual {
        nodes.settings.remove(&variable.name);
    } else if is_known != Some(&value) {
        nodes.settings.insert(variable.name.clone(), value);
    }
}
