//! The window for worlds, under File.

use egui::{RichText, Ui};

use super::{Work, FOLDER, VERSION};
use crate::icons;
use crate::theme::*;
use crate::widgets;
use crate::workspace::Workspace;

const WIDTH: f32 = 460.0;
const LIST_HEIGHT: f32 = 220.0;
const PAGE: &str = "https://github.com/softmarshmallow/via";

/// Returns whether to keep the window open.
pub fn show(ui: &mut Ui, workspace: &mut Workspace) -> bool {
    ui.set_width(WIDTH);
    widgets::title(ui, icons::MOUNTAINS, GREEN, "Worlds");
    ui.label("Describe ground, streams, roads, houses and woods in a text file, and Via builds a world from it.");
    ui.add_space(12.0);
    let busy = workspace.worlds.work().cloned();
    if let Some(work) = &busy {
        // The picture has to go on while something runs.
        ui.ctx().request_repaint();
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(match work {
                Work::Installing => {
                    "Downloading and installing Via. This can take a minute.".into()
                }
                Work::Building(name) => format!("Building {name}…"),
            });
        });
        ui.add_space(12.0);
    }
    if workspace.worlds.installed() {
        list(ui, workspace, busy.is_some());
    } else if busy.is_none() {
        offer(ui, workspace);
    }
    if let Some(news) = &workspace.worlds.news {
        ui.add_space(12.0);
        let (icon, color, text) = match news {
            Ok(text) => (icons::CHECK_CIRCLE, GOOD, text),
            Err(text) => (icons::WARNING_CIRCLE, ui.visuals().error_fg_color, text),
        };
        egui::ScrollArea::vertical()
            .id_salt("news")
            .max_height(LIST_HEIGHT)
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.label(RichText::new(icon).font(solid(16.0)).color(color));
                    ui.add(egui::Label::new(text).wrap());
                });
            });
    }
    ui.add_space(14.0);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        !widgets::secondary(ui, "", "Close").clicked()
    })
    .inner
}

/// Via is not there yet.
fn offer(ui: &mut Ui, workspace: &mut Workspace) {
    ui.label(format!(
        "Via is a free program (MIT license) that is not part of this engine. Version {VERSION} and \
         NumPy are downloaded from PyPI, about 35 MB, into a folder of their own. It needs Python \
         3.11 or newer. Your finished games will not need any of it."
    ));
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let text = "Download and install";
        let button = widgets::primary(ui, icons::DOWNLOAD_SIMPLE, text, true);
        if button.clicked() && !workspace.silent {
            workspace.worlds.install();
        }
        ui.hyperlink_to("About Via", PAGE);
    });
}

fn list(ui: &mut Ui, workspace: &mut Workspace, busy: bool) {
    let names = workspace.worlds_there();
    let mut problem = None;
    if !names.is_empty() {
        egui::ScrollArea::vertical()
            .id_salt("worlds")
            .max_height(LIST_HEIGHT)
            .show(ui, |ui| {
                for name in &names {
                    ui.horizontal(|ui| {
                        ui.label(widgets::label(icons::MOUNTAINS, GREEN, name));
                        let right = egui::Layout::right_to_left(egui::Align::Center);
                        ui.with_layout(right, |ui| {
                            let build =
                                egui::Button::new(widgets::label(icons::HAMMER, APRICOT, "Build"));
                            let build = ui.add_enabled(!busy, build);
                            workspace.spots.push((format!("build {name}"), build.rect));
                            if build.clicked() {
                                problem = workspace.build_world(name).err();
                            }
                            let edit = widgets::label(icons::PENCIL_SIMPLE, GRAY, "Edit text");
                            if ui.button(edit).clicked() && !workspace.silent {
                                crate::scripts::open_file(&workspace.world_file(name));
                            }
                        });
                    });
                }
            });
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);
    }
    ui.horizontal(|ui| {
        let field = egui::TextEdit::singleline(&mut workspace.worlds.new_name)
            .hint_text("Name of a new world")
            .margin(egui::Margin::symmetric(10, 7))
            .desired_width(200.0);
        let entered =
            ui.add(field).lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        let named = !workspace.worlds.new_name.trim().is_empty();
        let make = widgets::primary(ui, icons::PLUS_CIRCLE, "New world", named);
        if make.clicked() || (entered && named) {
            let name = workspace.worlds.new_name.clone();
            match workspace.write_world(&name, None) {
                Ok(_) => workspace.worlds.new_name.clear(),
                Err(text) => problem = Some(text),
            }
        }
    });
    ui.add_space(4.0);
    ui.weak(format!(
        "A new world starts with a small example. Its text is in the folder {FOLDER} of the project."
    ));
    if let Some(problem) = problem {
        workspace.worlds.news = Some(Err(problem));
    }
}
