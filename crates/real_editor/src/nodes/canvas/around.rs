//! What lies behind and on top of the nodes: the ground, frames, the overview and the zoom.

use super::{select_all, Do, View, BODY_FILL, FRAMES, FRAME_TITLE, GROUND};
use crate::icons;
use crate::nodes::language::Catalogue;
use crate::nodes::model::BEGINS;
use crate::nodes::sheet::Language;
use crate::nodes::{of_group, Drag, Nodes, Page, USUAL_ZOOM, ZOOMS};
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::Workspace;
use egui::{
    pos2, vec2, Color32, CursorIcon, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use real_script::nodes::Node;

impl Nodes {
    /// What a new, empty script offers.
    pub(super) fn first_steps(
        &mut self,
        ui: &mut Ui,
        workspace: &mut Workspace,
        rect: Rect,
        file: &str,
        catalogue: &Catalogue,
    ) {
        let size = vec2(300.0f32.min(rect.width() - 20.0), 270.0);
        let place = Rect::from_center_size(rect.center(), size);
        let column = egui::Layout::top_down(egui::Align::Center);
        let builder = egui::UiBuilder::new().max_rect(place).layout(column);
        ui.scope_builder(builder, |ui| {
            let is_model = Language::of(file) == Language::Model;
            let words = match is_model {
                true => "What should the model begin with?",
                false => "When should something happen?",
            };
            ui.label(egui::RichText::new(words).font(medium(16.0)));
            ui.add_space(8.0);
            for begin in BEGINS.iter().filter(|_| is_model) {
                let words = widgets::label(begin.icon, CYAN, begin.text);
                let button = egui::Button::new(words).min_size(vec2(230.0, 30.0));
                let button = ui.add(button);
                workspace.spots.push((begin.text.into(), button.rect));
                if button.clicked() {
                    self.begin_model(file, begin);
                }
            }
            let begins = [
                ("on start", icons::PLAY, "When the game starts"),
                ("on frame", icons::ARROWS_CLOCKWISE, "In every picture"),
                (
                    "on touch",
                    icons::HAND_POINTING,
                    "When something touches it",
                ),
                ("on key", icons::KEYBOARD, "When a key is pressed"),
            ];
            for (kind, icon, text) in begins {
                if is_model || catalogue.get(kind).is_none() {
                    continue;
                }
                let words = widgets::label(icon, ERROR, text);
                let button = egui::Button::new(words).min_size(vec2(230.0, 30.0));
                let button = ui.add(button);
                workspace.spots.push((text.into(), button.rect));
                if button.clicked() {
                    let page = self.pages.get_mut(file).expect("it is open");
                    let node = Node {
                        kind: kind.into(),
                        ..Node::default()
                    };
                    let id = page.add(node, page.pan - vec2(200.0, 40.0), None, None, catalogue);
                    page.selection = [id].into();
                }
            }
            ui.add_space(8.0);
            let words = match is_model {
                true => "Then drag from the dot at the right of a node to add the next one.",
                false => "Then drag from the white arrow of a node to say what comes next.",
            };
            ui.label(egui::RichText::new(words).size(SMALL).color(WEAK));
            ui.add_space(8.0);
            let words = widgets::label(icons::ROBOT, BLUE, "Let an AI write it");
            let button = egui::Button::new(words).min_size(vec2(230.0, 30.0));
            let button = ui.add(button);
            workspace
                .spots
                .push(("let an ai write it".into(), button.rect));
            if button.clicked() {
                self.text = Some(crate::nodes::text::View::Markdown);
            }
        });
    }

    /// The whole graph in a corner, as soon as it is larger than the view.
    pub(super) fn overview(
        &mut self,
        ui: &mut Ui,
        workspace: &mut Workspace,
        rect: Rect,
        file: &str,
    ) {
        let page = self.pages.get_mut(file).expect("it is open");
        if self.is_map_hidden || rect.width() < 420.0 || rect.height() < 260.0 {
            return;
        }
        let Some(all) = page.bounds() else {
            return;
        };
        let zoom = page.scale();
        let seen = Rect::from_center_size(page.pan.to_pos2(), rect.size() / zoom);
        if seen.contains_rect(all) {
            return;
        }
        let size = vec2(176.0, 112.0);
        let place = Rect::from_min_size(rect.right_bottom() - size - vec2(12.0, 12.0), size);
        workspace.spots.push(("node overview".into(), place));
        let all = all.union(seen.intersect(all.expand(400.0))).expand(30.0);
        let part = (size.x / all.width()).min(size.y / all.height());
        let show = |at: Pos2| place.center() + (at - all.center()) * part;
        let small = |one: Rect| Rect::from_min_max(show(one.min), show(one.max));
        let response = ui.interact(place, ui.scope_id().with("map"), Sense::click_and_drag());
        let painter = ui.painter().with_clip_rect(place.intersect(ui.clip_rect()));
        let line = Stroke::new(1.0, LINE);
        let fill = Color32::from_rgba_unmultiplied(20, 20, 23, 232);
        painter.rect(place, RADIUS, fill, line, StrokeKind::Inside);
        for frame in &page.graph.frames {
            let one = small(Rect::from_min_size(frame.at.into(), frame.size.into()));
            let color = FRAMES[frame.color as usize % FRAMES.len()];
            painter.rect_filled(one, 1.0, color.gamma_multiply(0.22));
        }
        for id in page.graph.nodes.keys() {
            let Some(one) = page.node_rect(*id) else {
                continue;
            };
            let color = match page.known.get(id) {
                _ if page.selection.contains(id) => ACCENT,
                Some(known) => mix(BODY_FILL, of_group(&known.group).1, 0.65),
                None => ERROR,
            };
            painter.rect_filled(small(one).expand(0.4), 1.0, color);
        }
        let line = Stroke::new(1.0, TEXT);
        painter.rect_stroke(small(seen), 2.0, line, StrokeKind::Inside);
        if let (true, Some(at)) = (
            response.is_pointer_button_down_on(),
            response.interact_pointer_pos(),
        ) {
            page.pan = (all.center() + (at - place.center()) / part).to_vec2();
        }
    }

    pub(super) fn zoom_buttons(&mut self, ui: &mut Ui, rect: Rect, file: &str) {
        if rect.width() < 260.0 || rect.height() < 120.0 {
            return;
        }
        let page = self.pages.get_mut(file).expect("it is open");
        let corner = rect.left_bottom() + vec2(12.0, -12.0 - widgets::SMALLER - 4.0);
        let place = Rect::from_min_size(corner, vec2(160.0, widgets::SMALLER + 6.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| {
            widgets::floating(ui, "zoom", |ui| {
                let less = Tool::new(icons::MAGNIFYING_GLASS_MINUS, "Smaller (mouse wheel)")
                    .enabled(page.zoom > 0);
                if less.show(ui).clicked() {
                    page.zoom -= 1;
                }
                let words = format!("{:.0} %", page.scale() * 100.0);
                if Tool::new("", "Back to the usual size")
                    .text(&words)
                    .wide(54.0)
                    .show(ui)
                    .clicked()
                {
                    page.zoom = USUAL_ZOOM;
                }
                let more = Tool::new(icons::MAGNIFYING_GLASS_PLUS, "Larger (mouse wheel)");
                if more.enabled(page.zoom + 1 < ZOOMS.len()).show(ui).clicked() {
                    page.zoom += 1;
                }
            });
        });
    }
}

pub(super) fn paint_ground(ui: &Ui, view: View) {
    let painter = ui.painter();
    painter.rect_filled(view.rect, 0.0, GROUND);
    let step = match view.zoom {
        zoom if zoom < 0.3 => 200.0,
        zoom if zoom < 0.6 => 100.0,
        _ => 50.0,
    };
    let low = view.place(view.rect.min) / step;
    let high = view.place(view.rect.max) / step;
    for line in low.x.ceil() as i32..=high.x.floor() as i32 {
        let x = view.show(vec2(line as f32 * step, 0.0)).x;
        let light = if line % 4 == 0 { 15 } else { 6 };
        let line = Stroke::new(1.0, Color32::from_white_alpha(light));
        painter.vline(painter.round_to_pixel_center(x), view.rect.y_range(), line);
    }
    for line in low.y.ceil() as i32..=high.y.floor() as i32 {
        let y = view.show(vec2(0.0, line as f32 * step)).y;
        let light = if line % 4 == 0 { 15 } else { 6 };
        let line = Stroke::new(1.0, Color32::from_white_alpha(light));
        painter.hline(view.rect.x_range(), painter.round_to_pixel_center(y), line);
    }
}

pub(super) fn frames(
    ui: &mut Ui,
    workspace: &mut Workspace,
    page: &mut Page,
    view: View,
    tasks: &mut Vec<Do>,
) {
    let zoom = view.zoom;
    for index in 0..page.graph.frames.len() {
        let frame = page.graph.frames[index].clone();
        let rect = view.rect(frame.at, frame.size.into());
        if !rect.intersects(view.rect) {
            continue;
        }
        let color = FRAMES[frame.color as usize % FRAMES.len()];
        let is_chosen = page.frame == Some(index);
        let line = match is_chosen {
            true => Stroke::new(1.5, ACCENT),
            false => Stroke::new(1.0, color.gamma_multiply(0.45)),
        };
        let round = 9.0 * zoom;
        let fill = mix(GROUND, color, 0.09);
        ui.painter()
            .rect(rect, round, fill, line, StrokeKind::Inside);
        // Readable from far away too.
        let letters = (13.5 * zoom).max(11.0);
        let title = match zoom < 0.6 {
            // Above it, where no nodes are in the way.
            true => rect
                .with_min_y(rect.top() - 18.0)
                .with_max_y(rect.top() - 1.0),
            false => rect.with_max_y(rect.top() + (FRAME_TITLE * zoom).max(18.0)),
        };
        let id = ui.scope_id().with(("frame", index));
        let response = ui.interact(title, id, Sense::click_and_drag());
        workspace
            .spots
            .push((format!("frame {}", index + 1), title));
        if page.naming == Some(index) {
            let mut text = frame.text.clone();
            let field = egui::TextEdit::singleline(&mut text)
                .id(id.with("name"))
                .font(medium(letters))
                .margin(vec2(6.0, 1.0))
                .desired_width(title.width() - 16.0);
            let field = ui.put(title.shrink2(vec2(6.0, 2.0)), field);
            if text != frame.text {
                page.graph.frames[index].text = text;
                page.moved();
            }
            let was_open = ui.data(|data| data.get_temp::<bool>(id)).unwrap_or(false);
            if field.lost_focus() {
                page.naming = None;
            } else if !was_open {
                field.request_focus();
                select_all(ui, field.id, frame.text.chars().count());
            }
            ui.data_mut(|data| data.insert_temp(id, page.naming.is_some()));
        } else {
            ui.data_mut(|data| data.insert_temp(id, false));
            let words = match &*frame.text {
                "" => "Without a title",
                text => text,
            };
            let words = widgets::line(ui, words, medium(letters), title.width() - 16.0 * zoom);
            let at = title.left_center() + vec2(10.0 * zoom, -words.size().y * 0.5);
            ui.painter().galley(at, words, mix(color, TEXT, 0.35));
        }
        let response = response.on_hover_cursor(CursorIcon::Grab);
        if response.clicked() || response.secondary_clicked() {
            page.frame = Some(index);
            page.selection.clear();
            page.wire = None;
        }
        if response.double_clicked() {
            page.naming = Some(index);
        }
        if response.drag_started_by(PointerButton::Primary) {
            if let Some(from) = ui.input(|input| input.pointer.press_origin()) {
                let inside = page.inside(&frame);
                let nodes = inside.iter().map(|id| (*id, page.graph.nodes[id].at));
                // Frames that lie in this one come along.
                let own = Rect::from_min_size(frame.at.into(), frame.size.into());
                let all = page.graph.frames.iter().enumerate();
                let frames = all.filter(|(other, one)| {
                    let one = Rect::from_min_size(one.at.into(), one.size.into());
                    *other == index || own.contains_rect(one)
                });
                page.drag = Drag::Nodes {
                    from: view.place(from).to_pos2(),
                    nodes: nodes.collect(),
                    frames: frames.map(|(index, one)| (index, one.at)).collect(),
                };
                page.frame = Some(index);
                page.selection.clear();
            }
        }
        response.context_menu(|ui| {
            ui.set_min_width(190.0);
            if widgets::entry(ui, icons::PENCIL_SIMPLE, GRAY, "Rename") {
                page.naming = Some(index);
            }
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                for (number, color) in FRAMES.iter().enumerate() {
                    let (dot, response) = ui.allocate_exact_size(vec2(19.0, 24.0), Sense::click());
                    let is_this = number == frame.color as usize;
                    let radius = if response.hovered() || is_this {
                        8.0
                    } else {
                        6.5
                    };
                    ui.painter().circle_filled(dot.center(), radius, *color);
                    if is_this {
                        ui.painter().circle_filled(dot.center(), 3.0, GROUND);
                    }
                    if response.clicked() {
                        page.graph.frames[index].color = number as u8;
                        page.moved();
                        ui.close();
                    }
                }
            });
            ui.separator();
            if widgets::entry(ui, icons::SELECTION_SLASH, GRAY, "Remove the frame") {
                tasks.push(Do::RemoveFrame(index, false));
            }
            if widgets::entry(ui, icons::TRASH, ERROR, "Delete with its nodes") {
                tasks.push(Do::RemoveFrame(index, true));
            }
        });
        let side = (16.0 * zoom).max(11.0);
        let corner = Rect::from_min_max(rect.max - Vec2::splat(side), rect.max);
        let response = ui.interact(corner, id.with("corner"), Sense::drag());
        let bright = if response.hovered() { 0.9 } else { 0.4 };
        for part in [0.35, 0.65] {
            let line = Stroke::new(1.2, color.gamma_multiply(bright));
            let (a, b) = (
                pos2(corner.left() + side * part, corner.bottom() - 4.0),
                pos2(corner.right() - 4.0, corner.top() + side * part),
            );
            ui.painter().line_segment([a, b], line);
        }
        if response.drag_started() {
            page.drag = Drag::Corner(index);
        }
        response.on_hover_cursor(CursorIcon::ResizeNwSe);
    }
}
