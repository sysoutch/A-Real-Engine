//! Choosing the object that becomes a sprite.

use super::{close_button, Clicked};
use crate::icons;
use crate::theme::*;
use crate::widgets;
use crate::workspace::{file_label, Workspace};
use egui::{pos2, vec2, Align2, Rect, RichText, Sense, Stroke, StrokeKind, Ui};
use real_runtime::AssetKind;

const TILE: egui::Vec2 = vec2(112.0, 146.0);

pub(super) fn model_page(ui: &mut Ui, workspace: &mut Workspace, clicked: &mut Clicked) {
    ui.horizontal(|ui| {
        let icon = icons::of_asset(AssetKind::Sprite);
        widgets::title(ui, icon, LIME, "Turn into 2D");
        let right = egui::Layout::right_to_left(egui::Align::Center);
        ui.with_layout(right, |ui| close_button(ui, clicked));
    });
    let about = "Choose what becomes a sprite: a model, a prefab, or an object of the scene. It \
                 is photographed from the side you like, still, turning or moving, as a smooth \
                 picture and in pixel art.";
    ui.add(egui::Label::new(RichText::new(about).color(WEAK)).wrap());
    ui.add_space(8.0);
    if let [id] = workspace.selection[..] {
        let node = workspace.document.get(id).cloned();
        if let (Some(node), true) = (node, workspace.can_be_flat(id)) {
            let name = format!("{}, selected in the scene", node.name);
            let about = "With everything inside it, in its own colors and size";
            let (icon, color) = icons::of_node(&node);
            let card = widgets::choice(ui, icon, color, &name, about, None);
            workspace.spots.push(("selected object".into(), card.rect));
            if card.clicked() {
                clicked.object = Some(id);
            }
            ui.add_space(8.0);
        }
    }
    let sources = workspace.sprite_sources();
    if sources.is_empty() {
        let words = "The project has no 3D models and no prefabs yet. Drop a .glb or .gltf file \
                     into the editor's window, or right-click an object of the scene and choose \
                     Turn into 2D.";
        widgets::nothing(ui, icons::CUBE, words);
        return;
    }
    let width = ui.available_width().min(320.0);
    let search = &mut workspace.sprites.search;
    widgets::search(ui, search, "Search models and prefabs", width);
    ui.add_space(8.0);
    let wanted = workspace.sprites.search.trim().to_lowercase();
    let fits =
        |source: &&(AssetKind, String)| file_label(&source.1).to_lowercase().contains(&wanted);
    let shown: Vec<&(AssetKind, String)> = sources.iter().filter(fits).collect();
    if shown.is_empty() {
        let words = "No model or prefab has this in its name.";
        widgets::nothing(ui, icons::MAGNIFYING_GLASS, words);
        return;
    }
    let gap = 8.0;
    let columns = (((ui.available_width() - 8.0 + gap) / (TILE.x + gap)) as usize).max(1);
    egui::ScrollArea::vertical()
        .id_salt("models")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            for row in shown.chunks(columns) {
                ui.horizontal(|ui| {
                    for (kind, name) in row {
                        if model_tile(ui, workspace, *kind, name) {
                            clicked.model = Some(name.to_string());
                        }
                    }
                });
            }
        });
}

fn model_tile(ui: &mut Ui, workspace: &mut Workspace, kind: AssetKind, model: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(TILE, Sense::click());
    workspace.spots.push((format!("model {model}"), rect));
    let over = response.hovered() || response.has_focus();
    let painter = ui.painter();
    painter.rect_filled(rect, 6.0, if over { CARD_HOVER } else { CARD });
    let picture = Rect::from_min_size(rect.min, vec2(TILE.x, TILE.x));
    painter.rect_filled(picture, 6.0, INPUT);
    match workspace.thumb(ui.ctx(), kind, model) {
        Some(texture) => {
            let source = egui::load::SizedTexture::new(texture, picture.size());
            egui::Image::new(source)
                .corner_radius(4.0)
                .paint_at(ui, picture.shrink(2.0));
        }
        None => {
            let middle = picture.center();
            painter.text(
                middle,
                Align2::CENTER_CENTER,
                icons::of_asset(kind),
                solid(44.0),
                icons::asset_color(kind),
            );
        }
    }
    let painter = ui.painter();
    if over {
        let line = Stroke::new(1.5, ACCENT);
        painter.rect_stroke(rect, 6.0, line, StrokeKind::Inside);
    }
    let words = widgets::line(ui, &file_label(model), font(12.5), TILE.x - 34.0);
    let left = rect.center().x - words.size().x * 0.5;
    let top = picture.bottom() + 8.0;
    let (icon, color) = (icons::of_asset(kind), icons::asset_color(kind));
    let at = pos2(left - 4.0, top + words.size().y * 0.5);
    painter.text(at, Align2::RIGHT_CENTER, icon, solid(14.0), color);
    painter.galley(pos2(left + 2.0, top), words, TEXT);
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(model)
        .clicked()
}
