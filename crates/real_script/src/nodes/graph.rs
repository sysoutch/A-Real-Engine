//! A script made of nodes, as it is in its file: the nodes, what is typed into
//! them, and the wires between them.

use std::collections::BTreeMap;
use std::fmt::Write;

use real_engine::prelude::Vec3;
use serde::{Deserialize, Serialize};

use super::kind::Kind;
use crate::data::Data;
use crate::Property;

/// How the names of such files end.
pub const NODES_END: &str = ".nodes.ron";
/// The name of the only way on that most nodes have.
pub const THEN: &str = "then";

pub type NodeId = u32;

/// What goes into a value socket.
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
    pub fn data(&self) -> Option<Data> {
        Some(match self {
            Self::Number(value) => Data::Number(*value),
            Self::Text(value) => Data::Text(value.clone()),
            Self::Flag(value) => Data::Bool(*value),
            Self::Place(x, y, z) => Data::Vector(Vec3::new(*x, *y, *z)),
            Self::From(..) => return None,
        })
    }

    /// What was typed in, as the first value of a variable.
    pub fn property(&self) -> Option<Property> {
        Some(match self {
            Self::Number(value) => Property::Number(*value),
            Self::Text(value) => Property::Text(value.clone()),
            Self::Flag(value) => Property::Bool(*value),
            Self::Place(x, y, z) => Property::Vector(Vec3::new(*x, *y, *z)),
            Self::From(..) => return None,
        })
    }

    pub fn of_property(property: &Property) -> Self {
        match property {
            Property::Bool(value) => Self::Flag(*value),
            Property::Number(value) => Self::Number(*value),
            Property::Text(value) => Self::Text(value.clone()),
            Property::Vector(value) => Self::Place(value.x, value.y, value.z),
        }
    }
}

fn is_empty(text: &str) -> bool {
    text.is_empty()
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Node {
    /// The name of a [`super::Definition`], such as `on touch` or `audio.play`.
    pub kind: String,
    /// Which variable or function it is about.
    #[serde(default, skip_serializing_if = "is_empty")]
    pub of: String,
    /// The top left corner, with X to the right and Y down.
    #[serde(default)]
    pub at: (f32, f32),
    /// Only what was changed or connected, by the names of the sockets.
    #[serde(default, rename = "with", skip_serializing_if = "BTreeMap::is_empty")]
    pub inputs: BTreeMap<String, Input>,
    /// Which node comes next, by the names of the ways on.
    #[serde(default, rename = "next", skip_serializing_if = "BTreeMap::is_empty")]
    pub then: BTreeMap<String, NodeId>,
}

/// A value that the script keeps for its object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Variable {
    pub name: String,
    pub kind: Kind,
    /// What it is at first. Only simple values can have one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usual: Option<Property>,
    /// It appears in the inspector, where every object can have its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shown: bool,
}

impl Variable {
    pub fn new(name: impl Into<String>, kind: Kind) -> Self {
        Self {
            name: name.into(),
            kind,
            usual: usual_of(kind),
            shown: false,
        }
    }

    pub fn first(&self) -> Data {
        match (self.usual.clone().or(usual_of(self.kind)), self.kind) {
            (Some(value), _) => value.into(),
            (None, Kind::List) => Data::List(Vec::new()),
            (None, Kind::Table) => Data::Map(BTreeMap::new()),
            (None, _) => Data::Nil,
        }
    }
}

/// What a new variable of a kind holds.
pub fn usual_of(kind: Kind) -> Option<Property> {
    Some(match kind {
        Kind::Number => Property::Number(0.0),
        Kind::Text => Property::Text(String::new()),
        Kind::Flag => Property::Bool(false),
        Kind::Place => Property::Vector(Vec3::ZERO),
        _ => return None,
    })
}

/// A part of the script that several places use. Other scripts reach it with
/// `send`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Function {
    pub name: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub takes: Vec<(String, Kind)>,
    /// What it gives back, if anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gives: Option<Kind>,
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
#[serde(default)]
pub struct Graph {
    pub variables: Vec<Variable>,
    pub functions: Vec<Function>,
    pub nodes: BTreeMap<NodeId, Node>,
    pub frames: Vec<Frame>,
}

