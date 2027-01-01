//! What a script holds: its variables and its functions, beside the graph.

use std::collections::BTreeMap;

use egui::{vec2, Align2, Color32, CursorIcon, DragValue, Rect, Sense, Ui};
use real_script::nodes::{
    shown_of, usual_of, variables_of, write_value, Function, Node, Variable, FUNCTION,
};
use real_script::Property;

use super::language::Kind;
use super::sheet::Language;
use super::{color_of, icon_of_kind, Nodes, Page};
use crate::icons;
use crate::inspector::{axis_field, readable};
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::Workspace;

pub const WIDTH: f32 = 216.0;
/// What a variable of a script can hold.
const KINDS: [Kind; 9] = [
    Kind::Number,
    Kind::Text,
    Kind::Flag,
    Kind::Place,
    Kind::Object,
    Kind::List,
    Kind::Table,
    Kind::Event,
    Kind::Any,
];
const LINE_HEIGHT: f32 = 28.0;

/// A variable that is dragged onto the graph, by its name.
pub struct DraggedVariable(pub String);

/// What a row of the list was used for.
enum Row {
    Nothing,
    Clicked,
    Dragged,
}

struct Look<'a> {
    icon: &'a str,
    color: Color32,
    name: &'a str,
    /// At the right side.
    more: &'a str,
    is_open: bool,
    /// Has its own value for each object.
    is_shown: bool,
}

