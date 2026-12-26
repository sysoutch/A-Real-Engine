//! Shows and changes the components of an entity, and materials.

use egui::{Color32, DragValue, RichText, Ui};
use real_engine::prelude::*;
use real_props::{Figure, FigureKind, Prop, PropKind};
use real_runtime::MaterialFile;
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
                        let slider = egui::Slider::new(&mut shown, low..=high)
                            .clamping(egui::SliderClamping::Edits);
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

/// One of `count` numbers that share a row, with the color of its axis at the
/// left.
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
    let bar = response.rect.with_max_x(response.rect.left() + 3.0);
    let corners = egui::CornerRadius {
        nw: CORNER as u8,
        sw: CORNER as u8,
        ne: 0,
        se: 0,
    };
    ui.painter().rect_filled(bar, corners, color);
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
                .add(egui::Slider::new(&mut shown, low..=high).max_decimals(2))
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

fn pick_name(ui: &mut Ui, path: &str, names: &[String], name: &mut String) -> bool {
    let before = name.clone();
    let label = |name: &str| match name {
        "" => "none".to_string(),
        // The folder is in the hint.
        _ if name.contains('/') => crate::workspace::file_label(name),
        _ => name.to_string(),
    };
    let list = widgets::combo((path, "name"))
        .selected_text(label(name))
        .truncate()
        .width(ui.available_width().min(260.0))
        .show_ui(ui, |ui| {
            for option in names {
                let choice = ui.selectable_value(name, option.clone(), label(option));
                if option.contains('/') {
                    choice.on_hover_text(option);
                }
            }
        });
    if name.contains('/') {
        list.response.on_hover_text(before.as_str());
    }
    *name != before
}

/// Where the last button for an icon was drawn, for the pictures.
pub const ICON_BUTTON: &str = "icon button";

/// A button that opens all icons, with a search field.
fn pick_icon(ui: &mut Ui, id: (u64, &str), name: &mut String) -> bool {
    const COLUMNS: usize = 8;
    const CELL: egui::Vec2 = egui::vec2(32.0, 32.0);
    let shown = match (real_ui::icon(name), name.is_empty()) {
        (Some(letter), _) => format!("{letter} {name}"),
        (None, true) => "none".into(),
        (None, false) => format!("{} {name}?", icons::WARNING),
    };
    let button = ui.button(shown).on_hover_text("Choose an icon");
    ui.data_mut(|data| data.insert_temp(egui::Id::unique(ICON_BUTTON), button.rect));
    let id = egui::Id::unique(("icons", id));
    let before = name.clone();
    egui::Popup::from_toggle_button_response(&button)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let width = COLUMNS as f32 * CELL.x + 16.0;
            ui.set_width(width);
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            let mut search: String = ui.data(|data| data.get_temp(id)).unwrap_or_default();
            ui.horizontal(|ui| {
                let field = widgets::search(ui, &mut search, "Search icons", width - 58.0);
                ui.add_space(6.0);
                if button.clicked() {
                    field.request_focus();
                }
                if ui.button("None").clicked() {
                    name.clear();
                    ui.close();
                }
            });
            ui.data_mut(|data| data.insert_temp(id, search.clone()));
            ui.add_space(6.0);
            let search = search.to_lowercase();
            let words: Vec<&str> = search.split_whitespace().collect();
            let found: Vec<_> = real_ui::ICONS
                .iter()
                .filter(|(name, _)| words.iter().all(|word| name.contains(word)))
                .collect();
            if found.is_empty() {
                ui.weak("There is no such icon.");
            }
            let rows = found.len().div_ceil(COLUMNS);
            egui::ScrollArea::vertical()
                .max_height(CELL.y * 7.0)
                .auto_shrink([false, true])
                .show_rows(ui, CELL.y, rows, |ui, range| {
                    for row in range {
                        ui.horizontal(|ui| {
                            for (option, letter) in found[row * COLUMNS..].iter().take(COLUMNS) {
                                let icon = RichText::new(letter.to_string()).size(20.0);
                                let icon = egui::Button::selectable(name == option, icon);
                                let icon = ui.add_sized(CELL, icon).on_hover_text(*option);
                                if icon.clicked() {
                                    *name = option.to_string();
                                    ui.close();
                                }
                            }
                        });
                    }
                });
        });
    *name != before
}

