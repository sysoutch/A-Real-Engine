//! Reads a graph from Markdown.

use std::collections::BTreeMap;

use real_engine::prelude::Vec3;

use super::{FromMarkdown, Problem, VARIABLES};
use crate::catalogue::{Catalogue, GET, RESULT};
use crate::curve::Curve;
use crate::graph::{Graph, Input, Node, NodeId, Variable};
use crate::reader::Reader;
use crate::value::{Kind, Property};

/// How far apart nodes lie in the editor.
const COLUMN: f32 = 240.0;
const ROW: f32 = 160.0;
/// Nobody writes brackets deeper than this.
const DEEPEST: usize = 100;

/// Reads a graph, or says in which lines something is wrong. Whether it makes
/// sense is for [`mistakes`](crate::mistakes) to say.
pub fn from_markdown(text: &str) -> Result<FromMarkdown, Vec<Problem>> {
    let mut made = FromMarkdown::default();
    let mut problems = Vec::new();
    let lines = || {
        let lines = text.lines().enumerate();
        let lines = lines.map(|(i, line)| (i + 1, line.trim()));
        lines.filter(|(_, line)| !line.is_empty() && !line.starts_with("```"))
    };
    // Variables first, because they may stand below the steps.
    let mut is_variables = false;
    let mut steps = Vec::new();
    for (number, line) in lines() {
        if let Some(title) = line.strip_prefix("##") {
            let title = title.trim_start_matches('#').trim();
            is_variables = title.eq_ignore_ascii_case(VARIABLES);
        } else if let Some(name) = line.strip_prefix('#') {
            made.name.get_or_insert(name.trim().into());
        } else if let Some(item) = line.strip_prefix(['-', '*']) {
            if !is_variables {
                steps.push((number, item));
                continue;
            }
            match variable(item) {
                Ok(new) if made.graph.variable(&new.name).is_some() => problems.push(Problem {
                    line: number,
                    text: format!("there is a variable named `{}` already", new.name),
                }),
                Ok(new) => made.graph.variables.push(new),
                Err(text) => problems.push(Problem { line: number, text }),
            }
        }
        // Everything else is words for people.
    }
    if steps.is_empty() {
        problems.push(Problem {
            line: 1,
            text: "there are no steps. Write each one as `- name = node(socket: value)`".into(),
        });
    }
    let mut writer = Writer {
        graph: made.graph,
        names: BTreeMap::new(),
        depth: 0,
    };
    for (line, item) in steps {
        if let Err(text) = writer.step(item) {
            problems.push(Problem { line, text });
        }
    }
    made.graph = writer.graph;
    problems.sort_by_key(|problem| problem.line);
    match problems.is_empty() {
        true => {
            put_in_order(&mut made.graph);
            Ok(made)
        }
        false => Err(problems),
    }
}

/// `name: kind = value, shown: "help"`
fn variable(item: &str) -> Result<Variable, String> {
    let mut reader = Reader::new(item);
    let name = reader.name().ok_or("a variable begins with its name")?;
    let has_kind = reader.take(":");
    let kind = reader.name().filter(|_| has_kind);
    let kind = kind.ok_or_else(|| format!("say what `{name}` holds: `{name}: number = 1`"))?;
    let known = Kind::from_name(&kind).filter(|kind| Property::usual_of(*kind).is_some());
    let kind = known.ok_or_else(|| {
        format!("`{name}` cannot hold {kind}, only number, text, yes or no, place or curve")
    })?;
    let mut variable = Variable::new(name, kind);
    if reader.take("=") {
        let value = property(&mut reader, kind);
        let value = value.ok_or_else(|| {
            let name = &variable.name;
            format!(
                "`{name}` holds {}, but its value is something else",
                kind.name()
            )
        })?;
        variable.usual = Some(value);
    }
    while reader.take(",") {
        if reader.take("shown") {
            variable.shown = true;
            if reader.take(":") {
                let about = reader.quoted();
                variable.about = about.ok_or("write what it is for in quotes")?;
            }
        } else if let (true, Some(Property::Curve(curve))) =
            (reader.take("closed"), &mut variable.usual)
        {
            curve.closed = true;
        } else {
            return Err("after the value there can only be `, shown`".into());
        }
    }
    ended(&mut reader)?;
    Ok(variable)
}

fn ended(reader: &mut Reader) -> Result<(), String> {
    match reader.is_done() {
        true => Ok(()),
        false => Err(format!("`{}` was not expected here", reader.rest)),
    }
}

