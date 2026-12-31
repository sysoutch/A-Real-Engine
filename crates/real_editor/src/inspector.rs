//! Shows and changes the components of an entity, and materials.

mod environment;
mod material;
mod pick;

pub use environment::{day_times, environment};
pub use material::{material, texture_field};
pub use pick::{pick_font, ICON_BUTTON};
use pick::{pick_icon, pick_name};

use egui::{Color32, DragValue, Ui};
use real_engine::prelude::*;
use real_props::{Figure, FigureKind, Prop, PropKind};
use real_scene::{Choices, Hint, RawValue, Registry, Value};

use crate::icons;
use crate::theme::*;
use crate::widgets;

/// Names that fields can refer to.
#[derive(Default)]
pub struct Names {
    pub meshes: Vec<String>,
    pub materials: Vec<String>,
    pub images: Vec<String>,
    pub sounds: Vec<String>,
    pub fonts: Vec<String>,
    pub grounds: Vec<String>,
    pub tilemaps: Vec<String>,
    pub geometry: Vec<String>,
    /// The first one is empty, for none.
    pub animations: Vec<String>,
}

/// Rotations are shown as angles. The same rotation has many angles, so the
/// ones being edited are kept until something else changes the rotation.
#[derive(Default)]
pub struct Angles {
    field: String,
    rotation: Quat,
    degrees: Vec3,
}

pub struct Fields<'a> {
    pub registry: &'a Registry,
    pub names: &'a Names,
    pub angles: &'a mut Angles,
    /// Tells the same field of different entities apart.
    pub owner: u64,
}

/// Things and figures from numbers, whose fields mean something else for each
/// kind.
#[derive(Clone, Copy)]
enum Made {
    Prop(PropKind),
    Figure(FigureKind),
}

impl Made {
    fn of(component: &str, fields: &[(&'static str, Value)]) -> Option<Self> {
        let kind = |all: &str| {
            fields
                .iter()
                .find_map(|(name, value)| match value {
                    Value::Enum { choice, .. } if *name == "kind" => Some(choice.to_string()),
                    _ => None,
                })
                .filter(|_| component == all)
        };
        if let Some(kind) = kind("Prop") {
            let mut all = PropKind::ALL.into_iter();
            return all.find(|one| format!("{one:?}") == kind).map(Self::Prop);
        }
        let kind = kind("Figure")?;
        let mut all = FigureKind::ALL.into_iter();
        all.find(|one| format!("{one:?}") == kind).map(Self::Figure)
    }

    fn label(self, field: &str) -> Option<&'static str> {
        match self {
            Self::Prop(kind) => Prop::label(kind, field),
            Self::Figure(kind) => Figure::label(kind, field),
        }
    }

    fn range(self, field: &str) -> Option<[u32; 2]> {
        match self {
            Self::Prop(kind) => Prop::range(kind, field),
            Self::Figure(_) => None,
        }
    }
}

/// Another kind of thing starts with the usual numbers of that kind: a barrel
/// with those of a crate would not look like one.
pub fn of_new_kind(component: &str, before: &RawValue, after: &RawValue) -> Option<Box<RawValue>> {
    let made = match component {
        "Prop" => {
            let [before, after] = [before, after].map(|text| text.into_rust::<Prop>().ok());
            let (before, after) = (before?, after?);
            let made = match before.kind == after.kind {
                false => Prop::of(after.kind),
                // Another topping or body starts with its own color.
                true if before.top != after.top => after.topped(after.top),
                true if before.body != after.body => after.bodied(after.body),
                true => return None,
            };
            RawValue::from_rust(&made)
        }
        "Figure" => {
            let [before, after] = [before, after].map(|text| text.into_rust::<Figure>().ok());
            let kind = after?.kind;
            (before?.kind != kind).then(|| RawValue::from_rust(&Figure::of(kind)))?
        }
        _ => return None,
    };
    made.ok()
}

/// "fov_y" and "RigidBody" become "Fov y" and "Rigid body".
pub fn readable(name: &str) -> String {
    let mut text = String::new();
    for (index, letter) in name.chars().enumerate() {
        if letter == '_' {
            text.push(' ');
        } else if index == 0 {
            text.extend(letter.to_uppercase());
        } else if letter.is_uppercase() {
            if !text.ends_with(|last: char| last.is_ascii_digit() || last == ' ') {
                text.push(' ');
            }
            text.extend(letter.to_lowercase());
        } else {
            text.push(letter);
        }
    }
    // The parts of a game's interface.
    match text.strip_prefix("Ui ") {
        Some(rest) => format!("UI {rest}"),
        None => text,
    }
}

fn is_simple(value: &Value) -> bool {
    match value {
        Value::Struct(..) | Value::Map(_) => false,
        Value::List(items) => items.is_empty(),
        Value::Tuple(name, items) => !name.is_empty() || items.iter().all(is_simple),
        Value::Some(value) => is_simple(value),
        Value::Enum { data, .. } => matches!(**data, Value::Unit),
        _ => true,
    }
}

impl Fields<'_> {
    /// Shows all fields of a component. Returns whether something changed.
    pub fn component(
        &mut self,
        ui: &mut Ui,
        name: &str,
        value: &mut Value,
        choices: &Choices,
    ) -> bool {
        match value {
            Value::Struct(_, fields) => self.fields(ui, name, fields, choices),
            _ => self.value(ui, name, value, choices),
        }
    }