/// Which font to use, or none, which is called `none`.
pub fn pick_font(ui: &mut Ui, id: &str, none: &str, names: &[String], name: &mut String) -> bool {
    let before = name.clone();
    let label = |name: &str| match name {
        "" => none.to_string(),
        name => crate::workspace::file_label(name),
    };
    widgets::combo(id)
        .selected_text(label(name))
        .truncate()
        .width(ui.available_width().min(120.0))
        .show_ui(ui, |ui| {
            ui.selectable_value(name, String::new(), label(""));
            for option in names.iter().filter(|option| !option.is_empty()) {
                ui.selectable_value(name, option.clone(), label(option));
            }
        });
    *name != before
}

fn vec4_color(ui: &mut Ui, label: &str, color: &mut Vec4) {
    name(ui, label);
    let mut shown = color.to_array();
    if ui.color_edit_button_rgba_unmultiplied(&mut shown).changed() {
        *color = shown.into();
    }
    ui.end_row();
}

pub fn texture_field(ui: &mut Ui, id: &str, images: &[String], texture: &mut Option<String>) {
    ui.horizontal(|ui| {
        let mut on = texture.is_some();
        let usable = on || !images.is_empty();
        if ui
            .add_enabled_ui(usable, |ui| widgets::check(ui, &mut on))
            .inner
            .on_disabled_hover_text("Import an image first")
            .changed()
        {
            *texture = on.then(|| images.first().cloned()).flatten();
        }
        if let Some(texture) = texture {
            pick_name(ui, id, images, texture);
        }
    });
}