fn row(ui: &mut Ui, look: &Look) -> (Row, Rect) {
    let size = vec2(ui.available_width(), LINE_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let painter = ui.painter_at(rect);
    let fill = match (look.is_open, response.hovered()) {
        (true, _) => CHOSEN,
        (false, true) => CARD_HOVER,
        (false, false) => Color32::TRANSPARENT,
    };
    painter.rect_filled(rect.shrink2(vec2(6.0, 1.0)), CORNER, fill);
    let left = rect.left_center();
    let at = left + vec2(22.0, 0.0);
    painter.text(
        at,
        Align2::CENTER_CENTER,
        look.icon,
        solid(15.0),
        look.color,
    );
    let name = widgets::line(ui, look.name, font(BODY), rect.width() - 104.0);
    let end = 37.0 + name.size().x;
    painter.galley(left + vec2(37.0, -name.size().y * 0.5), name, TEXT);
    let mut right = rect.right() - 14.0;
    if look.is_shown {
        let at = egui::pos2(right, rect.center().y);
        painter.text(
            at,
            Align2::RIGHT_CENTER,
            icons::SLIDERS_HORIZONTAL,
            font(13.0),
            FAINT,
        );
        right -= 20.0;
    }
    let room = right - rect.left() - end - 8.0;
    let more = widgets::line(ui, look.more, font(SMALL), room.min(90.0));
    let at = egui::pos2(right - more.size().x, rect.center().y - more.size().y * 0.5);
    painter.galley(at, more, WEAK);
    let hint = match look.is_shown {
        true => "Shows in the inspector. Drag it onto the graph to use it",
        false => "Drag it onto the graph to use it. A click shows its settings",
    };
    let answer = match () {
        _ if response.drag_started() => Row::Dragged,
        _ if response.clicked() => Row::Clicked,
        _ => Row::Nothing,
    };
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(hint);
    (answer, rect)
}

/// Says that the next name is of something new, and can be typed at once.
fn new_name() -> egui::Id {
    egui::Id::unique("a new name")
}

/// A name that only counts once it is finished, because others follow it.
pub(super) fn name_field(ui: &mut Ui, id: egui::Id, name: &str) -> Option<String> {
    let mut text: String = ui.data(|data| data.get_temp(id)).unwrap_or(name.into());
    let field = egui::TextEdit::singleline(&mut text)
        .id(id.with("field"))
        .desired_width(ui.available_width());
    let response = ui.add(field);
    let is_new = ui.data_mut(|data| data.remove_temp::<bool>(new_name()));
    if is_new == Some(true) {
        response.request_focus();
        super::canvas::select_all(ui, response.id, text.chars().count());
    }
    if response.has_focus() {
        ui.data_mut(|data| data.insert_temp(id, text));
        return None;
    }
    ui.data_mut(|data| data.remove::<String>(id));
    let text = text.trim();
    (response.lost_focus() && !text.is_empty() && text != name).then(|| text.to_string())
}

pub(super) fn kind_field(
    ui: &mut Ui,
    id: impl std::hash::Hash + std::fmt::Debug,
    kind: Kind,
    all: &[Kind],
    width: f32,
) -> Option<Kind> {
    let name =
        |kind: Kind| widgets::label(icon_of_kind(kind), color_of(kind), &readable(kind.name()));
    let mut chosen = None;
    widgets::combo(id)
        .width(width)
        .selected_text(name(kind))
        .show_ui(ui, |ui| {
            for &one in all {
                if ui.selectable_label(one == kind, name(one)).clicked() && one != kind {
                    chosen = Some(one);
                }
            }
        });
    chosen
}

pub(super) fn caption(ui: &mut Ui, text: &str) {
    ui.add_space(3.0);
    ui.label(egui::RichText::new(text).size(SMALL).color(WEAK));
}

/// Does not ask first, because everything can be undone.
pub(super) fn remove(ui: &mut Ui, count: usize) -> bool {
    ui.add_space(5.0);
    let hint = match count {
        0 => "Nothing uses it".to_string(),
        1 => "Also removes the node that uses it".into(),
        count => format!("Also removes the {count} nodes that use it"),
    };
    let button = egui::Button::new(widgets::label(icons::TRASH, ERROR, "Remove"));
    ui.add(button).on_hover_text(hint).clicked()
}

impl Page {
    /// The nodes about a variable or a function.
    pub(super) fn users(&self, name: &str, is_function: bool) -> Vec<u32> {
        let about = |node: &Node| match is_function {
            true => real_script::nodes::is_about_function(&node.kind),
            false => real_script::nodes::is_about_variable(&node.kind),
        };
        let nodes = self.graph.nodes.iter();
        let some = nodes.filter(|(_, node)| node.of == name && about(node));
        some.map(|(id, _)| *id).collect()
    }

    fn variable_settings(&mut self, ui: &mut Ui, index: usize) {
        let variable = self.graph.variables[index].clone();
        let id = ui.scope_id().with(("variable", index));
        caption(ui, "Name");
        if let Some(name) = name_field(ui, id, &variable.name) {
            let name = self.graph.free_name(&name, false);
            self.graph.rename(&variable.name, &name, false);
            self.chosen = Some((false, name));
            self.touch();
        }
        caption(ui, "Kind");
        let chosen = kind_field(ui, id.with("kind"), variable.kind.into(), &KINDS, 176.0);
        if let Some(kind) = chosen.and_then(Kind::of_script) {
            let one = &mut self.graph.variables[index];
            one.kind = kind;
            one.usual = usual_of(kind);
            one.shown &= shown_of(kind).is_some();
            self.touch();
        }
        let one = &mut self.graph.variables[index];
        if usual_of(one.kind).is_some() {
            caption(ui, "First value");
            let mut value = one.usual.clone().or(usual_of(one.kind));
            let changed = match &mut value {
                Some(Property::Number(number)) => {
                    let field = DragValue::new(number).speed(0.05).max_decimals(3);
                    ui.add_sized([90.0, 24.0], field).changed()
                }
                Some(Property::Text(text)) => {
                    let field = egui::TextEdit::singleline(text);
                    ui.add(field.desired_width(ui.available_width())).changed()
                }
                Some(Property::Bool(on)) => widgets::check(ui, on).changed(),
                Some(Property::Vector(place)) => {
                    let mut changed = false;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let axes = [&mut place.x, &mut place.y, &mut place.z];
                        for (axis, value) in axes.into_iter().enumerate() {
                            let field = DragValue::new(value).speed(0.05).max_decimals(3);
                            changed |= axis_field(ui, axis, 3, field);
                        }
                    });
                    changed
                }
                Some(Property::Object(_) | Property::Event(_)) | None => false,
            };
            if changed {
                one.usual = value;
                self.touch();
            }
        }
        let one = &mut self.graph.variables[index];
        if shown_of(one.kind).is_some() {
            ui.add_space(4.0);
            let mut shown = one.shown;
            let was_shown = shown;
            ui.horizontal(|ui| {
                widgets::check(ui, &mut shown);
                let words = "Show in the inspector";
                let label = egui::Label::new(words).sense(Sense::click());
                let hint = match one.kind {
                    real_script::nodes::Kind::Object => "Which object it is can be chosen there",
                    real_script::nodes::Kind::Event => "What it calls can be chosen there",
                    _ => "Every object can have its own first value there",
                };
                if ui.add(label).on_hover_text(hint).clicked() {
                    shown = !shown;
                }
            });
            one.shown = shown;
            let mut is_changed = shown != was_shown;
            if shown {
                caption(ui, "What it is for");
                let field = egui::TextEdit::singleline(&mut one.about);
                let field = field.desired_width(ui.available_width());
                let field = ui.add(field.hint_text("Shown as a tooltip"));
                is_changed |= field.changed();
            }
            if is_changed {
                self.touch();
            }
        }
        let users = self.users(&variable.name, false);
        if remove(ui, users.len()) {
            self.graph.remove(&users);
            self.graph.variables.remove(index);
            self.chosen = None;
            self.touch();
        }
    }

    fn function_settings(&mut self, ui: &mut Ui, index: usize) {
        let function = self.graph.functions[index].clone();
        let id = ui.scope_id().with(("function", index));
        caption(ui, "Name");
        if let Some(name) = name_field(ui, id, &function.name) {
            let name = self.graph.free_name(&name, true);
            self.graph.rename(&function.name, &name, true);
            self.chosen = Some((true, name));
            self.touch();
        }
        caption(ui, "Takes");
        for (number, (name, kind)) in function.takes.iter().enumerate() {
            let id = id.with(("takes", number));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let width = ui.available_width();
                ui.allocate_ui(vec2(width - 100.0, 24.0), |ui| {
                    if let Some(new) = name_field(ui, id, name) {
                        let taken = |name: &str| function.takes.iter().any(|one| one.0 == name);
                        if !taken(&new) {
                            self.graph.rename_parameter(&function.name, name, &new);
                            self.touch();
                        }
                    }
                });
                let chosen = kind_field(ui, id.with("kind"), (*kind).into(), &KINDS, 56.0);
                if let Some(kind) = chosen.and_then(Kind::of_script) {
                    self.graph.functions[index].takes[number].1 = kind;
                    self.touch();
                }
                if Tool::new(icons::X, "Take it away")
                    .color(WEAK)
                    .show(ui)
                    .clicked()
                {
                    self.graph.functions[index].takes.remove(number);
                    self.touch();
                }
            });
        }
        if ui
            .button(widgets::label(icons::PLUS, GOOD, "Add a value"))
            .clicked()
        {
            let mut names = (1..).map(|number| match number {
                1 => "value".to_string(),
                number => format!("value {number}"),
            });
            let name = names
                .find(|name| function.takes.iter().all(|one| one.0 != *name))
                .expect("numbers never run out");
            self.graph.functions[index]
                .takes
                .push((name, real_script::nodes::Kind::Number));
            self.touch();
        }
        ui.add_space(4.0);
        let mut gives = function.gives.is_some();
        ui.horizontal(|ui| {
            widgets::check(ui, &mut gives);
            let label = egui::Label::new("Gives something back").sense(Sense::click());
            let hint = "The node Give back says what it is";
            if ui.add(label).on_hover_text(hint).clicked() {
                gives = !gives;
            }
        });
        if gives != function.gives.is_some() {
            self.graph.functions[index].gives = gives.then_some(real_script::nodes::Kind::Number);
            self.touch();
        }
        if let Some(kind) = function.gives {
            let chosen = kind_field(ui, id.with("gives"), kind.into(), &KINDS, 176.0);
            if let Some(kind) = chosen.and_then(Kind::of_script) {
                self.graph.functions[index].gives = Some(kind);
                self.touch();
            }
        }
        ui.add_space(4.0);
        let users = self.users(&function.name, true);
        let begins = |id: &&u32| self.graph.nodes[id].kind == FUNCTION;
        let begin = users.iter().find(begins).copied();
        let words = match begin {
            Some(_) => "Show where it begins",
            None => "Add its beginning",
        };
        if ui
            .button(widgets::label(icons::CROSSHAIR, BLUE, words))
            .clicked()
        {
            let begin = begin.unwrap_or_else(|| self.begin_function(&function.name));
            self.selection = [begin].into();
            self.show_later(begin);
        }
        if remove(ui, users.len()) {
            self.graph.remove(&users);
            self.graph.functions.remove(index);
            self.chosen = None;
            self.touch();
        }
    }

    /// The node where a function begins, below everything else.
    fn begin_function(&mut self, name: &str) -> u32 {
        let nodes = self.graph.nodes.iter();
        let bottom = nodes.map(|(id, node)| {
            let height = self.shapes.get(id).map_or(60.0, |shape| shape.size.y);
            node.at.1 + height
        });
        let bottom = bottom.fold(f32::MIN, f32::max);
        let at = match self.graph.nodes.is_empty() {
            true => (0.0, 0.0),
            false => {
                let left = self.graph.nodes.values().map(|node| node.at.0);
                (left.fold(f32::MAX, f32::min), super::grid(bottom + 80.0))
            }
        };
        let node = Node {
            kind: FUNCTION.into(),
            of: name.into(),
            at,
            ..Node::default()
        };
        self.touch();
        self.graph.add(node)
    }

    /// The size of a new node is not known yet.
    fn show_later(&mut self, id: u32) {
        let at = self.graph.nodes[&id].at;
        self.pan = vec2(at.0 + 200.0, at.1 + 60.0);
        self.zoom = self.zoom.max(super::USUAL_ZOOM - 1);
    }
}

