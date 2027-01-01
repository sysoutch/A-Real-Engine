//! The variables of a model, in the list beside its graph. Every object that
//! shows the model can give them other values.

use egui::{DragValue, Sense, Ui};
use real_engine::prelude::Vec3;
use real_geometry::{Names, Property, Variable};

use super::language::Kind;
use super::model::rounded;
use super::side::{caption, kind_field, name_field, remove};
use super::Page;
use crate::fields::color_field;
use crate::icons;
use crate::inspector::{self, axis_field};
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::{file_label, Workspace};

/// Shapes and points only come from nodes.
const KINDS: [Kind; 5] = [
    Kind::Number,
    Kind::Text,
    Kind::Flag,
    Kind::Place,
    Kind::Curve,
];
const PLACES: usize = 8;
/// A curve needs a start and an end.
const FEWEST_PLACES: usize = 2;

/// The first value in a few letters.
pub fn in_words(variable: &Variable) -> String {
    match &variable.usual {
        Some(Property::Number(value)) => rounded(*value),
        Some(Property::Text(text)) if text.contains('/') => file_label(text),
        Some(Property::Text(text)) => text.clone(),
        Some(Property::Bool(true)) => "yes".into(),
        Some(Property::Bool(false)) => "no".into(),
        Some(Property::Vector(at)) => {
            let parts = at.to_array().map(|part| rounded(part.into()));
            parts.join(", ")
        }
        Some(Property::Curve(curve)) => match curve.points.len() {
            1 => "1 place".into(),
            count => format!("{count} places"),
        },
        None => String::new(),
    }
}

fn place(ui: &mut Ui, at: &mut Vec3) -> bool {
    ui.spacing_mut().item_spacing.x = 4.0;
    let mut changed = false;
    for (axis, value) in at.as_mut().iter_mut().enumerate() {
        let field = DragValue::new(value).speed(0.05).max_decimals(3);
        changed |= axis_field(ui, axis, 3, field);
    }
    changed
}

fn places(ui: &mut Ui, curve: &mut real_geometry::Curve) -> bool {
    let mut changed = false;
    let mut gone = None;
    let can_go = curve.points.len() > FEWEST_PLACES;
    let row = ui.spacing().interact_size.y;
    let height = (row + ui.spacing().item_spacing.y) * PLACES as f32;
    let area = egui::ScrollArea::vertical().max_height(height);
    area.auto_shrink([false, true])
        .show_rows(ui, row, curve.points.len(), |ui, rows| {
            for index in rows {
                ui.push_id(index, |ui| {
                    let right = egui::Layout::right_to_left(egui::Align::Center);
                    let size = egui::vec2(ui.available_width(), row);
                    ui.allocate_ui_with_layout(size, right, |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let hint = match can_go {
                            true => "Remove this place",
                            false => "A curve needs two places",
                        };
                        let button = Tool::new(icons::X, hint).color(WEAK).slim();
                        if button.enabled(can_go).show(ui).clicked() {
                            gone = Some(index);
                        }
                        let left = egui::Layout::left_to_right(egui::Align::Center);
                        ui.with_layout(left, |ui| changed |= place(ui, &mut curve.points[index]));
                    });
                });
            }
        });
    if let Some(index) = gone {
        curve.points.remove(index);
        changed = true;
    }
    ui.horizontal(|ui| {
        let add = egui::Button::new(widgets::label(icons::PLUS, GOOD, "Add a place"));
        if ui.add(add).clicked() {
            let next = match curve.points[..] {
                [] => Vec3::ZERO,
                [only] => only + Vec3::X,
                [.., before, last] => last + (last - before),
            };
            curve.points.push(next);
            changed = true;
        }
        let around = Tool::new(icons::POLYGON, "Lead back to the start");
        if around.on(curve.closed).show(ui).clicked() {
            curve.closed = !curve.closed;
            changed = true;
        }
    });
    changed
}

impl Page {
    /// The name, kind and first value of a variable of a model.
    pub(super) fn value_settings(&mut self, ui: &mut Ui, index: usize, workspace: &Workspace) {
        let variable = self.graph.values[index].clone();
        let id = ui.scope_id().with(("variable", index));
        caption(ui, "Name");
        if let Some(name) = name_field(ui, id, &variable.name) {
            let name = self.graph.free_name(&name, false);
            self.graph.rename(&variable.name, &name, false);
            self.chosen = Some((false, name));
            self.touch();
        }
        caption(ui, "Kind");
        if let Some(kind) = kind_field(ui, id.with("kind"), variable.kind.into(), &KINDS, 176.0) {
            let one = &mut self.graph.values[index];
            if let Some(kind) = kind.of_model() {
                one.kind = kind;
                one.usual = Property::usual_of(kind);
                self.touch();
            }
        }
        caption(ui, "First value");
        let one = &self.graph.values[index];
        let before = one.usual.clone().or_else(|| Property::usual_of(one.kind));
        let mut value = before.clone();
        match &mut value {
            Some(Property::Number(number)) => {
                let field = DragValue::new(number).speed(0.05).max_decimals(3);
                ui.add_sized([90.0, 24.0], field);
            }
            Some(Property::Bool(on)) => {
                widgets::check(ui, on);
            }
            Some(Property::Vector(at)) => {
                ui.horizontal(|ui| place(ui, at));
            }
            Some(Property::Curve(curve)) => {
                places(ui, curve);
            }
            // What a text means depends on where it goes.
            Some(Property::Text(text)) => match self.graph.model().names_of(&variable.name) {
                Names::Color => {
                    ui.horizontal(|ui| color_field(ui, text));
                }
                Names::Material => {
                    let all = &workspace.names.materials;
                    inspector::pick_name(ui, "first material", all, text);
                }
                Names::Choices(all) => {
                    inspector::pick_name(ui, "first choice", &all, text);
                }
                Names::None => {
                    let field = egui::TextEdit::singleline(text);
                    ui.add(field.desired_width(ui.available_width()));
                }
            },
            None => {}
        }
        if value != before {
            self.graph.values[index].usual = value;
            self.touch();
        }
        ui.add_space(4.0);
        let one = &mut self.graph.values[index];
        let mut is_changed = false;
        ui.horizontal(|ui| {
            let was = one.shown;
            widgets::check(ui, &mut one.shown);
            let label = egui::Label::new("Show in the inspector").sense(Sense::click());
            let hint = "Every object can have its own value there";
            if ui.add(label).on_hover_text(hint).clicked() {
                one.shown = !one.shown;
            }
            is_changed = one.shown != was;
        });
        if one.shown {
            caption(ui, "What it is for");
            let field = egui::TextEdit::singleline(&mut one.about);
            let field = field.desired_width(ui.available_width());
            is_changed |= ui.add(field.hint_text("Shown as a tooltip")).changed();
        }
        if is_changed {
            self.touch();
        }
        let users = self.users(&variable.name, false);
        if remove(ui, users.len()) {
            self.graph.remove(&users);
            self.graph.values.remove(index);
            self.chosen = None;
            self.touch();
        }
    }
}
