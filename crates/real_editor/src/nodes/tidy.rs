//! Puts nodes in order: what happens runs from left to right in rows, and what
//! gives values stands below, left of who needs it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use egui::{Rect, Vec2};
use real_script::nodes::{Definition, Graph, Input, NodeId};

use super::grid;
use super::shape::Shape;

const ACROSS: f32 = 60.0;
const DOWN: f32 = 20.0;
/// Between things that begin on their own, with room for the title of a frame.
const GROUPS: f32 = 90.0;
const ROWS: f32 = 40.0;
/// Values stand a little lower than what happens, and below its wires.
const BELOW_FLOW: f32 = 30.0;
const BELOW_WIRE: f32 = 16.0;

type Known = BTreeMap<NodeId, Arc<Definition>>;

struct Tidy<'a> {
    graph: &'a Graph,
    known: &'a Known,
    ids: BTreeSet<NodeId>,
    /// The row of each node that acts.
    rows: BTreeMap<NodeId, usize>,
    columns: BTreeMap<NodeId, usize>,
    count: usize,
}

impl Tidy<'_> {
    /// The nodes that come next, in the order of the ways on.
    fn next(&self, id: NodeId) -> Vec<NodeId> {
        let then = &self.graph.nodes[&id].then;
        let mut ways: Vec<(usize, NodeId)> = then
            .iter()
            .map(|(name, next)| {
                let flows = self.known.get(&id).map(|known| &known.flows);
                let place = flows.and_then(|flows| flows.iter().position(|way| way == name));
                (place.unwrap_or(usize::MAX), *next)
            })
            .collect();
        ways.sort_unstable();
        let nexts = ways.into_iter().map(|(_, next)| next);
        nexts.filter(|next| self.ids.contains(next)).collect()
    }

    /// The nodes that give this one values, from top to bottom.
    fn givers(&self, id: NodeId) -> Vec<(usize, NodeId)> {
        let node = &self.graph.nodes[&id];
        let place = |name: &str| {
            let known = self.known.get(&id)?;
            known.inputs.iter().position(|socket| socket.name == name)
        };
        let mut all: Vec<(usize, NodeId)> = node
            .inputs
            .iter()
            .filter_map(|(name, input)| match input {
                Input::From(from, _) if self.ids.contains(from) => {
                    Some((place(name).unwrap_or(usize::MAX), *from))
                }
                _ => None,
            })
            .collect();
        all.sort_unstable();
        all
    }

    /// Whether white wires lead to or from it.
    fn acts(&self, id: NodeId) -> bool {
        let known = self.known.get(&id);
        known.is_none_or(|known| !known.is_value())
    }

    /// Gives a node and all that follows it their rows.
    fn row(&mut self, id: NodeId, row: usize) {
        if self.rows.contains_key(&id) {
            return;
        }
        self.rows.insert(id, row);
        for (index, next) in self.next(id).into_iter().enumerate() {
            if self.rows.contains_key(&next) {
                continue;
            }
            if index == 0 {
                self.row(next, row);
            } else {
                self.count += 1;
                self.row(next, self.count - 1);
            }
        }
    }

    /// The column: right of everything that leads here.
    fn column(
        &mut self,
        id: NodeId,
        leading: &BTreeMap<NodeId, Vec<NodeId>>,
        way: &mut Vec<NodeId>,
    ) -> usize {
        if let Some(column) = self.columns.get(&id) {
            return *column;
        }
        if way.contains(&id) {
            // A circle. It is cut here.
            return 0;
        }
        way.push(id);
        let before = leading.get(&id).cloned().unwrap_or_default();
        let columns = before
            .into_iter()
            .map(|one| self.column(one, leading, way) + 1);
        let column = columns.max().unwrap_or(0);
        way.pop();
        self.columns.insert(id, column);
        column
    }
}

