//! The tab with the game, and its quality.

use super::DraggedAsset;
use crate::icons;
use crate::interface::On;
use crate::parts::DraggedPart;
use crate::theme::*;
use crate::widgets::{self, Tool as Button};
use crate::workspace::Workspace;
use egui::{Align2, Color32, FontId, Rect, Sense, Ui};
use real_engine::prelude::{Detail, Quality, QualityLevel, QualityPart, TextureSize, Vec2};

impl Workspace {
    /// Shows the scene as a weaker or stronger computer would.
    fn game_toolbar(&mut self, ui: &mut Ui) {
        let shown = self.quality_shown();
        let mut wanted = shown;
        let bar = egui::Frame::new().inner_margin(egui::Margin::symmetric(8, 5));
        bar.show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(widgets::SMALLER + 4.0);
                let roomy = ui.available_width() >= 615.0;
                let word = if roomy { "Quality" } else { "" };
                ui.label(widgets::label(icons::GAUGE, BLUE, word))
                    .on_hover_text(
                        "How much the picture may cost. Every player sets this for their own \
                         computer, so it is not saved with the scene.",
                    );
                if ui.available_width() >= 475.0 {
                    widgets::group(ui, |ui| {
                        for level in QualityLevel::ALL {
                            let (name, hint) = quality_words(level);
                            let button = Button::new("", hint).text(name);
                            let button = button.on(wanted.level == level).show(ui);
                            self.spots.push((format!("quality {name}"), button.rect));
                            if button.clicked() {
                                wanted.level = level;
                            }
                        }
                    });
                } else {
                    let (name, _) = quality_words(wanted.level);
                    let list = widgets::combo("quality").selected_text(name).width(84.0);
                    list.show_ui(ui, |ui| {
                        for level in QualityLevel::ALL {
                            let (name, hint) = quality_words(level);
                            ui.selectable_value(&mut wanted.level, level, name)
                                .on_hover_text(hint);
                        }
                    });
                }
                let hint = format!(
                    "While the game plays and stays below {} pictures a second, a 3D picture \
                     gets smaller, and larger again when there is room. If that is not \
                     enough, the quality steps down one level. It never steps up by itself.",
                    Quality::SLOWEST
                );
                let auto = Button::new(icons::MAGIC_WAND, &hint).text("Auto");
                let auto = auto.raised().on(wanted.auto_tune).show(ui);
                self.spots.push(("quality Auto".into(), auto.rect));
                wanted.auto_tune ^= auto.clicked();
                let hint = "Shadows, water, snow, antialiasing and more, each on its own";
                let own = QualityPart::ALL
                    .iter()
                    .any(|part| wanted.own_part(*part).is_some());
                let details = Button::new(icons::SLIDERS_HORIZONTAL, hint)
                    .text("Details")
                    .raised()
                    .on(own)
                    .show(ui);
                self.spots.push(("quality details".into(), details.rect));
                egui::Popup::from_toggle_button_response(&details)
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| quality_details(ui, &mut wanted, &mut self.spots));
                widgets::divider(ui, widgets::SMALLER);
                let word = if roomy { "Images" } else { "" };
                ui.label(widgets::label(icons::IMAGE, GREEN, word))
                    .on_hover_text(
                        "How large the images on models are. Smaller ones need less memory of \
                         the graphics card. Auto goes with the quality: a quarter on Low and Lowest, half \
                         on Medium.",
                    );
                widgets::combo("texture size")
                    .selected_text(texture_words(wanted.textures))
                    .width(84.0)
                    .show_ui(ui, |ui| {
                        for size in TextureSize::ALL {
                            ui.selectable_value(&mut wanted.textures, size, texture_words(size));
                        }
                    });
            });
        });
        if wanted != shown {
            self.set_quality(wanted);
        }
    }

    pub(super) fn game_tab(&mut self, ui: &mut Ui) {
        self.game_toolbar(ui);
        self.game_view(ui);
    }

    /// The picture of the game, in all the room that is left.
    pub(crate) fn game_view(&mut self, ui: &mut Ui) {
        let rect = ui.available_rect_before_wrap();
        if rect.width() < 2.0 || rect.height() < 2.0 {
            return;
        }
        let response = ui.allocate_rect(rect, Sense::click_and_drag());
        self.game_rect = rect;
        self.show_view(ui, 1, rect);
        if self.play.is_some() {
            if response.is_pointer_button_down_on() {
                self.game_focus = true;
            }
            // On the whole screen there is nothing else that could have the keys.
            if self.game_focus && self.alone.room != crate::alone::Room::Screen {
                let line = egui::Stroke::new(2.0, GOOD);
                ui.painter()
                    .rect_stroke(rect, 0.0, line, egui::StrokeKind::Inside);
            }
        } else {
            let pointer = ui.input(|input| input.pointer.latest_pos());
            let dropped = crate::widgets::dropped::<DraggedAsset>(&response);
            if let (Some(asset), Some(at)) = (dropped, response.hover_pos().or(pointer)) {
                let place = (at - rect.min) * ui.pixels_per_point();
                let onto = self.element_at(Vec2::new(place.x, place.y));
                let at = self.dropped_at(rect, at);
                self.drop_on_interface(asset.0, &asset.1, at, onto);
            }
            let dropped = crate::widgets::dropped::<DraggedPart>(&response);
            if let (Some(part), Some(at)) = (dropped, response.hover_pos().or(pointer)) {
                let place = (at - rect.min) * ui.pixels_per_point();
                let onto = self.element_at(Vec2::new(place.x, place.y));
                let at = self.dropped_at(rect, at);
                self.drop_part(part.0, at, onto);
            }
            let on = On {
                rect,
                clip: rect,
                pixels: ui.pixels_per_point(),
            };
            self.edit_interface(ui, &response, &on);
            self.outline_interface(ui, &on);
        }
        let world = &mut self.shown().app.world;
        let cameras = world
            .query::<&real_engine::render::Camera>()
            .iter(world)
            .count();
        // A prefab gets its camera from the scene. Only its interface shows here.
        let nothing = match self.prefab() {
            Some(_) => (!self.has_interface())
                .then_some("This prefab has no interface. See it in the Scene view."),
            None => Some("The scene has no camera. Add one with Create > Camera."),
        };
        self.prefab_frame(ui, rect);
        if let (0, Some(words)) = (cameras, nothing) {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                words,
                FontId::proportional(15.0),
                Color32::GRAY,
            );
        }
    }
}

