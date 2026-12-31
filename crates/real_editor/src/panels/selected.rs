//! What the Inspector shows about objects, materials, prefabs and the scene.

use super::hierarchy::{eye_hint, eye_of};
use crate::document::Id;
use crate::icons;
use crate::inspector::{self, readable, Fields};
use crate::theme::*;
use crate::widgets::{self, Tool as Button};
use crate::workspace::{file_label, Action, Workspace};
use egui::{Color32, RichText, Ui};
use real_runtime::AssetKind;
use std::sync::Arc;

impl Workspace {
    pub(super) fn inspector_tab(&mut self, ui: &mut Ui) {
        self.collect_names();
        ui.spacing_mut().item_spacing.y = 0.0;
        if self.play.is_some() {
            let note = egui::Frame::new()
                .fill(mix(BACKGROUND, GOOD, 0.16))
                .inner_margin(egui::Margin::symmetric(12, 7));
            note.show(ui, |ui| {
                ui.set_width(ui.available_width());
                let words = "The game is running. Stop it to edit.";
                ui.label(widgets::label(icons::PLAY_CIRCLE, GOOD, words));
            });
        }
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                if self.play.is_some() {
                    ui.disable();
                }
                if let Some(name) = self.material.clone() {
                    self.material_inspector(ui, &name);
                } else if let Some(&id) = self.selection.last() {
                    self.entity_inspector(ui, id);
                } else {
                    self.scene_inspector(ui);
                }
                ui.add_space(12.0);
            });
    }

    fn material_inspector(&mut self, ui: &mut Ui, name: &str) {
        let picture = self.thumb(ui.ctx(), AssetKind::Material, name);
        let icon = (icons::of_asset(AssetKind::Material), PINK);
        head(ui, icon, picture, |ui| {
            ui.label(RichText::new(file_label(name)).font(medium(HEADING)));
            let below = RichText::new(name).size(11.5).color(WEAK);
            ui.add(egui::Label::new(below).truncate());
        });
        let Some(file) = self.document.materials.get(name).cloned() else {
            widgets::settings(ui, |ui| {
                ui.label(match name.split_once('#') {
                    Some((model, _)) => format!("This material belongs to {model}."),
                    None => "This material comes with the engine.".into(),
                });
                ui.add_space(8.0);
                if widgets::primary(ui, icons::COPY, "Make a copy to change", true).clicked() {
                    self.new_material(Some(name));
                }
            });
            return;
        };
        let mut changed = (*file).clone();
        if matches!(
            changed.surface,
            real_engine::prelude::Surface::Lit | real_engine::prelude::Surface::Toon
        ) {
            let behind = self.texture_behind(name);
            let icon = icons::of_asset(AssetKind::Texture);
            let (words, hint) = match behind {
                Some(_) => (
                    "Change its texture…",
                    "Opens the texture that this material shows",
                ),
                None => (
                    "Texture generator…",
                    "Draws grass, bricks, snow and others, with a material for each",
                ),
            };
            let button = widgets::settings(ui, |ui| widgets::secondary(ui, icon, words));
            let button = button.on_hover_text(hint);
            self.spots.push(("material texture".into(), button.rect));
            if button.clicked() {
                self.open_texture(behind.as_deref());
            }
        }
        let id = egui::Id::unique("material section");
        let (open, _) = widgets::section(ui, id, icon.0, icon.1, "Surface", false);
        if open {
            widgets::settings(ui, |ui| {
                inspector::material(ui, &mut changed, &self.names.images);
            });
        }
        if changed.surface.takes_shader() {
            self.shader_section(ui, name, &mut changed);
        }
        if changed != *file {
            self.document
                .materials
                .insert(name.into(), Arc::new(changed));
        }
    }

    /// What stands for the scene's settings while a prefab is edited, which
    /// has no sky of its own.
    fn prefab_inspector(&mut self, ui: &mut Ui) {
        let name = self.open_name().to_string();
        let picture = self.thumb(ui.ctx(), AssetKind::Prefab, &name);
        head(ui, (icons::PACKAGE, BLUE), picture, |ui| {
            ui.label(RichText::new(file_label(&name)).font(medium(HEADING)));
            let words = "Select an object to see its settings.";
            let words = RichText::new(words).size(11.5).color(WEAK);
            ui.add(egui::Label::new(words).truncate());
        });
        widgets::settings(ui, |ui| {
            ui.label(
                "You are editing this prefab. Its copies change when you save it, in every \
                 scene, and keep what was changed on them alone.",
            );
            ui.add_space(4.0);
            ui.weak("The light and the sky here are only for editing.");
        });
    }

    fn scene_inspector(&mut self, ui: &mut Ui) {
        match self.prefab() {
            Some(_) => self.prefab_inspector(ui),
            None => self.sky_inspector(ui),
        }
        let id = egui::Id::unique("project section");
        let (open, _) = widgets::section(ui, id, icons::GEAR_SIX, GRAY, "Project", false);
        if open {
            widgets::settings(ui, |ui| self.project_settings(ui));
        }
        let id = egui::Id::unique("engine section");
        let name = "A Real Engine";
        let (open, _) = widgets::section(ui, id, icons::DIAMOND, YELLOW, name, false);
        if open {
            let updates = self.updates.clone();
            widgets::settings(ui, |ui| {
                crate::updates::section(ui, &mut updates.borrow_mut(), &mut self.spots);
            });
        }
    }

    /// Morning, day, evening and night, below the settings of the sun.
    fn day_buttons(&mut self, ui: &mut Ui) {
        let Some(day) = self.document.day() else {
            return;
        };
        if let Some(hour) = inspector::day_times(ui, Some(&day), &mut self.spots) {
            self.document.set_day(Some(real_runtime::DayCycle {
                hour,
                real_time: false,
                ..day
            }));
        }
    }

    fn sky_inspector(&mut self, ui: &mut Ui) {
        head(ui, (icons::FILM_SLATE, APRICOT), None, |ui| {
            ui.label(RichText::new(file_label(&self.scene_name)).font(medium(HEADING)));
            let words = "Select an object to see its settings.";
            let words = RichText::new(words).size(11.5).color(WEAK);
            ui.add(egui::Label::new(words).truncate());
        });
        let mut environment = (*self.document.environment).clone();
        let day = self.document.day();
        let images = &self.names.images;
        let picked = inspector::environment(ui, &mut environment, images, day, &mut self.spots);
        if environment != *self.document.environment {
            self.document.environment = Arc::new(environment);
        }
        if let Some(day) = picked.day {
            self.document.set_day(day);
        }
        if let Some(sky) = picked.sky {
            self.document.set_sky(sky);
        }
    }

    fn entity_inspector(&mut self, ui: &mut Ui, id: Id) {
        let Some(node) = self.document.get(id).cloned() else {
            return;
        };
        let picture = node.prefab.as_deref().and_then(|prefab| {
            let kind = AssetKind::of(prefab)?;
            self.thumb(ui.ctx(), kind, prefab)
        });
        let mut name = node.name.clone();
        let changed = head(ui, icons::of_node(&node), picture, |ui| {
            wells(ui);
            let field = egui::TextEdit::singleline(&mut name)
                .hint_text("Name")
                .font(medium(14.0))
                .margin(egui::Margin::symmetric(8, 4))
                .desired_width(ui.available_width() - 34.0);
            let mut changed = false;
            ui.horizontal(|ui| {
                changed = ui.add(field).changed();
                let eye = Button::new(eye_of(node.is_off()), eye_hint(node.is_off())).show(ui);
                self.spots.push(("eye".into(), eye.rect));
                if eye.clicked() {
                    self.switch(id);
                }
            });
            ui.add_space(4.0);
            let chosen = self.selection.len();
            let (words, color) = match &node.prefab {
                _ if chosen > 1 => (
                    format!("{chosen} objects selected, this is the last one"),
                    YELLOW,
                ),
                _ if node.is_off() => ("Switched off when the game starts".into(), YELLOW),
                Some(prefab) => (format!("From {}", file_label(prefab)), BLUE),
                None => match node.components.len() {
                    1 => ("1 component".into(), WEAK),
                    count => (format!("{count} components"), WEAK),
                },
            };
            let words = RichText::new(words).size(12.0).color(color);
            let line = ui.add(egui::Label::new(words).truncate());
            if let Some(prefab) = &node.prefab {
                line.on_hover_text(format!(
                    "{prefab}\nComponents listed here replace the prefab's own."
                ));
            }
            changed
        });
        if changed {
            self.document.edit(id, |node| node.name = name);
        }

        if let Some(prefab) = &node.prefab {
            self.prefab_note(ui, prefab);
        }

        let registry = self.registry();
        // The eye next to the name is for this one.
        let mut names: Vec<&String> = node.components.keys().collect();
        names.retain(|name| *name != real_scene::OFF);
        names.sort_by_key(|name| {
            let first = ["Transform", "UiElement", "Scripts", "Events"];
            let place = first.iter().position(|first| first == name);
            (place.unwrap_or(first.len()), *name)
        });
        for name in names {
            let text = &node.components[name];
            let (icon, color) = icons::of_component(name);
            let section = egui::Id::unique(("component", name));
            let removable = name != "Transform";
            let (open, remove) =
                widgets::section(ui, section, icon, color, &readable(name), removable);
            if open {
                widgets::settings(ui, |ui| {
                    ui.push_id(name, |ui| {
                        self.component_body(ui, id, &registry, name, text)
                    });
                });
            } else {
                ui.add_space(1.0);
            }
            if remove {
                self.document.edit(id, |node| {
                    node.components.remove(name);
                });
            }
        }

        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            let button = Button::new(icons::PLUS, "Give this object something new")
                .text("Add component")
                .color(GOOD)
                .raised();
            button.menu(ui, |ui| self.component_menu(ui, id, &node, &registry));
        });
    }

    /// Says what changes here do, and leads to the prefab itself.
    fn prefab_note(&mut self, ui: &mut Ui, prefab: &str) {
        if AssetKind::of(prefab) != Some(AssetKind::Prefab) {
            return;
        }
        // Narrower than this, the note stands below the button.
        const BESIDE: f32 = 150.0;
        let note = || {
            let words = RichText::new("Changes below are only for this copy.");
            egui::Label::new(words.size(12.0).color(WEAK)).wrap()
        };
        widgets::settings(ui, |ui| {
            let mut noted = false;
            ui.horizontal(|ui| {
                let edit =
                    Button::new(icons::PENCIL_SIMPLE, "Change the prefab and all its copies");
                let edit = edit.text("Edit prefab").color(BLUE).raised().show(ui);
                self.spots.push(("edit prefab".into(), edit.rect));
                if edit.clicked() {
                    self.run(Action::EditPrefab(prefab.into()));
                }
                if ui.available_width() >= BESIDE {
                    ui.add(note());
                    noted = true;
                }
            });
            if !noted {
                ui.add(note());
            }
        });
    }

    fn component_body(
        &mut self,
        ui: &mut Ui,
        id: Id,
        registry: &real_scene::Registry,
        name: &str,
        text: &real_scene::RawValue,
    ) {
        ui.spacing_mut().item_spacing.y = 5.0;
        if name == "Scripts" {
            self.script_inspector(ui, id, text);
            return;
        }
        if name == "Events" {
            self.events_inspector(ui, id, text);
            return;
        }
        if name == "GeometryNodes" {
            self.geometry_inspector(ui, id, text);
            return;
        }
        if name == "ShaderValues" {
            self.shader_values_inspector(ui, id, text);
            return;
        }
        let (mut value, choices) = match registry.open(name, text) {
            Ok(opened) => opened,
            Err(problem) => {
                ui.colored_label(ui.visuals().warn_fg_color, problem);
                return;
            }
        };
        let mut fields = Fields {
            registry,
            names: &self.names,
            angles: &mut self.angles,
            owner: id,
        };
        if fields.component(ui, name, &mut value, &choices) {
            match registry.close(name, &value) {
                Ok(new) => {
                    let new = inspector::of_new_kind(name, text, &new).unwrap_or(new);
                    self.document.edit(id, |node| {
                        node.components.insert(name.into(), new);
                    });
                }
                Err(problem) => log::error!("`{name}`: {problem}"),
            }
        }
        match name {
            "MeshRenderer" => self.material_link(ui, id, name),
            "Terrain" => self.ground_links(ui, id),
            "Prop" | "Figure" => self.made_links(ui, id),
            "Tilemap" => self.tilemap_links(ui, id),
            "BouncedLight" => self.light_links(ui),
            "DayCycle" => self.day_buttons(ui),
            _ => {}
        }
    }

    /// Everything the object does not have yet, with scripts at the top.
    fn component_menu(
        &mut self,
        ui: &mut Ui,
        id: Id,
        node: &crate::document::Node,
        registry: &real_scene::Registry,
    ) {
        ui.set_min_width(230.0);
        self.script_menu(ui, id);
        ui.separator();
        let area = egui::ScrollArea::vertical().max_height(420.0);
        area.show(ui, |ui| {
            for name in registry.names().filter(|name| *name != real_scene::OFF) {
                let (icon, color) = icons::of_component(name);
                let missing = !node.components.contains_key(name);
                if missing && widgets::entry(ui, icon, color, &readable(name)) {
                    self.add_component(id, name);
                }
            }
        });
    }

    /// Leads to the material that a component of an object uses.
    pub fn material_link(&mut self, ui: &mut Ui, id: Id, component: &str) {
        let renderer = self.document.get(id).and_then(|node| {
            let text = node.components.get(component)?;
            self.registry().open(component, text).ok()
        });
        let Some((real_scene::Value::Struct(_, fields), _)) = renderer else {
            return;
        };
        let material = fields.into_iter().find(|(name, _)| *name == "material");
        if let Some((_, real_scene::Value::Text(name))) = material {
            let label = widgets::label(icons::PALETTE, PINK, "Edit material");
            if ui.button(label).clicked() {
                self.material = Some(name);
            }
        }
    }
}

/// The top of the inspector: a picture or an icon, and beside it what is
/// shown.
fn head<R>(
    ui: &mut Ui,
    (icon, color): (&str, Color32),
    picture: Option<egui::TextureId>,
    content: impl FnOnce(&mut Ui) -> R,
) -> R {
    let frame = egui::Frame::new().inner_margin(egui::Margin::symmetric(12, 10));
    let shown = frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let place = widgets::badge(ui, icon, color, 50.0);
            if let Some(picture) = picture {
                let source = egui::load::SizedTexture::new(picture, place.size());
                egui::Image::new(source)
                    .corner_radius(7.0)
                    .paint_at(ui, place);
            }
            ui.vertical(|ui| {
                ui.add_space(3.0);
                content(ui)
            })
            .inner
        })
        .inner
    });
    shown.inner
}