/// Moves these nodes. Their upper left corner stays where it is, and frames
/// around them follow.
pub fn tidy(
    graph: &mut Graph,
    known: &Known,
    shapes: &BTreeMap<NodeId, Shape>,
    ids: &BTreeSet<NodeId>,
) {
    let ids: BTreeSet<NodeId> = ids
        .iter()
        .filter(|id| graph.nodes.contains_key(id) && shapes.contains_key(id))
        .copied()
        .collect();
    let rect = |graph: &Graph, id: NodeId| {
        Rect::from_min_size(graph.nodes[&id].at.into(), shapes[&id].size)
    };
    let corner = ids
        .iter()
        .map(|id| rect(graph, *id))
        .reduce(|a, b| a.union(b));
    let Some(corner) = corner.map(|all| all.min) else {
        return;
    };
    let framed: Vec<Vec<NodeId>> = graph
        .frames
        .iter()
        .map(|frame| {
            let area = Rect::from_min_size(frame.at.into(), frame.size.into());
            let all = graph.nodes.keys().filter(|id| shapes.contains_key(id));
            let inside = all.filter(|id| area.contains(rect(graph, **id).center()));
            inside.copied().collect()
        })
        .collect();

    let mut tidy = Tidy {
        graph,
        known,
        ids: ids.clone(),
        rows: BTreeMap::new(),
        columns: BTreeMap::new(),
        count: 0,
    };
    let mut leading: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
    let mut takers: BTreeMap<NodeId, Vec<(NodeId, usize)>> = BTreeMap::new();
    let mut has_before = BTreeSet::new();
    for id in &ids {
        for next in tidy.next(*id) {
            leading.entry(next).or_default().push(*id);
            has_before.insert(next);
        }
        for (index, from) in tidy.givers(*id) {
            leading.entry(*id).or_default().push(from);
            takers.entry(from).or_default().push((*id, index));
        }
    }
    // Everything that begins on its own is a group, from top to bottom.
    let mut roots: Vec<NodeId> = ids
        .iter()
        .filter(|id| tidy.acts(**id) && !has_before.contains(id))
        .copied()
        .collect();
    let height = |id: &NodeId| graph.nodes[id].at.1;
    roots.sort_by(|a, b| height(a).total_cmp(&height(b)));
    let acting: Vec<NodeId> = ids.iter().filter(|id| tidy.acts(**id)).copied().collect();
    let mut groups: Vec<usize> = Vec::new();
    // Circles without a beginning come last.
    for root in roots.into_iter().chain(acting) {
        if !tidy.rows.contains_key(&root) {
            groups.push(tidy.count);
            tidy.count += 1;
            tidy.row(root, tidy.count - 1);
        }
    }
    for id in &ids {
        tidy.column(*id, &leading, &mut Vec::new());
    }
    // Values go as far to the right as they can, from right to left.
    let mut values: Vec<NodeId> = ids.iter().filter(|id| !tidy.acts(**id)).copied().collect();
    values.sort_by_key(|id| std::cmp::Reverse(tidy.columns[id]));
    for id in &values {
        let columns = takers.get(id).into_iter().flatten();
        let columns = columns.map(|(taker, _)| tidy.columns[taker]);
        if let Some(least) = columns.min() {
            let column = least.saturating_sub(1).max(tidy.columns[id]);
            tidy.columns.insert(*id, column);
        }
    }
    // Whoever needs a value first has it in its row.
    values.sort_by_key(|id| std::cmp::Reverse(tidy.columns[id]));
    for id in &values {
        let rows = takers.get(id).into_iter().flatten();
        let row = rows.filter_map(|(taker, _)| tidy.rows.get(taker)).min();
        let row = row.copied().unwrap_or_else(|| {
            groups.push(tidy.count);
            tidy.count += 1;
            tidy.count - 1
        });
        tidy.rows.insert(*id, row);
    }

    let group_of = |row: usize| groups.iter().rev().position(|first| *first <= row);
    let group_of = |row: usize| group_of(row).map_or(0, |from_end| groups.len() - 1 - from_end);
    // How far right each column of a group begins.
    let mut widths: BTreeMap<(usize, usize), f32> = BTreeMap::new();
    for id in &ids {
        let place = (group_of(tidy.rows[id]), tidy.columns[id]);
        let width = widths.entry(place).or_default();
        *width = width.max(shapes[id].size.x);
    }
    let left_of = |group: usize, column: usize| {
        let before = widths.range((group, 0)..(group, column));
        before.map(|(_, width)| width + ACROSS).sum::<f32>()
    };
    let mut places: BTreeMap<NodeId, Vec2> = BTreeMap::new();
    let mut top = 0.0;
    for row in 0..tidy.count {
        if row > 0 {
            top += if groups.contains(&row) { GROUPS } else { ROWS };
        }
        let group = group_of(row);
        let here: Vec<NodeId> = ids
            .iter()
            .filter(|id| tidy.rows[id] == row)
            .copied()
            .collect();
        // How far down each column is full.
        let mut full: BTreeMap<usize, f32> = BTreeMap::new();
        let mut bottom: f32 = top;
        let has_flow = here.iter().any(|id| tidy.acts(*id));
        for id in here.iter().filter(|id| tidy.acts(**id)) {
            let column = tidy.columns[id];
            let from = full.get(&column).copied().unwrap_or(top);
            places.insert(*id, Vec2::new(left_of(group, column), from));
            let end = from + shapes[id].size.y + DOWN;
            full.insert(column, end);
            bottom = bottom.max(end - DOWN);
        }
        // How far down white wires pass through each column.
        let mut wires: BTreeMap<usize, f32> = BTreeMap::new();
        for id in here.iter().filter(|id| tidy.acts(**id)) {
            let ways = known.get(id).into_iter().flat_map(|known| &known.flows);
            for (way, at) in ways.zip(&shapes[id].flows) {
                let next = graph.nodes[id].then.get(way);
                let next = next.filter(|next| tidy.rows.get(next) == Some(&row));
                let end = next.map_or(0, |next| tidy.columns[next]);
                for column in tidy.columns[id] + 1..end {
                    let low = wires.entry(column).or_insert(top);
                    *low = low.max(places[id].y + at.y + BELOW_WIRE);
                }
            }
        }
        let mut wanted: Vec<(usize, f32, NodeId)> = Vec::new();
        let mut columns: Vec<usize> = here.iter().map(|id| tidy.columns[id]).collect();
        columns.sort_unstable();
        columns.dedup();
        for column in columns.into_iter().rev() {
            wanted.clear();
            for id in here
                .iter()
                .filter(|id| !tidy.acts(**id) && tidy.columns[id] == column)
            {
                // As high as the socket that it leads to.
                let mut sockets =
                    takers
                        .get(id)
                        .into_iter()
                        .flatten()
                        .filter_map(|(taker, index)| {
                            let place = places.get(taker)?;
                            let socket = shapes[taker].inputs.get(*index).copied().flatten()?;
                            Some(place.y + socket.y)
                        });
                let own = shapes[id].outputs.first().map_or(0.0, |at| at.y);
                let y = sockets.next().map_or(top, |y| y - own);
                wanted.push((column, y, *id));
            }
            wanted.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2)));
            for (column, y, id) in &wanted {
                let least = if has_flow { top + BELOW_FLOW } else { top };
                let least = least.max(wires.get(column).copied().unwrap_or(top));
                let from = full.get(column).copied().unwrap_or(top).max(*y).max(least);
                places.insert(*id, Vec2::new(left_of(group, *column), from));
                let end = from + shapes[id].size.y + DOWN;
                full.insert(*column, end);
                bottom = bottom.max(end - DOWN);
            }
        }
        top = bottom;
    }
    for (id, place) in places {
        if let Some(node) = graph.nodes.get_mut(&id) {
            node.at = (grid(corner.x + place.x), grid(corner.y + place.y));
        }
    }
    for (index, inside) in framed.iter().enumerate() {
        if !inside.iter().any(|id| ids.contains(id)) {
            continue;
        }
        let rects = inside.iter().map(|id| rect(graph, *id));
        if let Some(all) = rects.reduce(|a, b| a.union(b)) {
            fit_frame(graph, index, all);
        }
    }
}

/// Puts a frame around something, with room for its title.
pub fn fit_frame(graph: &mut Graph, index: usize, all: Rect) {
    let frame = &mut graph.frames[index];
    frame.at = (grid(all.left() - 20.0), grid(all.top() - 48.0));
    let end = (grid(all.right() + 20.0), grid(all.bottom() + 20.0));
    frame.size = (end.0 - frame.at.0, end.1 - frame.at.1);
}
