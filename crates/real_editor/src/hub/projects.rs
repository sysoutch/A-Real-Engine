//! The page with the projects that were opened lately.

use egui::{vec2, Align, Align2, Layout, Rect, ScrollArea, Sense, Ui};

use super::recent::Entry;
use super::widgets::{self, Weight};
use super::{Chosen, Hub, Outcome, Page};
use crate::choosing::What;
use crate::icons;
use crate::templates::{Kind, PLATFORMS};
use crate::theme::*;

/// The picture of a project, and a smaller one for narrow windows.
const PICTURE: egui::Vec2 = vec2(149.0, 84.0);
const SMALL_PICTURE: egui::Vec2 = vec2(96.0, 54.0);
/// Around the picture.
const EDGE: f32 = 8.0;
/// Below this width, a row has no room for the platforms.
const ROOMY: f32 = 620.0;
const SEARCH_FROM: usize = 6;
const SCROLL_BAR: f32 = 14.0;

fn open_folder(hub: &mut Hub) {
    let window = rfd::AsyncFileDialog::new().set_title("Open the folder of a project");
    hub.choosing.ask(Chosen::Project, What::Folder, window);
}

/// The two things this page can start.
fn actions(hub: &mut Hub, ui: &mut Ui, new_first: bool) {
    let new = |hub: &mut Hub, ui: &mut Ui| {
        let button = widgets::button(ui, icons::PLUS, "New project", Weight::Primary, true, None);
        hub.spots.push(("new project".into(), button.rect));
        if button.clicked() {
            hub.go(Page::NewProject);
        }
    };
    let open = |hub: &mut Hub, ui: &mut Ui| {
        let (icon, label) = (icons::FOLDER_OPEN, "Open folder…");
        if widgets::button(ui, icon, label, Weight::Secondary, true, None).clicked() {
            open_folder(hub);
        }
    };
    ui.spacing_mut().item_spacing.x = GAP;
    if new_first {
        new(hub, ui);
        open(hub, ui);
    } else {
        open(hub, ui);
        new(hub, ui);
    }
}

pub fn show(hub: &mut Hub, ui: &mut Ui) -> Option<Outcome> {
    let mut outcome = None;
    let empty = hub.recent.entries.is_empty();
    ui.horizontal(|ui| {
        widgets::text(ui, "Projects", TITLE, TEXT);
        // An empty page has the buttons in its middle instead.
        if !empty {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                actions(hub, ui, true);
            });
        }
    });
    ui.add_space(18.0);

    if let Some(problem) = hub.problem.clone() {
        if banner(ui, icons::WARNING, &problem, ERROR) {
            hub.problem = None;
        }
    }
    if let Some(id) = &hub.kept_entry {
        let words = format!(
            "Open or make a project to see “{}” in its library.",
            id.replace('-', " ")
        );
        if banner(ui, icons::STOREFRONT, &words, GREEN) {
            hub.kept_entry = None;
        }
    }
    if empty {
        ui.add_space((ui.available_height() * 0.5 - 150.0).max(20.0));
        widgets::empty(
            ui,
            icons::FOLDER_DASHED,
            "No projects yet",
            "Make one from a preset, or open a folder that has a project in it.",
        );
        ui.add_space(20.0);
        let new = widgets::size_of_button(ui, "New project");
        let open = widgets::size_of_button(ui, "Open folder…");
        let indent = (ui.available_width() - new.x - open.x - GAP) * 0.5;
        ui.horizontal(|ui| {
            ui.add_space(indent.max(0.0));
            ui.spacing_mut().item_spacing.x = 0.0;
            actions(hub, ui, true);
        });
        return outcome;
    }

    if hub.recent.entries.len() >= SEARCH_FROM {
        let width = 340.0_f32.min(ui.available_width());
        crate::widgets::search(ui, &mut hub.search, "Search projects", width);
        ui.add_space(14.0);
    }
    let wanted = hub.search.trim().to_lowercase();
    let fits = |entry: &&Entry| {
        let folder = entry.folder.display().to_string().to_lowercase();
        wanted.is_empty() || entry.name.to_lowercase().contains(&wanted) || folder.contains(&wanted)
    };
    let shown: Vec<Entry> = hub.recent.entries.iter().filter(fits).cloned().collect();
    if shown.is_empty() {
        ui.add_space(60.0);
        let words = format!(
            "No project has “{}” in its name or folder.",
            hub.search.trim()
        );
        widgets::empty(ui, icons::MAGNIFYING_GLASS, "Nothing found", &words);
        return outcome;
    }

    let mut remove = None;
    // The scroll bar is beside the rows, so that they end where the buttons
    // above them end.
    let width = ui.available_width();
    let area = ui.available_rect_before_wrap();
    let area = area.with_max_x(area.right() + SCROLL_BAR);
    ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            for entry in &shown {
                match row(hub, ui, entry, width) {
                    Some(Click::Open) => outcome = Some(Outcome::Open(entry.folder.clone())),
                    Some(Click::Remove) => remove = Some(entry.folder.clone()),
                    None => {}
                }
            }
            ui.add_space(28.0);
        });
    });
    if let Some(folder) = remove {
        hub.recent.remove(&folder);
        hub.portraits.forget(&folder, hub.recent.quiet);
    }
    outcome
}

