//! Every node there is, and what goes into it and comes out of it. The nodes
//! themselves are in `nodes`.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock};

use crate::field::Source;
use crate::graph::{Graph, Input, Node};
use crate::nodes::{self, Builtin, Op, Works};
use crate::reader::Reader;
use crate::value::Kind;

/// Gives a variable of the graph.
pub const GET: &str = "get";
/// What goes into it is the finished model.
pub const RESULT: &str = "result";
/// How the name of a socket ends of which there can be any number.
const MANY: &str = "_n";
/// Stands before the kind of a socket that takes a value for each place.
pub(crate) const EACH: &str = "each ";
/// So many sockets of the same name are enough. More are a mistake in a file.
const MOST_SOCKETS: usize = 1000;

/// What a socket has while nothing is typed in or connected.
#[derive(Debug, Clone, PartialEq)]
pub enum Usual {
    /// It can be left out.
    Nothing,
    /// It has to be connected.
    Missing,
    Value(Input),
    /// What each place knows of itself.
    Here(Source),
}

/// What the text in a socket names, so that the editor can offer it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Names {
    #[default]
    None,
    /// One of these.
    Choices(Vec<String>),
    /// A color such as `#8a5a2b`.
    Color,
    /// A material of the project.
    Material,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Socket {
    /// As in the file.
    pub name: String,
    /// As the editor shows it.
    pub label: String,
    pub kind: Kind,
    pub names: Names,
    pub usual: Usual,
    /// It also takes a value that differs for each place.
    pub each: bool,
}

impl Socket {
    fn new(name: &str, kind: Kind) -> Self {
        Self {
            name: name.into(),
            label: readable(name),
            kind,
            names: Names::None,
            usual: Usual::Nothing,
            each: false,
        }
    }
}

/// `new_low` as `New low`.
pub fn readable(name: &str) -> String {
    let words = name.replace('_', " ");
    let mut letters = words.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => words,
    }
}

#[derive(Debug, Clone)]
pub struct Definition {
    /// As in the file.
    pub kind: Cow<'static, str>,
    pub title: String,
    /// What it is listed under.
    pub group: &'static str,
    pub help: String,
    pub inputs: Vec<Socket>,
    pub outputs: Vec<Socket>,
    /// The socket of which there can be any number, such as `shape_n`. Its
    /// numbers are among the inputs, with a free one at the end.
    pub many: Option<Socket>,
    pub(crate) op: Op,
    pub(crate) works: Works,
}

impl Definition {
    pub fn input(&self, name: &str) -> Option<&Socket> {
        self.inputs.iter().find(|socket| socket.name == name)
    }

    pub fn output(&self, name: &str) -> Option<&Socket> {
        self.outputs.iter().find(|socket| socket.name == name)
    }

    fn read(from: &'static Builtin) -> Option<Self> {
        let mut reader = Reader::new(from.signature);
        let mut inputs = sockets(&mut reader, "(", ")")?;
        reader.take(":").then_some(())?;
        let outputs = match reader.rest.trim_start().starts_with('{') {
            true => sockets(&mut reader, "{", "}")?,
            false => match &*reader.name()? {
                "nothing" => Vec::new(),
                kind => vec![Socket::new("result", Kind::from_name(kind)?)],
            },
        };
        if matches!(from.works, Works::Each | Works::Choice) {
            for socket in &mut inputs {
                socket.each = true;
            }
        }
        let many = inputs
            .iter()
            .position(|socket| socket.name.ends_with(MANY))
            .map(|at| inputs.remove(at));
        reader.is_done().then_some(())?;
        Some(Self {
            kind: from.kind.into(),
            title: from.title.into(),
            group: from.group,
            help: from.help.into(),
            inputs,
            outputs,
            many,
            op: from.op,
            works: from.works,
        })
    }

    /// With the numbered sockets that a node uses, and a free one.
    fn numbered(&self, many: &Socket, node: &Node) -> Self {
        let start = many.name.trim_end_matches('n');
        let used = node.inputs.keys().filter_map(|name| {
            let number: usize = name.strip_prefix(start)?.parse().ok()?;
            (1..MOST_SOCKETS).contains(&number).then_some(number)
        });
        let mut all = self.clone();
        for number in 1..=used.max().unwrap_or(0) + 1 {
            all.inputs.push(Socket {
                names: many.names.clone(),
                each: many.each,
                ..Socket::new(&format!("{start}{number}"), many.kind)
            });
        }
        all
    }
}