fn property(reader: &mut Reader, kind: Kind) -> Option<Property> {
    Some(match kind {
        Kind::Number => Property::Number(reader.signed()?),
        Kind::Text => Property::Text(reader.quoted()?),
        Kind::Flag => Property::Bool(flag(&reader.name()?)?),
        Kind::Place => Property::Vector(reader.place()?.into()),
        Kind::Curve => {
            reader.take("[").then_some(())?;
            let mut points: Vec<Vec3> = Vec::new();
            while !reader.take("]") {
                points.push(reader.place()?.into());
                reader.take(",");
            }
            Property::Curve(Curve::new(points, false))
        }
        _ => return None,
    })
}

fn flag(word: &str) -> Option<bool> {
    match word {
        "true" | "yes" => Some(true),
        "false" | "no" => Some(false),
        _ => None,
    }
}

/// What a part of a line stands for.
enum Found {
    Typed(Input),
    /// All values of a node. Which one is meant may still follow.
    Node(NodeId),
}

struct Writer {
    graph: Graph,
    /// Which node each name stands for.
    names: BTreeMap<String, NodeId>,
    depth: usize,
}

type Read<T> = Result<T, String>;

impl Writer {
    fn step(&mut self, item: &str) -> Read<()> {
        self.depth = 0;
        let mut reader = Reader::new(item);
        let mut after = Reader::new(item);
        let name = after.name().filter(|_| after.take("="));
        if name.is_some() {
            reader = after;
        }
        let input = self.sum(&mut reader)?;
        ended(&mut reader)?;
        let Some(name) = name else {
            return match input {
                Input::From(id, _) if self.graph.nodes[&id].kind == RESULT => Ok(()),
                _ => Err("nothing uses this. Give it a name: `- name = ...`".into()),
            };
        };
        if self.names.contains_key(&name) || self.graph.variable(&name).is_some() {
            return Err(format!("something is named `{name}` already"));
        }
        let id = match input {
            Input::From(id, output) if self.is_first(id, &output) => id,
            // A name always stands for a node.
            other => self.value_node(other)?,
        };
        self.names.insert(name, id);
        Ok(())
    }

    fn is_first(&self, id: NodeId, output: &str) -> bool {
        let known = Catalogue::get().define(&self.graph, &self.graph.nodes[&id]);
        // A node without any value is the result, which has no use for a name.
        known.is_ok_and(|known| {
            known
                .outputs
                .first()
                .is_none_or(|first| first.name == output)
        })
    }

    /// A node that only holds a value.
    fn value_node(&mut self, input: Input) -> Read<NodeId> {
        let node = match (self.kind(&input), input) {
            (Kind::Place, Input::Place(x, y, z)) => {
                let parts = [("x", x), ("y", y), ("z", z)];
                let node = Node::new("place");
                parts.into_iter().fold(node, |node, (name, part)| {
                    node.with(name, Input::Number(part as f64))
                })
            }
            (Kind::Place, input) => Node::new("add places").with("a", input),
            (Kind::Number, input) => Node::new("number").with("value", input),
            (Kind::Text, input) => Node::new("text").with("value", input),
            (Kind::Flag, input) => Node::new("flag").with("value", input),
            _ => return Err("this value cannot have a name".into()),
        };
        Ok(self.graph.add(node))
    }

    fn kind(&self, input: &Input) -> Kind {
        match input {
            Input::From(id, output) => {
                let known = Catalogue::get().define(&self.graph, &self.graph.nodes[id]);
                let kind = known
                    .ok()
                    .and_then(|known| Some(known.output(output)?.kind));
                match kind.unwrap_or(Kind::Any) {
                    Kind::Any => self.passed_on(*id),
                    kind => kind,
                }
            }
            typed => typed.value().map_or(Kind::Any, |value| value.kind()),
        }
    }

    /// What `pick` gives: the kind of both, if they are of the same one.
    fn passed_on(&self, id: NodeId) -> Kind {
        let inputs = &self.graph.nodes[&id].inputs;
        match (inputs.get("yes"), inputs.get("no")) {
            (Some(yes), Some(no)) if self.kind(yes) == self.kind(no) => self.kind(yes),
            _ => Kind::Any,
        }
    }

    fn sum(&mut self, reader: &mut Reader) -> Read<Input> {
        let mut left = self.product(reader)?;
        loop {
            let sign = match (reader.take("+"), reader.rest.trim_start().starts_with('-')) {
                (true, _) => '+',
                (false, true) => '-',
                _ => break,
            };
            if sign == '-' {
                reader.take("-");
            }
            let right = self.product(reader)?;
            left = self.calculate(left, sign, right)?;
        }
        Ok(left)
    }

