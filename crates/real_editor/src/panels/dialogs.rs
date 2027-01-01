//! Questions in front of everything else.

use crate::icons;
use crate::scripts::choose_language;
use crate::theme::*;
use crate::widgets;
use crate::workspace::{file_label, Chosen, Dialog, Next, Workspace};
use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{Color32, Key, Ui};
use real_runtime::AssetKind;

impl Workspace {
    pub fn dialogs(&mut self, context: &egui::Context) {
        self.follow_worlds();
        self.follow_sprites();
        self.follow_light();
        self.follow_urage(Some(context));
        self.follow_chosen();
        self.follow_export();
        self.ask(context);
        // In front of the questions.
        self.choosing.cover(context);
        if let Some(exporting) = &self.exporting {
            exporting.cover(context);
        }
    }

    /// Uses the files or the folder that the user chose.
    fn follow_chosen(&mut self) {
        let Some((wish, files)) = self.choosing.answer() else {
            return;
        };
        match wish {
            Chosen::Import => self.import(files),
            Chosen::Export(target) => {
                self.exporting = Some(self.export_aside(target, &files[0]));
            }
            Chosen::Palette => {
                let made = self.import_palette(&files[0]);
                self.use_palette(made);
            }
            Chosen::Picture => self.choose_picture_file(&files[0]),
        }
    }

    /// The question that is open.
    fn ask(&mut self, context: &egui::Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let mut recover = None;
        let mut export = None;
        // Each button returns whether to keep the dialog open.
        let frame = egui::Frame::popup(&context.global_style()).inner_margin(20);
        let modal = egui::Modal::new(egui::Id::unique("dialog")).frame(frame);
        let modal = modal.show(context, |ui| {
            ui.set_width(360.0);
            match &mut dialog {
                Dialog::Unsaved(next) => {
                    widgets::title(ui, icons::FLOPPY_DISK, BLUE, "Save your changes?");
                    let name = file_label(self.open_name());
                    ui.label(match self.prefab() {
                        Some(_) => format!(
                            "The prefab {name} has unsaved changes. Saving changes all of its \
                             copies."
                        ),
                        None => format!("{name} has unsaved changes."),
                    });
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if widgets::primary(ui, icons::FLOPPY_DISK, "Save", true).clicked() {
                            if self.save() {
                                self.go(next.clone());
                            }
                            return false;
                        }
                        if widgets::secondary(ui, "", "Don't save").clicked() {
                            self.go_without_saving(next.clone());
                            return false;
                        }
                        !widgets::secondary(ui, "", "Cancel").clicked()
                    })
                    .inner
                }
                Dialog::NewScene(name, from) => {
                    let title = match from {
                        Some(from) => format!("Copy of {}", file_label(from)),
                        None => "New scene".into(),
                    };
                    match ask_name(ui, (icons::FILM_SLATE, APRICOT, &title), name, |_| {}) {
                        Answer::Waiting => true,
                        Answer::Cancelled => false,
                        Answer::Name(name) => {
                            self.go(Next::NewScene(name, from.clone()));
                            false
                        }
                    }
                }
                Dialog::NewScript(name, owner, language) => {
                    let choose = |ui: &mut Ui| choose_language(ui, language);
                    match ask_name(ui, (icons::CODE, YELLOW, "New script"), name, choose) {
                        Answer::Waiting => true,
                        Answer::Cancelled => false,
                        Answer::Name(name) => {
                            self.new_script(&name, *owner, *language);
                            false
                        }
                    }
                }
                Dialog::NewShader(name, material) => {
                    let icon = icons::of_asset(AssetKind::Shader);
                    match ask_name(ui, (icon, CYAN, "New shader"), name, |_| {}) {
                        Answer::Waiting => true,
                        Answer::Cancelled => false,
                        Answer::Name(name) => {
                            self.new_shader(&name, material.as_deref());
                            false
                        }
                    }
                }
                Dialog::NewGeometry(name, owner) => {
                    let icon = icons::of_asset(AssetKind::Geometry);
                    match ask_name(ui, (icon, CYAN, "New geometry nodes"), name, |_| {}) {
                        Answer::Waiting => true,
                        Answer::Cancelled => false,
                        Answer::Name(name) => {
                            self.new_geometry(&name, *owner);
                            false
                        }
                    }
                }
                Dialog::Worlds => crate::via::show(ui, self),
                Dialog::Sprite => crate::sprites::show(ui, self),
                Dialog::FakeScene => crate::sprites::scene::show(ui, self),
                Dialog::Texture => crate::textures::show(ui, self),
                Dialog::NewModel => crate::new_model::show(ui, self),
                Dialog::CleanUp(cleaning) => crate::clean::show(ui, self, cleaning),
                Dialog::Tileset(window) => window.show(ui, self),
                Dialog::Export => {
                    let javascript = self.javascript();
                    let was = javascript.is_fast(self.project.settings.fast_javascript);
                    let mut fast = was;
                    let choice = javascript.any.then_some(&mut fast);
                    let (open, target) = crate::export::choose(ui, choice);
                    if fast != was {
                        self.set_fast_javascript(fast);
                    }
                    export = target;
                    open
                }
                Dialog::Exported(result) => crate::export::show(ui, result, self.silent),
                Dialog::Recover(_) => {
                    let title = "Recover unsaved work?";
                    widgets::title(ui, icons::CLOCK_COUNTER_CLOCKWISE, YELLOW, title);
                    ui.label("The editor was closed without saving, but it kept a copy.");
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        let icon = icons::CLOCK_COUNTER_CLOCKWISE;
                        if widgets::primary(ui, icon, "Recover", true).clicked() {
                            recover = Some(true);
                        }
                        if widgets::secondary(ui, "", "Discard").clicked() {
                            recover = Some(false);
                        }
                    });
                    recover.is_none()
                }
            }
        });
        let cancelled = modal.should_close()
            && match dialog {
                Dialog::Recover(_) => false,
                Dialog::Texture => !self.texture_asks(),
                _ => true,
            };
        if let Some(target) = export {
            self.export_asking(target);
        }
        if let Some(yes) = recover {
            if let (true, Dialog::Recover(recovery)) = (yes, dialog) {
                self.recover(*recovery);
            } else {
                self.forget_recovery();
            }
        } else if modal.inner && !cancelled && self.dialog.is_none() {
            self.dialog = Some(dialog);
        } else if matches!(dialog, Dialog::Sprite) {
            self.close_sprite();
        } else if matches!(dialog, Dialog::Texture) {
            self.close_texture();
        }
    }
}

