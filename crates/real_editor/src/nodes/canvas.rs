//! Draws the graph, and everything the mouse does with it.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};

use bevy_ecs::prelude::World;
use egui::epaint::CubicBezierShape;
use egui::{
    pos2, vec2, Align2, Color32, CursorIcon, Id, PointerButton, Pos2, Rect, Response, Sense,
    Stroke, StrokeKind, Ui, Vec2,
};
use real_engine::prelude::Time;
use real_runtime::AssetKind;
use real_script::nodes::{
    write_value, Catalogue, Definition, Frame, Input, Kind, Node, NodeId, NodeWatch, Variable,
    Wire, CALL, CHANGE, FUNCTION, GET, SET, THEN,
};

use real_script::Data;

use super::field::{self, Answer};
use super::palette::name_of_way;
use super::shape::{is_connected, Shape, HEADER, NAME, ROW};
use super::side::{DraggedFunction, DraggedVariable};
use super::{
    color_of, derive, grid, of_group, Drag, End, Fit, Nodes, Page, READABLE_ZOOM, USUAL_ZOOM, ZOOMS,
};
use crate::icons;
use crate::panels::{DraggedAsset, DraggedNodes};
use crate::theme::*;
use crate::widgets::{self, Tool};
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
    /// The values as words, only of nodes in view.
    words: HashMap<(NodeId, usize), String>,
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

/// The curve between two sockets.
fn curve(from: Pos2, to: Pos2, zoom: f32) -> [Pos2; 4] {
    let across = (to.x - from.x).abs() * 0.5;
    let down = (to.y - from.y).abs() * 0.3;
    let out = match to.x >= from.x {
        true => across.max(down.min(60.0 * zoom)).max(14.0 * zoom),
        // Around both nodes.
        false => (across * 0.6 + down).clamp(50.0 * zoom, 160.0 * zoom),
    };
    [from, from + vec2(out, 0.0), to - vec2(out, 0.0), to]
}

fn along(points: &[Pos2; 4], part: f32) -> Pos2 {
    let rest = 1.0 - part;
    let weights = [
        rest * rest * rest,
        3.0 * rest * rest * part,
        3.0 * rest * part * part,
        part * part * part,
    ];
    let sum = points.iter().zip(weights);
    sum.fold(Vec2::ZERO, |sum, (point, weight)| {
        sum + point.to_vec2() * weight
    })
    .to_pos2()
}

/// How far a place is from a curve.
fn distance(points: &[Pos2; 4], at: Pos2) -> f32 {
    let bounds = Rect::from_points(points).expand(12.0);
    if !bounds.contains(at) {
        return f32::MAX;
    }
    let steps = 24;
    let mut last = points[0];
    let mut nearest = f32::MAX;
    for step in 1..=steps {
        let next = along(points, step as f32 / steps as f32);
        let line = next - last;
        let part = (at - last).dot(line) / line.length_sq().max(1e-6);
        nearest = nearest.min((last + line * part.clamp(0.0, 1.0)).distance(at));
        last = next;
    }
    nearest
}

impl Page {
    /// Where an end is in the graph.
    fn end(&self, end: End) -> Option<Vec2> {
        let id = end.node();
        let shape = self.shapes.get(&id)?;
        let place = match end {
            End::Enter(_) => shape.enter,
            End::Leave(_, way) => shape.flows.get(way).copied(),
            End::Input(_, index) => shape.inputs.get(index).copied().flatten(),
            End::Output(_, index) => shape.outputs.get(index).copied(),
        }?;
        Some(Vec2::from(self.graph.nodes.get(&id)?.at) + place.to_vec2())
    }

    /// What kind of value goes through an end. Nothing for white wires.
    pub fn kind_of(&self, end: End) -> Option<Kind> {
        let known = self.known.get(&end.node())?;
        match end {
            End::Input(_, index) => Some(known.inputs.get(index)?.kind),
            End::Output(_, index) => Some(known.outputs.get(index)?.kind),
            _ => None,
        }
    }

    /// Whether a wire could go from one end to the other.
    fn fits(&self, one: End, other: End) -> bool {
        if one.node() == other.node() {
            return false;
        }
        let (from, to) = if one.is_left() {
            (other, one)
        } else {
            (one, other)
        };
        match (from, to) {
            (End::Leave(..), End::Enter(_)) => true,
            (End::Output(..), End::Input(..)) => match (self.kind_of(from), self.kind_of(to)) {
                (Some(from), Some(to)) => from.fits(to),
                _ => false,
            },
            _ => false,
        }
    }