    fn product(&mut self, reader: &mut Reader) -> Read<Input> {
        let mut left = self.part(reader)?;
        loop {
            let sign = match (reader.take("*"), reader.rest.trim_start().starts_with('/')) {
                (true, _) => '*',
                (false, true) => '/',
                _ => return Ok(left),
            };
            if sign == '/' {
                reader.take("/");
            }
            let right = self.part(reader)?;
            left = self.calculate(left, sign, right)?;
        }
    }

    fn calculate(&mut self, a: Input, sign: char, b: Input) -> Read<Input> {
        use Kind::{Number, Place};
        let kinds = (self.kind(&a), self.kind(&b));
        let (kind, names, a, b) = match (kinds, sign) {
            ((Number, Number), '+') => ("add", ["a", "b"], a, b),
            ((Number, Number), '-') => ("subtract", ["a", "b"], a, b),
            ((Number, Number), '*') => ("multiply", ["a", "b"], a, b),
            ((Number, Number), _) => ("divide", ["a", "b"], a, b),
            ((Place, Place), '+') => ("add places", ["a", "b"], a, b),
            ((Place, Place), '-') => ("subtract places", ["a", "b"], a, b),
            ((Place, Number), '*') => ("times place", ["place", "by"], a, b),
            ((Number, Place), '*') => ("times place", ["place", "by"], b, a),
            ((Place, Number), '/') => {
                let part = Node::new("divide")
                    .with("a", Input::Number(1.0))
                    .with("b", b);
                let part = self.graph.add(part);
                (
                    "times place",
                    ["place", "by"],
                    a,
                    Input::From(part, "result".into()),
                )
            }
            ((a, b), sign) => {
                let (a, b) = (a.name(), b.name());
                return Err(format!("{a} {sign} {b} cannot be calculated"));
            }
        };
        let node = Node::new(kind).with(names[0], a).with(names[1], b);
        Ok(Input::From(self.graph.add(node), "result".into()))
    }

