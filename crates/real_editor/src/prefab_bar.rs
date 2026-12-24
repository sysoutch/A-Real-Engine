//! The bar that shows that a prefab is being edited instead of the scene, and
//! the way back.

use egui::{pos2, vec2, Align, Color32, Layout, Rect, Sense, Stroke, StrokeKind, Ui};

use crate::icons;
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::{file_label, Next, Workspace};

const HEIGHT: f32 = 42.0;
/// From this width on, the bar says what saving does.
const ROOMY: f32 = 900.0;
/// The ground of the bar, and the frame around the views.
pub const GROUND: Color32 = CHOSEN;
/// How long the names in the bar get at least and at most.
const NAMES: (f32, f32) = (30.0, 220.0);
/// What the way back needs, and each name for its icon and the gaps.
const BACK: f32 = 95.0;
const STEP: f32 = 50.0;

/// What saving does, in a few words.
fn effect(copies: usize) -> String {
    match copies {
        0 => "The scene has no copy of it yet".into(),
        1 => "Saving changes the copy in the scene".into(),
        count => format!("Saving changes the {count} copies in the scene"),
    }
}

impl Workspace {
    pub fn prefab_bar(&mut self, ui: &mut Ui) {
        let Some(copies) = self.prefab().map(|open| open.copies) else {
            return;
        };
        let names = self.open_names();
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::hover());
        ui.painter().rect_filled(bar, 0.0, GROUND);
        let edge = bar.with_min_y(bar.bottom() - 2.0);
        ui.painter().rect_filled(edge, 0.0, ACCENT);
        let inner = bar.shrink2(vec2(10.0, 0.0));

        let right = egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::right_to_left(Align::Center));
        let used = ui.scope_builder(right, |ui| {
            let changed = self.is_changed();
            let button = egui::Button::new(widgets::label(
                icons::FLOPPY_DISK,
                Color32::WHITE,
                "Save prefab",
            ))
            .fill(ACCENT_FILL)
            .min_size(vec2(0.0, 28.0));
            let save = ui.add_enabled(changed, button);
            self.spots.push(("save prefab".into(), save.rect));
            let save = save
                .on_hover_text(format!("{} (Ctrl+S)", effect(copies)))
                .on_disabled_hover_text("Everything is saved");
            if save.clicked() {
                self.save();
            }
            if bar.width() >= ROOMY {
                ui.add_space(6.0);
                let words = egui::RichText::new(effect(copies)).size(SMALL).color(TEXT);
                ui.label(words);
            }
            ui.min_rect().left()
        });

        let place = Rect::from_min_max(inner.min, pos2(used.inner - 10.0, inner.bottom()));
        let left = egui::UiBuilder::new()
            .max_rect(place)
            .layout(Layout::left_to_right(Align::Center));
        ui.scope_builder(left, |ui| {
            ui.set_clip_rect(place.intersect(ui.clip_rect()));
            ui.spacing_mut().item_spacing.x = 8.0;
            let before = &names[names.len() - 2];
            let hint = format!("Go back to {before}. It is as you left it.");
            let back = Tool::new(icons::ARROW_LEFT, &hint).text("Back").raised();
            let back = back.show(ui);
            self.spots.push(("leave prefab".into(), back.rect));
            if back.clicked() {
                self.go(Next::Back);
            }
            ui.add_space(4.0);
            // The current one is never pushed out by those before it.
            let count = names.len() as f32;
            let room = (place.width() - BACK - STEP * count) / count;
            let longest = room.clamp(NAMES.0, NAMES.1);
            for (index, name) in names.iter().enumerate() {
                let last = index + 1 == names.len();
                let (icon, color) = match index {
                    0 => (icons::FILM_SLATE, APRICOT),
                    _ => (icons::PACKAGE, BLUE),
                };
                if index > 0 {
                    let arrow = egui::RichText::new(icons::CARET_RIGHT);
                    ui.label(arrow.size(11.0).color(WEAK));
                }
                let icon = egui::RichText::new(icon).font(solid(17.0)).color(color);
                ui.label(icon);
                ui.spacing_mut().item_spacing.x = 5.0;
                let font = if last { medium(HEADING) } else { font(BODY) };
                let words = widgets::line(ui, &file_label(name), font, longest);
                let (rect, label) = ui.allocate_exact_size(words.size(), Sense::hover());
                let color = if last { Color32::WHITE } else { WEAK };
                ui.painter().galley(rect.min, words, color);
                label.on_hover_text(name);
                ui.spacing_mut().item_spacing.x = 8.0;
            }
        });
    }

    /// The frame around a view while it shows a prefab.
    pub fn prefab_frame(&self, ui: &Ui, view: Rect) {
        if self.prefab().is_some() {
            let line = Stroke::new(2.0, ACCENT);
            ui.painter()
                .rect_stroke(view, 0.0, line, StrokeKind::Inside);
        }
    }
}
