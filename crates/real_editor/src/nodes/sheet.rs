//! What is drawn in the tab: a script, or the graph of a model. Both have the
//! same nodes, wires and frames, so the tab works with the form of scripts.
//! Only the variables of models are of another kind and lie beside it.

use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut};

use real_engine::prelude::Vec3;
use real_geometry::{Property, GEOMETRY_END, GET};
use real_script::nodes::{Frame, Graph, Input, Node, NodeId, Variable};

use super::language::Kind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Language {
    #[default]
    Script,
    /// Geometry nodes, which build a model.
    Model,
}

impl Language {
    pub fn of(file: &str) -> Self {
        match file.ends_with(GEOMETRY_END) {
            true => Self::Model,
            false => Self::Script,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sheet {
    pub language: Language,
    /// Without variables if it is a model.
    graph: Graph,
    /// Those of a model. Empty for scripts.
    pub values: Vec<real_geometry::Variable>,
}

impl Deref for Sheet {
    type Target = Graph;

    fn deref(&self) -> &Graph {
        &self.graph
    }
}

impl DerefMut for Sheet {
    fn deref_mut(&mut self) -> &mut Graph {
        &mut self.graph
    }
}

fn input_of_model(input: real_geometry::Input) -> Input {
    use real_geometry::Input as Model;
    match input {
        Model::Number(value) => Input::Number(value),
        Model::Text(text) => Input::Text(text),
        Model::Flag(value) => Input::Flag(value),
        Model::Place(x, y, z) => Input::Place(x, y, z),
        Model::From(id, name) => Input::From(id, name),
    }
}

/// Typed values and wires are the same in both.
pub fn model_input(input: &Input) -> real_geometry::Input {
    use real_geometry::Input as Model;
    match input {
        Input::Number(value) => Model::Number(*value),
        Input::Text(text) => Model::Text(text.clone()),
        Input::Flag(value) => Model::Flag(*value),
        Input::Place(x, y, z) => Model::Place(*x, *y, *z),
        Input::From(id, name) => Model::From(*id, name.clone()),
    }
}

pub fn model_node(node: &Node) -> real_geometry::Node {
    let inputs = node.inputs.iter();
    real_geometry::Node {
        kind: node.kind.clone(),
        of: node.of.clone(),
        at: node.at,
        inputs: inputs
            .map(|(name, input)| (name.clone(), model_input(input)))
            .collect(),
    }
}

impl From<real_geometry::Graph> for Sheet {
    fn from(model: real_geometry::Graph) -> Self {
        let nodes = model.nodes.into_iter().map(|(id, node)| {
            let inputs = node.inputs.into_iter();
            let node = Node {
                kind: node.kind,
                of: node.of,
                at: node.at,
                inputs: inputs
                    .map(|(name, input)| (name, input_of_model(input)))
                    .collect(),
                then: BTreeMap::new(),
            };
            (id, node)
        });
        let frames = model.frames.into_iter().map(|frame| Frame {
            text: frame.text,
            at: frame.at,
            size: frame.size,
            color: frame.color,
        });
        Self {
            language: Language::Model,
            graph: Graph {
                nodes: nodes.collect(),
                frames: frames.collect(),
                ..Graph::default()
            },
            values: model.variables,
        }
    }
}

impl From<Graph> for Sheet {
    fn from(graph: Graph) -> Self {
        Self {
            graph,
            ..Self::default()
        }
    }
}

impl Sheet {
    pub fn empty(language: Language) -> Self {
        Self {
            language,
            ..Self::default()
        }
    }

    pub fn read(text: &str, language: Language) -> Result<Self, String> {
        match language {
            Language::Script => Graph::read(text).map(Self::from),
            Language::Model => real_geometry::Graph::read(text).map(Self::from),
        }
    }

    pub fn write(&self) -> String {
        match self.language {
            Language::Script => self.graph.write(),
            Language::Model => self.model().write(),
        }
    }

    pub fn is_empty(&self) -> bool {
        *self == Self::empty(self.language)
    }

    pub fn script(&self) -> &Graph {
        &self.graph
    }

    pub fn script_mut(&mut self) -> &mut Graph {
        &mut self.graph
    }

    /// The graph as the model is built from it.
    pub fn model(&self) -> real_geometry::Graph {
        let nodes = self.graph.nodes.iter();
        let frames = self.graph.frames.iter().map(|frame| real_geometry::Frame {
            text: frame.text.clone(),
            at: frame.at,
            size: frame.size,
            color: frame.color,
        });
        real_geometry::Graph {
            variables: self.values.clone(),
            nodes: nodes.map(|(id, node)| (*id, model_node(node))).collect(),
            frames: frames.collect(),
        }
    }

    /// The names of all variables, with their kinds.
    pub fn variable_kinds(&self) -> Vec<(String, Kind)> {
        let of_script = self.graph.variables.iter();
        let of_script = of_script.map(|one| (one.name.clone(), one.kind.into()));
        let of_model = self.values.iter();
        let of_model = of_model.map(|one| (one.name.clone(), one.kind.into()));
        of_script.chain(of_model).collect()
    }

    pub fn has_variable(&self, name: &str) -> bool {
        self.graph.variable(name).is_some() || self.values.iter().any(|one| one.name == name)
    }

    /// A name that no variable, or no function, has yet.
    pub fn free_name(&self, wanted: &str, is_function: bool) -> String {
        if is_function || self.language == Language::Script {
            return self.graph.free_name(wanted, is_function);
        }
        let numbered = (2..).map(|number| format!("{wanted} {number}"));
        let mut names = std::iter::once(wanted.to_string()).chain(numbered);
        names
            .find(|name| !self.has_variable(name))
            .expect("numbers never run out")
    }

    /// Gives a variable or function another name, everywhere.
    pub fn rename(&mut self, old: &str, new: &str, is_function: bool) {
        self.graph.rename(old, new, is_function);
        if !is_function {
            for value in self.values.iter_mut().filter(|one| one.name == old) {
                value.name = new.into();
            }
        }
    }

    /// Adds a variable that holds what was typed in, and shows it in the
    /// inspector.
    pub fn add_variable(&mut self, name: &str, kind: Kind, first: &Input) {
        match self.language {
            Language::Script => {
                let kind = kind.of_script().unwrap_or_default();
                let mut variable = Variable::new(name, kind);
                variable.usual = first.property();
                variable.shown = true;
                self.graph.variables.push(variable);
            }
            Language::Model => {
                let first = match first {
                    Input::Number(value) => Property::Number(*value),
                    Input::Text(text) => Property::Text(text.clone()),
                    Input::Flag(value) => Property::Bool(*value),
                    Input::Place(x, y, z) => Property::Vector(Vec3::new(*x, *y, *z)),
                    Input::From(..) => return,
                };
                let mut variable = real_geometry::Variable::new(name, first.kind());
                variable.usual = Some(first);
                variable.shown = true;
                self.values.push(variable);
            }
        }
    }

    /// Whether the nodes of a part exist here. Both kinds of files look alike,
    /// so reading one as the other can work.
    pub fn understands(&self, part: &Self) -> bool {
        let all = real_geometry::Catalogue::get();
        let is_of_model = |node: &Node| node.kind == GET || all.find(&node.kind).is_some();
        match self.language {
            Language::Model => part.nodes.values().all(is_of_model),
            Language::Script => true,
        }
    }

    /// A part with everything it needs, for the clipboard.
    pub fn part(&self, ids: &[NodeId]) -> Self {
        let graph = self.graph.part(ids);
        let is_used = |name: &str| graph.nodes.values().any(|node| node.of == name);
        let values = self.values.iter().filter(|one| is_used(&one.name));
        Self {
            language: self.language,
            values: values.cloned().collect(),
            graph,
        }
    }

    /// Adds the nodes of another sheet, moved by `by`. Variables that exist
    /// already are shared. Returns the new nodes.
    pub fn insert(&mut self, part: &Self, by: (f32, f32)) -> Vec<NodeId> {
        for value in &part.values {
            if !self.has_variable(&value.name) {
                self.values.push(value.clone());
            }
        }
        self.graph.insert(&part.graph, by)
    }
}