/// One end of a wire.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Wire {
    pub from: (NodeId, String),
    pub to: (NodeId, String),
    /// White: it says what happens next. Its `to` has no name.
    pub is_flow: bool,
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
        let mut text = String::from("(\n");
        let square = ('[', ']');
        let variables = self.variables.iter().map(line).collect();
        list(&mut text, "variables", variables, square);
        let functions = self.functions.iter().map(line).collect();
        list(&mut text, "functions", functions, square);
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

    pub fn function(&self, name: &str) -> Option<&Function> {
        self.functions.iter().find(|one| one.name == name)
    }

    /// A name that no variable, or no function, has yet.
    pub fn free_name(&self, wanted: &str, is_function: bool) -> String {
        let is_taken = |name: &str| match is_function {
            true => self.function(name).is_some(),
            false => self.variable(name).is_some(),
        };
        let numbered = (2..).map(|number| format!("{wanted} {number}"));
        let mut names = std::iter::once(wanted.to_string()).chain(numbered);
        names
            .find(|name| !is_taken(name))
            .expect("numbers never run out")
    }

    pub fn wires(&self) -> Vec<Wire> {
        let mut wires = Vec::new();
        for (&id, node) in &self.nodes {
            for (name, &next) in &node.then {
                wires.push(Wire {
                    from: (id, name.clone()),
                    to: (next, String::new()),
                    is_flow: true,
                });
            }
            for (name, input) in &node.inputs {
                if let Input::From(other, output) = input {
                    wires.push(Wire {
                        from: (*other, output.clone()),
                        to: (id, name.clone()),
                        is_flow: false,
                    });
                }
            }
        }
        wires
    }

    pub fn cut(&mut self, wire: &Wire) {
        let (from, to) = (&wire.from, &wire.to);
        if wire.is_flow {
            if let Some(node) = self.nodes.get_mut(&from.0) {
                if node.then.get(&from.1) == Some(&to.0) {
                    node.then.remove(&from.1);
                }
            }
        } else if let Some(node) = self.nodes.get_mut(&to.0) {
            if matches!(node.inputs.get(&to.1), Some(Input::From(id, name)) if (*id, name) == (from.0, &from.1))
            {
                node.inputs.remove(&to.1);
            }
        }
    }

    /// Takes nodes away, with all wires that touch them.
    pub fn remove(&mut self, ids: &[NodeId]) {
        for id in ids {
            self.nodes.remove(id);
        }
        for node in self.nodes.values_mut() {
            node.then.retain(|_, next| !ids.contains(next));
            node.inputs
                .retain(|_, input| !matches!(input, Input::From(id, _) if ids.contains(id)));
        }
    }

    /// A part of the graph with everything it needs, for the clipboard.
    pub fn part(&self, ids: &[NodeId]) -> Self {
        let mut part = Self {
            nodes: ids
                .iter()
                .filter_map(|id| Some((*id, self.nodes.get(id)?.clone())))
                .collect(),
            ..Self::default()
        };
        let gone: Vec<NodeId> = self
            .nodes
            .keys()
            .filter(|id| !ids.contains(id))
            .copied()
            .collect();
        part.remove(&gone);
        let is_used = |name: &str| part.nodes.values().any(|node| node.of == name);
        let variables = self.variables.iter().filter(|one| is_used(&one.name));
        part.variables = variables.cloned().collect();
        let functions = self.functions.iter().filter(|one| is_used(&one.name));
        part.functions = functions.cloned().collect();
        part
    }

    /// Adds another graph's nodes, moved by `by`. Variables and functions that
    /// exist already are shared. Returns the new nodes.
    pub fn insert(&mut self, part: &Self, by: (f32, f32)) -> Vec<NodeId> {
        let first = self.free_id();
        let ids: BTreeMap<NodeId, NodeId> = part.nodes.keys().copied().zip(first..).collect();
        for (id, node) in &part.nodes {
            let mut node = node.clone();
            node.at = (node.at.0 + by.0, node.at.1 + by.1);
            node.then.retain(|_, next| match ids.get(next) {
                Some(new) => {
                    *next = *new;
                    true
                }
                None => false,
            });
            node.inputs.retain(|_, input| match input {
                Input::From(from, _) => match ids.get(from) {
                    Some(new) => {
                        *from = *new;
                        true
                    }
                    None => false,
                },
                _ => true,
            });
            self.nodes.insert(ids[id], node);
        }
        for variable in &part.variables {
            if self.variable(&variable.name).is_none() {
                self.variables.push(variable.clone());
            }
        }
        for function in &part.functions {
            if self.function(&function.name).is_none() {
                self.functions.push(function.clone());
            }
        }
        for frame in &part.frames {
            let at = (frame.at.0 + by.0, frame.at.1 + by.1);
            self.frames.push(Frame {
                at,
                ..frame.clone()
            });
        }
        ids.into_values().collect()
    }

    /// Gives something that a function takes another name, with its wires.
    pub fn rename_parameter(&mut self, function: &str, old: &str, new: &str) {
        let mut functions = self.functions.iter_mut();
        if let Some(function) = functions.find(|one| one.name == function) {
            for (name, _) in &mut function.takes {
                if name == old {
                    *name = new.into();
                }
            }
        }
        let about = |kind: &str, node: &Node| node.kind == kind && node.of == function;
        let begins = self.nodes.iter();
        let begins = begins.filter(|(_, node)| about(super::catalogue::FUNCTION, node));
        let begins: Vec<NodeId> = begins.map(|(id, _)| *id).collect();
        for node in self.nodes.values_mut() {
            if about(super::catalogue::CALL, node) {
                if let Some(input) = node.inputs.remove(old) {
                    node.inputs.insert(new.into(), input);
                }
            }
            for input in node.inputs.values_mut() {
                match input {
                    Input::From(id, output) if begins.contains(id) && output == old => {
                        *output = new.into();
                    }
                    _ => {}
                }
            }
        }
    }

    /// Gives a variable or function another name, everywhere in this script.
    pub fn rename(&mut self, old: &str, new: &str, is_function: bool) {
        match is_function {
            true => {
                let found = self.functions.iter_mut().find(|one| one.name == old);
                if let Some(function) = found {
                    function.name = new.into();
                }
            }
            false => {
                let found = self.variables.iter_mut().find(|one| one.name == old);
                if let Some(variable) = found {
                    variable.name = new.into();
                }
            }
        }
        for node in self.nodes.values_mut() {
            if node.of == old && super::catalogue::is_about_function(&node.kind) == is_function {
                node.of = new.into();
            }
        }
    }
}
