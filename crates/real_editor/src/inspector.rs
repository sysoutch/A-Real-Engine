//! Shows and changes the components of an entity, and materials.

use egui::{Color32, ComboBox, DragValue, RichText, Ui};
use real_engine::prelude::*;
use real_runtime::MaterialFile;
use real_scene::{Choices, Hint, Registry, Value};

/// Names that fields can refer to.
#[derive(Default)]
pub struct Names {
    pub meshes: Vec<String>,
    pub materials: Vec<String>,
    pub images: Vec<String>,
    pub sounds: Vec<String>,
    pub fonts: Vec<String>,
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
    text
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
        for (name, value) in fields {
            let path = format!("{path}.{name}");
            changed |= self.labelled(ui, &readable(name), &path, value, choices);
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
        let width = (ui.available_width() * 0.38).clamp(60.0, 170.0);
        let size = egui::vec2(width, ui.spacing().interact_size.y);
        ui.allocate_ui_with_layout(
            size,
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(width);
                ui.add(egui::Label::new(label).truncate());
            },
        );
    }

    /// Several rows.
    fn data(&mut self, ui: &mut Ui, path: &str, value: &mut Value, choices: &Choices) -> bool {
        match value {
            Value::Struct(_, fields) => self.fields(ui, path, fields, choices),
            Value::Some(inner) => {
                let mut on = true;
                let toggled = ui.checkbox(&mut on, "In use").changed();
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
                            if ui
                                .small_button(crate::icons::X)
                                .on_hover_text("Remove")
                                .clicked()
                            {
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
            .small_button(crate::icons::with(crate::icons::PLUS, "Add"))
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
            Value::Bool(on) => ui.checkbox(on, "").changed(),
            Value::Integer(number) => {
                let mut shown = (*number).clamp(i64::MIN as i128, i64::MAX as i128) as i64;
                let changed = ui.add(DragValue::new(&mut shown).speed(0.1)).changed();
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
                None => ui.text_edit_singleline(text).changed(),
            },
            Value::None => {
                let mut on = false;
                let mut changed = ui.checkbox(&mut on, "").changed();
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
                let toggled = ui.checkbox(&mut on, "").changed();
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
                let mut changed = false;
                for (index, part) in parts.iter_mut().enumerate() {
                    if named {
                        axis_label(ui, index);
                        changed |= match part {
                            Value::Number(number) => number_field(ui, number, None),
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
                ComboBox::from_id_salt((self.owner, path, "choice"))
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
            axis_label(ui, index);
            let field = DragValue::new(angle).speed(0.5).max_decimals(2).suffix("°");
            changed |= ui.add(field).changed();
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

fn axis_label(ui: &mut Ui, index: usize) {
    let (name, color) = [
        ("X", Color32::from_rgb(235, 100, 100)),
        ("Y", Color32::from_rgb(130, 205, 95)),
        ("Z", Color32::from_rgb(105, 155, 250)),
        ("W", Color32::from_gray(170)),
    ][index.min(3)];
    ui.label(RichText::new(name).color(color).small());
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
            let changed = ui.add(field.suffix("°")).changed();
            if changed {
                *number = shown.to_radians().into();
            }
            changed
        }
        _ => {
            // Large numbers change faster than small ones.
            let speed = (number.abs() * 0.01).clamp(0.01, 10.0);
            let mut shown = *number as f32;
            let field = DragValue::new(&mut shown).speed(speed).max_decimals(3);
            let changed = ui.add(field).changed();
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
    let label = |name: &str| if name.is_empty() { "none" } else { name }.to_string();
    ComboBox::from_id_salt((path, "name"))
        .selected_text(label(name))
        .truncate()
        .width(ui.available_width().min(220.0))
        .show_ui(ui, |ui| {
            for option in names {
                ui.selectable_value(name, option.clone(), label(option));
            }
        });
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
        (None, false) => format!("{} {name}?", crate::icons::WARNING),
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
                let field = egui::TextEdit::singleline(&mut search)
                    .hint_text("Search")
                    .desired_width(width - 60.0);
                let field = ui.add(field);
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

fn vec4_color(ui: &mut Ui, label: &str, color: &mut Vec4) {
    ui.label(label);
    let mut shown = color.to_array();
    if ui.color_edit_button_rgba_unmultiplied(&mut shown).changed() {
        *color = shown.into();
    }
    ui.end_row();
}

fn texture_field(ui: &mut Ui, id: &str, images: &[String], texture: &mut Option<String>) {
    ui.horizontal(|ui| {
        let mut on = texture.is_some();
        let usable = on || !images.is_empty();
        if ui
            .add_enabled(usable, egui::Checkbox::new(&mut on, ""))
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
    egui::Grid::new("material").num_columns(2).show(ui, |ui| {
        ui.label("Surface");
        let mut surface = file.surface;
        ComboBox::from_id_salt("surface")
            .selected_text(readable(&format!("{surface:?}")))
            .show_ui(ui, |ui| {
                for option in [
                    Surface::Lit,
                    Surface::Water,
                    Surface::SnowIce,
                    Surface::Grass,
                    Surface::Ground,
                ] {
                    ui.selectable_value(&mut surface, option, readable(&format!("{option:?}")));
                }
            });
        if surface != file.surface {
            // The other numbers mean something else on every surface.
            *file = MaterialFile {
                texture: file.texture.take(),
                double_sided: file.double_sided,
                ..MaterialFile::with_surface(surface)
            };
        }
        ui.end_row();

        vec4_color(ui, "Color", &mut file.color);
        match file.surface {
            Surface::Lit => {
                ui.label("Glow");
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
                ui.label("Flower color");
                let mut shown = file.emissive.to_array();
                if ui.color_edit_button_rgb(&mut shown).changed() {
                    file.emissive = shown.into();
                }
                ui.end_row();
            }
            Surface::Ground => vec4_color(ui, "Earth color", &mut file.color2),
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
            ui.label(*name);
            let high = if file.surface == Surface::Lit {
                1.0
            } else {
                3.0
            };
            ui.add(egui::Slider::new(&mut file.params[index], 0.0..=high).max_decimals(2));
            ui.end_row();
        }
        if file.surface == Surface::Ground {
            let own = file.texture.is_none();
            if own {
                ui.label("Path").on_hover_text(
                    "How a path goes through the ground. A texture can say it more freely",
                );
                let name = |shape: Option<PathShape>| match shape {
                    Some(shape) => readable(&format!("{shape:?}")),
                    None => "In patches".into(),
                };
                ComboBox::from_id_salt("path")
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
                ui.label("Path width")
                    .on_hover_text("How much of the ground the path takes up");
                ui.add(egui::Slider::new(&mut file.emissive.y, 0.05..=1.0).max_decimals(2));
                ui.end_row();
            }
            ui.label("Road")
                .on_hover_text("What the paths are made of: every place without turf");
            let current = Road::from_number(file.extra.w).unwrap_or_default();
            ComboBox::from_id_salt("road")
                .selected_text(readable(&format!("{current:?}")))
                .show_ui(ui, |ui| {
                    for option in Road::ALL {
                        let name = readable(&format!("{option:?}"));
                        ui.selectable_value(&mut file.extra.w, option.number(), name);
                    }
                });
            ui.end_row();
            ui.label("Path edge")
                .on_hover_text("What is painted along the border of turf and bare earth");
            let name = |edge: Option<PathEdge>| match edge {
                Some(edge) => readable(&format!("{edge:?}")),
                None => "Soft".into(),
            };
            let current = PathEdge::from_number(file.extra.y);
            ComboBox::from_id_salt("path edge")
                .selected_text(name(current))
                .show_ui(ui, |ui| {
                    for option in std::iter::once(None).chain(PathEdge::ALL.map(Some)) {
                        let number = option.map_or(0.0, PathEdge::number);
                        ui.selectable_value(&mut file.extra.y, number, name(option));
                    }
                });
            ui.end_row();
        }
        let extra = MaterialFile::extra_names(file.surface);
        for (index, (name, high)) in extra.into_iter().enumerate() {
            // Without an edge there is nothing to be wide.
            let no_edge = file.surface == Surface::Ground && index == 2 && file.extra.y == 0.0;
            if name.is_empty() || no_edge {
                continue;
            }
            ui.label(name);
            ui.add(egui::Slider::new(&mut file.extra[index], 0.0..=high).max_decimals(2));
            ui.end_row();
        }
        if file.surface != Surface::Lit {
            if let Some(help) = MaterialFile::texture_use(file.surface) {
                ui.label("Texture").on_hover_text(help);
                texture_field(ui, "Texture", images, &mut file.texture);
                ui.end_row();
            }
        }
        if file.surface == Surface::Lit {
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
                ui.label(name).on_hover_text(help);
                texture_field(ui, name, images, texture);
                ui.end_row();
            }
            if file.height_texture.is_some() {
                ui.label("Depth")
                    .on_hover_text("How far black lies below the surface, in meters");
                ui.add(egui::Slider::new(&mut file.extra.y, 0.0..=0.3).max_decimals(3));
                ui.end_row();
            }
            // Something that was just added should be visible.
            if file.height_texture.is_some() && !before.3 && file.extra.y == 0.0 {
                file.extra.y = 0.04;
            }
            if file.normal_texture.is_some() && !before.0 && file.params.z == 0.0 {
                file.params.z = 1.0;
            }
            if file.surface_texture.is_some() && !before.1 && file.params.w == 0.0 {
                file.params.w = 1.0;
            }
            if file.emissive_texture.is_some() && !before.2 && file.emissive == Vec3::ZERO {
                file.emissive = Vec3::ONE;
            }

            ui.label("See-through");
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
                if let Transparency::Cutout(limit) = &mut file.transparency {
                    ui.add(DragValue::new(limit).range(0.0..=1.0).speed(0.01));
                }
            });
            ui.end_row();
            ui.label("Ignore light");
            ui.checkbox(&mut file.unlit, "");
            ui.end_row();
        }
        if matches!(
            file.surface,
            Surface::Lit | Surface::SnowIce | Surface::Ground
        ) {
            ui.label("Show both sides");
            ui.checkbox(&mut file.double_sided, "");
            ui.end_row();
        }
    });
}

/// The sizes of the shadow picture that can be picked.
const SHADOW_DETAILS: [u32; 4] = [1024, 2048, 4096, 8192];

fn shadow_detail_name(size: u32) -> String {
    let name = match size {
        ..=1024 => "Low",
        1025..=2048 => "Medium",
        2049..=4096 => "High",
        _ => "Very high",
    };
    format!("{name} ({size})")
}

/// What is in the sky besides its colors.
fn skybox(ui: &mut Ui, sky: &mut Skybox, images: &[String]) {
    egui::Grid::new("skybox").num_columns(2).show(ui, |ui| {
        let slider = |ui: &mut Ui, name: &str, help: &str, number: &mut f32, high: f32| {
            let label = ui.label(name);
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
        ui.label("Picture").on_hover_text(
            "A picture of a whole sky, twice as wide as high. It takes the place of the colors, the sun and the stars, and lights the scene",
        );
        let mut image = (!sky.image.is_empty()).then(|| sky.image.clone());
        texture_field(ui, "sky picture", images, &mut image);
        sky.image = image.unwrap_or_default();
        ui.end_row();
        if !sky.image.is_empty() {
            slider(ui, "Picture turned", "In degrees", &mut sky.image_turn, 360.0);
            slider(
                ui,
                "Picture brightness",
                "",
                &mut sky.image_brightness,
                3.0,
            );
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
        ui.label("Moon instead of the sun");
        ui.checkbox(&mut sky.moon, "");
        ui.end_row();
        slider(ui, "Stars", "", &mut sky.stars, 2.0);
        slider(ui, "Northern lights", "", &mut sky.aurora, 2.0);
    });
}

/// Answers with a ready-made sky if one was picked. It also changes the sun,
/// which is an object of the scene.
pub fn environment(
    ui: &mut Ui,
    environment: &mut Environment,
    images: &[String],
) -> Option<SkyPreset> {
    let mut picked = None;
    egui::Grid::new("ready-made sky")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("Ready-made sky").on_hover_text(
                "Sets the colors, clouds and light from the sky, and turns the sun of the scene to suit. Adjust it below",
            );
            let chosen = SkyPreset::ALL
                .into_iter()
                .find(|sky| sky.is_in(environment));
            ComboBox::from_id_salt("sky")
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
        });
    egui::CollapsingHeader::new("Clouds, stars and picture")
        .id_salt("skybox")
        .show(ui, |ui| skybox(ui, &mut environment.skybox, images));
    egui::Grid::new("environment")
        .num_columns(2)
        .show(ui, |ui| {
            vec4_color(ui, "Sky", &mut environment.sky);
            vec4_color(ui, "Horizon and fog", &mut environment.horizon);
            for (name, help, number, high) in [
                (
                    "Light from the sky",
                    "",
                    &mut environment.ambient,
                    3.0,
                ),
                ("Fog", "", &mut environment.fog_density, 0.2),
                (
                    "Shadow distance",
                    "Half the width of the area around the camera that has shadows",
                    &mut environment.shadow_distance,
                    200.0,
                ),
                (
                    "Shadow softness",
                    "How blurred the edges of shadows are",
                    &mut environment.shadow_softness,
                    3.0,
                ),
                (
                    "Shadow strength",
                    "How dark shadows are",
                    &mut environment.shadow_strength,
                    1.0,
                ),
                (
                    "Corner shade",
                    "Ambient occlusion: how dark corners and gaps between things get. Zero turns it off",
                    &mut environment.ambient_occlusion,
                    1.0,
                ),
                (
                    "Corner shade reach",
                    "How far away something can be and still darken a place",
                    &mut environment.ambient_occlusion_radius,
                    3.0,
                ),
                (
                    "Soft edges",
                    "How far things melt into what they touch, in meters: a rock into the sand, a wall into the floor. Zero keeps every edge hard",
                    &mut environment.edge_blend,
                    1.0,
                ),
                (
                    "Relief",
                    "How deep painted bumps look close up: stones, grass and snow on the ground, and height textures. On High and Ultra quality",
                    &mut environment.relief,
                    2.0,
                ),
                (
                    "Snow trail area",
                    "Width of the square that keeps trails in snow. Smaller gives finer trails",
                    &mut environment.trail_size,
                    256.0,
                ),
                (
                    "Snow trail refill",
                    "Seconds until snow has filled a trail again. Zero keeps trails",
                    &mut environment.trail_refill,
                    600.0,
                ),
            ] {
                let label = ui.label(name);
                if !help.is_empty() {
                    label.on_hover_text(help);
                }
                let slider = egui::Slider::new(number, 0.0..=high);
                ui.add(slider.max_decimals(if high < 1.0 { 4 } else { 2 }));
                ui.end_row();
            }
            ui.label("Shadow detail")
                .on_hover_text("Width of the shadow picture. More is sharper and costs more");
            ComboBox::from_id_salt("shadow detail")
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
            ui.label("Mirror images").on_hover_text(
                "Smooth surfaces, puddles and water mirror what is on the screen, and water bends the view of what lies below it",
            );
            ui.checkbox(&mut environment.reflections, "");
            ui.end_row();
            ui.label("Look").on_hover_text(
                "The mood of the finished picture. Pick one, then adjust the numbers below it",
            );
            let chosen = environment.look.name();
            ComboBox::from_id_salt("look")
                .selected_text(chosen.map_or("Custom".to_string(), |preset| format!("{preset:?}")))
                .show_ui(ui, |ui| {
                    for preset in LookPreset::ALL {
                        let picked = ui.selectable_label(chosen == Some(preset), format!("{preset:?}"));
                        if picked.clicked() {
                            environment.look = Look::preset(preset);
                        }
                    }
                });
            ui.end_row();
            let look = &mut environment.look;
            for (name, help, number, low, high) in [
                ("Brightness", "", &mut look.exposure, 0.0, 2.0),
                ("Contrast", "", &mut look.contrast, 0.5, 1.6),
                ("Color", "0 is gray, 1 unchanged", &mut look.saturation, 0.0, 2.0),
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
                ("Grain", "Fine noise over the picture", &mut look.grain, 0.0, 1.0),
            ] {
                let label = ui.label(name);
                if !help.is_empty() {
                    label.on_hover_text(help);
                }
                ui.add(egui::Slider::new(number, low..=high).max_decimals(2));
                ui.end_row();
            }
            ui.label("Snow trail middle")
                .on_hover_text("The middle of the square that keeps trails, as X and Z");
            ui.horizontal(|ui| {
                ui.add(DragValue::new(&mut environment.trail_center.x).speed(0.1));
                ui.add(DragValue::new(&mut environment.trail_center.y).speed(0.1));
            });
            ui.end_row();
        });
    environment.trail_size = environment.trail_size.max(1.0);
    // Without any area, shadows cannot be drawn.
    environment.shadow_distance = environment.shadow_distance.max(1.0);
    picked
}
