//! Shader files in the editor: making them, giving them to materials, and
//! changing their values.

use std::collections::BTreeMap;
use std::sync::Arc;

use egui::{DragValue, RichText, Ui};
use real_engine::prelude::*;
use real_runtime::{AssetKind, MaterialFile, SHADER_END};
use real_scene::RawValue;

use crate::document::Id;
use crate::icons;
use crate::inspector::{self, readable};
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::{file_label, Dialog, Workspace};

const TEMPLATE: &str = "\
// A piece of a material: how a surface looks, or where its corners are.
// Light, shadows and fog are added by the engine.

// Values and images appear in the inspector, with the comment as their help.
value tint: color = #c2410c;            // The color of the stripes
value stripes: f32 = 4.0 in 1.0..20.0;  // How many there are per meter

fn surface(at: Place, look: Look) -> Look {
    var out = look;
    let stripe = step(0.5, fract(at.world.y * stripes));
    out.color = mix(look.color, tint.rgb, stripe);
    return out;
}
";

impl Workspace {
    /// The shader files that a material can name.
    fn shader_files(&self) -> Vec<String> {
        let files = self.assets.iter();
        files
            .filter(|(kind, _)| *kind == AssetKind::Shader)
            .map(|(_, name)| name.clone())
            .collect()
    }

    pub fn shader(&self, name: &str) -> Option<&Shader> {
        let shaders = self.live.app.world.resource::<Assets<Shader>>();
        shaders.get(shaders.find(name)?)
    }

    /// Writes a shader file, gives it to a material if there is one, and opens
    /// it.
    pub fn new_shader(&mut self, name: &str, material: Option<&str>) -> Option<String> {
        let file = self.free_name("shaders", name, SHADER_END);
        if let Err(error) = self.project.write(&file, TEMPLATE) {
            log::error!("{error}");
            return None;
        }
        self.refresh();
        if let Some(material) = material {
            self.give_shader(material, &file);
        }
        self.open_script(&file);
        Some(file)
    }

    fn give_shader(&mut self, material: &str, shader: &str) {
        let Some(file) = self.document.materials.get(material) else {
            return;
        };
        let mut file = match file.surface {
            Surface::Lit => (**file).clone(),
            // The other surfaces have a program of their own.
            _ => MaterialFile {
                color: file.color,
                double_sided: file.double_sided,
                ..MaterialFile::default()
            },
        };
        file.shader = Some(shader.into());
        self.document
            .materials
            .insert(material.into(), Arc::new(file));
    }

    /// A shader file dropped onto an object changes its material. One that comes
    /// with the engine or a model is copied for that.
    pub fn drop_shader(&mut self, shader: &str, onto: Option<Id>) {
        let Some(id) = onto else {
            self.say("Drop a shader onto an object");
            return;
        };
        let Some(material) = self.material_of(id) else {
            self.say("Only objects with a mesh can have a shader");
            return;
        };
        let material = match self.document.materials.contains_key(&material) {
            true => material,
            false => {
                let copy = self.new_material(Some(&material));
                self.set_name(id, "MeshRenderer", "material", &copy);
                copy
            }
        };
        self.give_shader(&material, shader);
        self.material = Some(material);
    }

    /// The material that an object names itself.
    pub fn material_of(&self, id: Id) -> Option<String> {
        let text = self.document.get(id)?.components.get("MeshRenderer")?;
        let (value, _) = self.registry().open("MeshRenderer", text).ok()?;
        let real_scene::Value::Struct(_, fields) = value else {
            return None;
        };
        fields.into_iter().find_map(|(name, value)| match value {
            real_scene::Value::Text(text) if name == "material" => Some(text),
            _ => None,
        })
    }

