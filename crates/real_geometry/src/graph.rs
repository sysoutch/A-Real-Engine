//! A graph as it is in its file: the nodes, what is typed into them, and the
//! wires between them. The form is that of scripts made of nodes
//! (`real_script::nodes::Graph`), so that one editor can show both.

use std::collections::BTreeMap;
use std::fmt::Write;

use real_engine::prelude::Vec3;
use serde::{Deserialize, Serialize};

use crate::value::{Kind, Property, Value};

/// How the names of such files end.
pub const GEOMETRY_END: &str = ".geometry.ron";

pub type NodeId = u32;

/// What goes into a socket.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Input {
    Number(f64),
    Text(String),
    Flag(bool),
    Place(f32, f32, f32),
    /// A wire from another node, and which of its values.
    From(NodeId, String),
}

impl Input {
    /// What was typed in. `None` for wires.
    pub fn value(&self) -> Option<Value> {
        Some(match self {
            Self::Number(value) => Value::Number(*value),
            Self::Text(value) => Value::Text(value.clone()),
            Self::Flag(value) => Value::Flag(*value),
            Self::Place(x, y, z) => Value::Place(Vec3::new(*x, *y, *z)),
            Self::From(..) => return None,
        })
    }
}

fn is_empty(text: &str) -> bool {
    text.is_empty()
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Node {
    /// The name of a [`Definition`](crate::Definition), such as `box`.
    pub kind: String,
    /// Which variable it is about.
    #[serde(default, skip_serializing_if = "is_empty")]
    pub of: String,
    /// The top left corner in the editor, with X to the right and Y down.
    #[serde(default)]
    pub at: (f32, f32),
    /// Only what was changed or connected, by the names of the sockets.
    #[serde(default, rename = "with", skip_serializing_if = "BTreeMap::is_empty")]
    pub inputs: BTreeMap<String, Input>,
}

impl Node {
    pub fn new(kind: &str) -> Self {
        Self {
            kind: kind.into(),
            ..Self::default()
        }
    }

    pub fn with(mut self, socket: &str, input: Input) -> Self {
        self.inputs.insert(socket.into(), input);
        self
    }

    /// The nodes that its wires come from.
    pub fn needs(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.inputs.values().filter_map(|input| match input {
            Input::From(id, _) => Some(*id),
            _ => None,
        })
    }
}

/// A value that an object of a scene can set, if it is shown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Variable {
    pub name: String,
    pub kind: Kind,
    /// What it is unless an object says otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usual: Option<Property>,
    /// It appears in the inspector, where every object can have its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shown: bool,
    /// What it is for. The inspector shows it as the tooltip.
    #[serde(default, skip_serializing_if = "is_empty")]
    pub about: String,
}

impl Variable {
    pub fn new(name: impl Into<String>, kind: Kind) -> Self {
        Self {
            name: name.into(),
            kind,
            usual: Property::usual_of(kind),
            shown: false,
            about: String::new(),
        }
    }
}

/// A box with a title around nodes that belong together.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Frame {
    pub text: String,
    pub at: (f32, f32),
    pub size: (f32, f32),
    /// One of the editor's few colors.
    #[serde(default)]
    pub color: u8,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Graph {
    pub variables: Vec<Variable>,
    pub nodes: BTreeMap<NodeId, Node>,
    pub frames: Vec<Frame>,
}

/// One end of a wire has a node and the name of its socket.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Wire {
    pub from: (NodeId, String),
    pub to: (NodeId, String),
}

impl Graph {
    pub fn read(text: &str) -> Result<Self, String> {
        ron::from_str(text).map_err(|error| error.to_string())
    }