    pub(super) fn connect(&mut self, one: End, other: End) {
        if !self.fits(one, other) {
            return;
        }
        let (from, to) = if one.is_left() {
            (other, one)
        } else {
            (one, other)
        };
        match (from, to) {
            (End::Leave(id, way), End::Enter(next)) => {
                let name = self.known[&id].flows[way].clone();
                if let Some(node) = self.graph.nodes.get_mut(&id) {
                    node.then.insert(name, next);
                }
            }
            (End::Output(id, output), End::Input(next, input)) => {
                let output = self.known[&id].outputs[output].name.clone();
                let input = self.known[&next].inputs[input].name.clone();
                if let Some(node) = self.graph.nodes.get_mut(&next) {
                    node.inputs.insert(input, Input::From(id, output));
                }
            }
            _ => return,
        }
        self.touch();
    }

    /// All ends of a node that a loose wire could go to, the best first.
    fn ends_of(&self, id: NodeId, from: End) -> Vec<End> {
        let Some(known) = self.known.get(&id) else {
            return Vec::new();
        };
        let mut ends: Vec<End> = match from {
            End::Leave(..) => vec![End::Enter(id)],
            End::Enter(_) => (0..known.flows.len())
                .map(|way| End::Leave(id, way))
                .collect(),
            End::Output(..) => (0..known.inputs.len()).map(|n| End::Input(id, n)).collect(),
            End::Input(..) => (0..known.outputs.len())
                .map(|n| End::Output(id, n))
                .collect(),
        };
        ends.retain(|end| self.fits(from, *end) && self.end(*end).is_some());
        let kind = self.kind_of(from);
        // Those of the same kind that nothing leads to yet.
        ends.sort_by_key(|end| {
            let is_used = self.ends.iter().any(|line| line.to == Some(*end));
            (is_used, self.kind_of(*end) != kind)
        });
        ends
    }

    /// Every wire at an end.
    fn wires_at(&self, end: End) -> Vec<Wire> {
        let ends = self.ends.iter();
        let some = ends.filter(|line| line.from == Some(end) || line.to == Some(end));
        some.map(|line| line.wire.clone()).collect()
    }

    fn node_rect(&self, id: NodeId) -> Option<Rect> {
        let at = self.graph.nodes.get(&id)?.at;
        Some(Rect::from_min_size(at.into(), self.shapes.get(&id)?.size))
    }

    /// Everything there is, in the graph.
    fn bounds(&self) -> Option<Rect> {
        let nodes = self.graph.nodes.keys().filter_map(|id| self.node_rect(*id));
        let frames = self.graph.frames.iter();
        let frames = frames.map(|frame| Rect::from_min_size(frame.at.into(), frame.size.into()));
        nodes.chain(frames).reduce(|all, one| all.union(one))
    }

    /// Brings a node into the middle.
    pub fn show(&mut self, id: NodeId) {
        if let Some(rect) = self.node_rect(id) {
            self.pan = rect.center().to_vec2();
            self.fit = Fit::Keep;
            if self.scale() < FIELDS_FROM {
                self.zoom = USUAL_ZOOM;
            }
        }
    }

    pub fn frame_selection(&mut self) {
        let rects = self.selection.iter().filter_map(|id| self.node_rect(*id));
        let Some(all) = rects.reduce(|all, one| all.union(one)) else {
            return;
        };
        let (left, top) = (
            grid(all.left() - 20.0),
            grid(all.top() - FRAME_TITLE - 20.0),
        );
        self.graph.frames.push(Frame {
            text: "What this does".into(),
            at: (left, top),
            size: (
                grid(all.right() + 20.0) - left,
                grid(all.bottom() + 20.0) - top,
            ),
            color: 1,
        });
        self.frame = Some(self.graph.frames.len() - 1);
        self.naming = self.frame;
        self.selection.clear();
        self.touch();
    }

    pub fn align_menu(&mut self, ui: &mut Ui) {
        if let Some(align) = align_entries(ui) {
            self.align(align);
        }
    }

