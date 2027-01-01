//! Finding, connecting and lining up the nodes of a page.

use super::{Align, FRAME_TITLE};
use crate::icons;
use crate::nodes::language::{Catalogue, Kind};
use crate::nodes::{grid, End, Page};
use crate::theme::*;
use crate::widgets;
use egui::{pos2, Pos2, Rect, Ui, Vec2};
use real_script::nodes::{Frame, Input, Node, NodeId, Wire};

impl Page {
    /// Where an end is in the graph.
    pub(super) fn end(&self, end: End) -> Option<Vec2> {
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

    /// Whether an output gives another value for each place of a shape.
    pub(super) fn varies(&self, end: Option<End>) -> bool {
        match end {
            Some(End::Output(id, _)) => self.varying.contains(&id),
            _ => false,
        }
    }

    /// Whether a wire could go from one end to the other.
    pub(super) fn fits(&self, one: End, other: End) -> bool {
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
                (Some(from), Some(to)) => from.fits(to, self.graph.language),
                _ => false,
            },
            _ => false,
        }
    }

    pub(crate) fn connect(&mut self, one: End, other: End) {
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
    pub(super) fn ends_of(&self, id: NodeId, from: End) -> Vec<End> {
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
    pub(super) fn wires_at(&self, end: End) -> Vec<Wire> {
        let ends = self.ends.iter();
        let some = ends.filter(|line| line.from == Some(end) || line.to == Some(end));
        some.map(|line| line.wire.clone()).collect()
    }

    pub(super) fn node_rect(&self, id: NodeId) -> Option<Rect> {
        let at = self.graph.nodes.get(&id)?.at;
        Some(Rect::from_min_size(at.into(), self.shapes.get(&id)?.size))
    }

    /// Everything there is, in the graph.
    pub(in crate::nodes) fn bounds(&self) -> Option<Rect> {
        let nodes = self.graph.nodes.keys().filter_map(|id| self.node_rect(*id));
        let frames = self.graph.frames.iter();
        let frames = frames.map(|frame| Rect::from_min_size(frame.at.into(), frame.size.into()));
        nodes.chain(frames).reduce(|all, one| all.union(one))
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
    pub(crate) fn inside(&self, frame: &Frame) -> Vec<NodeId> {
        let rect = Rect::from_min_size(frame.at.into(), frame.size.into());
        let ids = self.graph.nodes.keys().copied();
        ids.filter(|id| {
            let node = self.node_rect(*id);
            node.is_some_and(|node| rect.contains(node.center()))
        })
        .collect()
    }

    /// Adds something of the project that was dropped.
    pub(super) fn add_kind(
        &mut self,
        kind: &str,
        input: &str,
        value: String,
        at: Vec2,
        all: &Catalogue,
    ) {
        let node = Node {
            kind: kind.into(),
            inputs: [(input.to_string(), Input::Text(value))].into(),
            ..Node::default()
        };
        let id = self.add(node, at, None, None, all);
        self.selection = [id].into();
    }
}

pub(super) fn align_entries(ui: &mut Ui) -> Option<Align> {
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