    /// The part of the material inspector about its shader file.
    pub fn shader_section(&mut self, ui: &mut Ui, material: &str, file: &mut MaterialFile) {
        let id = egui::Id::unique("shader section");
        let icon = icons::of_asset(AssetKind::Shader);
        let color = icons::asset_color(AssetKind::Shader);
        let (open, _) = widgets::section(ui, id, icon, color, "Shader", false);
        if !open {
            return;
        }
        widgets::settings(ui, |ui| {
            self.shader_choice(ui, material, file);
            let Some(name) = file.shader.clone() else {
                let words =
                    "A shader file changes how this material looks, with a few lines of code.";
                ui.label(RichText::new(words).size(12.0).color(WEAK));
                return;
            };
            let Some(shader) = self.shader(&name) else {
                return;
            };
            if let Some(problem) = &shader.problem {
                let words = widgets::label(icons::WARNING, ERROR, &problem.to_string());
                ui.add(egui::Label::new(words).wrap());
            }
            if shader.fields.is_empty() && shader.images.is_empty() {
                return;
            }
            ui.add_space(4.0);
            inspector::grid(ui, "shader values", |ui| {
                let hint = "Use the value from the shader file";
                values(ui, shader, &mut file.values, &|field| field.usual, hint);
                for image in &shader.images {
                    let label = readable(&image.name);
                    inspector::name(ui, label).on_hover_text(match image.help.is_empty() {
                        true => "An image of the shader file",
                        false => &image.help,
                    });
                    let mut chosen = file.images.get(&image.name).cloned();
                    let id = format!("shader image {}", image.name);
                    inspector::texture_field(ui, &id, &self.names.images, &mut chosen);
                    match chosen {
                        Some(chosen) => file.images.insert(image.name.clone(), chosen),
                        None => file.images.remove(&image.name),
                    };
                    ui.end_row();
                }
            });
        });
    }

    fn shader_choice(&mut self, ui: &mut Ui, material: &str, file: &mut MaterialFile) {
        let before = file.shader.clone();
        // The buttons come first, from the right, and the list gets what is left.
        let size = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
        let from_right = egui::Layout::right_to_left(egui::Align::Center);
        ui.allocate_ui_with_layout(size, from_right, |ui| {
            let between = ui.spacing().item_spacing.x;
            ui.spacing_mut().item_spacing.x = 2.0;
            let button = Tool::new(icons::PLUS_CIRCLE, "Make a new shader file");
            if button.color(GOOD).show(ui).clicked() {
                self.dialog = Some(Dialog::NewShader(
                    file_label(material),
                    Some(material.into()),
                ));
            }
            let button = Tool::new(icons::ARROW_SQUARE_OUT, "Open the shader file");
            let button = button.color(BLUE).enabled(before.is_some());
            if button.show(ui).clicked() {
                if let Some(name) = &before {
                    self.open_script(name);
                }
            }
            ui.add_space(between);
            let label = before.as_deref().map_or("None".into(), file_label);
            let list = widgets::combo("shader file")
                .selected_text(label)
                .truncate()
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut file.shader, None, "None");
                    for option in self.shader_files() {
                        let choice = Some(option.clone());
                        ui.selectable_value(&mut file.shader, choice, file_label(&option))
                            .on_hover_text(option);
                    }
                });
            if let Some(name) = &before {
                list.response.on_hover_text(name);
            }
        });
    }

    /// The `ShaderValues` component: values for this object alone.
    pub fn shader_values_inspector(&mut self, ui: &mut Ui, id: Id, text: &RawValue) {
        let before: ShaderValues = match text.into_rust() {
            Ok(values) => values,
            Err(problem) => {
                ui.colored_label(ui.visuals().warn_fg_color, problem.to_string());
                return;
            }
        };
        let world = &self.live.app.world;
        let material = self.live.entity(id).and_then(|entity| {
            let material = world.get::<MeshRenderer>(entity)?.material;
            world.resource::<Assets<Material>>().get(material)
        });
        let shader = material.and_then(|material| {
            let shaders = world.resource::<Assets<Shader>>();
            shaders.get(material.shader?)
        });
        let (Some(material), Some(shader)) = (material, shader) else {
            let words = "Its material has no shader file, so there are no values to change.";
            ui.label(RichText::new(words).color(WEAK));
            return;
        };
        if let Some(problem) = &shader.problem {
            let words = widgets::label(icons::WARNING, ERROR, &problem.to_string());
            ui.add(egui::Label::new(words).wrap());
        }
        if shader.fields.is_empty() && shader.problem.is_none() {
            ui.label(RichText::new("Its shader file has no values.").color(WEAK));
            return;
        }
        let mut changed = before.clone();
        let of_material = |field: &ShaderField| {
            let value = material.values.get(&field.name);
            let fits = |value: &&ShaderValue| value.numbers().len() == field.kind.count();
            value.filter(fits).copied().unwrap_or(field.usual)
        };
        inspector::grid(ui, "values of the object", |ui| {
            let hint = "Use the value from the material";
            values(ui, shader, &mut changed.0, &of_material, hint);
        });
        if changed != before {
            match RawValue::from_rust(&changed) {
                Ok(text) => self.document.edit(id, |node| {
                    node.components.insert("ShaderValues".into(), text);
                }),
                Err(error) => log::error!("`ShaderValues`: {error}"),
            }
        }
    }
}

