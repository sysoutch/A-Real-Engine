//! One node: its title, its sockets and its menu.

use super::page::align_entries;
use super::{Do, Play, View, BODY_FILL, FIELDS_FROM, GROUND, NAMES_FROM};
use crate::icons;
use crate::nodes::field::{self, Answer};
use crate::nodes::language::{Catalogue, Definition, Kind};
use crate::nodes::palette::name_of_way;
use crate::nodes::preview::Words;
use crate::nodes::shape::{is_connected, Shape, HEADER, NAME, ROW};
use crate::nodes::{color_of, of_group, Drag, End, Page};
use crate::theme::*;
use crate::widgets;
use crate::workspace::Workspace;
use bevy_ecs::prelude::World;
use egui::{
    pos2, vec2, Align2, Color32, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use real_script::nodes::{
    write_value, Input, Node, NodeId, CALL, CHANGE, FIRE, FUNCTION, GET, SET, THEN,
};
use real_script::Data;
use std::cell::RefCell;

/// Letters and spacing at another size, for the fields in nodes.
fn scale_style(ui: &mut Ui, zoom: f32) {
    let style = ui.style_mut();
    for font in style.text_styles.values_mut() {
        font.size *= zoom * 12.5 / BODY;
    }
    let spacing = &mut style.spacing;
    spacing.button_padding = vec2(4.0, 1.0) * zoom;
    spacing.interact_size = vec2(10.0, 21.0) * zoom;
    spacing.item_spacing *= zoom;
}

fn flow_pin(painter: &egui::Painter, at: Pos2, zoom: f32, color: Color32, is_full: bool) {
    let point = |x: f32, y: f32| at + vec2(x, y) * zoom;
    let points = vec![
        point(-5.0, -5.5),
        point(0.5, -5.5),
        point(6.5, 0.0),
        point(0.5, 5.5),
        point(-5.0, 5.5),
    ];
    let fill = if is_full { color } else { BODY_FILL };
    let line = Stroke::new((1.6 * zoom).max(1.0), color);
    painter.add(egui::Shape::convex_polygon(points, fill, line));
}

/// `varies` is for values that can differ for each place of a shape.
fn value_pin(
    painter: &egui::Painter,
    at: Pos2,
    zoom: f32,
    (kind, varies): (Kind, bool),
    is_full: bool,
    lit: f32,
) {
    let color = mix(color_of(kind), GROUND, 1.0 - lit);
    let fill = if is_full { color } else { BODY_FILL };
    let line = Stroke::new((1.8 * zoom).max(1.0), color);
    match kind {
        _ if varies => {
            let arm = 6.4 * zoom;
            let corners = [
                vec2(0.0, -arm),
                vec2(arm, 0.0),
                vec2(0.0, arm),
                vec2(-arm, 0.0),
            ];
            let corners = corners.map(|by| at + by).to_vec();
            painter.add(egui::Shape::convex_polygon(corners, fill, line));
        }
        Kind::List | Kind::Table => {
            let rect = Rect::from_center_size(at, Vec2::splat(10.0 * zoom));
            painter.rect(rect, 2.0 * zoom, fill, line, StrokeKind::Middle);
        }
        _ => {
            painter.circle(at, 5.2 * zoom, fill, line);
        }
    }
}

/// What a node needs to know to be drawn.
pub(super) struct Look<'a> {
    pub(super) view: View,
    pub(super) place: Rect,
    pub(super) target: Option<End>,
    pub(super) failure: Option<&'a str>,
    /// What is wrong, which is drawn above all nodes.
    pub(super) notes: &'a RefCell<Vec<(Rect, String, Color32)>>,
    pub(super) play: Option<&'a Play>,
    /// What came out of the nodes, and what is only said in tooltips.
    pub(super) words: &'a Words,
    pub(super) hidden: &'a Words,
}