    pub fn align(&mut self, align: Align) {
        let selection = self.selection.iter();
        let mut rects: Vec<(NodeId, Rect)> = selection
            .filter_map(|id| Some((*id, self.node_rect(*id)?)))
            .collect();
        let Some(all) = rects
            .iter()
            .map(|(_, rect)| *rect)
            .reduce(|a, b| a.union(b))
        else {
            return;
        };
        let count = rects.len();
        let mut place = |id: &NodeId, at: Pos2| {
            if let Some(node) = self.graph.nodes.get_mut(id) {
                node.at = (grid(at.x), grid(at.y));
            }
        };
        match align {
            Align::Across | Align::Down => {
                let is_across = align == Align::Across;
                let start = |rect: &Rect| if is_across { rect.left() } else { rect.top() };
                let long = |rect: &Rect| {
                    if is_across {
                        rect.width()
                    } else {
                        rect.height()
                    }
                };
                rects.sort_by(|a, b| start(&a.1).total_cmp(&start(&b.1)));
                let used: f32 = rects.iter().map(|(_, rect)| long(rect)).sum();
                let gap = (long(&all) - used) / (count.max(2) - 1) as f32;
                let gap = gap.max(if is_across { 50.0 } else { 20.0 });
                let mut next = start(&all);
                for (id, rect) in &rects {
                    let at = match is_across {
                        true => pos2(next, rect.top()),
                        false => pos2(rect.left(), next),
                    };
                    place(id, at);
                    next += long(rect) + gap;
                }
            }
            _ => {
                for (id, rect) in &rects {
                    let at = match align {
                        Align::Left => pos2(all.left(), rect.top()),
                        Align::Right => pos2(all.right() - rect.width(), rect.top()),
                        Align::Top => pos2(rect.left(), all.top()),
                        _ => pos2(rect.left(), all.bottom() - rect.height()),
                    };
                    place(id, at);
                }
            }
        }
        self.moved();
    }

    /// Nodes that lie in a frame.
    pub(super) fn inside(&self, frame: &Frame) -> Vec<NodeId> {
        let rect = Rect::from_min_size(frame.at.into(), frame.size.into());
        let ids = self.graph.nodes.keys().copied();
        ids.filter(|id| {
            let node = self.node_rect(*id);
            node.is_some_and(|node| rect.contains(node.center()))
        })
        .collect()
    }

    /// Adds something of the project that was dropped.
    fn add_kind(&mut self, kind: &str, input: &str, value: String, at: Vec2, all: &Catalogue) {
        let node = Node {
            kind: kind.into(),
            inputs: [(input.to_string(), Input::Text(value))].into(),
            ..Node::default()
        };
        let id = self.add(node, at, None, None, all);
        self.selection = [id].into();
    }
}

fn align_entries(ui: &mut Ui) -> Option<Align> {
    let entries = [
        (icons::ALIGN_LEFT, "Left edges", Align::Left),
        (icons::ALIGN_RIGHT, "Right edges", Align::Right),
        (icons::ALIGN_TOP, "Top edges", Align::Top),
        (icons::ALIGN_BOTTOM, "Bottom edges", Align::Bottom),
        (icons::ARROWS_HORIZONTAL, "Same room across", Align::Across),
        (icons::ARROWS_VERTICAL, "Same room down", Align::Down),
    ];
    let mut chosen = None;
    for (icon, text, align) in entries {
        if widgets::entry(ui, icon, GRAY, text) {
            chosen = Some(align);
        }
    }
    chosen
}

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