/// One row for each value. Only those that differ from the usual ones are kept,
/// so changing the file still reaches everything else.
fn values(
    ui: &mut Ui,
    shader: &Shader,
    own: &mut BTreeMap<String, ShaderValue>,
    usual: &dyn Fn(&ShaderField) -> ShaderValue,
    reset_hint: &str,
) {
    for field in &shader.fields {
        let usual = usual(field);
        let known = own.get(&field.name).copied();
        let known = known.filter(|value| value.numbers().len() == field.kind.count());
        let mut value = known.unwrap_or(usual);
        let label = RichText::new(readable(&field.name));
        let label = inspector::name(
            ui,
            match known {
                Some(_) => label.color(BLUE),
                None => label,
            },
        );
        if !field.help.is_empty() {
            label.on_hover_text(&field.help);
        }
        ui.horizontal(|ui| {
            value_field(ui, field, &mut value);
            let reset = known.is_some()
                && ui
                    .small_button(icons::ARROW_COUNTER_CLOCKWISE)
                    .on_hover_text(reset_hint)
                    .clicked();
            if reset {
                value = usual;
            }
        });
        ui.end_row();
        if value == usual {
            own.remove(&field.name);
        } else {
            own.insert(field.name.clone(), value);
        }
    }
}

/// Room for the button that takes a value back.
const RESET: f32 = 30.0;

fn value_field(ui: &mut Ui, field: &ShaderField, value: &mut ShaderValue) {
    match (field.kind, value.numbers_mut()) {
        (ShaderKind::Color, [r, g, b, a]) => {
            let mut color = [*r, *g, *b, *a];
            if ui.color_edit_button_rgba_unmultiplied(&mut color).changed() {
                [*r, *g, *b, *a] = color;
            }
        }
        (ShaderKind::Number, [number]) => match field.range {
            Some((low, high)) => {
                ui.spacing_mut().slider_width -= RESET;
                let digits = if high - low < 0.1 { 4 } else { 2 };
                ui.add(egui::Slider::new(number, low..=high).max_decimals(digits));
            }
            None => {
                let speed = (number.abs() * 0.01).clamp(0.01, 10.0);
                inspector::number(ui, DragValue::new(number).speed(speed).max_decimals(3));
            }
        },
        (_, numbers) => {
            let count = numbers.len();
            ui.scope(|ui| {
                ui.set_max_width(ui.available_width() - RESET);
                for (index, number) in numbers.iter_mut().enumerate() {
                    let mut drag = DragValue::new(number).speed(0.02).max_decimals(3);
                    if let Some((low, high)) = field.range {
                        drag = drag.range(low..=high);
                    }
                    inspector::axis_field(ui, index, count, drag);
                }
            });
        }
    }
}