/// A row for each part of the picture. What was set on its own can go with the
/// quality again.
fn quality_details(ui: &mut Ui, quality: &mut Quality, spots: &mut Vec<(String, Rect)>) {
    ui.spacing_mut().item_spacing.y = 4.0;
    egui::Grid::new("quality details")
        .num_columns(3)
        .min_row_height(32.0)
        .show(ui, |ui| {
            for part in QualityPart::ALL {
                let (icon, color, name, hint) = part_words(part);
                ui.label(widgets::label(icon, color, name))
                    .on_hover_text(hint);
                ui.horizontal(|ui| {
                    widgets::group(ui, |ui| {
                        for detail in part.choices() {
                            let name = detail_words(part, *detail);
                            let button = Button::new("", hint).text(name);
                            let button = button.on(quality.part(part) == *detail).show(ui);
                            spots.push((format!("{} {name}", part.name()), button.rect));
                            if button.clicked() {
                                quality.set_part(part, Some(*detail));
                            }
                        }
                    });
                    let smaller = part == QualityPart::Resolution && quality.auto_resolution < 1.0;
                    if smaller && quality.auto_tune && quality.own_part(part).is_none() {
                        let now = format!("Now {:.0} %", quality.resolution() * 100.0);
                        let label = ui.label(widgets::label(icons::MAGIC_WAND, BLUE, &now));
                        let hint = "Auto made the picture smaller, because the game was slow. \
                                Choose a size to keep that one.";
                        spots.push(("resolution now".into(), label.on_hover_text(hint).rect));
                    }
                });
                if quality.own_part(part).is_some() {
                    let back = Button::new(icons::ARROW_COUNTER_CLOCKWISE, "As the quality has it");
                    if back.show(ui).clicked() {
                        quality.set_part(part, None);
                    }
                }
                ui.end_row();
            }
        });
}

