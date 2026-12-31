//! Writes a graph as Markdown.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use super::{literal, VARIABLES};
use crate::catalogue::{Catalogue, GET, RESULT};
use crate::graph::{Graph, Input, Node, NodeId, Variable};
use crate::reader::{quote, Reader};
use crate::value::Property;

/// A graph as Markdown, one node to a line, each after those that it needs.
/// Nodes that need each other in a circle cannot be written in any order: that
/// is an error, with the nodes of the circle.
pub fn to_markdown(graph: &Graph, name: &str) -> Result<String, Vec<NodeId>> {
    let mut text = format!("# {name}\n");
    if !graph.variables.is_empty() {
        let _ = write!(text, "\n## {VARIABLES}\n");
        for one in &graph.variables {
            let _ = writeln!(text, "- {}", variable(one));
        }
    }
    let (mut state, mut order) = Default::default();
    for id in graph.nodes.keys() {
        graph.order_into(*id, &mut state, &mut order)?;
    }
    let names = names(graph, &order);
    text += "\n## Steps\n";
    for id in &order {
        let node = &graph.nodes[id];
        if node.kind == GET {
            continue;
        }
        let name = match node.kind == RESULT {
            true => String::new(),
            false => format!("{} = ", names[id]),
        };
        let inputs = node.inputs.iter();
        let inputs =
            inputs.map(|(socket, input)| format!("{socket}: {}", value(graph, input, &names)));
        let inputs: Vec<String> = inputs.collect();
        let _ = writeln!(text, "- {name}{}({})", node.kind, inputs.join(", "));
    }
    Ok(text)
}

fn variable(from: &Variable) -> String {
    let mut line = format!("{}: {}", written(&from.name), from.kind.name());
    match &from.usual {
        None => {}
        Some(Property::Bool(value)) => line += &format!(" = {value}"),
        Some(Property::Number(value)) => line += &format!(" = {value}"),
        Some(Property::Text(value)) => line += &format!(" = {}", quote(value)),
        Some(Property::Vector(at)) => line += &format!(" = [{}, {}, {}]", at.x, at.y, at.z),
        Some(Property::Curve(curve)) => {
            let points = curve.points.iter();
            let points = points.map(|at| format!("[{}, {}, {}]", at.x, at.y, at.z));
            let points: Vec<String> = points.collect();
            line += &format!(" = [{}]", points.join(", "));
            if curve.closed {
                line += ", closed";
            }
        }
    }
    if from.shown || !from.about.is_empty() {
        line += ", shown";
    }
    if !from.about.is_empty() {
        line += &format!(": {}", quote(&from.about));
    }
    line
}

/// In backticks if it could not be read otherwise.
fn written(name: &str) -> String {
    let mut reader = Reader::new(name);
    let is_plain = reader.name().as_deref() == Some(name)
        && reader.is_done()
        && !["true", "false", "yes", "no"].contains(&name);
    match is_plain {
        true => name.into(),
        false => format!("`{name}`"),
    }
}

/// A name for each node: its kind, with a number if there are several.
fn names(graph: &Graph, order: &[NodeId]) -> BTreeMap<NodeId, String> {
    let variables = graph.variables.iter().map(|one| one.name.clone());
    let mut taken: BTreeSet<String> = variables.collect();
    let name = |id: &NodeId| {
        let node: &Node = &graph.nodes[id];
        if node.kind == GET {
            return (*id, written(&node.of));
        }
        let numbers = (2..).map(|number| format!("{} {number}", node.kind));
        let mut names = std::iter::once(node.kind.clone()).chain(numbers);
        let name = names.find(|name| !taken.contains(name));
        let name = name.expect("numbers never run out");
        taken.insert(name.clone());
        (*id, name)
    };
    order.iter().map(name).collect()
}

fn value(graph: &Graph, input: &Input, names: &BTreeMap<NodeId, String>) -> String {
    let Input::From(id, output) = input else {
        return literal(input).unwrap_or_default();
    };
    // A wire that comes from nowhere stays a mistake when it is read again.
    let Some(name) = names.get(id) else {
        return format!("missing {id}");
    };
    let known = Catalogue::get().define(graph, &graph.nodes[id]);
    let is_only =
        known.is_ok_and(|known| known.outputs.first().is_some_and(|one| one.name == *output));
    match is_only {
        true => name.clone(),
        false => format!("{name}.{output}"),
    }
}