pub fn material(ui: &mut Ui, file: &mut MaterialFile, images: &[String]) {
    grid(ui, "material", |ui| {
        name(ui, "Surface");
        let mut surface = file.surface;
        widgets::combo("surface")
            .selected_text(readable(&format!("{surface:?}")))
            .show_ui(ui, |ui| {
                for option in [
                    Surface::Lit,
                    Surface::Toon,
                    Surface::Water,
                    Surface::SnowIce,
                    Surface::Grass,
                    Surface::Ground,
                    Surface::Terrain,
                    Surface::Rock,
                ] {
                    ui.selectable_value(&mut surface, option, readable(&format!("{option:?}")));
                }
            });
        if surface != file.surface {
            // The other numbers mean something else on every surface.
            let before = std::mem::replace(file, MaterialFile::with_surface(surface));
            file.texture = before.texture;
            file.double_sided = before.double_sided;
            let alike = |surface| matches!(surface, Surface::Lit | Surface::Toon);
            if alike(before.surface) && alike(surface) {
                file.normal_texture = before.normal_texture;
                file.emissive_texture = before.emissive_texture;
                file.emissive = before.emissive;
                file.transparency = before.transparency;
                file.color = before.color;
            }
        }
        ui.end_row();

        let color = match file.surface {
            Surface::Terrain => "Grass color",
            _ => "Color",
        };
        vec4_color(ui, color, &mut file.color);
        if file.surface == Surface::Toon {
            name(ui, "Shade color").on_hover_text("What the color is multiplied with in the shade");
            let mut shown = file.color2.truncate().to_array();
            if ui.color_edit_button_rgb(&mut shown).changed() {
                file.color2 = Vec3::from(shown).extend(file.color2.w);
            }
            ui.end_row();
        }
        match file.surface {
            Surface::Lit | Surface::Toon | Surface::Melt => {
                name(ui, "Glow");
                let strength = file.emissive.max_element().max(1.0);
                let mut color = (file.emissive / strength).to_array();
                let mut shown = strength;
                ui.horizontal(|ui| {
                    let mut changed = ui.color_edit_button_rgb(&mut color).changed();
                    changed |= ui
                        .add(DragValue::new(&mut shown).range(1.0..=100.0).prefix("×"))
                        .changed();
                    if changed {
                        file.emissive = Vec3::from(color) * shown;
                    }
                });
                ui.end_row();
            }
            Surface::Water => vec4_color(ui, "Deep color", &mut file.color2),
            Surface::SnowIce => vec4_color(ui, "Ice color", &mut file.color2),
            Surface::Grass => {
                vec4_color(ui, "Root color", &mut file.color2);
                name(ui, "Flower color");
                let mut shown = file.emissive.to_array();
                if ui.color_edit_button_rgb(&mut shown).changed() {
                    file.emissive = shown.into();
                }
                ui.end_row();
            }
            Surface::Ground => vec4_color(ui, "Earth color", &mut file.color2),
            Surface::Rock => {}
            Surface::Terrain => {
                vec4_color(ui, "Rock color", &mut file.color2);
                let mut earth = file.extra.truncate();
                for (label, color) in [
                    ("Sand color", &mut file.emissive),
                    ("Earth color", &mut earth),
                ] {
                    name(ui, label);
                    let mut shown = color.to_array();
                    if ui.color_edit_button_rgb(&mut shown).changed() {
                        *color = shown.into();
                    }
                    ui.end_row();
                }
                file.extra = earth.extend(file.extra.w);
            }
        }
        for (index, name) in MaterialFile::param_names(file.surface).iter().enumerate() {
            let used = file.surface != Surface::Lit
                || match index {
                    2 => file.normal_texture.is_some(),
                    3 => file.surface_texture.is_some(),
                    _ => true,
                };
            // Something else already says where the bare places are.
            let told = file.surface == Surface::Ground
                && index == 3
                && (file.texture.is_some() || file.emissive.x > 0.0);
            if name.is_empty() || !used || told {
                continue;
            }
            let label = self::name(ui, *name);
            if file.surface == Surface::Toon && index == 0 {
                let mut steps = file.params.x.round().clamp(2.0, 6.0) as u32;
                if ui.add(egui::Slider::new(&mut steps, 2..=6)).changed() {
                    file.params.x = steps as f32;
                }
                ui.end_row();
                continue;
            }
            if file.surface == Surface::Terrain && index >= 2 {
                let (help, low, high) = match index {
                    2 => (
                        "Below this height in the world there is sand",
                        -100.0,
                        100.0,
                    ),
                    _ => ("Walls that face up less than this are rock", 0.1, 0.95),
                };
                label.on_hover_text(help);
                let field = DragValue::new(&mut file.params[index]).range(low..=high);
                let field = field.max_decimals(2).speed((high - low) * 0.002);
                ui.add(field.suffix(if index == 2 { " m" } else { "" }));
                ui.end_row();
                continue;
            }
            let high = match file.surface {
                Surface::Lit | Surface::Toon => 1.0,
                _ => 3.0,
            };
            ui.add(egui::Slider::new(&mut file.params[index], 0.0..=high).max_decimals(2));
            ui.end_row();
        }
        if file.surface == Surface::Ground {
            let own = file.texture.is_none();
            if own {
                name(ui, "Path").on_hover_text(
                    "How a path goes through the ground. A texture can say it more freely",
                );
                let name = |shape: Option<PathShape>| match shape {
                    Some(shape) => readable(&format!("{shape:?}")),
                    None => "In patches".into(),
                };
                widgets::combo("path")
                    .selected_text(name(PathShape::from_number(file.emissive.x)))
                    .show_ui(ui, |ui| {
                        for option in std::iter::once(None).chain(PathShape::ALL.map(Some)) {
                            let number = option.map_or(0.0, PathShape::number);
                            if ui
                                .selectable_value(&mut file.emissive.x, number, name(option))
                                .changed()
                                && file.emissive.y <= 0.0
                            {
                                file.emissive.y = 0.32;
                            }
                        }
                    });
                ui.end_row();
            }
            if own && file.emissive.x > 0.0 {
                name(ui, "Path width").on_hover_text("How much of the ground the path takes up");
                ui.add(egui::Slider::new(&mut file.emissive.y, 0.05..=1.0).max_decimals(2));
                ui.end_row();
            }
            name(ui, "Road").on_hover_text("What the paths are made of: every place without turf");
            let current = Road::from_number(file.extra.w).unwrap_or_default();
            widgets::combo("road")
                .selected_text(readable(&format!("{current:?}")))
                .show_ui(ui, |ui| {
                    for option in Road::ALL {
                        let name = readable(&format!("{option:?}"));
                        ui.selectable_value(&mut file.extra.w, option.number(), name);
                    }
                });
            ui.end_row();
            name(ui, "Path edge")
                .on_hover_text("What is painted along the border of turf and bare earth");
            let name = |edge: Option<PathEdge>| match edge {
                Some(edge) => readable(&format!("{edge:?}")),
                None => "Soft".into(),
            };
            let current = PathEdge::from_number(file.extra.y);
            widgets::combo("path edge")
                .selected_text(name(current))
                .show_ui(ui, |ui| {
                    for option in std::iter::once(None).chain(PathEdge::ALL.map(Some)) {
                        let number = option.map_or(0.0, PathEdge::number);
                        ui.selectable_value(&mut file.extra.y, number, name(option));
                    }
                });
            ui.end_row();
        }
        if file.surface == Surface::Toon {
            name(ui, "Shade drawn with").on_hover_text(
                "Dots and lines grow as it gets darker, and take the place of the steps",
            );
            let current = ShadePattern::from_number(file.extra.y).unwrap_or_default();
            let name = |pattern: ShadePattern| match pattern {
                ShadePattern::Plain => "Plain color".into(),
                other => readable(&format!("{other:?}")),
            };
            widgets::combo("shade pattern")
                .selected_text(name(current))
                .show_ui(ui, |ui| {
                    for option in ShadePattern::ALL {
                        ui.selectable_value(&mut file.extra.y, option.number(), name(option));
                    }
                });
            ui.end_row();
        }
        let extra = MaterialFile::extra_names(file.surface);
        for (index, (name, high)) in extra.into_iter().enumerate() {
            // Without an edge there is nothing to be wide.
            let no_edge = file.surface == Surface::Ground && index == 2 && file.extra.y == 0.0;
            let no_pattern = file.surface == Surface::Toon && index == 2 && file.extra.y == 0.0;
            if name.is_empty() || no_edge || no_pattern {
                continue;
            }
            self::name(ui, name);
            ui.add(egui::Slider::new(&mut file.extra[index], 0.0..=high).max_decimals(2));
            ui.end_row();
        }
        let textured = matches!(file.surface, Surface::Lit | Surface::Toon);
        if !textured {
            if let Some(help) = MaterialFile::texture_use(file.surface) {
                name(ui, "Texture").on_hover_text(help);
                texture_field(ui, "Texture", images, &mut file.texture);
                ui.end_row();
            }
        }
        if textured {
            let before = (
                file.normal_texture.is_some(),
                file.surface_texture.is_some(),
                file.emissive_texture.is_some(),
                file.height_texture.is_some(),
            );
            for (name, help, texture) in [
                (
                    "Texture",
                    "The color, multiplied with the one above",
                    &mut file.texture,
                ),
                (
                    "Bump texture",
                    "A normal map: small bumps, as directions with green pointing up",
                    &mut file.normal_texture,
                ),
                (
                    "Surface texture",
                    "Shading in red, roughness in green, metal in blue",
                    &mut file.surface_texture,
                ),
                (
                    "Height texture",
                    "White is high. Close up it looks deep, and it makes the bumps too when there is no bump texture",
                    &mut file.height_texture,
                ),
                (
                    "Glow texture",
                    "Multiplied with the glow",
                    &mut file.emissive_texture,
                ),
            ] {
                // A shader file has its own images in that place.
                let used = match name {
                    "Surface texture" => file.surface == Surface::Lit,
                    "Height texture" => file.surface == Surface::Lit && file.shader.is_none(),
                    _ => true,
                };
                if !used {
                    continue;
                }
                self::name(ui, name).on_hover_text(help);
                texture_field(ui, name, images, texture);
                ui.end_row();
            }
            if file.surface == Surface::Lit
                && file.height_texture.is_some()
                && file.shader.is_none()
            {
                name(ui, "Depth").on_hover_text("How far black lies below the surface, in meters");
                ui.add(egui::Slider::new(&mut file.extra.y, 0.0..=0.3).max_decimals(3));
                ui.end_row();
            }
            // Something that was just added should be visible.
            if file.surface == Surface::Lit
                && file.height_texture.is_some()
                && !before.3
                && file.extra.y == 0.0
            {
                file.extra.y = 0.04;
            }
            if file.surface == Surface::Lit
                && file.normal_texture.is_some()
                && !before.0
                && file.params.z == 0.0
            {
                file.params.z = 1.0;
            }
            if file.surface_texture.is_some() && !before.1 && file.params.w == 0.0 {
                file.params.w = 1.0;
            }
            if file.emissive_texture.is_some() && !before.2 && file.emissive == Vec3::ZERO {
                file.emissive = Vec3::ONE;
            }

            name(ui, "See-through");
            ui.horizontal(|ui| {
                for (option, name, help) in [
                    (Transparency::None, "No", "Ignores alpha"),
                    (
                        Transparency::Cutout(0.5),
                        "Holes",
                        "Holes where alpha is low, for leaves and fences",
                    ),
                    (
                        Transparency::Blend,
                        "Glass",
                        "Alpha of the color and texture",
                    ),
                ] {
                    let kind = std::mem::discriminant::<Transparency>;
                    let chosen = kind(&file.transparency) == kind(&option);
                    let button = ui.selectable_label(chosen, name).on_hover_text(help);
                    if button.clicked() && !chosen {
                        file.transparency = option;
                    }
                }
            });
            ui.end_row();
            if let Transparency::Cutout(limit) = &mut file.transparency {
                name(ui, "Holes below")
                    .on_hover_text("Where alpha is lower than this, there is a hole");
                number(ui, DragValue::new(limit).range(0.0..=1.0).speed(0.01));
                ui.end_row();
            }
            if file.surface == Surface::Lit {
                name(ui, "Ignore light");
                widgets::check(ui, &mut file.unlit);
                ui.end_row();
            }
        }
        let lined = matches!(
            file.surface,
            Surface::Lit | Surface::Toon | Surface::SnowIce
        );
        if lined && file.transparency == Transparency::None {
            name(ui, "Outline").on_hover_text(
                "A line around the object. Its width is in pixels of a picture that is 1080 high, and 0 draws none",
            );
            ui.add(egui::Slider::new(&mut file.outline.w, 0.0..=12.0).max_decimals(1));
            ui.end_row();
        }
        if lined && file.transparency == Transparency::None && file.outline.w > 0.0 {
            name(ui, "Outline color");
            let mut color = file.outline.truncate().to_array();
            if ui.color_edit_button_rgb(&mut color).changed() {
                file.outline = Vec3::from(color).extend(file.outline.w);
            }
            ui.end_row();
        }
        if matches!(
            file.surface,
            Surface::Lit | Surface::SnowIce | Surface::Ground | Surface::Toon | Surface::Rock
        ) {
            name(ui, "Show both sides");
            widgets::check(ui, &mut file.double_sided);
            ui.end_row();
            name(ui, "Always in front")
                .on_hover_text("Shows it even where something else is in front of it, such as a marker behind a wall");
            widgets::check(ui, &mut file.on_top);
            ui.end_row();
        }
    });
}

