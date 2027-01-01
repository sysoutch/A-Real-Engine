//! Which nodes make less round shapes for the low-poly look.
//!
//! The same graph is built once more with fewer sides. What is placed by looking
//! at a shape stays where it was: those shapes keep everything.

use std::collections::{BTreeMap, BTreeSet};

use crate::graph::{Graph, NodeId};

/// Nodes, their sockets for how round a shape is, and the most of it in this look.
const ROUND: [(&str, &str, f64); 7] = [
    ("ball", "detail", 1.0),
    ("cylinder", "sides", 8.0),
    ("ring", "sides", 10.0),
    ("ring", "tube_sides", 6.0),
    ("tube", "sides", 6.0),
    ("bevel", "steps", 1.0),
    ("subdivide", "steps", 2.0),
];
/// What these give depends on the exact form of a shape.
const LOOKING: [&str; 2] = ["scatter", "measure"];

/// The nodes that may be less round, out of all that `order` names.
pub(crate) fn simpler(graph: &Graph, order: &[NodeId]) -> BTreeSet<NodeId> {
    // Nodes come after those that they need.
    let mut kept = BTreeSet::new();
    for id in order.iter().rev() {
        let node = &graph.nodes[id];
        if kept.contains(id) || LOOKING.contains(&node.kind.as_str()) {
            kept.extend(node.needs());
        }
    }
    let round = |id: &NodeId| {
        let kind = graph.nodes[id].kind.as_str();
        ROUND.iter().any(|(known, ..)| *known == kind)
    };
    let all = order.iter().copied();
    all.filter(|id| round(id) && !kept.contains(id)).collect()
}

/// The most that a socket of such a node gets.
pub(crate) fn most(kind: &str, socket: &str) -> Option<f64> {
    static MOST: std::sync::LazyLock<BTreeMap<(&str, &str), f64>> =
        std::sync::LazyLock::new(|| ROUND.iter().map(|(a, b, most)| ((*a, *b), *most)).collect());
    MOST.get(&(kind, socket)).copied()
}
