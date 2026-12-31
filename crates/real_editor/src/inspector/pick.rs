//! Choosing an icon, a font or another name.

use crate::icons;
use crate::widgets;
use egui::{RichText, Ui};

pub fn pick_name(ui: &mut Ui, path: &str, names: &[String], name: &mut String) -> bool {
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
pub(super) fn pick_icon(ui: &mut Ui, id: (u64, &str), name: &mut String) -> bool {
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