pub(super) fn node_ui(
    ui: &mut Ui,
    workspace: &mut Workspace,
    page: &mut Page,
    id: NodeId,
    look: &Look,
    catalogue: &Catalogue,
    tasks: &mut Vec<Do>,
) {
    let (view, place) = (look.view, look.place);
    let zoom = view.zoom;
    let known = page.known.get(&id).cloned();
    let shape = page.shapes[&id].clone();
    let round = 7.0 * zoom;
    let is_selected = page.selection.contains(&id);
    let own = ui.scope_id().with(("node", id));
    let response = ui.interact(place, own, Sense::click_and_drag());
    let (icon, color) = match &known {
        Some(known) => of_group(&known.group),
        None => (icons::WARNING, ERROR),
    };
    // Variables have the color of what they hold.
    let color = match &known {
        Some(known) if [GET, SET, CHANGE, FIRE].contains(&&*known.kind) => {
            let sockets = known.outputs.iter().chain(&known.inputs);
            let kind = sockets.last().map_or(Kind::Any, |socket| socket.kind);
            let first = known.outputs.first().map_or(kind, |socket| socket.kind);
            color_of(match &*known.kind {
                FIRE => Kind::Event,
                _ => first,
            })
        }
        _ => color,
    };
    let title = known.as_ref().map_or_else(
        || page.graph.nodes[&id].kind.clone(),
        |known| known.title.clone(),
    );
    workspace.spots.push((format!("node {id}"), place));

    let mistakes: Vec<(Option<String>, String, bool)> = page
        .mistakes
        .iter()
        .filter(|one| one.node == id)
        .map(|one| (one.socket.clone(), one.text.clone(), one.is_serious))
        .collect();
    let serious = mistakes.iter().find(|one| one.2);

    // The node itself.
    let glow = look
        .play
        .map_or(0.0, |play| play.glow(play.watch.ran.get(&id)));
    let is_value = known.as_ref().is_some_and(|known| known.is_value());
    let painter = ui.painter().clone();
    if zoom >= 0.5 {
        let shadow = egui::epaint::Shadow {
            offset: [0, 3],
            blur: 10,
            spread: 0,
            color: Color32::from_black_alpha(90),
        };
        painter.add(shadow.as_shape(place, round));
    }
    if glow > 0.0 && !is_value {
        let halo = Stroke::new(5.0 * zoom, YELLOW.gamma_multiply(0.22 * glow));
        painter.rect_stroke(place, round, halo, StrokeKind::Outside);
    }
    painter.rect_filled(place, round, BODY_FILL);
    let head = match shape.is_slim {
        true => place,
        false => place.with_max_y(place.top() + HEADER * zoom),
    };
    let is_event = known.as_ref().is_some_and(|known| known.is_event());
    let tint = if is_event { 0.42 } else { 0.22 };
    let fill = mix(
        BODY_FILL,
        color,
        if response.hovered() {
            tint + 0.06
        } else {
            tint
        },
    );
    let corners = match shape.is_slim || shape.size.y <= HEADER {
        true => egui::CornerRadius::from(round),
        false => egui::CornerRadius {
            nw: round as u8,
            ne: round as u8,
            ..egui::CornerRadius::ZERO
        },
    };
    painter.rect_filled(head, corners, fill);
    let border = match () {
        _ if is_selected => Stroke::new(2.0, ACCENT),
        _ if look.failure.is_some() => Stroke::new(2.0, ERROR),
        _ if serious.is_some() => Stroke::new(1.5, WARN),
        _ if glow > 0.0 && !is_value => Stroke::new(1.5, mix(LINE, YELLOW, glow)),
        _ if response.hovered() => Stroke::new(1.0, mix(LINE, WEAK, 0.5)),
        _ => Stroke::new(1.0, LINE),
    };
    painter.rect_stroke(place, round, border, StrokeKind::Inside);
    let left = if shape.enter.is_some() { 24.0 } else { 9.0 };
    if zoom >= NAMES_FROM {
        let at = pos2(place.left() + left * zoom, head.center().y);
        painter.text(at, Align2::LEFT_CENTER, icon, solid(15.0 * zoom), color);
        let at = at + vec2(20.0 * zoom, 0.0);
        let room = head.right() - at.x - 6.0;
        let words = widgets::line(ui, &title, medium(13.0 * zoom), room);
        painter.galley(at - vec2(0.0, words.size().y * 0.5), words, TEXT);
    } else {
        // From far away words are too small. The sign still says what it is.
        let size = (place.height() * 0.6).clamp(5.0, 14.0);
        painter.text(
            place.center(),
            Align2::CENTER_CENTER,
            icon,
            solid(size),
            color,
        );
    }

    // Selecting, moving and the menu.
    let is_adding = ui.input(|input| input.modifiers.command || input.modifiers.shift);
    if response.clicked() {
        match (is_adding, is_selected) {
            (true, true) => {
                page.selection.remove(&id);
            }
            (true, false) => {
                page.selection.insert(id);
            }
            (false, _) => page.selection = [id].into(),
        }
        page.wire = None;
        page.frame = None;
    }
    if response.secondary_clicked() && !is_selected {
        page.selection = [id].into();
        page.wire = None;
        page.frame = None;
    }
    if response.drag_started_by(PointerButton::Primary) && page.drag == Drag::None {
        if !is_selected {
            if !is_adding {
                page.selection.clear();
            }
            page.selection.insert(id);
        }
        page.wire = None;
        page.frame = None;
        if let Some(from) = ui.input(|input| input.pointer.press_origin()) {
            let nodes = page.selection.iter();
            let nodes = nodes.filter_map(|id| Some((*id, page.graph.nodes.get(id)?.at)));
            page.drag = Drag::Nodes {
                from: view.place(from).to_pos2(),
                nodes: nodes.collect(),
                frames: Vec::new(),
            };
        }
    }
    if response.double_clicked() {
        // To the begin of a function that is called here.
        let node = &page.graph.nodes[&id];
        if node.kind == CALL {
            let all = page.graph.nodes.iter();
            let mut begins = all.filter(|(_, one)| one.kind == FUNCTION && one.of == node.of);
            if let Some(begin) = begins.next().map(|(id, _)| *id) {
                page.show(begin);
                page.selection = [begin].into();
            }
        }
    }
    let over_head = ui
        .ctx()
        .pointer_latest_pos()
        .is_some_and(|at| head.contains(at));
    let response = match (&known, over_head && page.drag == Drag::None) {
        (Some(known), true) => response.on_hover_ui(|ui| {
            ui.set_max_width(300.0);
            ui.label(egui::RichText::new(&known.title).font(medium(BODY)));
            ui.label(egui::RichText::new(&known.help).color(WEAK));
            for (_, text, _) in &mistakes {
                let words = format!("{}  {text}", icons::WARNING);
                ui.label(egui::RichText::new(words).color(WARN));
            }
        }),
        _ => response,
    };
    response.context_menu(|ui| node_menu(ui, page, id, &shape, tasks));

    let Some(known) = known else {
        let words = "Unknown";
        let at = head.left_bottom() + vec2(10.0, ROW * 0.5) * zoom;
        painter.text(at, Align2::LEFT_CENTER, words, font(12.5 * zoom), ERROR);
        return look.note(serious.map(|one| &*one.1));
    };
    sockets(
        ui, workspace, page, id, look, &known, &shape, &mistakes, catalogue, tasks,
    );
    look.note(serious.map(|one| &*one.1));
}