    /// A value, a name, a node or something in brackets, but not too many
    /// inside of each other: each one takes a piece of the stack.
    fn part(&mut self, reader: &mut Reader) -> Read<Input> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return Err("there are too many brackets inside of each other".into());
        }
        let part = self.whole_part(reader)?;
        self.depth -= 1;
        Ok(part)
    }

    fn whole_part(&mut self, reader: &mut Reader) -> Read<Input> {
        if reader.take("(") {
            let inner = self.sum(reader)?;
            return closed(reader, ")").map(|()| inner);
        }
        if reader.take("[") {
            return self.place(reader);
        }
        if reader.take("-") {
            if let Some(number) = reader.number() {
                return Ok(Input::Number(-number));
            }
            let inner = self.part(reader)?;
            return self.calculate(inner, '*', Input::Number(-1.0));
        }
        if let Some(number) = reader.number() {
            return Ok(Input::Number(number));
        }
        if reader.rest.trim_start().starts_with('"') {
            let text = reader.quoted().ok_or("a text needs quotes at both ends")?;
            return Ok(Input::Text(text));
        }
        let Some(name) = reader.name() else {
            return Err(match reader.is_done() {
                true => "something is missing at the end".into(),
                false => format!("a value was expected instead of `{}`", reader.rest),
            });
        };
        let found = if reader.take("(") {
            Found::Node(self.call(reader, &name)?)
        } else {
            self.named(&name)?
        };
        let id = match found {
            Found::Typed(input) => return Ok(input),
            Found::Node(id) => id,
        };
        let known = Catalogue::get().define(&self.graph, &self.graph.nodes[&id])?;
        if reader.take(".") {
            let output = reader.name().unwrap_or_default();
            if known.output(&output).is_none() {
                let names: Vec<&str> = known.outputs.iter().map(|one| &*one.name).collect();
                let names = names.join(", ");
                return Err(format!("`{name}` has no `{output}`, only {names}"));
            }
            return Ok(Input::From(id, output));
        }
        let first = known.outputs.first();
        Ok(Input::From(
            id,
            first.map_or(String::new(), |first| first.name.clone()),
        ))
    }

    /// `[1, 2, 3]`, whose parts can be anything that gives a number.
    fn place(&mut self, reader: &mut Reader) -> Read<Input> {
        let mut parts = Vec::new();
        for i in 0..3 {
            if i > 0 && !reader.take(",") {
                return Err("a place has three numbers: `[x, y, z]`".into());
            }
            parts.push(self.sum(reader)?);
        }
        closed(reader, "]")?;
        if let [Input::Number(x), Input::Number(y), Input::Number(z)] = parts[..] {
            return Ok(Input::Place(x as f32, y as f32, z as f32));
        }
        let parts = ["x", "y", "z"].into_iter().zip(parts);
        let node = parts.fold(Node::new("place"), |node, (name, part)| {
            node.with(name, part)
        });
        Ok(Input::From(self.graph.add(node), "result".into()))
    }

    fn named(&mut self, name: &str) -> Read<Found> {
        if let Some(value) = flag(name) {
            return Ok(Found::Typed(Input::Flag(value)));
        }
        if let Some(id) = self.names.get(name) {
            return Ok(Found::Node(*id));
        }
        if self.graph.variable(name).is_none() {
            if let Some(id) = self.without_brackets(name) {
                return Ok(Found::Node(id));
            }
            return Err(format!(
                "`{name}` is not known here. Only variables and names of lines above are"
            ));
        }
        // One node for each variable is enough.
        let nodes = self.graph.nodes.iter();
        let mut known = nodes.filter(|(_, node)| node.kind == GET && node.of == name);
        if let Some((id, _)) = known.next() {
            return Ok(Found::Node(*id));
        }
        let node = Node {
            of: name.into(),
            ..Node::new(GET)
        };
        Ok(Found::Node(self.graph.add(node)))
    }

    /// `position` and others that take nothing. One node of each is enough.
    fn without_brackets(&mut self, name: &str) -> Option<NodeId> {
        let known = Catalogue::get().find(name);
        known.filter(|known| known.inputs.is_empty() && known.many.is_none())?;
        let mut nodes = self.graph.nodes.iter();
        let found = nodes.find(|(_, node)| node.kind == name).map(|(id, _)| *id);
        Some(found.unwrap_or_else(|| self.graph.add(Node::new(name))))
    }

    /// The sockets of a node, after its opening bracket.
    fn call(&mut self, reader: &mut Reader, name: &str) -> Read<NodeId> {
        // Assistants like to write names as in code.
        let kind = name.replace('_', " ");
        let known = Catalogue::get().find(&kind);
        let known = known.ok_or_else(|| format!("there is no node named `{name}`"))?;
        let mut node = Node::new(&kind);
        let mut number = 0;
        while !reader.take(")") {
            if number > 0 && !reader.take(",") {
                return Err(format!("`{name}` has no closing bracket"));
            }
            let mut after = Reader::new(reader.rest);
            let socket = match after.name().filter(|_| after.take(":")) {
                Some(socket) => {
                    *reader = after;
                    socket
                }
                // Without a name it is the next one.
                None => {
                    let next = known.inputs.get(number).map(|socket| socket.name.clone());
                    next.ok_or_else(|| format!("say which socket of `{name}` this is for"))?
                }
            };
            number += 1;
            let input = self.sum(reader)?;
            if node.inputs.insert(socket.clone(), input).is_some() {
                return Err(format!("`{socket}` of `{name}` is there twice"));
            }
            let all = Catalogue::get().define(&self.graph, &node)?;
            if all.input(&socket).is_none() {
                let names: Vec<&str> = all.inputs.iter().map(|one| &*one.name).collect();
                let names = names.join(", ");
                return Err(format!(
                    "`{name}` has no socket named `{socket}`, it takes: {names}"
                ));
            }
        }
        Ok(self.graph.add(node))
    }
}

fn closed(reader: &mut Reader, bracket: &str) -> Read<()> {
    match reader.take(bracket) {
        true => Ok(()),
        false => Err(format!("a closing `{bracket}` is missing")),
    }
}

/// Puts every node to the right of those that it needs.
fn put_in_order(graph: &mut Graph) {
    let mut columns: BTreeMap<NodeId, usize> = BTreeMap::new();
    let mut rows: BTreeMap<usize, usize> = BTreeMap::new();
    // Nodes only need what was read before them, so their numbers are in order.
    let ids: Vec<NodeId> = graph.nodes.keys().copied().collect();
    for id in ids {
        let node = &graph.nodes[&id];
        let last = node.needs().filter_map(|need| columns.get(&need)).max();
        let column = last.map_or(0, |last| last + 1);
        let row = rows.entry(column).or_default();
        let at = (column as f32 * COLUMN, *row as f32 * ROW);
        *row += 1;
        columns.insert(id, column);
        if let Some(node) = graph.nodes.get_mut(&id) {
            node.at = at;
        }
    }
}
