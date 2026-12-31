//! Finds out what is wrong with a graph.

use std::collections::BTreeSet;

use crate::catalogue::{Catalogue, Names, Socket, Usual, GET, RESULT};
use crate::graph::{Graph, Input, Node, NodeId};
use crate::nodes::Works;
use crate::value::{Kind, Property};

#[derive(Debug, Clone, PartialEq)]
pub struct Mistake {
    pub node: NodeId,
    /// The socket it is about.
    pub socket: Option<String>,
    pub text: String,
    /// The node cannot do its work. The others are only hints.
    pub is_serious: bool,
}

impl Mistake {
    pub(crate) fn serious(node: NodeId, socket: Option<&str>, text: String) -> Self {
        Self {
            node,
            socket: socket.map(String::from),
            text,
            is_serious: true,
        }
    }

    fn hint(node: NodeId, text: &str) -> Self {
        Self {
            is_serious: false,
            ..Self::serious(node, None, text.into())
        }
    }
}

/// Everything that is wrong with a graph.
pub fn mistakes(graph: &Graph) -> Vec<Mistake> {
    let mut found = Vec::new();
    let varying = varying(graph);
    for (&id, node) in &graph.nodes {
        look_at(graph, &varying, id, node, &mut found);
    }
    let (mut state, mut order) = Default::default();
    for id in graph.nodes.keys() {
        if let Err(circle) = graph.order_into(*id, &mut state, &mut order) {
            found.push(in_circle(graph, &circle));
        }
    }
    let is_result = |node: &Node| node.kind == RESULT;
    let nodes = graph.nodes.iter();
    let results = nodes.filter(|(_, node)| is_result(node));
    for (id, _) in results.skip(1) {
        let text = "there is another result already, and a graph has only one".into();
        found.push(Mistake::serious(*id, None, text));
    }
    let used: BTreeSet<NodeId> = graph.nodes.values().flat_map(Node::needs).collect();
    for (id, node) in &graph.nodes {
        if !used.contains(id) && !is_result(node) {
            found.push(Mistake::hint(
                *id,
                "Nothing uses it, so it is never worked out",
            ));
        }
    }
    found.sort_by_key(|mistake| mistake.node);
    found
}

/// Says around which way nodes need each other.
pub(crate) fn in_circle(graph: &Graph, circle: &[NodeId]) -> Mistake {
    let title = |id: &NodeId| {
        let node = &graph.nodes[id];
        let known = Catalogue::get().define(graph, node);
        let title = known.map_or(node.kind.clone(), |known| known.title.clone());
        format!("{title} ({id})")
    };
    // The list says who needs whom. It is easier to read the way the wires go.
    let mut way: Vec<String> = circle.iter().rev().map(title).collect();
    way.insert(0, title(&circle[0]));
    let text = format!("its wires go in a circle: {}", way.join(" → "));
    let node = circle[0];
    // The next one on the list, or itself if it is alone.
    let needed = circle[1 % circle.len()];
    let mut inputs = graph.nodes[&node].inputs.iter();
    let socket = inputs.find(|(_, input)| matches!(input, Input::From(id, _) if *id == needed));
    Mistake::serious(node, socket.map(|(name, _)| name.as_str()), text)
}

/// The nodes whose values differ for each place, so that the editor can show
/// their wires in another way.
pub fn varying(graph: &Graph) -> BTreeSet<NodeId> {
    let (mut state, mut order) = Default::default();
    for id in graph.nodes.keys() {
        // Those in a circle are not among them. They have a mistake anyway.
        let _ = graph.order_into(*id, &mut state, &mut order);
    }
    varying_in(graph, &order)
}

