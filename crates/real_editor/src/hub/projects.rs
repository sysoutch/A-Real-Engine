//! The page with the projects that were opened lately.

use egui::{vec2, Align, Align2, Layout, Rect, ScrollArea, Sense, Ui};

use super::recent::Entry;
use super::theme::*;
use super::widgets::{self, Weight};
use super::{Hub, Outcome, Page};
use crate::icons;
use crate::templates::PLATFORMS;

const ROW: f32 = 64.0;
/// Below this width, a row has no room for the platforms.
const ROOMY: f32 = 620.0;
const SEARCH_FROM: usize = 6;
const SCROLL_BAR: f32 = 14.0;

fn open_folder() -> Option<Outcome> {
    let folder = rfd::FileDialog::new()
        .set_title("Open the folder of a project")
        .pick_folder();
    folder.map(Outcome::Open)
}

/// The two things this page can start. Returns what was decided.
fn actions(hub: &mut Hub, ui: &mut Ui, new_first: bool) -> Option<Outcome> {
    let mut outcome = None;
    let new = |hub: &mut Hub, ui: &mut Ui| {
        let button = widgets::button(ui, icons::PLUS, "New project", Weight::Primary, true, None);
        hub.spots.push(("new project".into(), button.rect));
        if button.clicked() {
            hub.go(Page::NewProject);
        }
    };
    let mut open = |ui: &mut Ui| {
        let (icon, label) = (icons::FOLDER_OPEN, "Open folder…");
        if widgets::button(ui, icon, label, Weight::Secondary, true, None).clicked() {
            outcome = open_folder();
        }
    };
    ui.spacing_mut().item_spacing.x = GAP;
    if new_first {
        new(hub, ui);
        open(ui);
    } else {
        open(ui);
        new(hub, ui);
    }
    outcome
}

pub fn show(hub: &mut Hub, ui: &mut Ui) -> Option<Outcome> {
    let mut outcome = None;
    let empty = hub.recent.entries.is_empty();
    ui.horizontal(|ui| {
        widgets::text(ui, "Projects", TITLE, TEXT);
        // An empty page has the buttons in its middle instead.
        if !empty {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                outcome = actions(hub, ui, true);
            });
        }
    });
    ui.add_space(18.0);

    if let Some(problem) = hub.problem.clone() {
        problem_banner(hub, ui, &problem);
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
            outcome = actions(hub, ui, true);
        });
        return outcome;
    }

    if hub.recent.entries.len() >= SEARCH_FROM {
        let search = egui::TextEdit::singleline(&mut hub.search)
            .hint_text(icons::with(icons::MAGNIFYING_GLASS, "Search projects"))
            .font(font(BODY))
            .margin(egui::Margin::symmetric(10, 8))
            .desired_width(320.0_f32.min(ui.available_width()));
        ui.add(search);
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
    }
    outcome
}

fn problem_banner(hub: &mut Hub, ui: &mut Ui, problem: &str) {
    let frame = egui::Frame::new()
        .fill(mix(CARD, ERROR, 0.12))
        .corner_radius(RADIUS)
        .inner_margin(egui::Margin::symmetric(14, 10));
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        let close = 26.0;
        // One row as high as the button, with the text in its middle.
        let row = vec2(ui.available_width(), close);
        ui.allocate_ui_with_layout(row, Layout::left_to_right(Align::Center), |ui| {
            let room = ui.available_width() - close - 8.0;
            ui.scope(|ui| {
                ui.set_width(room);
                widgets::note(ui, icons::WARNING, problem, ERROR);
            });
            let (rect, _) = ui.allocate_exact_size(vec2(close, close), Sense::hover());
            let id = ui.scope_id().with("close problem");
            if widgets::icon_button(ui, rect, id, icons::X, "Close").clicked() {
                hub.problem = None;
            }
        });
    });
    ui.add_space(14.0);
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
    let (rect, response) = ui.allocate_exact_size(vec2(width, ROW), sense);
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
    let tile = Rect::from_center_size(rect.left_center() + vec2(34.0, 0.0), vec2(40.0, 40.0));
    painter.rect_filled(tile, RADIUS, mix(CARD_HOVER, LINE, 0.4));
    let kind = match (entry.missing, entry.two_d) {
        (true, _) => icons::FOLDER_DASHED,
        (false, true) => icons::STACK,
        (false, false) => icons::CUBE,
    };
    painter.text(
        tile.center(),
        Align2::CENTER_CENTER,
        kind,
        font(20.0),
        pale(TEXT),
    );

    // From the right: remove, the kind, the platforms.
    let middle = rect.center().y;
    let mut right = remove_rect.left() - 14.0;
    if entry.missing {
        let pill = widgets::pill(ui, egui::pos2(right, middle), "Folder not found", WARNING);
        right = pill.left() - 14.0;
    } else {
        let label = if entry.two_d { "2D" } else { "3D" };
        let pill = widgets::pill(ui, egui::pos2(right, middle), label, WEAK);
        right = pill.left() - 16.0;
        if width >= ROOMY {
            for platform in PLATFORMS.iter().rev() {
                if entry.platforms.contains(platform) {
                    let icon = icons::of_platform(*platform);
                    let at = egui::pos2(right, middle);
                    painter.text(at, Align2::RIGHT_CENTER, icon, font(17.0), WEAK);
                    right -= 26.0;
                }
            }
        }
    }

    let left = tile.right() + 14.0;
    let room = right - left - 8.0;
    let name = egui::pos2(left, rect.top() + 13.0);
    widgets::one_line(ui, name, &entry.name, HEADING, pale(TEXT), room);
    let folder = entry.folder.display().to_string();
    let below = egui::pos2(left, rect.top() + 36.0);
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