/// Reads `(name: kind, name: kind = 1)`. `each` before a kind says that it may
/// differ for each place, and the name of a [`Source`] can stand for a value. A text can have choices instead of a
/// kind: `"x" | "y"`. The first one is the usual one.
fn sockets(reader: &mut Reader, open: &str, close: &str) -> Option<Vec<Socket>> {
    reader.take(open).then_some(())?;
    let mut found = Vec::new();
    while !reader.take(close) {
        let name = reader.name()?;
        reader.take(":").then_some(())?;
        let mut socket = Socket::new(&name, Kind::Text);
        if let Some(first) = reader.quoted() {
            let mut choices = vec![first.clone()];
            while reader.take("|") {
                choices.push(reader.quoted()?);
            }
            socket.names = Names::Choices(choices);
            socket.usual = Usual::Value(Input::Text(first));
        } else {
            let kind = reader.name()?;
            socket.each = kind.starts_with(EACH);
            match kind.trim_start_matches(EACH) {
                "color" => socket.names = Names::Color,
                "material" => socket.names = Names::Material,
                kind => socket.kind = Kind::from_name(kind)?,
            }
            socket.usual = match socket.kind {
                Kind::Number => Usual::Value(Input::Number(0.0)),
                Kind::Flag => Usual::Value(Input::Flag(false)),
                Kind::Place => Usual::Value(Input::Place(0.0, 0.0, 0.0)),
                Kind::Text => Usual::Value(Input::Text(String::new())),
                Kind::Shape | Kind::Curve | Kind::Points | Kind::Any => Usual::Missing,
            };
        }
        let is_given = reader.take("=");
        let mut after = Reader::new(reader.rest);
        let source = after.name().and_then(|name| Source::from_name(&name));
        if let (true, Some(source)) = (is_given, source) {
            *reader = after;
            socket.usual = Usual::Here(source);
        } else if is_given {
            socket.usual = Usual::Value(match socket.kind {
                Kind::Number => Input::Number(reader.signed()?),
                Kind::Flag => Input::Flag(match &*reader.name()? {
                    "true" => true,
                    "false" => false,
                    _ => return None,
                }),
                Kind::Place => {
                    let (x, y, z) = reader.place()?;
                    Input::Place(x, y, z)
                }
                Kind::Text => Input::Text(reader.quoted()?),
                _ => return None,
            });
        }
        found.push(socket);
        reader.take(",");
    }
    Some(found)
}

pub struct Catalogue {
    all: Vec<Arc<Definition>>,
    /// Where each one is, by its kind.
    numbers: BTreeMap<String, usize>,
}

impl Graph {
    /// What the text of a variable names, by the first socket it is connected
    /// to that wants something certain.
    pub fn names_of(&self, variable: &str) -> Names {
        let gives = |id| {
            let node = self.nodes.get(id);
            node.is_some_and(|node| node.kind == GET && node.of == variable)
        };
        for node in self.nodes.values() {
            for (name, input) in &node.inputs {
                if !matches!(input, Input::From(id, _) if gives(id)) {
                    continue;
                }
                let Ok(definition) = Catalogue::get().define(self, node) else {
                    continue;
                };
                match definition.input(name).map(|socket| &socket.names) {
                    None | Some(Names::None) => {}
                    Some(names) => return names.clone(),
                }
            }
        }
        Names::None
    }
}

impl Catalogue {
    /// They are always the same, so there is only one catalogue.
    pub fn get() -> &'static Self {
        static CATALOGUE: LazyLock<Catalogue> = LazyLock::new(|| {
            let read = |from| Definition::read(from).expect("a test reads all signatures");
            let all: Vec<Arc<Definition>> = nodes::all().map(read).map(Arc::new).collect();
            let numbers = all.iter().enumerate();
            let numbers = numbers.map(|(i, one)| (one.kind.to_string(), i)).collect();
            Catalogue { all, numbers }
        });
        &CATALOGUE
    }

    /// In the order in which they are needed, group by group. Without `get`,
    /// of which there is one for each variable.
    pub fn iter(&self) -> impl Iterator<Item = &Arc<Definition>> {
        self.all.iter()
    }

    pub fn find(&self, kind: &str) -> Option<&Arc<Definition>> {
        self.numbers.get(kind).map(|i| &self.all[*i])
    }

    /// What a node of a graph takes and gives, or why nobody knows.
    pub fn define(&self, graph: &Graph, node: &Node) -> Result<Arc<Definition>, String> {
        if node.kind == GET {
            let Some(variable) = graph.variable(&node.of) else {
                return Err(format!("there is no variable named `{}`", node.of));
            };
            return Ok(Arc::new(Definition {
                kind: GET.into(),
                title: readable(&variable.name),
                group: "Variables",
                help: variable.about.clone(),
                inputs: Vec::new(),
                outputs: vec![Socket::new("value", variable.kind)],
                many: None,
                works: Works::Once,
                op: |_| Err("variables have no work to do".into()),
            }));
        }
        let Some(found) = self.find(&node.kind) else {
            return Err(format!("there is no node named `{}`", node.kind));
        };
        Ok(match &found.many {
            Some(many) => Arc::new(found.numbered(many, node)),
            None => found.clone(),
        })
    }
}
