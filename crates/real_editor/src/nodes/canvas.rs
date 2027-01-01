//! Draws the graph, and everything the mouse does with it.

mod around;
mod node;
mod page;
mod wires;

use around::{frames, paint_ground};
use node::{mistake_line, node_ui, short_value, Look};
use wires::{drag_target, loose_wire, wires};

use std::cell::RefCell;
use std::collections::BTreeSet;

use egui::{
    vec2, Color32, CursorIcon, Id, PointerButton, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use real_engine::prelude::Time;
use real_runtime::AssetKind;
use real_script::nodes::{Input, Node, NodeId, NodeWatch, Wire, CALL, CHANGE, FIRE, GET, SET};

use super::field;
use super::language::{Catalogue, Kind};
use super::preview::Words;
use super::sheet::Language;
use super::side::{DraggedFunction, DraggedVariable};
use super::{
    color_of, derive, grid, Drag, End, Fit, Nodes, Page, READABLE_ZOOM, USUAL_ZOOM, ZOOMS,
};
use crate::icons;
use crate::panels::{DraggedAsset, DraggedNodes};
use crate::theme::*;
use crate::widgets;
use crate::workspace::{file_label, Workspace};

pub const GROUND: Color32 = Color32::from_rgb(22, 22, 25);
const BODY_FILL: Color32 = Color32::from_rgb(38, 38, 43);
/// About as wide as most nodes.
pub const USUAL_WIDTH: f32 = 180.0;
/// Fields can be used from this size on, and names can be read.
const FIELDS_FROM: f32 = 0.6;
const NAMES_FROM: f32 = 0.35;
/// How long something glows after it happened, in seconds of the game.
const GLOW: f64 = 0.45;
const FRAME_TITLE: f32 = 28.0;

/// The colors of frames, by their numbers in the file.
pub const FRAMES: [Color32; 7] = [GRAY, BLUE, GREEN, YELLOW, APRICOT, PINK, PURPLE];

/// A wire as it is drawn.
#[derive(Debug, Clone)]
pub struct Line {
    wire: Wire,
    from: Option<End>,
    to: Option<End>,
    color: Color32,
}

/// Finds the ends of all wires.
pub fn lines(page: &Page) -> Vec<Line> {
    let wires = page.wires.iter().map(|wire| {
        let from = page.known.get(&wire.from.0);
        let to = page.known.get(&wire.to.0);
        let (id, name) = &wire.from;
        if wire.is_flow {
            let way = from.and_then(|known| known.flows.iter().position(|way| way == name));
            return Line {
                from: way.map(|way| End::Leave(*id, way)),
                to: to.filter(|known| known.acts).map(|_| End::Enter(wire.to.0)),
                color: if way.is_some() { TEXT } else { ERROR },
                wire: wire.clone(),
            };
        }
        let output = from.and_then(|known| known.outputs.iter().position(|one| one.name == *name));
        let kind = output.and_then(|index| Some(from?.outputs[index].kind));
        let input = to.and_then(|known| known.inputs.iter().position(|one| one.name == wire.to.1));
        Line {
            from: output.map(|index| End::Output(*id, index)),
            to: input.map(|index| End::Input(wire.to.0, index)),
            color: kind.map_or(ERROR, color_of),
            wire: wire.clone(),
        }
    });
    wires.collect()
}

/// What a menu asked for. Done once nothing is borrowed any more.
enum Do {
    Copy,
    Cut,
    Duplicate,
    Delete,
    Frame,
    CutWires,
    Align(Align),
    /// Cuts everything at a socket.
    Loosen(End),
    /// Makes a variable out of what is typed into a socket.
    Variable(NodeId, usize),
    Usual(NodeId, usize),
    Palette(Pos2),
    Fold(NodeId),
    RemoveFrame(usize, bool),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Right,
    Top,
    Bottom,
    /// In a row with the same room between them.
    Across,
    Down,
}

/// What the running game says.
struct Play {
    now: f64,
    watch: NodeWatch,
}

impl Play {
    /// From 0 to 1, how much something glows that happened then.
    fn glow(&self, then: Option<&f64>) -> f32 {
        let age = then.map_or(GLOW, |then| self.now - then);
        (1.0 - age / GLOW).clamp(0.0, 1.0) as f32
    }
}

/// Between places in the graph and in the window.
#[derive(Clone, Copy)]
struct View {
    rect: Rect,
    pan: Vec2,
    zoom: f32,
}

impl View {
    fn show(&self, at: Vec2) -> Pos2 {
        self.rect.center() + (at - self.pan) * self.zoom
    }

    fn place(&self, at: Pos2) -> Vec2 {
        (at - self.rect.center()) / self.zoom + self.pan
    }

    fn rect(&self, at: (f32, f32), size: Vec2) -> Rect {
        Rect::from_min_size(self.show(at.into()), size * self.zoom)
    }
}

impl Page {
    /// Brings a node into the middle.
    pub fn show(&mut self, id: NodeId) {
        if let Some(rect) = self.node_rect(id) {
            self.pan = rect.center().to_vec2();
            self.fit = Fit::Keep;
            if self.scale() < FIELDS_FROM {
                self.zoom = USUAL_ZOOM;
            }
            self.pan += self.aside / self.scale();
        }
    }
}

impl Nodes {
    pub(super) fn place_at(&self, at: Pos2) -> Vec2 {
        let page = self.file.as_ref().and_then(|file| self.pages.get(file));
        let (pan, zoom) = page.map_or((Vec2::ZERO, 1.0), |page| (page.pan, page.scale()));
        let view = View {
            rect: self.rect,
            pan,
            zoom,
        };
        view.place(at)
    }

    pub(super) fn canvas(
        &mut self,
        workspace: &mut Workspace,
        ui: &mut Ui,
        rect: Rect,
        file: &str,
        catalogue: &Catalogue,
    ) {
        let builder = egui::UiBuilder::new()
            .max_rect(rect)
            .id_salt(("graph", file));
        let mut canvas = ui.new_child(builder);
        canvas.set_clip_rect(rect.intersect(ui.clip_rect()));
        let ui = &mut canvas;
        let ground = ui.interact(rect, ui.scope_id().with("ground"), Sense::click_and_drag());
        workspace.spots.push(("graph".into(), rect));

        // The picture of a model should not hide its nodes.
        let model = match Language::of(file) {
            Language::Model => self.preview_place(rect),
            Language::Script => None,
        };
        // Beside or below the picture, wherever there is more room.
        let free = |all: Rect, least: f32| {
            let Some(model) = model else {
                return rect;
            };
            let left = rect.with_max_x(model.left());
            let below = rect.with_min_y(model.bottom());
            let scale = |room: Rect| {
                let parts = room.size() / all.size().max(vec2(1.0, 1.0));
                // Nothing is shown larger than it is.
                parts.min_elem().min(1.0)
            };
            match scale(below) > scale(left).max(least) {
                true => below,
                false => left,
            }
        };
        let page = self.pages.get_mut(file).expect("it is open");
        derive(page, catalogue, ui.ctx());
        page.aside = model.map_or(Vec2::ZERO, |model| {
            rect.center() - rect.with_max_x(model.left()).center()
        });
        if let Some(node) = self.wanted.take() {
            page.show(node);
        }
        let fit = std::mem::replace(&mut page.fit, Fit::Keep);
        if fit != Fit::Keep {
            let all = page.bounds().unwrap_or(Rect::ZERO).expand(30.0);
            let least = if fit == Fit::Begin { READABLE_ZOOM } else { 0 };
            let free = free(all, if least > 0 { ZOOMS[least] } else { 0.0 });
            let room = |zoom: usize| {
                let room = free.size() / ZOOMS[zoom];
                room.x >= all.width() && room.y >= all.height()
            };
            let zoom = (least..=USUAL_ZOOM).rev().find(|zoom| room(*zoom));
            page.zoom = zoom.unwrap_or(least);
            let half = free.size() * 0.5 / page.scale();
            // From the upper left if there is not enough room.
            page.pan = match zoom {
                Some(_) => all.center().to_vec2(),
                None => {
                    let begin = all.left_top() + half;
                    all.center().min(begin).to_vec2()
                }
            };
            page.pan += (rect.center() - free.center()) / page.scale();
        }
        self.move_view(ui, rect, file);
        let page = self.pages.get_mut(file).expect("it is open");
        let view = View {
            rect,
            pan: page.pan,
            zoom: page.scale(),
        };
        paint_ground(ui, view);

        let mut play = None;
        let is_script = page.graph.language == Language::Script;
        if let Some(game) = workspace.play.as_mut().filter(|_| is_script) {
            let world = &mut game.live.app.world;
            let now = world
                .get_resource::<Time>()
                .map_or(0.0, |time| time.elapsed);
            if let Some(mut watch) = world.get_resource_mut::<NodeWatch>() {
                play = Some(Play {
                    now,
                    watch: std::mem::take(&mut watch),
                });
            }
        }
        let mut tasks: Vec<Do> = Vec::new();
        frames(ui, workspace, page, view, &mut tasks);
        let hovered = wires(ui, page, view, &ground, play.as_ref());
        let is_failed = self.failure.clone();
        let notes = RefCell::default();
        let mut words_of = Words::new();
        // Known, but only shown when one looks for it.
        let mut hidden = Words::new();
        let mut order: Vec<NodeId> = page.graph.nodes.keys().copied().collect();
        order.sort_by_key(|id| page.selection.contains(id));
        let target = drag_target(ui, page, view);
        for id in order {
            let Some(place) = page.node_rect(id) else {
                continue;
            };
            let place = view.rect((place.left(), place.top()), place.size());
            if !place.expand(60.0).intersects(rect) {
                continue;
            }
            if let (Some(play), Some(game)) = (&play, &workspace.play) {
                if view.zoom >= FIELDS_FROM {
                    let count = page.shapes[&id].outputs.len();
                    for index in 0..count {
                        if let Some(value) = play.watch.values.get(&(id, index)) {
                            let words = short_value(&game.live.app.world, value);
                            let words = shortened(words);
                            words_of.insert((id, index), words);
                        }
                    }
                }
            }
            let shows_values = self.preview.shows_values || page.selection.contains(&id);
            if !is_script && view.zoom >= FIELDS_FROM {
                let all = self.preview.words_of(id).enumerate();
                let all = all.map(|(index, words)| ((id, index), shortened(words)));
                match shows_values {
                    true => words_of.extend(all),
                    false => hidden.extend(all),
                }
            }
            let failure = is_failed.as_ref().filter(|failure| failure.node == id);
            let failure = failure.map(|failure| &*failure.text);
            let look = Look {
                view,
                place,
                target,
                failure,
                notes: &notes,
                play: play.as_ref(),
                words: &words_of,
                hidden: &hidden,
            };
            node_ui(ui, workspace, page, id, &look, catalogue, &mut tasks);
        }
        for (place, text, color) in notes.take() {
            mistake_line(ui, view, place, &text, color);
        }
        loose_wire(ui, page, view, target);
        self.finish_drag(ui, file, view, target);
        let page = self.pages.get_mut(file).expect("it is open");
        if let Some(play) = play {
            if let Some(game) = &mut workspace.play {
                let world = &mut game.live.app.world;
                if let Some(mut watch) = world.get_resource_mut::<NodeWatch>() {
                    *watch = play.watch;
                }
            }
            ui.ctx().request_repaint();
        }

        // Clicks on nothing, or on a wire.
        let keep = ui.input(|input| input.modifiers.command || input.modifiers.shift);
        if ground.clicked() {
            match &hovered {
                Some(wire) if ui.input(|input| input.modifiers.alt) => {
                    page.graph.cut(wire);
                    page.touch();
                }
                Some(wire) => {
                    page.wire = Some(wire.clone());
                    page.selection.clear();
                }
                None if !keep => {
                    page.selection.clear();
                    page.wire = None;
                }
                None => {}
            }
            page.frame = None;
            page.naming = None;
        }
        if ground.drag_started_by(PointerButton::Primary) && page.drag == Drag::None {
            if let Some(from) = ui.input(|input| input.pointer.press_origin()) {
                let before = if keep {
                    page.selection.clone()
                } else {
                    BTreeSet::new()
                };
                page.drag = Drag::Box(view.place(from).to_pos2(), before);
                page.frame = None;
                page.wire = None;
            }
        }
        if ground.secondary_clicked() {
            page.wire = hovered.clone();
        }
        let at = ground
            .interact_pointer_pos()
            .or(ui.ctx().pointer_latest_pos());
        let menu_at = ui.scope_id().with("menu at");
        if let (true, Some(at)) = (ground.secondary_clicked(), at) {
            if hovered.is_none() {
                tasks.push(Do::Palette(at));
            }
            ui.data_mut(|data| data.insert_temp(menu_at, at));
        }
        if page.wire.is_some() {
            ground.context_menu(|ui| {
                ui.set_min_width(170.0);
                if widgets::entry_with(ui, icons::SCISSORS, ERROR, "Cut this wire", "Del", true)
                    .clicked()
                {
                    tasks.push(Do::Delete);
                }
            });
        }
        if ground.double_clicked() && hovered.is_none() {
            if let Some(at) = at {
                tasks.push(Do::Palette(at));
            }
        }
        if page.graph.nodes.is_empty() && page.graph.frames.is_empty() && self.palette.is_none() {
            self.first_steps(ui, workspace, rect, file, catalogue);
        }
        self.drops(ui, workspace, rect, file, catalogue);
        self.overview(ui, workspace, rect, file);
        self.zoom_buttons(ui, rect, file);
        if !is_script {
            self.preview_ui(ui, workspace, rect, file, catalogue);
        }
        for task in tasks {
            self.perform(workspace, ui, file, task);
        }
        let page = self.pages.get_mut(file).expect("it is open");
        derive(page, catalogue, ui.ctx());
    }

    /// The wheel, and dragging with the middle or the right button.
    fn move_view(&mut self, ui: &Ui, rect: Rect, file: &str) {
        let model = match Language::of(file) {
            Language::Model => self.preview.rect,
            Language::Script => Rect::NOTHING,
        };
        let page = self.pages.get_mut(file).expect("it is open");
        let zoom = page.scale();
        let mouse = ui.ctx().pointer_latest_pos();
        let is_at_model = mouse.is_some_and(|mouse| model.contains(mouse));
        if ui.rect_contains_pointer(rect) && !is_at_model {
            let mut lines = 0.0;
            let mut by = Vec2::ZERO;
            ui.input(|input| {
                for event in &input.events {
                    let egui::Event::MouseWheel {
                        unit,
                        delta,
                        modifiers,
                        ..
                    } = event
                    else {
                        continue;
                    };
                    match unit {
                        _ if modifiers.shift => by.x += (delta.x + delta.y) * 40.0,
                        egui::MouseWheelUnit::Point if !modifiers.command => by += *delta,
                        egui::MouseWheelUnit::Point => lines += delta.y / 50.0,
                        _ => {
                            lines += delta.y;
                            by.x += delta.x * 40.0;
                        }
                    }
                }
                lines += input.zoom_delta().ln() * f32::from(!input.modifiers.command) * 6.0;
            });
            page.pan -= by / zoom;
            if lines != 0.0 {
                if lines.signum() != self.wheel.signum() {
                    self.wheel = 0.0;
                }
                self.wheel += lines;
                let steps = self.wheel.trunc();
                self.wheel -= steps;
                let last = (ZOOMS.len() - 1) as f32;
                let next = (page.zoom as f32 + steps).clamp(0.0, last) as usize;
                if let (true, Some(at)) = (next != page.zoom, ui.ctx().pointer_latest_pos()) {
                    // What is below the mouse stays there.
                    let old = View {
                        rect,
                        pan: page.pan,
                        zoom,
                    };
                    let fixed = old.place(at);
                    page.zoom = next;
                    page.pan = fixed - (at - rect.center()) / page.scale();
                }
            }
        }
        let (by, is_moving) = ui.input(|input| {
            let pointer = &input.pointer;
            let is_down = pointer.middle_down() || pointer.secondary_down();
            (pointer.delta(), is_down && pointer.is_decidedly_dragging())
        });
        let begin = ui.input(|input| input.pointer.press_origin());
        let is_here = begin.is_some_and(|begin| {
            rect.contains(begin)
                && !model.contains(begin)
                && ui.ctx().layer_id_at(begin) == Some(ui.layer_id())
        });
        if is_moving && is_here {
            page.pan -= by / page.scale();
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        // Near the edge the view goes along with what is dragged.
        if !matches!(page.drag, Drag::None) {
            if let Some(at) = ui.ctx().pointer_latest_pos() {
                let inner = rect.shrink(22.0);
                let out = at - inner.clamp(at);
                if out != Vec2::ZERO {
                    let time = ui.input(|input| input.stable_dt).min(0.05);
                    let out = vec2(out.x.clamp(-40.0, 40.0), out.y.clamp(-40.0, 40.0));
                    page.pan += out * time * 14.0 / page.scale();
                    ui.ctx().request_repaint();
                }
            }
        }
    }

    /// Moves, selects and connects, as long as and when the button is up.
    fn finish_drag(&mut self, ui: &Ui, file: &str, view: View, target: Option<End>) {
        let page = self.pages.get_mut(file).expect("it is open");
        let Some(at) = ui.ctx().pointer_latest_pos() else {
            return;
        };
        let is_up = !ui.input(|input| input.pointer.primary_down());
        let place = view.place(at).to_pos2();
        match page.drag.clone() {
            Drag::None => return,
            Drag::Nodes {
                from,
                nodes,
                frames,
            } => {
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                let by = place - from;
                let mut has_moved = false;
                let mut set = |at: &mut (f32, f32), old: (f32, f32)| {
                    let new = (grid(old.0 + by.x), grid(old.1 + by.y));
                    has_moved |= *at != new;
                    *at = new;
                };
                for (id, old) in nodes {
                    if let Some(node) = page.graph.nodes.get_mut(&id) {
                        set(&mut node.at, old);
                    }
                }
                for (index, old) in frames {
                    if let Some(frame) = page.graph.frames.get_mut(index) {
                        set(&mut frame.at, old);
                    }
                }
                if has_moved {
                    page.moved();
                }
            }
            Drag::Corner(index) => {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeNwSe);
                if let Some(frame) = page.graph.frames.get_mut(index) {
                    let size = place - Pos2::from(frame.at);
                    let size = (grid(size.x).max(80.0), grid(size.y).max(50.0));
                    if frame.size != size {
                        frame.size = size;
                        page.moved();
                    }
                }
            }
            Drag::Box(from, before) => {
                let area = Rect::from_two_pos(from, place);
                let ids = page.graph.nodes.keys().copied();
                let inside = ids.filter(|id| {
                    let node = page.node_rect(*id);
                    node.is_some_and(|node| node.intersects(area))
                });
                page.selection = inside.chain(before).collect();
                let shown = Rect::from_two_pos(view.show(from.to_vec2()), at);
                let line = Stroke::new(1.0, ACCENT);
                let fill = ACCENT.gamma_multiply(0.12);
                ui.painter()
                    .rect(shown, 2.0, fill, line, StrokeKind::Inside);
            }
            Drag::Wire(from, was_taken) => {
                if is_up {
                    let is_over = page.graph.nodes.keys().any(|id| {
                        let node = page.node_rect(*id);
                        node.is_some_and(|node| node.contains(place))
                    });
                    match target {
                        Some(target) => page.connect(from, target),
                        None if !is_over && !was_taken && view.rect.contains(at) => {
                            page.drag = Drag::None;
                            self.open_palette(at, Some(from));
                            return;
                        }
                        None => {}
                    }
                }
            }
        }
        if is_up {
            page.drag = Drag::None;
        }
    }

    fn perform(&mut self, workspace: &mut Workspace, ui: &Ui, file: &str, task: Do) {
        match task {
            Do::Copy | Do::Cut => {
                if let Some(text) = self.copy() {
                    ui.ctx().copy_text(text);
                }
                if matches!(task, Do::Cut) {
                    self.delete();
                }
                return;
            }
            Do::Duplicate => return self.duplicate(workspace),
            Do::Delete => return self.delete(),
            Do::Palette(at) => return self.open_palette(at, None),
            _ => {}
        }
        let page = self.pages.get_mut(file).expect("it is open");
        match task {
            Do::Frame => page.frame_selection(),
            Do::Align(align) => page.align(align),
            Do::CutWires => {
                let selection = page.selection.clone();
                for wire in page.wires.clone() {
                    if selection.contains(&wire.from.0) || selection.contains(&wire.to.0) {
                        page.graph.cut(&wire);
                    }
                }
                page.touch();
            }
            Do::Loosen(end) => {
                for wire in page.wires_at(end) {
                    page.graph.cut(&wire);
                }
                page.touch();
            }
            Do::Fold(id) => {
                if !page.unfolded.remove(&id) {
                    page.unfolded.insert(id);
                }
                page.is_stale = true;
            }
            Do::Usual(id, index) => {
                let name = page.known[&id].inputs[index].name.clone();
                if let Some(node) = page.graph.nodes.get_mut(&id) {
                    node.inputs.remove(&name);
                    page.touch();
                }
            }
            Do::Variable(id, index) => {
                let socket = page.known[&id].inputs[index].clone();
                let Some(value) = socket.typed(&page.graph.nodes[&id]) else {
                    return;
                };
                let kind = match socket.kind {
                    Kind::Any => field::kind_of(&value),
                    kind => kind,
                };
                let name = page.graph.free_name(&socket.label.to_lowercase(), false);
                page.graph.add_variable(&name, kind, &value);
                let at = page.end(End::Input(id, index)).unwrap_or_default();
                let node = Node {
                    kind: GET.into(),
                    of: name,
                    at: (grid(at.x - 190.0), grid(at.y - 15.0)),
                    ..Node::default()
                };
                let get = page.graph.add(node);
                if let Some(node) = page.graph.nodes.get_mut(&id) {
                    let from = Input::From(get, "value".into());
                    node.inputs.insert(socket.name, from);
                }
                page.touch();
            }
            Do::RemoveFrame(index, with_nodes) if index < page.graph.frames.len() => {
                if with_nodes {
                    let ids = page.inside(&page.graph.frames[index]);
                    page.graph.remove(&ids);
                }
                page.graph.frames.remove(index);
                page.frame = None;
                page.naming = None;
                page.touch();
            }
            _ => {}
        }
    }

    /// Things of the project that are dropped on the graph become nodes.
    fn drops(
        &mut self,
        ui: &mut Ui,
        workspace: &mut Workspace,
        rect: Rect,
        file: &str,
        catalogue: &Catalogue,
    ) {
        let context = ui.ctx().clone();
        let view = self.pages.get(file).map(|page| (page.pan, page.scale()));
        let (pan, zoom) = view.expect("it is open");
        let view = View { rect, pan, zoom };
        let is_script = Language::of(file) == Language::Script;
        let over = context
            .pointer_latest_pos()
            .filter(|at| ui.rect_contains_pointer(rect) && rect.contains(*at));
        let is_released = context.input(|input| input.pointer.any_released());
        if let Some(at) = over {
            let is_known = egui::DragAndDrop::has_payload_of_type::<DraggedAsset>(&context)
                || egui::DragAndDrop::has_payload_of_type::<DraggedNodes>(&context)
                || egui::DragAndDrop::has_payload_of_type::<DraggedVariable>(&context)
                || egui::DragAndDrop::has_payload_of_type::<DraggedFunction>(&context);
            if is_known {
                let line = Stroke::new(2.0, ACCENT);
                ui.painter()
                    .rect_stroke(rect.shrink(1.0), 0.0, line, StrokeKind::Inside);
            }
            let place = view.place(at);
            let page = self.pages.get_mut(file).expect("it is open");
            if is_known && is_released {
                if let Some(asset) = egui::DragAndDrop::take_payload::<DraggedAsset>(&context) {
                    let name = file_label(&asset.1);
                    let found = match asset.0 {
                        AssetKind::Material if !is_script => Some(("material", "material")),
                        _ if !is_script => None,
                        AssetKind::Sound => Some(("audio.play", "sound")),
                        AssetKind::Prefab => Some(("spawn", "what")),
                        AssetKind::Scene => Some(("scene.load", "name")),
                        _ => None,
                    };
                    // The first socket for text, whatever it is called.
                    let input = |kind: &str| {
                        let known = catalogue.get(kind)?;
                        let mut texts = known.inputs.iter();
                        Some(texts.find(|one| one.kind == Kind::Text)?.name.clone())
                    };
                    match found.and_then(|(kind, _)| Some((kind, input(kind)?))) {
                        Some((kind, input)) if !is_script => {
                            page.add_kind(kind, &input, asset.1.clone(), place, catalogue);
                        }
                        Some((kind, input)) => page.add_kind(kind, &input, name, place, catalogue),
                        None if is_script => {
                            workspace.say("Sounds, prefabs and scenes can be dropped here");
                        }
                        None => workspace.say("Materials can be dropped here"),
                    }
                }
                if let Some(nodes) = egui::DragAndDrop::take_payload::<DraggedNodes>(&context) {
                    if !is_script {
                        workspace.say("Models do not know the objects of a scene");
                    }
                    let nodes = nodes.0.iter().filter(|_| is_script);
                    for (index, id) in nodes.enumerate() {
                        if let Some(object) = workspace.document.get(*id) {
                            let at = place + vec2(0.0, 90.0 * index as f32);
                            page.add_kind("find", "name", object.name.clone(), at, catalogue);
                        }
                    }
                }
                if let Some(name) = egui::DragAndDrop::take_payload::<DraggedFunction>(&context) {
                    let node = Node {
                        kind: CALL.into(),
                        of: name.0.clone(),
                        ..Node::default()
                    };
                    let id = page.add(node, place, None, None, catalogue);
                    page.selection = [id].into();
                }
                if let Some(name) = egui::DragAndDrop::take_payload::<DraggedVariable>(&context) {
                    if is_script {
                        self.dropped = Some((name.0.clone(), at));
                        return;
                    }
                    // Nodes of models only read them.
                    let node = Node {
                        kind: GET.into(),
                        of: name.0.clone(),
                        ..Node::default()
                    };
                    let id = page.add(node, place, None, None, catalogue);
                    page.selection = [id].into();
                }
            }
        }
        let Some((name, at)) = self.dropped.clone() else {
            return;
        };
        let page = self.pages.get_mut(file).expect("it is open");
        let Some(variable) = page.graph.variable(&name).cloned() else {
            self.dropped = None;
            return;
        };
        let area = egui::Area::new(Id::unique("dropped variable"))
            .order(egui::Order::Foreground)
            .fixed_pos(at);
        let mut chosen = None;
        let shown = area.show(&context, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(190.0);
                let kind = Kind::from(variable.kind);
                let color = color_of(kind);
                if widgets::entry(ui, icons::EXPORT, color, &format!("Get {name}")) {
                    chosen = Some(GET);
                }
                if widgets::entry(ui, icons::PENCIL_SIMPLE, color, &format!("Set {name}")) {
                    chosen = Some(SET);
                }
                if kind == Kind::Number
                    && widgets::entry(ui, icons::PLUS_MINUS, color, &format!("Change {name} by"))
                {
                    chosen = Some(CHANGE);
                }
                if kind == Kind::Event
                    && widgets::entry(ui, icons::LIGHTNING, color, &format!("Fire {name}"))
                {
                    chosen = Some(FIRE);
                }
            });
        });
        workspace
            .spots
            .push(("dropped variable".into(), shown.response.rect));
        if let Some(kind) = chosen {
            let node = Node {
                kind: kind.into(),
                of: name,
                ..Node::default()
            };
            let id = page.add(node, view.place(at), None, None, catalogue);
            page.selection = [id].into();
        }
        let is_outside = context.input(|input| {
            let at = input.pointer.interact_pos();
            input.pointer.any_pressed() && at.is_some_and(|at| !shown.response.rect.contains(at))
        });
        if chosen.is_some() || is_outside || context.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.dropped = None;
        }
    }
}

/// Values beside nodes have little room.
fn shortened(mut words: String) -> String {
    if let Some((end, _)) = words.char_indices().nth(22) {
        words.truncate(end);
        words.push('…');
    }
    words
}

pub(super) fn select_all(ui: &Ui, id: Id, length: usize) {
    let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
    let ends = [0, length].map(egui::text::CCursor::new);
    let all = egui::text::CCursorRange::two(ends[0], ends[1]);
    state.cursor.set_char_range(Some(all));
    state.store(ui.ctx(), id);
}
