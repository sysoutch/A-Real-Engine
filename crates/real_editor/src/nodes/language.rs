//! Which nodes there are, in one form for scripts and for models. So the
//! graph, the list and the fields need not know which of them they show.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use real_script::nodes::{
    is_about_function, is_about_variable, Input, Mistake, Names, Node, NodeId,
};

use super::sheet::{model_node, Language, Sheet};

/// The kinds of values that wires carry. The last three are only in models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Any,
    Number,
    Text,
    Flag,
    Place,
    Object,
    List,
    Table,
    Event,
    Shape,
    Curve,
    Points,
}

impl From<real_script::nodes::Kind> for Kind {
    fn from(kind: real_script::nodes::Kind) -> Self {
        use real_script::nodes::Kind as Script;
        match kind {
            Script::Any => Self::Any,
            Script::Number => Self::Number,
            Script::Text => Self::Text,
            Script::Flag => Self::Flag,
            Script::Place => Self::Place,
            Script::Object => Self::Object,
            Script::List => Self::List,
            Script::Table => Self::Table,
            Script::Event => Self::Event,
        }
    }
}

impl From<real_geometry::Kind> for Kind {
    fn from(kind: real_geometry::Kind) -> Self {
        use real_geometry::Kind as Model;
        match kind {
            Model::Any => Self::Any,
            Model::Number => Self::Number,
            Model::Text => Self::Text,
            Model::Flag => Self::Flag,
            Model::Place => Self::Place,
            Model::Shape => Self::Shape,
            Model::Curve => Self::Curve,
            Model::Points => Self::Points,
        }
    }
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Shape => real_geometry::Kind::Shape.name(),
            Self::Curve => real_geometry::Kind::Curve.name(),
            Self::Points => real_geometry::Kind::Points.name(),
            other => other.of_script().unwrap_or_default().name(),
        }
    }

    pub fn of_script(self) -> Option<real_script::nodes::Kind> {
        let mut all = real_script::nodes::Kind::ALL.into_iter();
        all.find(|kind| Self::from(*kind) == self)
    }

    pub fn of_model(self) -> Option<real_geometry::Kind> {
        let mut all = real_geometry::Kind::ALL.into_iter();
        all.find(|kind| Self::from(*kind) == self)
    }

    /// Whether a wire may go from a value of this kind to a socket for `to`.
    pub fn fits(self, to: Self, language: Language) -> bool {
        let fits = match language {
            Language::Script => self.of_script().zip(to.of_script()).map(|(a, b)| a.fits(b)),
            Language::Model => self.of_model().zip(to.of_model()).map(|(a, b)| a.fits(b)),
        };
        fits.unwrap_or(false)
    }
}