    fn fields(
        &mut self,
        ui: &mut Ui,
        path: &str,
        fields: &mut [(&'static str, Value)],
        choices: &Choices,
    ) -> bool {
        let mut changed = false;
        let made = Made::of(path, fields);
        for (name, value) in fields {
            let path = format!("{path}.{name}");
            let Some(made) = made else {
                changed |= self.labelled(ui, &readable(name), &path, value, choices);
                continue;
            };
            let Some(label) = made.label(name) else {
                continue;
            };
            match (made.range(name), value) {
                (Some([low, high]), Value::Integer(number)) => {
                    ui.horizontal(|ui| {
                        self.label(ui, label);
                        let mut shown = (*number).clamp(0, 60) as u32;
                        // Numbers from a file or a script can be outside.
                        let slider =
                            slider(&mut shown, low..=high).clamping(egui::SliderClamping::Edits);
                        if ui.add(slider).changed() {
                            *number = shown.into();
                            changed = true;
                        }
                    });
                }
                (_, value) => changed |= self.labelled(ui, label, &path, value, choices),
            }
        }
        changed
    }

    fn labelled(
        &mut self,
        ui: &mut Ui,
        label: &str,
        path: &str,
        value: &mut Value,
        choices: &Choices,
    ) -> bool {
        if let (Some(Hint::Numbers(most)), Value::List(items)) =
            (self.registry.hint_for(path), &mut *value)
        {
            return ui
                .vertical(|ui| {
                    ui.label(label);
                    numbers_field(ui, items, most)
                })
                .inner;
        }
        if is_simple(value) || matches!(value, Value::Enum { .. }) {
            let mut changed = ui
                .horizontal(|ui| {
                    self.label(ui, label);
                    self.simple(ui, path, value, choices)
                })
                .inner;
            // The data of a choice goes below it.
            if let Value::Enum { data, .. } = value {
                if !matches!(**data, Value::Unit | Value::Default) {
                    ui.indent(path, |ui| changed |= self.data(ui, path, data, choices));
                }
            }
            return changed;
        }
        egui::CollapsingHeader::new(label)
            .id_salt((self.owner, path))
            .show(ui, |ui| self.data(ui, path, value, choices))
            .body_returned
            .unwrap_or(false)
    }

    fn label(&self, ui: &mut Ui, label: &str) {
        let width = label_width(ui);
        let size = egui::vec2(width, ui.spacing().interact_size.y);
        ui.allocate_ui_with_layout(
            size,
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(width);
                ui.add(egui::Label::new(label).truncate());
            },
        );
        let room = ui.available_width();
        fit_sliders(ui, room);
    }

    /// Several rows.
    fn data(&mut self, ui: &mut Ui, path: &str, value: &mut Value, choices: &Choices) -> bool {
        match value {
            Value::Struct(_, fields) => self.fields(ui, path, fields, choices),
            Value::Some(inner) => {
                let mut on = true;
                let toggled = ui
                    .horizontal(|ui| {
                        let toggled = widgets::check(ui, &mut on).changed();
                        ui.label("In use");
                        toggled
                    })
                    .inner;
                let changed = self.data(ui, path, inner, choices);
                if toggled {
                    *value = Value::None;
                }
                toggled || changed
            }
            Value::List(items) => {
                let mut changed = false;
                let mut gone = None;
                let path = format!("{path}.*");
                for (index, item) in items.iter_mut().enumerate() {
                    ui.push_id(index, |ui| {
                        ui.horizontal(|ui| {
                            if ui.small_button(icons::X).on_hover_text("Remove").clicked() {
                                gone = Some(index);
                            }
                            ui.vertical(|ui| changed |= self.value(ui, &path, item, choices));
                        });
                    });
                }
                if let Some(index) = gone {
                    items.remove(index);
                    changed = true;
                }
                changed | self.add_item(ui, items)
            }
            Value::Tuple("", items) => {
                let mut changed = false;
                for (index, item) in items.iter_mut().enumerate() {
                    let path = format!("{path}.{index}");
                    changed |= self.value(ui, &path, item, choices);
                }
                changed
            }
            _ => self.value(ui, path, value, choices),
        }
    }

    fn add_item(&self, ui: &mut Ui, items: &mut Vec<Value>) -> bool {
        let add = ui
            .button(widgets::label(icons::PLUS_CIRCLE, GOOD, "Add"))
            .clicked();
        if add {
            // A copy of the last item is a better start than an empty one.
            items.push(items.last().cloned().unwrap_or(Value::Default));
        }
        add
    }

    fn value(&mut self, ui: &mut Ui, path: &str, value: &mut Value, choices: &Choices) -> bool {
        if is_simple(value) {
            ui.horizontal(|ui| self.simple(ui, path, value, choices))
                .inner
        } else {
            match value {
                Value::Enum { .. } => {
                    let mut changed = ui
                        .horizontal(|ui| self.simple(ui, path, value, choices))
                        .inner;
                    if let Value::Enum { data, .. } = value {
                        changed |= self.data(ui, path, data, choices);
                    }
                    changed
                }
                _ => self.data(ui, path, value, choices),
            }
        }
    }

    /// Something that fits in one row.
    fn simple(&mut self, ui: &mut Ui, path: &str, value: &mut Value, choices: &Choices) -> bool {
        let hint = self.registry.hint_for(path);
        match value {
            Value::Bool(on) => widgets::check(ui, on).changed(),
            Value::Integer(number) => {
                let mut shown = (*number).clamp(i64::MIN as i128, i64::MAX as i128) as i64;
                let changed = self::number(ui, DragValue::new(&mut shown).speed(0.1));
                if changed {
                    *number = shown as i128;
                }
                changed
            }
            Value::Number(number) => number_field(ui, number, hint),
            Value::Text(text) => match self.known_names(hint) {
                Some(names) => pick_name(ui, path, names, text),
                None if hint == Some(Hint::Icon) => pick_icon(ui, (self.owner, path), text),
                None if hint == Some(Hint::Paragraph) => {
                    let field = egui::TextEdit::multiline(text)
                        .desired_rows(2)
                        .desired_width(ui.available_width());
                    ui.add(field).changed()
                }
                None => {
                    let field = egui::TextEdit::singleline(text);
                    ui.add(field.desired_width(f32::INFINITY)).changed()
                }
            },
            Value::None => {
                let mut on = false;
                let mut changed = widgets::check(ui, &mut on).changed();
                if changed {
                    // A name must exist, so start with a real one.
                    let first = self.known_names(hint).and_then(|names| names.first());
                    *value = match (self.known_names(hint), first) {
                        (Some(_), None) => {
                            changed = false;
                            Value::None
                        }
                        (_, Some(first)) => Value::Some(Box::new(Value::Text(first.clone()))),
                        (None, _) => Value::Some(Box::new(Value::Default)),
                    };
                }
                if self.known_names(hint).is_some_and(<[String]>::is_empty) {
                    ui.weak("nothing to choose from yet");
                }
                changed
            }
            Value::Some(inner) => {
                let mut on = true;
                let toggled = widgets::check(ui, &mut on).changed();
                let changed = self.simple(ui, path, inner, choices);
                if toggled {
                    *value = Value::None;
                }
                toggled || changed
            }
            Value::List(items) => {
                ui.weak("empty");
                self.add_item(ui, items)
            }
            Value::Tuple("Quat", parts) => self.rotation(ui, path, parts),
            Value::Tuple(_, parts) if hint == Some(Hint::Color) => color_field(ui, parts),
            Value::Tuple(name, parts) => {
                let named = !name.is_empty();
                let count = parts.len();
                let mut changed = false;
                for (index, part) in parts.iter_mut().enumerate() {
                    if named {
                        changed |= match part {
                            Value::Number(number) => {
                                let mut shown = *number as f32;
                                let speed = speed_of(*number);
                                let field = DragValue::new(&mut shown).speed(speed).max_decimals(3);
                                let changed = axis_field(ui, index, count, field);
                                if changed {
                                    *number = shown.into();
                                }
                                changed
                            }
                            other => self.simple(ui, path, other, choices),
                        };
                    } else {
                        changed |= self.simple(ui, &format!("{path}.{index}"), part, choices);
                    }
                }
                changed
            }
            Value::Enum { name, choice, data } => {
                let mut picked = *choice;
                widgets::combo((self.owner, path, "choice"))
                    .selected_text(readable(choice))
                    .show_ui(ui, |ui| {
                        for option in choices.get(name).copied().unwrap_or_default() {
                            ui.selectable_value(&mut picked, option, readable(option));
                        }
                    });
                let changed = picked != *choice;
                if changed {
                    *choice = picked;
                    **data = Value::Default;
                }
                changed
            }
            Value::Default | Value::Unit | Value::Struct(..) | Value::Map(_) => {
                ui.weak("–");
                false
            }
        }
    }

    fn known_names(&self, hint: Option<Hint>) -> Option<&[String]> {
        match hint? {
            Hint::Mesh => Some(&self.names.meshes),
            Hint::Material => Some(&self.names.materials),
            Hint::Image => Some(&self.names.images),
            Hint::Sound => Some(&self.names.sounds),
            Hint::Font => Some(&self.names.fonts),
            Hint::Terrain => Some(&self.names.grounds),
            Hint::Tilemap => Some(&self.names.tilemaps),
            Hint::Geometry => Some(&self.names.geometry),
            Hint::Animation => Some(&self.names.animations),
            _ => None,
        }
    }

    fn rotation(&mut self, ui: &mut Ui, path: &str, parts: &mut [Value]) -> bool {
        let part = |index: usize| match parts.get(index) {
            Some(Value::Number(number)) => *number as f32,
            _ => 0.0,
        };
        let rotation = Quat::from_xyzw(part(0), part(1), part(2), part(3));
        let field = format!("{}{path}", self.owner);
        if self.angles.field != field || self.angles.rotation != rotation {
            let (y, x, z) = rotation.to_euler(EulerRot::YXZ);
            // Rounding hides noise such as 89.99999, and adding zero turns -0 into 0.
            let shown = |angle: f32| (angle.to_degrees() * 1000.0).round() / 1000.0 + 0.0;
            *self.angles = Angles {
                field,
                rotation,
                degrees: Vec3::new(shown(x), shown(y), shown(z)),
            };
        }
        let mut changed = false;
        for (index, angle) in self.angles.degrees.as_mut().iter_mut().enumerate() {
            let field = DragValue::new(angle).speed(0.5).max_decimals(2).suffix("°");
            changed |= axis_field(ui, index, 3, field);
        }
        if changed {
            let angles = self.angles.degrees * std::f32::consts::PI / 180.0;
            let new = Quat::from_euler(EulerRot::YXZ, angles.y, angles.x, angles.z);
            self.angles.rotation = new;
            for (part, number) in parts.iter_mut().zip(new.to_array()) {
                *part = Value::Number(number.into());
            }
        }
        changed
    }
}

pub const AXES: [(&str, Color32); 4] = [
    ("X", Color32::from_rgb(240, 92, 92)),
    ("Y", Color32::from_rgb(126, 208, 90)),
    ("Z", Color32::from_rgb(92, 150, 255)),
    ("W", GRAY),
];

/// Room that a field needs beside its digits for the letter of its axis.
const ROOM_FOR_AXIS: f32 = 58.0;

/// Shows which axis a field is about: a veil in its color, and its letter where
/// there is room for it.
pub fn name_axis(ui: &Ui, rect: egui::Rect, name: &str, color: Color32, zoom: f32) {
    let painter = ui.painter();
    painter.rect_filled(rect, CORNER, color.gamma_multiply(0.16));
    if rect.width() >= ROOM_FOR_AXIS * zoom {
        painter.text(
            rect.left_center() + egui::vec2(5.0, 0.0) * zoom,
            egui::Align2::LEFT_CENTER,
            name,
            egui::FontId::proportional(10.0 * zoom),
            color,
        );
    }
}

/// One of `count` numbers that share a row, with the color of its axis.
pub fn axis_field(ui: &mut Ui, index: usize, count: usize, field: DragValue) -> bool {
    let gap = ui.spacing().item_spacing.x;
    let left = count.saturating_sub(index).max(1) as f32;
    let width = ((ui.available_width() - gap * (left - 1.0)) / left).clamp(26.0, 130.0);
    let height = ui.spacing().interact_size.y;
    let (name, color) = AXES[index.min(3)];
    let response = ui
        .scope(|ui| {
            // Room for as many digits as possible.
            ui.spacing_mut().button_padding.x = 3.0;
            // Or it stays wider than its part of the row, which pushes the last
            // of four over the edge, and all rows below with it.
            ui.spacing_mut().interact_size.x = width;
            ui.style_mut().drag_value_text_style = egui::TextStyle::Name("small number".into());
            ui.add_sized([width, height], field)
        })
        .inner;
    name_axis(ui, response.rect, name, color, 1.0);
    let changed = response.changed();
    response.on_hover_text(name);
    changed
}

/// A single number. All are equally wide.
pub fn number(ui: &mut Ui, field: DragValue) -> bool {
    let size = [
        ui.available_width().clamp(40.0, 84.0),
        ui.spacing().interact_size.y,
    ];
    ui.add_sized(size, field).changed()
}

/// How wide the names of settings are.
fn label_width(ui: &Ui) -> f32 {
    (ui.available_width() * 0.43).clamp(60.0, 170.0)
}

/// How wide sliders can be with a number beside them.
fn fit_sliders(ui: &mut Ui, room: f32) {
    let number = 58.0;
    let gap = ui.spacing().item_spacing.x;
    ui.spacing_mut().slider_width = (room - number - gap).clamp(40.0, 220.0);
}

/// The name of a setting in a [`grid`]. What does not fit ends in "…".
pub fn name(ui: &mut Ui, text: impl Into<egui::WidgetText>) -> egui::Response {
    let width: f32 = ui.data(|data| data.get_temp(egui::Id::unique(LABELS)).unwrap_or(120.0));
    let size = egui::vec2(width, ui.spacing().interact_size.y);
    let row = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(size, row, |ui| {
        ui.set_min_width(width);
        ui.add(egui::Label::new(text).truncate())
    })
    .inner
}

const LABELS: &str = "width of labels";

/// Settings in two columns, as wide as those of components.
pub fn grid(ui: &mut Ui, id: &str, content: impl FnOnce(&mut Ui)) {
    let label = label_width(ui);
    let spacing = egui::vec2(8.0, 6.0);
    let room = ui.available_width() - label - spacing.x;
    fit_sliders(ui, room);
    ui.data_mut(|data| data.insert_temp(egui::Id::unique(LABELS), label));
    egui::Grid::new(id)
        .num_columns(2)
        .min_col_width(label)
        .spacing(spacing)
        .show(ui, content);
}

fn speed_of(number: f64) -> f64 {
    (number.abs() * 0.01).clamp(0.01, 10.0)
}

/// Buttons for the numbers from 1 to `most`, on for those in the list.
fn numbers_field(ui: &mut Ui, items: &mut Vec<Value>, most: u32) -> bool {
    const PER_ROW: u32 = 8;
    const GAP: f32 = 2.0;
    let mut changed = false;
    let room = ui.available_width() - GAP * (PER_ROW - 1) as f32;
    let size = egui::vec2((room / PER_ROW as f32).clamp(14.0, 26.0), 22.0);
    ui.spacing_mut().button_padding.x = 1.0;
    egui::Grid::new("numbers")
        .spacing([GAP, GAP])
        .min_col_width(0.0)
        .show(ui, |ui| {
            for number in 1..=most {
                let this = Value::Integer(number.into());
                let on = items.contains(&this);
                let text = egui::RichText::new(number.to_string()).size(11.0);
                let button = egui::Button::selectable(on, text).frame_when_inactive(true);
                if ui.add_sized(size, button).clicked() {
                    match on {
                        true => items.retain(|item| *item != this),
                        false => items.push(this),
                    }
                    items.sort_by_key(|item| match item {
                        Value::Integer(number) => *number,
                        _ => 0,
                    });
                    changed = true;
                }
                if number % PER_ROW == 0 {
                    ui.end_row();
                }
            }
        });
    changed
}

fn number_field(ui: &mut Ui, number: &mut f64, hint: Option<Hint>) -> bool {
    match hint {
        Some(Hint::Range(low, high)) => {
            let mut shown = *number as f32;
            let changed = ui
                .add(slider(&mut shown, low..=high).max_decimals(2))
                .changed();
            if changed {
                *number = shown.into();
            }
            changed
        }
        Some(Hint::Angle) => {
            let mut shown = (*number as f32).to_degrees();
            let field = DragValue::new(&mut shown).speed(0.5).max_decimals(1);
            let changed = self::number(ui, field.suffix("°"));
            if changed {
                *number = shown.to_radians().into();
            }
            changed
        }
        _ => {
            // Large numbers change faster than small ones.
            let speed = speed_of(*number);
            let mut shown = *number as f32;
            let field = DragValue::new(&mut shown).speed(speed).max_decimals(3);
            let changed = self::number(ui, field);
            if changed {
                *number = shown.into();
            }
            changed
        }
    }
}

fn color_field(ui: &mut Ui, parts: &mut [Value]) -> bool {
    let read = |index: usize| match parts.get(index) {
        Some(Value::Number(number)) => *number as f32,
        _ => 1.0,
    };
    let mut color = [read(0), read(1), read(2), read(3)];
    let changed = if parts.len() == 4 {
        ui.color_edit_button_rgba_unmultiplied(&mut color).changed()
    } else {
        let mut plain = [color[0], color[1], color[2]];
        let changed = ui.color_edit_button_rgb(&mut plain).changed();
        color[..3].copy_from_slice(&plain);
        changed
    };
    if changed {
        for (part, number) in parts.iter_mut().zip(color) {
            *part = Value::Number(number.into());
        }
    }
    changed
}

/// Settings that are sliders: name, help, number, and from where to where.
type Slide<'a> = (&'a str, &'a str, &'a mut f32, f32, f32);

/// A slider that leaves values outside its range alone until somebody moves it: looking
/// at something must not change it.
pub fn slider<Number: egui::emath::Numeric>(
    number: &mut Number,
    range: std::ops::RangeInclusive<Number>,
) -> egui::Slider<'_> {
    egui::Slider::new(number, range).clamping(egui::SliderClamping::Edits)
}

fn sliders<const COUNT: usize>(ui: &mut Ui, rows: [Slide; COUNT]) {
    for (name, help, number, low, high) in rows {
        let label = self::name(ui, name);
        if !help.is_empty() {
            label.on_hover_text(help);
        }
        let digits = if high < 1.0 { 4 } else { 2 };
        ui.add(slider(number, low..=high).max_decimals(digits));
        ui.end_row();
    }
}

/// A group of the scene's settings that can be closed.
fn part(ui: &mut Ui, name: &str, icon: &str, color: Color32, content: impl FnOnce(&mut Ui)) {
    let id = egui::Id::unique(("scene section", name));
    let (open, _) = widgets::section(ui, id, icon, color, name, false);
    if open {
        widgets::settings(ui, content);
    } else {
        ui.add_space(1.0);
    }
}