impl Page {
    /// The variables of a model.
    fn values_list(&mut self, ui: &mut Ui, workspace: &mut Workspace) {
        let add = "Add a variable, which every object with this model can set";
        if heading(ui, workspace, icons::ARCHIVE, LIME, "Variables", add) {
            let name = self.graph.free_name("variable", false);
            let first = real_script::nodes::Input::Number(1.0);
            self.graph.add_variable(&name, Kind::Number, &first);
            self.chosen = Some((false, name));
            self.touch();
            ui.data_mut(|data| data.insert_temp(new_name(), true));
        }
        for index in 0..self.graph.values.len() {
            let Some(variable) = self.graph.values.get(index).cloned() else {
                break;
            };
            let is_open = self.chosen == Some((false, variable.name.clone()));
            let look = Look {
                icon: icon_of_kind(variable.kind.into()),
                color: color_of(variable.kind.into()),
                name: &variable.name,
                more: &super::values::in_words(&variable),
                is_open,
                is_shown: variable.shown,
            };
            let (answer, rect) = row(ui, &look);
            workspace
                .spots
                .push((format!("variable {}", variable.name), rect));
            match answer {
                Row::Clicked if is_open => self.chosen = None,
                Row::Clicked => self.chosen = Some((false, variable.name.clone())),
                Row::Dragged => {
                    let payload = DraggedVariable(variable.name.clone());
                    egui::DragAndDrop::set_payload(ui.ctx(), payload);
                }
                Row::Nothing => {}
            }
            if is_open {
                details(ui, |ui| self.value_settings(ui, index, workspace));
            }
        }
        if self.graph.values.is_empty() {
            let words = "Sizes, colors and more that every object with this model can set";
            empty(ui, words);
        }
        ui.add_space(12.0);
    }
}