/// What a value socket has while nothing is typed in or connected.
#[derive(Debug, Clone, PartialEq)]
pub enum Usual {
    /// The object that the script belongs to.
    This,
    /// It can be left out.
    Nothing,
    /// It has to be filled in.
    Missing,
    Value(Input),
    /// What each place of a shape knows of itself, such as its position.
    Here(&'static str),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Socket {
    /// As in the file.
    pub name: String,
    pub label: String,
    pub kind: Kind,
    pub names: Names,
    /// Its text is a color.
    pub is_color: bool,
    /// Its text is the whole name of a file, with folder and ending.
    pub has_whole_names: bool,
    pub usual: Usual,
    /// It also takes a value that differs for each place of a shape.
    pub each: bool,
}

impl Socket {
    /// What it has without a wire: typed in, or the usual value.
    pub fn typed(&self, node: &Node) -> Option<Input> {
        match node.inputs.get(&self.name) {
            Some(Input::From(..)) => None,
            Some(value) => Some(value.clone()),
            None => match &self.usual {
                Usual::Value(value) => Some(value.clone()),
                _ => None,
            },
        }
    }
}

impl From<&real_script::nodes::Socket> for Socket {
    fn from(socket: &real_script::nodes::Socket) -> Self {
        use real_script::nodes::Usual as Script;
        let kind = socket.kind.into();
        let is_free = matches!(socket.names, Names::None | Names::Icon);
        Self {
            name: socket.name.clone(),
            label: socket.label.clone(),
            kind,
            names: socket.names.clone(),
            has_whole_names: false,
            is_color: kind == Kind::Text && is_free && socket.name == "color",
            usual: match &socket.usual {
                Script::This => Usual::This,
                Script::Nothing => Usual::Nothing,
                Script::Missing => Usual::Missing,
                Script::Value(value) => Usual::Value(value.clone()),
            },
            each: false,
        }
    }
}

impl From<&real_geometry::Socket> for Socket {
    fn from(socket: &real_geometry::Socket) -> Self {
        use real_geometry::{Input as Typed, Names as Model, Usual as First};
        Self {
            name: socket.name.clone(),
            label: socket.label.clone(),
            kind: socket.kind.into(),
            names: match &socket.names {
                Model::None | Model::Color => Names::None,
                Model::Choices(all) => Names::Choices(all.clone()),
                Model::Material => Names::Material,
            },
            is_color: socket.names == Model::Color,
            has_whole_names: socket.names == Model::Material,
            usual: match &socket.usual {
                First::Nothing => Usual::Nothing,
                First::Missing => Usual::Missing,
                First::Here(source) => Usual::Here(source.name()),
                First::Value(value) => match value {
                    Typed::Number(value) => Usual::Value(Input::Number(*value)),
                    Typed::Text(text) => Usual::Value(Input::Text(text.clone())),
                    Typed::Flag(value) => Usual::Value(Input::Flag(*value)),
                    Typed::Place(x, y, z) => Usual::Value(Input::Place(*x, *y, *z)),
                    // No node is connected before it is in a graph.
                    Typed::From(..) => Usual::Missing,
                },
            },
            each: socket.each,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Definition {
    /// As in the file.
    pub kind: String,
    pub title: String,
    /// What it is listed under.
    pub group: Cow<'static, str>,
    pub help: String,
    pub inputs: Vec<Socket>,
    pub outputs: Vec<Socket>,
    /// The ways on. Empty for nodes that only give values.
    pub flows: Vec<String>,
    /// White wires lead into it.
    pub acts: bool,
}

impl Definition {
    pub fn is_event(&self) -> bool {
        !self.acts && !self.flows.is_empty()
    }

    /// Only gives values, whenever another node needs them.
    pub fn is_value(&self) -> bool {
        !self.acts && self.flows.is_empty()
    }

    pub fn output(&self, name: &str) -> Option<&Socket> {
        self.outputs.iter().find(|socket| socket.name == name)
    }
}

impl From<&real_script::nodes::Definition> for Definition {
    fn from(one: &real_script::nodes::Definition) -> Self {
        Self {
            kind: one.kind.clone(),
            title: one.title.clone(),
            group: one.group.clone(),
            help: one.help.clone(),
            inputs: one.inputs.iter().map(Socket::from).collect(),
            outputs: one.outputs.iter().map(Socket::from).collect(),
            flows: one.flows.clone(),
            acts: one.acts,
        }
    }
}

impl From<&real_geometry::Definition> for Definition {
    fn from(one: &real_geometry::Definition) -> Self {
        Self {
            kind: one.kind.to_string(),
            title: one.title.clone(),
            group: one.group.into(),
            help: one.help.clone(),
            inputs: one.inputs.iter().map(Socket::from).collect(),
            outputs: one.outputs.iter().map(Socket::from).collect(),
            flows: Vec::new(),
            acts: false,
        }
    }
}

pub type Known = BTreeMap<NodeId, Arc<Definition>>;

/// What the nodes of a script are, for work without the tab.
pub fn known_of(
    graph: &real_script::nodes::Graph,
    catalogue: &real_script::nodes::Catalogue,
) -> Known {
    let known = real_script::nodes::definitions(graph, catalogue).into_iter();
    known
        .map(|(id, one)| (id, Arc::new(Definition::from(&*one))))
        .collect()
}

/// All nodes of one language.
pub struct Catalogue {
    /// Nothing for models, whose nodes are the same in all projects.
    script: Option<Arc<real_script::nodes::Catalogue>>,
    all: Vec<Arc<Definition>>,
    /// Where each one is, by its kind.
    numbers: BTreeMap<String, usize>,
}

impl Catalogue {
    fn new(
        script: Option<Arc<real_script::nodes::Catalogue>>,
        all: impl Iterator<Item = Definition>,
    ) -> Self {
        let all: Vec<Arc<Definition>> = all.map(Arc::new).collect();
        let numbers = all.iter().enumerate();
        Self {
            script,
            numbers: numbers.map(|(at, one)| (one.kind.clone(), at)).collect(),
            all,
        }
    }

    pub fn of_scripts(script: Arc<real_script::nodes::Catalogue>) -> Self {
        let all: Vec<Definition> = script.iter().map(|one| (&**one).into()).collect();
        Self::new(Some(script), all.into_iter())
    }

    pub fn of_models() -> Self {
        let all = real_geometry::Catalogue::get().iter();
        Self::new(None, all.map(|one| (&**one).into()))
    }

    pub fn script(&self) -> Option<&Arc<real_script::nodes::Catalogue>> {
        self.script.as_ref()
    }

    pub fn get(&self, kind: &str) -> Option<&Arc<Definition>> {
        self.numbers.get(kind).map(|at| &self.all[*at])
    }

    /// Everything but the nodes about variables and own functions.
    pub fn iter(&self) -> impl Iterator<Item = &Arc<Definition>> {
        self.all.iter()
    }

    /// Which nodes of its group a node comes after in the list.
    pub fn place(&self, kind: &str) -> usize {
        match &self.script {
            Some(_) => real_script::nodes::usual_place(kind),
            None => self.numbers.get(kind).copied().unwrap_or(0),
        }
    }

    /// What a node is. Those about a variable or a function depend on it, and
    /// some nodes of models have as many sockets as they need.
    pub fn define(&self, sheet: &Sheet, node: &Node) -> Result<Arc<Definition>, String> {
        let Some(script) = &self.script else {
            let of = sheet.values.iter().filter(|one| one.name == node.of);
            let graph = real_geometry::Graph {
                variables: of.cloned().collect(),
                ..Default::default()
            };
            let all = real_geometry::Catalogue::get();
            let found = all.define(&graph, &model_node(node))?;
            return Ok(Arc::new((&*found).into()));
        };
        if is_about_variable(&node.kind) || is_about_function(&node.kind) {
            let found = script.define(sheet.script(), node)?;
            return Ok(Arc::new((&*found).into()));
        }
        let found = self.get(&node.kind).cloned();
        found.ok_or_else(|| format!("there is no node named `{}`", node.kind))
    }

    pub fn definitions(&self, sheet: &Sheet) -> Known {
        let nodes = sheet.nodes.iter();
        nodes
            .filter_map(|(id, node)| Some((*id, self.define(sheet, node).ok()?)))
            .collect()
    }

    /// What is wrong, by node.
    pub fn mistakes(&self, sheet: &Sheet) -> Vec<Mistake> {
        let Some(script) = &self.script else {
            let found = real_geometry::mistakes(&sheet.model()).into_iter();
            return found.map(mistake_of_model).collect();
        };
        real_script::nodes::mistakes(sheet.script(), script)
    }

    /// The nodes whose values differ for each place of a shape.
    pub fn varying(&self, sheet: &Sheet) -> BTreeSet<NodeId> {
        match self.script {
            Some(_) => BTreeSet::new(),
            None => real_geometry::varying(&sheet.model()),
        }
    }
}

pub fn mistake_of_model(one: real_geometry::Mistake) -> Mistake {
    Mistake {
        node: one.node,
        socket: one.socket,
        text: one.text,
        is_serious: one.is_serious,
    }
}