    /// The file's text. Every node has a line of its own, in a fixed order, so
    /// that differences between two versions are easy to read.
    pub fn write(&self) -> String {
        fn line(value: &impl Serialize) -> String {
            let look = ron::ser::PrettyConfig::new()
                .depth_limit(0)
                .separator(" ")
                .new_line("");
            // Only maps with keys that are not text could fail.
            ron::ser::to_string_pretty(value, look).unwrap_or_default()
        }
        fn list(text: &mut String, name: &str, lines: Vec<String>, ends: (char, char)) {
            if lines.is_empty() {
                return;
            }
            let (open, close) = ends;
            writeln!(text, "    {name}: {open}").expect("writing to text never fails");
            for line in lines {
                writeln!(text, "        {line},").expect("same here");
            }
            writeln!(text, "    {close},").expect("same here");
        }
        let square = ('[', ']');
        let mut text = String::from("(\n");
        let variables = self.variables.iter().map(line).collect();
        list(&mut text, "variables", variables, square);
        let nodes = self.nodes.iter();
        let nodes = nodes.map(|(id, node)| format!("{id}: {}", line(node)));
        list(&mut text, "nodes", nodes.collect(), ('{', '}'));
        let frames = self.frames.iter().map(line).collect();
        list(&mut text, "frames", frames, square);
        text.push_str(")\n");
        text
    }

    pub fn free_id(&self) -> NodeId {
        self.nodes.keys().last().map_or(1, |last| last + 1)
    }

    pub fn add(&mut self, node: Node) -> NodeId {
        let id = self.free_id();
        self.nodes.insert(id, node);
        id
    }

    pub fn variable(&self, name: &str) -> Option<&Variable> {
        self.variables.iter().find(|one| one.name == name)
    }

    pub fn wires(&self) -> Vec<Wire> {
        let mut wires = Vec::new();
        for (&id, node) in &self.nodes {
            for (name, input) in &node.inputs {
                if let Input::From(other, output) = input {
                    wires.push(Wire {
                        from: (*other, output.clone()),
                        to: (id, name.clone()),
                    });
                }
            }
        }
        wires
    }

    /// Takes nodes away, with all wires that touch them.
    pub fn remove(&mut self, ids: &[NodeId]) {
        for id in ids {
            self.nodes.remove(id);
        }
        for node in self.nodes.values_mut() {
            node.inputs
                .retain(|_, input| !matches!(input, Input::From(id, _) if ids.contains(id)));
        }
    }

    /// The nodes that `last` needs, itself at the end, each one after those
    /// that it needs. If some need each other in a circle, gives that circle.
    pub fn order(&self, last: NodeId) -> Result<Vec<NodeId>, Vec<NodeId>> {
        let mut order = Vec::new();
        let mut state = BTreeMap::new();
        self.order_into(last, &mut state, &mut order)?;
        Ok(order)
    }

    /// `state` remembers over several calls which nodes are done (`true`), and
    /// which ones are still on the way that is being followed (`false`).
    /// It keeps its own list instead of calling itself, because a graph can be
    /// longer than what the stack of a browser holds.
    pub(crate) fn order_into(
        &self,
        last: NodeId,
        state: &mut BTreeMap<NodeId, bool>,
        order: &mut Vec<NodeId>,
    ) -> Result<(), Vec<NodeId>> {
        if state.contains_key(&last) || !self.nodes.contains_key(&last) {
            return Ok(());
        }
        let needs = |id: NodeId| self.nodes[&id].needs().collect::<Vec<_>>().into_iter();
        let mut way = vec![(last, needs(last))];
        state.insert(last, false);
        while let Some((id, left)) = way.last_mut() {
            let Some(next) = left.next() else {
                state.insert(*id, true);
                order.push(*id);
                way.pop();
                continue;
            };
            match state.get(&next) {
                Some(true) => {}
                Some(false) => {
                    let ids = way.iter().map(|(id, _)| *id);
                    let circle = ids.skip_while(|id| *id != next).collect();
                    // What is left on the way must not look like a new circle.
                    for (id, _) in way {
                        state.insert(id, true);
                    }
                    return Err(circle);
                }
                None if self.nodes.contains_key(&next) => {
                    state.insert(next, false);
                    way.push((next, needs(next)));
                }
                None => {}
            }
        }
        Ok(())
    }
}