impl Nodes {
    pub(super) fn side(&mut self, ui: &mut Ui, rect: Rect, file: &str, workspace: &mut Workspace) {
        ui.painter().rect_filled(rect, 0.0, BACKGROUND);
        ui.painter().vline(
            rect.right() + 0.5,
            rect.y_range(),
            egui::Stroke::new(1.0, GAPS),
        );
        // What they hold in the running game.
        let mut now: BTreeMap<String, String> = BTreeMap::new();
        if let (Some(play), Some(object)) = (&workspace.play, self.watched) {
            let world = &play.live.app.world;
            for (name, value) in variables_of(world, object, file).unwrap_or_default() {
                now.insert(name, write_value(world, &value));
            }
        }
        let page = self.pages.get_mut(file).expect("it is open");
        let builder = egui::UiBuilder::new()
            .max_rect(rect)
            .id_salt(("side", file));
        let mut side = ui.new_child(builder);
        side.set_clip_rect(rect.intersect(ui.clip_rect()));
        let ui = &mut side;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.set_width(rect.width());
                ui.spacing_mut().item_spacing.y = 0.0;
                if page.graph.language == Language::Model {
                    page.values_list(ui, workspace);
                    return;
                }
                let add = "Add a variable, which keeps a value for its object";
                if heading(ui, workspace, icons::ARCHIVE, LIME, "Variables", add) {
                    let name = page.graph.free_name("variable", false);
                    let mut variable =
                        Variable::new(name.clone(), real_script::nodes::Kind::Number);
                    variable.shown = true;
                    page.graph.variables.push(variable);
                    page.chosen = Some((false, name));
                    page.touch();
                    ui.data_mut(|data| data.insert_temp(new_name(), true));
                }
                for index in 0..page.graph.variables.len() {
                    let Some(variable) = page.graph.variables.get(index).cloned() else {
                        break;
                    };
                    let is_open = page.chosen == Some((false, variable.name.clone()));
                    let first = variable.usual.clone().map(|value| match value {
                        Property::Text(text) => text,
                        Property::Bool(true) => "yes".into(),
                        Property::Bool(false) => "no".into(),
                        Property::Number(value) => format!("{}", (value * 1000.0).round() / 1000.0),
                        Property::Vector(at) => format!("{}, {}, {}", at.x, at.y, at.z),
                        Property::Object(_) | Property::Event(_) => String::new(),
                    });
                    let first = first.unwrap_or_default();
                    let more = now.get(&variable.name).unwrap_or(&first);
                    let look = Look {
                        icon: icon_of_kind(variable.kind.into()),
                        color: color_of(variable.kind.into()),
                        name: &variable.name,
                        more,
                        is_open,
                        is_shown: variable.shown,
                    };
                    let (answer, rect) = row(ui, &look);
                    workspace
                        .spots
                        .push((format!("variable {}", variable.name), rect));
                    match answer {
                        Row::Clicked if is_open => page.chosen = None,
                        Row::Clicked => page.chosen = Some((false, variable.name.clone())),
                        Row::Dragged => {
                            let payload = DraggedVariable(variable.name.clone());
                            egui::DragAndDrop::set_payload(ui.ctx(), payload);
                        }
                        Row::Nothing => {}
                    }
                    if is_open {
                        details(ui, |ui| page.variable_settings(ui, index));
                    }
                }
                if page.graph.variables.is_empty() {
                    empty(ui, "Numbers, texts and more that this script remembers");
                }
                ui.add_space(8.0);
                let add = "Add a function, which other scripts can call too";
                if heading(ui, workspace, icons::FUNCTION, PURPLE, "Functions", add) {
                    let name = page.graph.free_name("function", true);
                    page.graph.functions.push(Function {
                        name: name.clone(),
                        ..Function::default()
                    });
                    let begin = page.begin_function(&name);
                    page.selection = [begin].into();
                    page.show_later(begin);
                    page.chosen = Some((true, name));
                    page.touch();
                    ui.data_mut(|data| data.insert_temp(new_name(), true));
                }
                for index in 0..page.graph.functions.len() {
                    let Some(function) = page.graph.functions.get(index).cloned() else {
                        break;
                    };
                    let is_open = page.chosen == Some((true, function.name.clone()));
                    let more = match function.takes.len() {
                        0 => String::new(),
                        1 => "1 value".into(),
                        count => format!("{count} values"),
                    };
                    let look = Look {
                        icon: icons::FUNCTION,
                        color: PURPLE,
                        name: &function.name,
                        more: &more,
                        is_open,
                        is_shown: false,
                    };
                    let (answer, rect) = row(ui, &look);
                    workspace
                        .spots
                        .push((format!("function {}", function.name), rect));
                    match answer {
                        Row::Clicked if is_open => page.chosen = None,
                        Row::Clicked => page.chosen = Some((true, function.name.clone())),
                        Row::Dragged => {
                            let payload = DraggedFunction(function.name.clone());
                            egui::DragAndDrop::set_payload(ui.ctx(), payload);
                        }
                        Row::Nothing => {}
                    }
                    if is_open {
                        details(ui, |ui| page.function_settings(ui, index));
                    }
                }
                if page.graph.functions.is_empty() {
                    empty(ui, "Parts that are used in several places");
                }
                ui.add_space(12.0);
            });
    }
}