impl Look<'_> {
    fn note(&self, mistake: Option<&str>) {
        let note = match (self.failure, mistake) {
            (Some(text), _) => (self.place, text.into(), ERROR),
            (None, Some(text)) => (self.place, text.into(), WARN),
            (None, None) => return,
        };
        self.notes.borrow_mut().push(note);
    }
}

/// What is wrong, below the node.
pub(super) fn mistake_line(ui: &Ui, view: View, place: Rect, text: &str, color: Color32) {
    let zoom = view.zoom;
    let painter = ui.painter();
    if zoom < 0.5 {
        let at = place.right_top();
        painter.circle_filled(at, 6.0, color);
        painter.text(at, Align2::CENTER_CENTER, "!", medium(9.0), GROUND);
        return;
    }
    let width = place.width().max(190.0 * zoom);
    let words = format!("{} {text}", icons::WARNING);
    let words = painter.layout(words, font(12.0 * zoom), color, width - 14.0 * zoom);
    let size = words.size() + vec2(14.0, 8.0) * zoom;
    let rect = Rect::from_min_size(place.left_bottom() + vec2(0.0, 5.0 * zoom), size);
    let line = Stroke::new(1.0, color.gamma_multiply(0.5));
    painter.rect(
        rect,
        5.0 * zoom,
        mix(GROUND, color, 0.12),
        line,
        StrokeKind::Inside,
    );
    painter.galley(rect.min + vec2(7.0, 4.0) * zoom, words, color);
}

