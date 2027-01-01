//! The wires between nodes.

use super::{Line, Play, View, GROUND};
use crate::nodes::shape::{HEADER, ROW};
use crate::nodes::{color_of, Drag, End, Page};
use crate::theme::*;
use egui::epaint::CubicBezierShape;
use egui::{vec2, Color32, CursorIcon, Pos2, Rect, Response, Stroke, Ui, Vec2};
use real_script::nodes::{NodeId, Wire};

/// Wires whose value differs for each place are drawn in pieces of this length.
const DASH: f32 = 7.0;
const GAP: f32 = 5.0;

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

pub(super) fn along(points: &[Pos2; 4], part: f32) -> Pos2 {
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

/// Draws all wires. Returns the one below the mouse.
pub(super) fn wires(
    ui: &Ui,
    page: &Page,
    view: View,
    ground: &Response,
    play: Option<&Play>,
) -> Option<Wire> {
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
        let whole = CubicBezierShape::from_points_stroke(*points, false, clear, stroke);
        if page.varies(line.from) {
            // It carries another value for each place.
            let line = whole.flatten(None);
            let (dash, gap) = (DASH * zoom.max(0.45), GAP * zoom.max(0.45));
            painter.extend(egui::Shape::dashed_line(&line, stroke, dash, gap));
        } else {
            painter.add(whole);
        }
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
pub(super) fn drag_target(ui: &Ui, page: &Page, view: View) -> Option<End> {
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

pub(super) fn loose_wire(ui: &Ui, page: &Page, view: View, target: Option<End>) {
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