/// A line over the whole page. Whether it was closed.
fn banner(ui: &mut Ui, icon: &str, words: &str, color: egui::Color32) -> bool {
    let mut closed = false;
    let frame = egui::Frame::new()
        .fill(mix(CARD, color, 0.12))
        .corner_radius(RADIUS)
        .inner_margin(egui::Margin::symmetric(14, 10));
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        let close = 26.0;
        // One row as high as the button, with the text in its middle.
        let row = vec2(ui.available_width(), close);
        ui.allocate_ui_with_layout(row, Layout::left_to_right(Align::Center), |ui| {
            let room = ui.available_width() - close - 8.0;
            let middle = Layout::left_to_right(Align::Center);
            ui.allocate_ui_with_layout(vec2(room, close), middle, |ui| {
                ui.set_width(room);
                ui.spacing_mut().item_spacing.x = 8.0;
                ui.label(egui::RichText::new(icon).font(solid(17.0)).color(color));
                let words = egui::RichText::new(words).size(SMALL).color(color);
                ui.add(egui::Label::new(words).selectable(false).wrap());
            });
            let (rect, _) = ui.allocate_exact_size(vec2(close, close), Sense::hover());
            let id = ui.scope_id().with(("close", icon));
            if widgets::icon_button(ui, rect, id, icons::X, "Close").clicked() {
                closed = true;
            }
        });
    });
    ui.add_space(14.0);
    closed
}

enum Click {
    Open,
    Remove,
}

fn row(hub: &mut Hub, ui: &mut Ui, entry: &Entry, width: f32) -> Option<Click> {
    let sense = match entry.missing {
        true => Sense::hover(),
        false => Sense::click(),
    };
    let size = if width >= ROOMY {
        PICTURE
    } else {
        SMALL_PICTURE
    };
    let (rect, response) = ui.allocate_exact_size(vec2(width, size.y + EDGE * 2.0), sense);
    let remove_rect =
        Rect::from_center_size(rect.right_center() - vec2(28.0, 0.0), vec2(30.0, 30.0));
    hub.spots.push((format!("open {}", entry.name), rect));
    hub.spots
        .push((format!("remove {}", entry.name), remove_rect));
    if !ui.is_rect_visible(rect) {
        return None;
    }
    let lift = match entry.missing {
        true => 0.0,
        false => ui.ctx().animate_bool(response.id, response.hovered()),
    };
    let painter = ui.painter().clone();
    painter.rect_filled(rect, RADIUS, mix(CARD, CARD_HOVER, lift));
    if response.has_focus() {
        let stroke = egui::Stroke::new(1.5, ACCENT);
        painter.rect_stroke(rect, RADIUS, stroke, egui::StrokeKind::Inside);
    }

    let pale = |color| match entry.missing {
        true => mix(CARD, color, 0.55),
        false => color,
    };
    let corner = rect.left_center() + vec2(EDGE, -size.y * 0.5);
    let tile = Rect::from_min_size(corner, size);
    let (kind, tint) = match (entry.missing, entry.two_d) {
        (true, _) => (icons::FOLDER_DASHED, WEAK),
        (false, true) => icons::of_kind(Kind::TwoD),
        (false, false) => icons::of_kind(Kind::ThreeD),
    };
    let quiet = hub.recent.quiet;
    if let Some(picture) = hub.portraits.of(ui.ctx(), &entry.folder, quiet) {
        let light = if entry.missing { 90 } else { 255 };
        egui::Image::from_texture((picture, size))
            .corner_radius(CORNER)
            .tint(egui::Color32::from_white_alpha(light))
            .paint_at(ui, tile);
    } else {
        painter.rect_filled(tile, CORNER, mix(CARD, tint, 0.16));
        painter.text(
            tile.center(),
            Align2::CENTER_CENTER,
            kind,
            solid(34.0),
            pale(tint),
        );
    }

    // From the right: remove, the kind, the platforms.
    let middle = rect.center().y;
    let mut right = remove_rect.left() - 14.0;
    if entry.missing {
        let pill = widgets::pill(ui, egui::pos2(right, middle), "Folder not found", WARN);
        right = pill.left() - 14.0;
    } else {
        let label = if entry.two_d { "2D" } else { "3D" };
        let pill = widgets::pill(ui, egui::pos2(right, middle), label, tint);
        right = pill.left() - 16.0;
        if width >= ROOMY {
            for platform in PLATFORMS.iter().rev() {
                if entry.platforms.contains(platform) {
                    let icon = icons::of_platform(*platform);
                    let at = egui::pos2(right, middle);
                    painter.text(at, Align2::RIGHT_CENTER, icon, solid(20.0), WEAK);
                    right -= 28.0;
                }
            }
        }
    }

    let left = tile.right() + 16.0;
    let room = right - left - 8.0;
    let name = egui::pos2(left, middle - 21.0);
    widgets::one_line(ui, name, &entry.name, HEADING, pale(TEXT), room);
    let mut folder = entry.folder.display().to_string();
    if let Some((start, other)) = &hub.shown_as {
        folder = folder.replacen(start, other, 1);
    }
    let below = egui::pos2(left, middle + 4.0);
    widgets::one_line(ui, below, &folder, SMALL, pale(WEAK), room);

    let id = response.id.with("remove");
    let hint = "Take it off this list. The folder stays where it is.";
    if widgets::icon_button(ui, remove_rect, id, icons::X, hint).clicked() {
        return Some(Click::Remove);
    }
    if entry.missing {
        return None;
    }
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    response.clicked().then_some(Click::Open)
}