/// The sizes of the shadow picture that can be picked.
const SHADOW_DETAILS: [u32; 3] = [1024, 2048, 4096];

fn shadow_detail_name(size: u32) -> String {
    let name = match size {
        ..=1024 => "Low",
        1025..=2048 => "Medium",
        _ => "High",
    };
    // Scenes of older versions may ask for more than there is.
    format!("{name} ({})", size.min(4096))
}

/// What is in the sky besides its colors.
fn skybox(ui: &mut Ui, sky: &mut Skybox, images: &[String]) {
    grid(ui, "skybox", |ui| {
        let slider = |ui: &mut Ui, name: &str, help: &str, number: &mut f32, high: f32| {
            let label = self::name(ui, name);
            if !help.is_empty() {
                label.on_hover_text(help);
            }
            ui.add(egui::Slider::new(number, 0.0..=high).max_decimals(2));
            ui.end_row();
        };
        slider(
            ui,
            "Clouds",
            "How much of the sky they cover",
            &mut sky.clouds,
            1.0,
        );
        if sky.clouds > 0.0 {
            slider(
                ui,
                "Cloud softness",
                "Left for crisp heaps, right for veils",
                &mut sky.cloud_softness,
                1.0,
            );
            slider(ui, "Cloud size", "", &mut sky.cloud_size, 4.0);
            slider(ui, "Cloud speed", "", &mut sky.cloud_speed, 10.0);
            vec4_color(ui, "Clouds in the light", &mut sky.cloud_color);
            vec4_color(ui, "Clouds in the shade", &mut sky.cloud_shade);
        }
        name(ui, "Picture").on_hover_text(
            "A picture of a whole sky, twice as wide as high. It takes the place of the colors, the sun and the stars, and lights the scene",
        );
        let mut image = (!sky.image.is_empty()).then(|| sky.image.clone());
        texture_field(ui, "sky picture", images, &mut image);
        sky.image = image.unwrap_or_default();
        ui.end_row();
        if !sky.image.is_empty() {
            slider(
                ui,
                "Picture turned",
                "In degrees",
                &mut sky.image_turn,
                360.0,
            );
            slider(ui, "Picture brightness", "", &mut sky.image_brightness, 3.0);
            return;
        }
        slider(
            ui,
            "Glow at the horizon",
            "Light around a low sun, for mornings and evenings",
            &mut sky.glow_strength,
            2.0,
        );
        if sky.glow_strength > 0.0 {
            vec4_color(ui, "Glow color", &mut sky.glow);
        }
        slider(
            ui,
            "Size of the sun",
            "Zero hides it. The light stays",
            &mut sky.sun_size,
            4.0,
        );
        name(ui, "Moon instead of the sun");
        widgets::check(ui, &mut sky.moon);
        ui.end_row();
        slider(ui, "Stars", "", &mut sky.stars, 2.0);
        slider(ui, "Northern lights", "", &mut sky.aurora, 2.0);
    });
}