fn value_pin(painter: &egui::Painter, at: Pos2, zoom: f32, kind: Kind, is_full: bool, lit: f32) {
    let color = mix(color_of(kind), GROUND, 1.0 - lit);
    let fill = if is_full { color } else { BODY_FILL };
    let line = Stroke::new((1.8 * zoom).max(1.0), color);
    match kind {
        Kind::List | Kind::Table => {
            let rect = Rect::from_center_size(at, Vec2::splat(10.0 * zoom));
            painter.rect(rect, 2.0 * zoom, fill, line, StrokeKind::Middle);
        }
        _ => {
            painter.circle(at, 5.2 * zoom, fill, line);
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

        let page = self.pages.get_mut(file).expect("it is open");
        derive(page, catalogue, ui.ctx());
        if let Some(node) = self.wanted.take() {
            page.show(node);
        }
        let fit = std::mem::replace(&mut page.fit, Fit::Keep);
        if fit != Fit::Keep {
            let all = page.bounds().unwrap_or(Rect::ZERO).expand(30.0);
            let room = |zoom: usize| {
                let room = rect.size() / ZOOMS[zoom];
                room.x >= all.width() && room.y >= all.height()
            };
            let least = if fit == Fit::Begin { READABLE_ZOOM } else { 0 };
            let zoom = (least..=USUAL_ZOOM).rev().find(|zoom| room(*zoom));
            page.zoom = zoom.unwrap_or(least);
            let half = rect.size() * 0.5 / page.scale();
            // From the upper left if there is not enough room.
            page.pan = match zoom {
                Some(_) => all.center().to_vec2(),
                None => {
                    let begin = all.left_top() + half;
                    all.center().min(begin).to_vec2()
                }
            };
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
        if let Some(game) = &mut workspace.play {
            let world = &mut game.live.app.world;
            let now = world
                .get_resource::<Time>()
                .map_or(0.0, |time| time.elapsed);
            if let Some(mut watch) = world.get_resource_mut::<NodeWatch>() {
                play = Some(Play {
                    now,
                    watch: std::mem::take(&mut watch),
                    words: HashMap::new(),
                });
            }
        }
        let mut tasks: Vec<Do> = Vec::new();
        frames(ui, workspace, page, view, &mut tasks);
        let hovered = wires(ui, page, view, &ground, play.as_ref());
        let is_failed = self.failure.clone();
        let notes = RefCell::default();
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
            if let (Some(play), Some(game)) = (&mut play, &workspace.play) {
                if view.zoom >= FIELDS_FROM {
                    let count = page.shapes[&id].outputs.len();
                    for index in 0..count {
                        if let Some(value) = play.watch.values.get(&(id, index)) {
                            let mut words = short_value(&game.live.app.world, value);
                            if let Some((end, _)) = words.char_indices().nth(22) {
                                words.truncate(end);
                                words.push('…');
                            }
                            play.words.insert((id, index), words);
                        }
                    }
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
        for task in tasks {
            self.perform(workspace, ui, file, task);
        }
        let page = self.pages.get_mut(file).expect("it is open");
        derive(page, catalogue, ui.ctx());
    }

    /// The wheel, and dragging with the middle or the right button.
    fn move_view(&mut self, ui: &Ui, rect: Rect, file: &str) {
        let page = self.pages.get_mut(file).expect("it is open");
        let zoom = page.scale();
        if ui.rect_contains_pointer(rect) {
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
            rect.contains(begin) && ui.ctx().layer_id_at(begin) == Some(ui.layer_id())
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
                let mut variable = Variable::new(name.clone(), kind);
                variable.usual = value.property();
                variable.shown = true;
                page.graph.variables.push(variable);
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

    /// What a new, empty script offers.
    fn first_steps(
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
            ui.label(egui::RichText::new("When should something happen?").font(medium(16.0)));
            ui.add_space(8.0);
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
                if catalogue.get(kind).is_none() {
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
            let words = "Then drag from the white arrow of a node to say what comes next.";
            ui.label(egui::RichText::new(words).size(SMALL).color(WEAK));
            ui.add_space(8.0);
            let words = widgets::label(icons::ROBOT, BLUE, "Let an AI write it");
            let button = egui::Button::new(words).min_size(vec2(230.0, 30.0));
            let button = ui.add(button);
            workspace
                .spots
                .push(("let an ai write it".into(), button.rect));
            if button.clicked() {
                self.text = Some(super::text::View::Markdown);
            }
        });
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
                        Some((kind, input)) => page.add_kind(kind, &input, name, place, catalogue),
                        None => workspace.say("Sounds, prefabs and scenes can be dropped here"),
                    }
                }
                if let Some(nodes) = egui::DragAndDrop::take_payload::<DraggedNodes>(&context) {
                    for (index, id) in nodes.0.iter().enumerate() {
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
                    self.dropped = Some((name.0.clone(), at));
                    return;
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
                let color = color_of(variable.kind);
                if widgets::entry(ui, icons::EXPORT, color, &format!("Get {name}")) {
                    chosen = Some(GET);
                }
                if widgets::entry(ui, icons::PENCIL_SIMPLE, color, &format!("Set {name}")) {
                    chosen = Some(SET);
                }
                if variable.kind == Kind::Number
                    && widgets::entry(ui, icons::PLUS_MINUS, color, &format!("Change {name} by"))
                {
                    chosen = Some(CHANGE);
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

    /// The whole graph in a corner, as soon as it is larger than the view.
    fn overview(&mut self, ui: &mut Ui, workspace: &mut Workspace, rect: Rect, file: &str) {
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

    fn zoom_buttons(&mut self, ui: &mut Ui, rect: Rect, file: &str) {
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

fn paint_ground(ui: &Ui, view: View) {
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

fn frames(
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

pub(super) fn select_all(ui: &Ui, id: Id, length: usize) {
    let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
    let ends = [0, length].map(egui::text::CCursor::new);
    let all = egui::text::CCursorRange::two(ends[0], ends[1]);
    state.cursor.set_char_range(Some(all));
    state.store(ui.ctx(), id);
}

/// Draws all wires. Returns the one below the mouse.
fn wires(ui: &Ui, page: &Page, view: View, ground: &Response, play: Option<&Play>) -> Option<Wire> {
    let zoom = view.zoom;
    let painter = ui.painter();
    let mouse = ui.ctx().pointer_latest_pos();
    let mouse = mouse.filter(|_| ground.hovered() && page.drag == Drag::None);
    let corner = |id: NodeId, right: bool| {
        let rect = page.node_rect(id)?;
        let x = if right { rect.right() } else { rect.left() };
        Some(vec2(x, rect.top() + HEADER * 0.5))
    };
    let mut curves: Vec<(&Line, [Pos2; 4])> = Vec::new();
    let seen = view.rect.expand(20.0);
    for line in &page.ends {
        // Without a socket it ends at the node.
        let from = line.from.and_then(|end| page.end(end));
        let to = line.to.and_then(|end| page.end(end));
        let Some(from) = from.or_else(|| corner(line.wire.from.0, true)) else {
            continue;
        };
        let Some(to) = to.or_else(|| corner(line.wire.to.0, false)) else {
            continue;
        };
        let points = curve(view.show(from), view.show(to), zoom);
        if Rect::from_points(&points).intersects(seen) {
            curves.push((line, points));
        }
    }
    let mut nearest: Option<(f32, &Wire)> = None;
    if let Some(mouse) = mouse {
        for (line, points) in &curves {
            let far = distance(points, mouse);
            if far < 7.0 && nearest.is_none_or(|(least, _)| far < least) {
                nearest = Some((far, &line.wire));
            }
        }
    }
    let nearest = nearest.map(|(_, wire)| wire);
    for (line, points) in &curves {
        let is_flow = line.wire.is_flow;
        let is_chosen = page.wire.as_ref() == Some(&line.wire);
        let is_over = nearest == Some(&line.wire);
        // Those at selected nodes stand out.
        let ids = [line.wire.from.0, line.wire.to.0];
        let is_near = ids.iter().any(|id| page.selection.contains(id));
        let mut width = if is_flow { 2.6 } else { 2.0 } * zoom.max(0.45);
        let glow = play.map_or(0.0, |play| match line.from {
            Some(End::Leave(id, way)) => play.glow(play.watch.taken.get(&(id, way))),
            Some(End::Output(..)) => play.glow(play.watch.ran.get(&line.wire.to.0)) * 0.6,
            _ => 0.0,
        });
        let mut color = match (is_chosen, is_over) {
            (true, _) => ACCENT,
            (_, true) => mix(line.color, Color32::WHITE, 0.5),
            _ if is_near => line.color,
            _ if play.is_some() => mix(GROUND, line.color, 0.4 + 0.6 * glow),
            _ => mix(GROUND, line.color, 0.78),
        };
        if is_chosen || is_over {
            width += 1.2;
        }
        if glow > 0.0 && is_flow {
            color = mix(color, YELLOW, glow);
            let halo = Stroke::new(width + 7.0 * zoom, YELLOW.gamma_multiply(0.16 * glow));
            let shape =
                CubicBezierShape::from_points_stroke(*points, false, Color32::TRANSPARENT, halo);
            painter.add(shape);
        }
        let stroke = Stroke::new(width, color);
        let clear = Color32::TRANSPARENT;
        painter.add(CubicBezierShape::from_points_stroke(
            *points, false, clear, stroke,
        ));
        if glow > 0.0 && is_flow {
            let now = play.map_or(0.0, |play| play.now);
            let length = points[0].distance(points[3]) / zoom;
            let count = (length / 130.0).ceil().clamp(1.0, 5.0) as i32;
            for index in 0..count {
                let phase = (now * 1.6) as f32 + index as f32 / count as f32;
                let at = along(points, phase.fract());
                painter.circle_filled(at, 3.6 * zoom, mix(YELLOW, Color32::WHITE, 0.4));
            }
        }
    }
    if nearest.is_some() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    nearest.cloned()
}

/// The socket that a loose wire would go to if it was let go now.
fn drag_target(ui: &Ui, page: &Page, view: View) -> Option<End> {
    let Drag::Wire(from, _) = page.drag else {
        return None;
    };
    let at = ui.ctx().pointer_latest_pos()?;
    let place = view.place(at);
    let near = 26.0;
    let mut best: Option<(f32, End)> = None;
    let mut over = None;
    for id in page.graph.nodes.keys() {
        let Some(rect) = page.node_rect(*id) else {
            continue;
        };
        if !rect.expand(near).contains(place.to_pos2()) {
            continue;
        }
        let ends = page.ends_of(*id, from);
        for end in &ends {
            let far = page
                .end(*end)
                .map_or(f32::MAX, |end| (end - place).length());
            if far < near && best.is_none_or(|(least, _)| far < least) {
                best = Some((far, *end));
            }
        }
        if rect.contains(place.to_pos2()) {
            // The row counts, and otherwise the first that fits.
            let row = ends.iter().find(|end| {
                let at = page.end(**end);
                at.is_some_and(|at| (at.y - place.y).abs() < ROW * 0.5)
            });
            over = row.or(ends.first()).copied();
        }
    }
    best.map(|(_, end)| end).or(over)
}

fn loose_wire(ui: &Ui, page: &Page, view: View, target: Option<End>) {
    let Drag::Wire(from, _) = page.drag else {
        return;
    };
    let (Some(begin), Some(at)) = (page.end(from), ui.ctx().pointer_latest_pos()) else {
        return;
    };
    let begin = view.show(begin);
    let end = target.and_then(|target| page.end(target));
    let end = end.map_or(at, |end| view.show(end));
    let points = match from.is_left() {
        true => curve(end, begin, view.zoom),
        false => curve(begin, end, view.zoom),
    };
    let color = page.kind_of(from).map_or(TEXT, color_of);
    let stroke = Stroke::new(3.0 * view.zoom.max(0.5), color);
    let clear = Color32::TRANSPARENT;
    let shape = CubicBezierShape::from_points_stroke(points, false, clear, stroke);
    ui.painter().add(shape);
    ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
}

/// What a node needs to know to be drawn.
struct Look<'a> {
    view: View,
    place: Rect,
    target: Option<End>,
    failure: Option<&'a str>,
    /// What is wrong, which is drawn above all nodes.
    notes: &'a RefCell<Vec<(Rect, String, Color32)>>,
    play: Option<&'a Play>,
}

fn node_ui(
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
        Some(known) if [GET, SET, CHANGE].contains(&&*known.kind) => {
            let sockets = known.outputs.iter().chain(&known.inputs);
            let kind = sockets.last().map_or(Kind::Any, |socket| socket.kind);
            let first = known.outputs.first().map_or(kind, |socket| socket.kind);
            color_of(first)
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
fn mistake_line(ui: &Ui, view: View, place: Rect, text: &str, color: Color32) {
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
fn sockets(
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
            Some(kind) => value_pin(&painter, middle, size, kind, is_full, bright),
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
                true => (Align2::LEFT_CENTER, NAME - super::shape::PIN),
                false => (Align2::RIGHT_CENTER, super::shape::PIN - NAME),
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
            let value = match (end, look.play) {
                (End::Output(_, index), Some(play)) => play.words.get(&(id, index)),
                _ => None,
            };
            response.on_hover_ui(|ui| {
                ui.set_max_width(260.0);
                let words = match (kind, end) {
                    (Some(kind), _) => {
                        let color = color_of(kind);
                        let words = format!("{} {}", super::icon_of_kind(kind), kind.name());
                        if !label.is_empty() {
                            ui.label(egui::RichText::new(&label).font(medium(BODY)));
                        }
                        ui.label(egui::RichText::new(words).color(color));
                        match end {
                            End::Input(..) => "Drag a wire here, or type a value",
                            _ => "Drag to where this value is needed",
                        }
                    }
                    (None, End::Enter(_)) => "Drag here what comes before",
                    (None, _) => "Drag to what comes next",
                };
                ui.label(egui::RichText::new(words).color(WEAK));
                if let Some(value) = value {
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
            let width = super::shape::field_width(socket);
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

    // What the outputs last held.
    let Some(play) = look.play else {
        return;
    };
    for (index, point) in shape.outputs.iter().enumerate() {
        let Some(words) = play.words.get(&(id, index)) else {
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

/// A value beside its socket, where there is not much room.
fn short_value(world: &World, value: &Data) -> String {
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