fn part_words(part: QualityPart) -> (&'static str, Color32, &'static str, &'static str) {
    match part {
        QualityPart::Resolution => (
            icons::FRAME_CORNERS,
            BLUE,
            "Resolution",
            "How much of the window's width and height is drawn. The rest is stretched. Auto \
             makes it smaller when a 3D game is slow. Texts and buttons stay sharp.",
        ),
        QualityPart::Antialiasing => (
            icons::LINE_SEGMENTS,
            BLUE,
            "Antialiasing",
            "Edges without stairs. Fast smooths the finished picture, 4x takes four samples \
             along edges, and Best does both on a picture that is drawn larger.",
        ),
        QualityPart::Shadows => (
            icons::CIRCLE_HALF,
            YELLOW,
            "Shadows",
            "How sharp shadows are.",
        ),
        QualityPart::Water => (
            icons::WAVES,
            CYAN,
            "Water",
            "Ripples, the lace of the foam, and the light that waves throw on the ground.",
        ),
        QualityPart::Snow => (
            icons::SNOWFLAKE,
            CYAN,
            "Snow",
            "Bumps, cracks deep in the ice, and glitter.",
        ),
        QualityPart::Plants => (
            icons::PLANT,
            GREEN,
            "Plants",
            "How much grass is drawn, and how far away it thins out.",
        ),
        QualityPart::Ground => (
            icons::MOUNTAINS,
            GREEN,
            "Ground",
            "Stones that stand out of the ground from High on, and from farther away with Ultra.",
        ),
        QualityPart::SoftEdges => (
            icons::INTERSECT,
            GREEN,
            "Soft edges",
            "Colors run into each other where things touch: sand climbs up a rock. High and \
             Ultra cost a lot, so every quality but Lowest has it on Low.",
        ),
        QualityPart::CornerShade => (
            icons::CUBE_FOCUS,
            GRAY,
            "Ambient occlusion",
            "Darker corners and gaps, where little light gets in.",
        ),
        QualityPart::Glow => (
            icons::SPARKLE,
            YELLOW,
            "Bloom",
            "What is bright shines over its edges.",
        ),
        QualityPart::Reflections => (
            icons::FLIP_VERTICAL,
            CYAN,
            "Reflections",
            "Reflections on water and polished things. Medium shows what is on the \
             screen, High also what is around the camera, and Ultra shows that finer.",
        ),
        QualityPart::Clouds => (icons::CLOUD, BLUE, "Clouds", "How fine clouds are."),
        QualityPart::Models => (
            icons::POLYGON,
            APRICOT,
            "Models",
            "How far away models keep all their triangles.",
        ),
    }
}

fn detail_words(part: QualityPart, detail: Detail) -> &'static str {
    match (part, detail) {
        (_, Detail::Off) => "Off",
        (QualityPart::CornerShade | QualityPart::Glow, _) => "On",
        (QualityPart::Resolution, Detail::Low) => "50 %",
        (QualityPart::Resolution, Detail::Medium) => "75 %",
        (QualityPart::Resolution, _) => "100 %",
        (QualityPart::Antialiasing, Detail::Low) => "Fast",
        (QualityPart::Antialiasing, Detail::High) => "4x",
        (QualityPart::Antialiasing, _) => "Best",
        (_, Detail::Low) => "Low",
        (_, Detail::Medium) => "Medium",
        (_, Detail::High) => "High",
        (_, Detail::Ultra) => "Ultra",
    }
}

fn texture_words(size: TextureSize) -> &'static str {
    match size {
        TextureSize::Auto => "Auto",
        TextureSize::Full => "Full size",
        TextureSize::Half => "Half",
        TextureSize::Quarter => "Quarter",
    }
}

/// The name of a quality, and what it leaves out.
fn quality_words(level: QualityLevel) -> (&'static str, &'static str) {
    match level {
        QualityLevel::Lowest => (
            "Lowest",
            "For computers on which Low is still slow: half the width and height, no shadows \
             and no soft edges.",
        ),
        QualityLevel::Low => (
            "Low",
            "For old laptops and phones: a smaller picture that is stretched, small shadows, \
             plain water and snow, less grass, and no ambient occlusion, reflections or bloom.",
        ),
        QualityLevel::Medium => (
            "Medium",
            "Ambient occlusion and bloom, but no reflections, smaller shadows, and models with \
             fewer triangles from nearer on.",
        ),
        QualityLevel::High => ("High", "Everything the scene asks for."),
        QualityLevel::Ultra => (
            "Ultra",
            "Everything, with the largest shadows, and models with all their triangles from further away.",
        ),
    }
}