enum Answer {
    Waiting,
    Cancelled,
    Name(String),
}

/// Asks for a name that can be used for a file.
fn ask_name(
    ui: &mut Ui,
    (icon, color, title): (&str, Color32, &str),
    name: &mut String,
    more: impl FnOnce(&mut Ui),
) -> Answer {
    widgets::title(ui, icon, color, title);
    let field = egui::TextEdit::singleline(name)
        .margin(egui::Margin::symmetric(10, 7))
        .desired_width(f32::INFINITY);
    let field = ui.add(field);
    let entered = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    // The name can be typed at once, over the one that is there.
    if ui.memory(|memory| memory.focused().is_none()) {
        field.request_focus();
        let mut state = TextEditState::load(ui.ctx(), field.id).unwrap_or_default();
        let all = CCursorRange::two(CCursor::new(0), CCursor::new(name.chars().count()));
        state.cursor.set_char_range(Some(all));
        state.store(ui.ctx(), field.id);
    }
    ui.add_space(4.0);
    more(ui);
    ui.add_space(12.0);
    let forbidden = |c: char| c.is_control() || r#"\/:*?"<>|."#.contains(c);
    let usable = !name.trim().is_empty() && !name.contains(forbidden);
    ui.horizontal(|ui| {
        let create = widgets::primary(ui, icons::CHECK_CIRCLE, "Create", usable);
        if create.clicked() || (entered && usable) {
            return Answer::Name(name.trim().into());
        }
        if widgets::secondary(ui, "", "Cancel").clicked() {
            return Answer::Cancelled;
        }
        Answer::Waiting
    })
    .inner
}