fn node_menu(ui: &mut Ui, page: &Page, id: NodeId, shape: &Shape, tasks: &mut Vec<Do>) {
    ui.set_min_width(200.0);
    let many = page.selection.len() > 1;
    let mut entry = |ui: &mut Ui, icon, color, text: &str, keys: &str, task: Do| {
        if widgets::entry_with(ui, icon, color, text, keys, true).clicked() {
            tasks.push(task);
        }
    };
    entry(
        ui,
        icons::COPY_SIMPLE,
        GRAY,
        "Duplicate",
        "Ctrl+D",
        Do::Duplicate,
    );
    entry(ui, icons::COPY, GRAY, "Copy", "Ctrl+C", Do::Copy);
    entry(ui, icons::SCISSORS, GRAY, "Cut", "Ctrl+X", Do::Cut);
    ui.separator();
    let text = if many {
        "Frame around them"
    } else {
        "Frame around it"
    };
    entry(ui, icons::SELECTION_PLUS, BLUE, text, "C", Do::Frame);
    if shape.more.is_some() && !many {
        let text = match shape.more {
            Some((_, 0)) => "Hide unused settings",
            _ => "Show all settings",
        };
        entry(ui, icons::LIST, GRAY, text, "", Do::Fold(id));
    }
    let is_wired = page
        .wires
        .iter()
        .any(|wire| page.selection.contains(&wire.from.0) || page.selection.contains(&wire.to.0));
    if is_wired {
        entry(ui, icons::PLUGS, GRAY, "Cut all wires", "", Do::CutWires);
    }
    if many {
        widgets::submenu(ui, icons::ALIGN_LEFT, GRAY, "Align", |ui| {
            if let Some(align) = align_entries(ui) {
                tasks.push(Do::Align(align));
            }
        });
    }
    ui.separator();
    if widgets::entry_with(ui, icons::TRASH, ERROR, "Delete", "Del", true).clicked() {
        tasks.push(Do::Delete);
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn sockets(
    ui: &mut Ui,
    workspace: &mut Workspace,
    page: &mut Page,
    id: NodeId,
    look: &Look,
    known: &Definition,
    shape: &Shape,
    mistakes: &[(Option<String>, String, bool)],
    catalogue: &Catalogue,
    tasks: &mut Vec<Do>,
) {
    let (view, place, zoom) = (look.view, look.place, look.view.zoom);
    let at = |point: Pos2| place.min + point.to_vec2() * zoom;
    let painter = ui.painter().clone();
    let loose = match page.drag {
        Drag::Wire(from, _) => Some(from),
        _ => None,
    };
    // While a wire is dragged, only what it fits to stays bright.
    let lit = |page: &Page, end: End| match loose {
        Some(from) if from != end && !page.fits(from, end) => 0.3,
        _ => 1.0,
    };
    let names = zoom >= NAMES_FROM;
    let mut ends: Vec<(End, Pos2)> = Vec::new();
    if let Some(enter) = shape.enter {
        ends.push((End::Enter(id), at(enter)));
    }
    ends.extend(
        shape
            .flows
            .iter()
            .enumerate()
            .map(|(way, point)| (End::Leave(id, way), at(*point))),
    );
    let inputs = shape.inputs.iter().enumerate();
    ends.extend(inputs.filter_map(|(index, point)| Some((End::Input(id, index), at((*point)?)))));
    let outputs = shape.outputs.iter().enumerate();
    ends.extend(outputs.map(|(index, point)| (End::Output(id, index), at(*point))));

    for (end, middle) in ends {
        let is_full = page
            .ends
            .iter()
            .any(|line| line.from == Some(end) || line.to == Some(end));
        let bright = lit(page, end);
        let reach = Rect::from_center_size(middle, vec2(24.0, 24.0) * zoom.max(0.5));
        let key = ui.scope_id().with(("socket", end));
        let response = ui.interact(reach, key, Sense::click_and_drag());
        let is_target = look.target == Some(end) || loose == Some(end);
        let size = if response.hovered() || is_target {
            zoom * 1.3
        } else {
            zoom
        };
        let label = match end {
            End::Enter(_) => String::new(),
            End::Leave(_, way) if known.flows.len() == 1 && known.flows[way] == THEN => {
                String::new()
            }
            End::Leave(_, way) => name_of_way(&known.flows[way]),
            End::Input(_, index) => known.inputs[index].label.clone(),
            End::Output(_, index) => known.outputs[index].label.clone(),
        };
        match page.kind_of(end) {
            None => flow_pin(&painter, middle, size, mix(GROUND, TEXT, bright), is_full),
            Some(kind) => {
                let varies = match end {
                    End::Input(_, index) => known.inputs[index].each,
                    end => page.varies(Some(end)),
                };
                value_pin(&painter, middle, size, (kind, varies), is_full, bright);
            }
        }
        workspace.spots.push((socket_spot(end, known), reach));
        if names && !shape.is_slim && !label.is_empty() {
            let is_wrong = matches!(end, End::Input(..))
                && mistakes.iter().any(|(socket, _, _)| {
                    let End::Input(_, index) = end else {
                        return false;
                    };
                    socket.as_ref() == Some(&known.inputs[index].name)
                });
            let color = if is_wrong {
                WARN
            } else {
                mix(GROUND, WEAK, bright)
            };
            let (side, by) = match end.is_left() {
                true => (Align2::LEFT_CENTER, NAME - crate::nodes::shape::PIN),
                false => (Align2::RIGHT_CENTER, crate::nodes::shape::PIN - NAME),
            };
            let by = vec2(by * zoom, 0.0);
            painter.text(middle + by, side, &label, font(12.5 * zoom), color);
        }
        // Dragging makes a wire, or takes one off.
        if response.drag_started_by(PointerButton::Primary) && page.drag == Drag::None {
            let wires = page.wires_at(end);
            page.drag = match (end, wires.first()) {
                (End::Input(..), Some(wire)) => {
                    let line = page.ends.iter().find(|line| line.wire == *wire);
                    let from = line.and_then(|line| line.from);
                    let wire = wire.clone();
                    page.graph.cut(&wire);
                    page.touch();
                    match from {
                        Some(from) => Drag::Wire(from, true),
                        None => Drag::None,
                    }
                }
                _ => Drag::Wire(end, false),
            };
            page.wire = None;
        }
        if response.clicked() && ui.input(|input| input.modifiers.alt) {
            tasks.push(Do::Loosen(end));
        }
        let typed = match end {
            End::Input(_, index) => {
                let socket = &known.inputs[index];
                let typed = socket.typed(&page.graph.nodes[&id]);
                typed.filter(|_| socket.kind != Kind::Object).map(|_| index)
            }
            _ => None,
        };
        let is_changed = match end {
            End::Input(_, index) => page.graph.nodes[&id]
                .inputs
                .contains_key(&known.inputs[index].name),
            _ => false,
        };
        if is_full || typed.is_some() {
            response.context_menu(|ui| {
                ui.set_min_width(200.0);
                if is_full && widgets::entry(ui, icons::SCISSORS, ERROR, "Cut its wires") {
                    tasks.push(Do::Loosen(end));
                }
                if let Some(index) = typed {
                    if widgets::entry(ui, icons::ARCHIVE, LIME, "Make a variable of it") {
                        tasks.push(Do::Variable(id, index));
                    }
                    if is_changed
                        && widgets::entry(
                            ui,
                            icons::ARROW_COUNTER_CLOCKWISE,
                            GRAY,
                            "Back to the usual value",
                        )
                    {
                        tasks.push(Do::Usual(id, index));
                    }
                }
            });
        }
        if page.drag == Drag::None {
            let kind = page.kind_of(end);
            let value = match end {
                End::Output(_, index) => {
                    let shown = look.words.get(&(id, index));
                    shown.or_else(|| look.hidden.get(&(id, index)))
                }
                _ => None,
            };
            let varies = page.varies(Some(end));
            let each = match end {
                End::Input(_, index) => known.inputs[index].each,
                _ => false,
            };
            response.on_hover_ui(|ui| {
                ui.set_max_width(260.0);
                let words = match (kind, end) {
                    (Some(kind), _) => {
                        let color = color_of(kind);
                        let words = format!("{} {}", crate::nodes::icon_of_kind(kind), kind.name());
                        if !label.is_empty() {
                            ui.label(egui::RichText::new(&label).font(medium(BODY)));
                        }
                        ui.label(egui::RichText::new(words).color(color));
                        if each {
                            let words =
                                "It can also differ for each place of a shape, as in wires \
                                         made of dashes";
                            ui.label(words);
                        }
                        if varies {
                            ui.label("It differs for each place of a shape");
                        }
                        match end {
                            End::Input(..) if !can_be_typed(kind) => "Drag a wire here",
                            End::Input(..) => "Drag a wire here, or type a value",
                            _ => "Drag to where this value is needed",
                        }
                    }
                    (None, End::Enter(_)) => "Drag here what comes before",
                    (None, _) => "Drag to what comes next",
                };
                ui.label(egui::RichText::new(words).color(WEAK));
                if let Some(value) = value.filter(|_| !varies) {
                    ui.label(egui::RichText::new(format!("Now: {value}")).color(YELLOW));
                }
            });
        }
    }

    // The fields.
    if names {
        for (index, socket) in known.inputs.iter().enumerate() {
            let Some(point) = shape.inputs[index] else {
                continue;
            };
            if is_connected(&page.graph.nodes[&id], socket) {
                continue;
            }
            let width = crate::nodes::shape::field_width(socket);
            let left = NAME + shape.names + 8.0;
            let middle = at(pos2(left, point.y));
            let rect =
                Rect::from_min_size(middle - vec2(0.0, 10.5 * zoom), vec2(width, 21.0) * zoom);
            if width == 0.0 || !rect.intersects(view.rect) {
                continue;
            }
            if zoom < FIELDS_FROM {
                let words = field::as_words(socket, &page.graph.nodes[&id]);
                let words = widgets::line(ui, &words, font(12.0 * zoom), rect.width());
                let at = rect.left_center() - vec2(0.0, words.size().y * 0.5);
                painter.galley(at, words, FAINT);
                continue;
            }
            let builder =
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .id_salt(("field", id, &socket.name));
            let mut child = ui.new_child(builder);
            scale_style(&mut child, zoom);
            workspace
                .spots
                .push((format!("field {id} {}", socket.name), rect));
            if loose.is_some() {
                // The wire can be let go above them.
                child.multiply_opacity(0.6);
            }
            // What the other values of this node are.
            let like = known.inputs.iter().filter(|one| one.kind == Kind::Any);
            let like = like.filter_map(|one| page.graph.nodes[&id].inputs.get(&one.name));
            let like = like
                .filter_map(|input| match input {
                    Input::From(from, name) => Some(page.known.get(from)?.output(name)?.kind),
                    typed => Some(field::kind_of(typed)),
                })
                .find(|kind| *kind != Kind::Any);
            let node = page.graph.nodes.get_mut(&id).expect("it is drawn");
            match field::show(workspace, &mut child, rect, socket, node, like, zoom) {
                Answer::Nothing => {}
                Answer::Changed => page.touch(),
                Answer::Find(name) => {
                    let node = Node {
                        kind: "find".into(),
                        inputs: [("name".to_string(), Input::Text(name))].into(),
                        ..Node::default()
                    };
                    let end = End::Input(id, index);
                    let to = page.end(end).unwrap_or_default() - vec2(110.0, 40.0);
                    page.add(node, to, Some(end), Some(Kind::Object), catalogue);
                }
            }
        }
        if let Some((y, hidden)) = shape.more {
            let words = match hidden {
                0 => format!("{} Fewer", icons::CARET_UP),
                count => format!("{} {count} more", icons::CARET_DOWN),
            };
            let row = Rect::from_center_size(
                at(pos2(shape.size.x * 0.25, y)),
                vec2(shape.size.x * 0.5 - 10.0, ROW - 6.0) * zoom,
            );
            let response = ui.interact(row, ui.scope_id().with(("more", id)), Sense::click());
            let color = if response.hovered() { TEXT } else { FAINT };
            let left = at(pos2(NAME, y));
            painter.text(left, Align2::LEFT_CENTER, words, font(11.5 * zoom), color);
            workspace.spots.push((format!("more {id}"), row));
            if response.clicked() {
                tasks.push(Do::Fold(id));
            }
        }
    }

    // What the outputs hold.
    for (index, point) in shape.outputs.iter().enumerate() {
        let Some(words) = look.words.get(&(id, index)) else {
            continue;
        };
        let color = color_of(known.outputs[index].kind);
        let words = painter.layout_no_wrap(words.clone(), font(11.0 * zoom), color);
        let size = words.size() + vec2(10.0, 3.0) * zoom;
        let at = pos2(place.right() + 4.0 * zoom, at(*point).y - size.y * 0.5);
        let rect = Rect::from_min_size(at, size);
        let line = Stroke::new(1.0, color.gamma_multiply(0.45));
        painter.rect(
            rect,
            size.y * 0.5,
            mix(GROUND, color, 0.1),
            line,
            StrokeKind::Inside,
        );
        painter.galley(rect.min + vec2(5.0, 1.5) * zoom, words, color);
    }
}

/// Everything else only comes out of other nodes.
fn can_be_typed(kind: Kind) -> bool {
    !matches!(kind, Kind::Shape | Kind::Curve | Kind::Points)
}

/// A value beside its socket, where there is not much room.
pub(super) fn short_value(world: &World, value: &Data) -> String {
    match value {
        Data::Vector(at) => {
            let round = |part: f32| (part * 100.0).round() / 100.0 + 0.0;
            format!("{}, {}, {}", round(at.x), round(at.y), round(at.z))
        }
        other => write_value(world, other),
    }
}

/// How robots find a socket.
fn socket_spot(end: End, known: &Definition) -> String {
    match end {
        End::Enter(id) => format!("enter {id}"),
        End::Leave(id, way) => format!("leave {id} {}", known.flows[way]),
        End::Input(id, index) => format!("input {id} {}", known.inputs[index].name),
        End::Output(id, index) => format!("output {id} {}", known.outputs[index].name),
    }
}