/// The same for nodes that are in the order in which they are worked out.
pub(crate) fn varying_in(graph: &Graph, order: &[NodeId]) -> BTreeSet<NodeId> {
    let mut found = BTreeSet::new();
    for id in order {
        let node = &graph.nodes[id];
        let Some(definition) = Catalogue::get().find(&node.kind) else {
            continue;
        };
        let is_varying = match definition.works {
            Works::Once => false,
            Works::Source => true,
            Works::Each | Works::Choice => {
                let is_here = |socket: &Socket| {
                    matches!(socket.usual, Usual::Here(_))
                        && !node.inputs.contains_key(&socket.name)
                };
                node.needs().any(|from| found.contains(&from))
                    || definition.inputs.iter().any(is_here)
            }
        };
        if is_varying {
            found.insert(*id);
        }
    }
    found
}

pub(crate) fn only_one(label: &str) -> String {
    format!("{label}: this needs one value for everything, not a value for each place")
}

/// What is wrong with one node and the wires that lead into it.
pub(crate) fn look_at(
    graph: &Graph,
    varying: &BTreeSet<NodeId>,
    id: NodeId,
    node: &Node,
    found: &mut Vec<Mistake>,
) {
    let catalogue = Catalogue::get();
    let mut add = |socket: Option<&str>, text: String| {
        found.push(Mistake::serious(id, socket, text));
    };
    let definition = match catalogue.define(graph, node) {
        Ok(definition) => definition,
        Err(text) => return add(None, text),
    };
    if let Some(variable) = graph.variable(&node.of).filter(|_| node.kind == GET) {
        let (name, kind) = (&variable.name, variable.kind);
        match (&variable.usual, Property::usual_of(kind)) {
            (_, None) => add(
                None,
                format!("the variable `{name}` cannot hold {}", kind.name()),
            ),
            (Some(usual), _) if usual.kind() != kind => add(
                None,
                format!(
                    "the variable `{name}` should be {}, but at first it is {}",
                    kind.name(),
                    usual.kind().name()
                ),
            ),
            _ => {}
        }
    }
    for (name, input) in &node.inputs {
        let Some(socket) = definition.input(name) else {
            let names = definition.inputs.iter().map(|socket| &*socket.name);
            let names: Vec<&str> = names.collect();
            let names = match names.is_empty() {
                true => "it has none".into(),
                false => format!("it has {}", names.join(", ")),
            };
            add(None, format!("there is no socket named `{name}`, {names}"));
            continue;
        };
        let have = match input {
            Input::From(from, output) => {
                let other = graph.nodes.get(from);
                let Some(other) = other.and_then(|other| catalogue.define(graph, other).ok())
                else {
                    // A node that is unknown has a mistake of its own.
                    if other.is_none() {
                        let text = format!("{}: its wire comes from nowhere", socket.label);
                        add(Some(name), text);
                    }
                    continue;
                };
                let Some(output) = other.output(output) else {
                    let text = format!(
                        "{}: \"{}\" gives nothing named `{output}`",
                        socket.label, other.title
                    );
                    add(Some(name), text);
                    continue;
                };
                output.kind
            }
            typed => typed.value().map_or(Kind::Any, |value| value.kind()),
        };
        if !have.fits(socket.kind) {
            let (have, want) = (have.name(), socket.kind.name());
            let text = format!("{}: this needs {want}, not {have}", socket.label);
            add(Some(name), text);
        }
        let is_each = matches!(input, Input::From(from, _) if varying.contains(from));
        if is_each && !socket.each {
            add(Some(name), only_one(&socket.label));
        }
        if let (Names::Choices(choices), Input::Text(text)) = (&socket.names, input) {
            if !choices.contains(text) {
                let choices = choices.join(", ");
                let text = format!("{}: `{text}` is none of {choices}", socket.label);
                add(Some(name), text);
            }
        }
    }
    for socket in &definition.inputs {
        if socket.usual == Usual::Missing && !node.inputs.contains_key(&socket.name) {
            let (label, kind) = (&socket.label, socket.kind.name());
            let text = format!("{label} is missing: connect something that gives {kind}");
            add(Some(&socket.name), text);
        }
    }
}