/// A function that is dragged onto the graph, to call it there.
pub struct DraggedFunction(pub String);

/// Returns whether a click wants another one.
fn heading(
    ui: &mut Ui,
    workspace: &mut Workspace,
    icon: &str,
    color: Color32,
    text: &str,
    add: &str,
) -> bool {
    let size = vec2(ui.available_width(), 32.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let left = rect.left_center();
    let painter = ui.painter();
    painter.text(
        left + vec2(22.0, 0.0),
        Align2::CENTER_CENTER,
        icon,
        solid(16.0),
        color,
    );
    painter.text(
        left + vec2(37.0, 0.0),
        Align2::LEFT_CENTER,
        text,
        medium(BODY),
        TEXT,
    );
    let place = Rect::from_center_size(rect.right_center() - vec2(22.0, 0.0), vec2(26.0, 26.0));
    let mut clicked = false;
    ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| {
        clicked = Tool::new(icons::PLUS, add).color(GOOD).show(ui).clicked();
    });
    workspace
        .spots
        .push((format!("add to {}", text.to_lowercase()), place));
    clicked
}

fn details(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    let frame = egui::Frame::new().inner_margin(egui::Margin {
        left: 18,
        right: 16,
        top: 2,
        bottom: 10,
    });
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 4.0;
        wells(ui);
        content(ui);
    });
}

fn empty(ui: &mut Ui, words: &str) {
    let frame = egui::Frame::new().inner_margin(egui::Margin {
        left: 18,
        right: 16,
        top: 0,
        bottom: 4,
    });
    frame.show(ui, |ui| {
        ui.label(egui::RichText::new(words).size(SMALL).color(FAINT));
    });
}