/// Settings that are sliders: name, help, number, and from where to where.
type Slide<'a> = (&'a str, &'a str, &'a mut f32, f32, f32);

fn sliders<const COUNT: usize>(ui: &mut Ui, rows: [Slide; COUNT]) {
    for (name, help, number, low, high) in rows {
        let label = self::name(ui, name);
        if !help.is_empty() {
            label.on_hover_text(help);
        }
        let digits = if high < 1.0 { 4 } else { 2 };
        ui.add(egui::Slider::new(number, low..=high).max_decimals(digits));
        ui.end_row();
    }
}

/// Answers with a ready-made sky if one was picked. It also changes the sun,
/// which is an object of the scene.
pub fn environment(
    ui: &mut Ui,
    environment: &mut Environment,
    images: &[String],
) -> Option<SkyPreset> {
    let mut picked = None;
    part(ui, "Sky", icons::CLOUD_SUN, BLUE, |ui| {
        grid(ui, "sky", |ui| {
            name(ui, "Ready-made sky").on_hover_text(
                "Sets the colors, clouds and light from the sky, and turns the sun of the scene to suit. Adjust it below",
            );
            let chosen = SkyPreset::ALL
                .into_iter()
                .find(|sky| sky.is_in(environment));
            widgets::combo("sky")
                .selected_text(chosen.map_or("Custom", SkyPreset::name))
                .show_ui(ui, |ui| {
                    for sky in SkyPreset::ALL {
                        if ui
                            .selectable_label(chosen == Some(sky), sky.name())
                            .clicked()
                        {
                            picked = Some(sky);
                        }
                    }
                });
            ui.end_row();
            vec4_color(ui, "Sky", &mut environment.sky);
            vec4_color(ui, "Horizon and fog", &mut environment.horizon);
            sliders(
                ui,
                [
                    ("Light from the sky", "", &mut environment.ambient, 0.0, 3.0),
                    ("Fog", "", &mut environment.fog_density, 0.0, 0.2),
                ],
            );
        });
    });
    part(ui, "Clouds, stars and picture", icons::CLOUD, CYAN, |ui| {
        skybox(ui, &mut environment.skybox, images);
    });
    part(ui, "Shadows", icons::SUN_DIM, YELLOW, |ui| {
        grid(ui, "shadows", |ui| {
            sliders(
                ui,
                [
                    (
                        "Distance",
                        "How far sharp shadows reach around the camera, in meters. High quality adds softer ones up to three times as far",
                        &mut environment.shadow_distance,
                        0.0,
                        200.0,
                    ),
                    (
                        "Softness",
                        "How blurred the edges of shadows are",
                        &mut environment.shadow_softness,
                        0.0,
                        3.0,
                    ),
                    (
                        "Strength",
                        "How dark shadows are",
                        &mut environment.shadow_strength,
                        0.0,
                        1.0,
                    ),
                ],
            );
            name(ui, "Detail")
                .on_hover_text("Width of each shadow map. More is sharper and costs more. Above 2048 only ultra quality shows it");
            widgets::combo("shadow detail")
                .selected_text(shadow_detail_name(environment.shadow_resolution))
                .show_ui(ui, |ui| {
                    for size in SHADOW_DETAILS {
                        ui.selectable_value(
                            &mut environment.shadow_resolution,
                            size,
                            shadow_detail_name(size),
                        );
                    }
                });
            ui.end_row();
            sliders(
                ui,
                [
                    (
                        "Corner shade",
                        "Ambient occlusion: how dark corners and gaps between things get. Zero turns it off",
                        &mut environment.ambient_occlusion,
                        0.0,
                        1.0,
                    ),
                    (
                        "Corner shade reach",
                        "How far away something can be and still darken a place",
                        &mut environment.ambient_occlusion_radius,
                        0.0,
                        3.0,
                    ),
                ],
            );
        });
    });
    part(ui, "Surfaces", icons::DROP_HALF, GREEN, |ui| {
        grid(ui, "surfaces", |ui| {
            name(ui, "Mirror images").on_hover_text(
                "Smooth surfaces, puddles and water mirror what is on the screen, and water bends the view of what lies below it",
            );
            widgets::check(ui, &mut environment.reflections);
            ui.end_row();
            sliders(
                ui,
                [
                    (
                        "Soft edges",
                        "How far things melt into what they touch, in meters: a rock into the sand, a wall into the floor. Zero keeps every edge hard. Only shows when soft edges are turned on under Details in the Game tab",
                        &mut environment.edge_blend,
                        0.0,
                        1.0,
                    ),
                    (
                        "Relief",
                        "How deep painted bumps look close up: stones, grass and snow on the ground, and height textures. On High and Ultra quality",
                        &mut environment.relief,
                        0.0,
                        2.0,
                    ),
                ],
            );
        });
    });
    part(ui, "Look", icons::APERTURE, PINK, |ui| {
        grid(ui, "look", |ui| {
            name(ui, "Ready-made look").on_hover_text(
                "The mood of the finished picture. Pick one, then adjust the numbers below it",
            );
            let chosen = environment.look.name();
            widgets::combo("look")
                .selected_text(chosen.map_or("Custom".to_string(), |preset| format!("{preset:?}")))
                .show_ui(ui, |ui| {
                    for preset in LookPreset::ALL {
                        let picked =
                            ui.selectable_label(chosen == Some(preset), format!("{preset:?}"));
                        if picked.clicked() {
                            environment.look = Look::preset(preset);
                        }
                    }
                });
            ui.end_row();
            let look = &mut environment.look;
            sliders(
                ui,
                [
                    ("Brightness", "", &mut look.exposure, 0.0, 2.0),
                    ("Contrast", "", &mut look.contrast, 0.5, 1.6),
                    (
                        "Color",
                        "0 is gray, 1 unchanged",
                        &mut look.saturation,
                        0.0,
                        2.0,
                    ),
                    (
                        "Warmth",
                        "Left is colder and bluer, right warmer",
                        &mut look.temperature,
                        -1.0,
                        1.0,
                    ),
                    (
                        "Glow",
                        "How much bright places glow into their surroundings",
                        &mut look.bloom,
                        0.0,
                        2.0,
                    ),
                    (
                        "Glow from",
                        "How bright a place must be to glow",
                        &mut look.bloom_threshold,
                        0.0,
                        1.0,
                    ),
                    ("Dark corners", "", &mut look.vignette, 0.0, 1.0),
                    (
                        "Fade",
                        "Lifts the darkest parts to a soft gray, as on old film",
                        &mut look.fade,
                        0.0,
                        1.0,
                    ),
                    (
                        "Grain",
                        "Fine noise over the picture",
                        &mut look.grain,
                        0.0,
                        1.0,
                    ),
                ],
            );
        });
    });
    part(ui, "Trails in snow", icons::SNOWFLAKE, CYAN, |ui| {
        grid(ui, "trails", |ui| {
            sliders(
                ui,
                [
                    (
                        "Area",
                        "Width of the square that keeps trails in snow. Smaller gives finer trails",
                        &mut environment.trail_size,
                        0.0,
                        256.0,
                    ),
                    (
                        "Refill",
                        "Seconds until snow has filled a trail again. Zero keeps trails",
                        &mut environment.trail_refill,
                        0.0,
                        600.0,
                    ),
                ],
            );
            name(ui, "Middle")
                .on_hover_text("The middle of the square that keeps trails, as X and Z");
            ui.horizontal(|ui| {
                let center = &mut environment.trail_center;
                // They lie on the ground, so the second one is Z.
                axis_field(ui, 0, 2, DragValue::new(&mut center.x).speed(0.1));
                axis_field(ui, 2, 3, DragValue::new(&mut center.y).speed(0.1));
            });
            ui.end_row();
        });
    });
    environment.trail_size = environment.trail_size.max(1.0);
    // Without any area, shadows cannot be drawn.
    environment.shadow_distance = environment.shadow_distance.max(1.0);
    picked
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
