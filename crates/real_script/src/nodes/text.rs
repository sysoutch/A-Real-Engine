//! Writes a script made of nodes as Lua or JavaScript, for learning and for
//! going on with it as text.
//!
//! What happens is written in order, and values stand right where they are
//! needed. A value that is needed somewhere else is kept in a local variable,
//! or in the script itself if it is needed after the function is over.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::sync::Arc;

use super::builtin::{self, Event, Flow, Op};
use super::catalogue::{Argument, Catalogue, Definition, Shape, Usual, CALL};
use super::compile::{definitions, following, message_name, mistakes};
use super::graph::{Graph, Input, NodeId, Variable};
use super::kind::Kind;
use crate::js::camel_case;
use crate::Property;

/// The languages that nodes can be written as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextLanguage {
    Lua,
    JavaScript,
}

impl TextLanguage {
    pub const ALL: [Self; 2] = [Self::Lua, Self::JavaScript];

    pub fn name(self) -> &'static str {
        match self {
            Self::Lua => "Lua",
            Self::JavaScript => "JavaScript",
        }
    }

    pub fn end(self) -> &'static str {
        match self {
            Self::Lua => ".lua",
            Self::JavaScript => ".js",
        }
    }
}

/// Words that cannot name anything, and what scripts can use without a prefix.
const TAKEN: &[&str] = &[
    "and",
    "audio",
    "break",
    "camera",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "default",
    "delete",
    "display",
    "do",
    "else",
    "elseif",
    "end",
    "error",
    "export",
    "false",
    "field",
    "find",
    "for",
    "function",
    "goto",
    "if",
    "import",
    "in",
    "input",
    "let",
    "list",
    "loading",
    "local",
    "material",
    "math",
    "melt",
    "mix",
    "new",
    "nil",
    "not",
    "null",
    "or",
    "particles",
    "physics",
    "pick",
    "platform",
    "print",
    "quality",
    "quit",
    "repeat",
    "restart",
    "return",
    "same",
    "save",
    "scene",
    "self",
    "sign",
    "sky",
    "spawn",
    "string",
    "style",
    "switch",
    "table",
    "terrain",
    "text",
    "then",
    "this",
    "throw",
    "time",
    "true",
    "type",
    "typeof",
    "ui",
    "until",
    "var",
    "vec",
    "void",
    "wait",
    "water",
    "while",
    "with",
    "yield",
];
/// What every script has already.
const MEMBERS: &[&str] = &[
    "after",
    "cancel",
    "constructor",
    "entity",
    "every",
    "fixed_update",
    "start",
    "task",
    "tween",
    "update",
];
/// More lines than this are not worth reading, and would only come from ways
/// that meet again and again.
const MAX_LINES: usize = 20_000;

/// The script as text. `name` is that of its file.
pub fn to_text(graph: &Graph, catalogue: &Catalogue, name: &str, language: TextLanguage) -> String {
    let known = definitions(graph, catalogue);
    let mut broken = BTreeMap::new();
    for mistake in mistakes(graph, catalogue) {
        if mistake.is_serious {
            broken.entry(mistake.node).or_insert(mistake.text);
        }
    }
    let mut kept = BTreeSet::new();
    // What has to be kept shows only while writing.
    loop {
        let mut writer = Writer::new(graph, &known, &broken, language, kept.clone());
        let text = writer.script(name);
        if writer.kept == kept {
            return text;
        }
        kept = writer.kept;
    }
}

struct Writer<'a> {
    graph: &'a Graph,
    known: &'a BTreeMap<NodeId, Arc<Definition>>,
    broken: &'a BTreeMap<NodeId, String>,
    is_lua: bool,
    /// Values that are needed after their function is over.
    kept: BTreeSet<(NodeId, usize)>,
    /// Which values some node needs.
    needed: BTreeSet<(NodeId, usize)>,
    /// Functions that wait inside.
    waiting: BTreeSet<String>,
    /// How variables and functions are called in the text.
    fields: BTreeMap<(bool, String), String>,

    lines: Vec<String>,
    depth: usize,
    /// Local names that can be used now, the innermost block last.
    scopes: Vec<BTreeMap<(NodeId, usize), String>>,
    used: BTreeSet<String>,
    /// Values that were calculated in front of the line being written.
    ready: BTreeMap<NodeId, String>,
    /// Parts that several ways lead to, written as functions of their own.
    parts: BTreeSet<NodeId>,
    open_parts: Vec<NodeId>,
    /// The part whose first line comes next.
    current: Option<NodeId>,
    done_parts: BTreeSet<NodeId>,
}

impl<'a> Writer<'a> {
    fn new(
        graph: &'a Graph,
        known: &'a BTreeMap<NodeId, Arc<Definition>>,
        broken: &'a BTreeMap<NodeId, String>,
        language: TextLanguage,
        kept: BTreeSet<(NodeId, usize)>,
    ) -> Self {
        let mut needed = BTreeSet::new();
        for node in graph.nodes.values() {
            for input in node.inputs.values() {
                let Input::From(from, output) = input else {
                    continue;
                };
                let outputs = known.get(from).map(|from| from.outputs.iter());
                let index = outputs.and_then(|mut all| all.position(|one| one.name == *output));
                needed.extend(index.map(|index| (*from, index)));
            }
        }
        let mut writer = Self {
            graph,
            known,
            broken,
            is_lua: language == TextLanguage::Lua,
            kept,
            needed,
            waiting: BTreeSet::new(),
            fields: BTreeMap::new(),
            lines: Vec::new(),
            depth: 0,
            scopes: Vec::new(),
            used: BTreeSet::new(),
            ready: BTreeMap::new(),
            parts: BTreeSet::new(),
            open_parts: Vec::new(),
            current: None,
            done_parts: BTreeSet::new(),
        };
        writer.name_fields();
        // Functions that call a function that waits do so as well.
        loop {
            let begins = graph.nodes.iter();
            let begins = begins.filter(|(_, node)| node.kind == super::FUNCTION);
            let found: BTreeSet<String> = begins
                .filter(|(id, _)| known.contains_key(id) && writer.waits(**id))
                .map(|(_, node)| node.of.clone())
                .collect();
            if found == writer.waiting {
                break;
            }
            writer.waiting = found;
        }
        writer
    }

    fn name_fields(&mut self) {
        let functions = self.graph.functions.iter().map(|one| (true, &one.name));
        let variables = self.graph.variables.iter().map(|one| (false, &one.name));
        let mut taken: BTreeSet<String> = MEMBERS.iter().map(|name| name.to_string()).collect();
        for (is_function, name) in functions.chain(variables) {
            let mut base = identifier(&message_name(name));
            if taken.contains(&base) || (!is_function && TAKEN.contains(&&*base)) {
                base.push_str(if is_function { "_part" } else { "_value" });
            }
            let mut found = base.clone();
            let mut number = 2;
            while !taken.insert(found.clone()) {
                found = format!("{base}_{number}");
                number += 1;
            }
            self.fields
                .insert((is_function, name.clone()), self.cased(&found));
        }
    }

    /// Names have words with capital letters in JavaScript.
    fn cased(&self, name: &str) -> String {
        match self.is_lua {
            true => name.into(),
            false => camel_case(name),
        }
    }

    fn this(&self) -> &'static str {
        if self.is_lua {
            "self"
        } else {
            "this"
        }
    }

    fn nil(&self) -> &'static str {
        if self.is_lua {
            "nil"
        } else {
            "null"
        }
    }

    fn waits(&self, begin: NodeId) -> bool {
        following(self.graph, self.known, begin).iter().any(|id| {
            let node = &self.graph.nodes[id];
            (node.kind == CALL && self.waiting.contains(&node.of))
                || matches!(
                    self.known[id].op,
                    Op::Flow(Flow::Wait | Flow::WaitUntil | Flow::Glide)
                )
        })
    }

    // -------------------------------------------------------------------- lines

    fn line(&mut self, text: impl AsRef<str>) {
        if self.lines.len() < MAX_LINES {
            let text = text.as_ref();
            self.lines
                .push(format!("{}{text}", "    ".repeat(self.depth)));
        }
    }

    fn comment(&mut self, text: &str) {
        let mark = if self.is_lua { "--" } else { "//" };
        for part in text.lines().filter(|part| !part.trim().is_empty()) {
            self.line(format!("{mark} {part}"));
        }
    }

    /// The end of a line that does something.
    fn stop(&self) -> &'static str {
        if self.is_lua {
            ""
        } else {
            ";"
        }
    }

    fn open(&mut self, lua: impl AsRef<str>, js: impl AsRef<str>) {
        self.line(if self.is_lua {
            lua.as_ref()
        } else {
            js.as_ref()
        });
        self.depth += 1;
        self.scopes.push(BTreeMap::new());
    }

    fn close(&mut self) {
        self.close_with("end", "}");
    }

    fn close_with(&mut self, lua: &str, js: &str) {
        self.depth -= 1;
        self.scopes.pop();
        self.line(if self.is_lua { lua } else { js });
    }

    fn otherwise(&mut self) {
        self.depth -= 1;
        self.scopes.pop();
        self.open("else", "} else {");
    }

    fn if_open(&mut self, condition: &str) {
        self.open(
            format!("if {condition} then"),
            format!("if ({condition}) {{"),
        );
    }

    fn local(&mut self, name: &str, value: &str) {
        let word = if self.is_lua { "local" } else { "const" };
        let value = without_brackets(value.into());
        self.line(format!("{word} {name} = {value}{}", self.stop()));
    }

    // -------------------------------------------------------------------- names

    fn free_name(&mut self, wanted: &str) -> String {
        let mut base = identifier(&message_name(wanted));
        if TAKEN.contains(&&*base) {
            base.push_str("_value");
        }
        let mut name = base.clone();
        let mut number = 2;
        while self.used.contains(&name) {
            name = format!("{base}_{number}");
            number += 1;
        }
        self.used.insert(name.clone());
        self.cased(&name)
    }

    /// What a value is called when it needs a name.
    fn name_of(&mut self, id: NodeId, output: usize) -> String {
        let definition = self.known[&id].clone();
        let output = definition.outputs.get(output);
        let bare = definition
            .kind
            .rsplit(['.', ':'])
            .next()
            .unwrap_or_default();
        let wanted = match (&definition.op, output) {
            (Op::Api(_, _, Shape::Fields(_)), _) => "hit",
            (Op::Call, _) => "result",
            (Op::Event(_), Some(output)) if output.name == "seconds" => "dt",
            (_, Some(output)) if output.name != "result" => &output.name,
            _ => bare,
        };
        self.free_name(wanted)
    }

    fn place_kept(&self, id: NodeId, output: usize) -> String {
        let this = self.this();
        let output = self.known[&id].outputs.get(output);
        let name = output.map_or("value".into(), |output| {
            identifier(&message_name(&output.name))
        });
        format!("{this}._{}", self.cased(&format!("{name}_{id}")))
    }

    /// Notes the name of a value, and keeps it if that is needed.
    fn has(&mut self, id: NodeId, output: usize, name: String) {
        if self.kept.contains(&(id, output)) {
            let place = self.place_kept(id, output);
            let stop = self.stop();
            self.line(format!("{place} = {name}{stop}"));
        }
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert((id, output), name);
        }
    }

    // ------------------------------------------------------------------- values

    fn literal(&self, input: &Input) -> String {
        match input {
            Input::Number(value) => format!("{value}"),
            Input::Flag(value) => value.to_string(),
            Input::Text(value) => quoted(value),
            Input::Place(x, y, z) => format!("vec({x}, {y}, {z})"),
            Input::From(..) => self.nil().into(),
        }
    }

    /// What goes into a socket, with the kind that it needs.
    fn input(&mut self, id: NodeId, index: usize) -> String {
        let socket = &self.known[&id].inputs[index].clone();
        let node = &self.graph.nodes[&id];
        let Some(Input::From(from, output)) = node.inputs.get(&socket.name) else {
            return match (socket.typed(node), &socket.usual) {
                (Some(typed), _) => self.literal(&typed),
                (None, Usual::This) => format!("{}.entity", self.this()),
                _ => self.nil().into(),
            };
        };
        let source = self.known.get(from).cloned();
        let found = source.as_ref().and_then(|source| {
            let place = source.outputs.iter().position(|one| one.name == *output)?;
            Some((place, source.outputs[place].kind))
        });
        let Some((place, kind)) = found else {
            return self.nil().into();
        };
        let value = self.output(*from, place);
        match (kind, socket.kind) {
            (Kind::Text, Kind::Text) => value,
            (_, Kind::Text) => format!("text({})", without_brackets(value)),
            (Kind::Object, Kind::Place) if self.is_lua => format!("{value}.world_position"),
            (Kind::Object, Kind::Place) => format!("{value}.worldPosition"),
            _ => value,
        }
    }

    fn output(&mut self, id: NodeId, output: usize) -> String {
        let definition = self.known[&id].clone();
        let node = &self.graph.nodes[&id];
        if matches!(definition.op, Op::Get | Op::Set | Op::Change) {
            return self.variable(&node.of);
        }
        // All parts of a table have one name.
        let fields = match &definition.op {
            Op::Api(_, _, Shape::Fields(names)) => Some(names),
            _ => None,
        };
        let slot = if fields.is_some() { 0 } else { output };
        let whole = if definition.is_value() {
            match self.ready.get(&id) {
                Some(name) => name.clone(),
                None => self.expression(id),
            }
        } else {
            let name = self
                .scopes
                .iter()
                .rev()
                .find_map(|scope| scope.get(&(id, slot)));
            match name {
                Some(name) => name.clone(),
                None => {
                    self.kept.insert((id, slot));
                    self.place_kept(id, slot)
                }
            }
        };
        let part = &definition.outputs[output].name;
        match fields {
            Some(_) if output == 0 && self.is_lua => format!("({whole} ~= nil)"),
            Some(_) if output == 0 => format!("({whole} !== null)"),
            Some(_) if self.is_lua => format!("field({whole}, \"{part}\")"),
            Some(_) => format!("({whole}?.{} ?? null)", self.cased(part)),
            None if definition.is_value() && definition.outputs.len() > 1 => {
                format!("{whole}.{part}")
            }
            None => whole,
        }
    }

    fn variable(&self, name: &str) -> String {
        let field = self.fields.get(&(false, name.into()));
        format!("{}.{}", self.this(), field.map_or(name, |name| name))
    }

    fn inputs(&mut self, id: NodeId) -> Vec<String> {
        let count = self.known[&id].inputs.len();
        (0..count).map(|index| self.input(id, index)).collect()
    }

    /// Whether a socket gets something that counts as true in Lua.
    fn is_never_nothing(&self, id: NodeId, socket: &str) -> bool {
        let kind = match self.graph.nodes[&id].inputs.get(socket) {
            Some(Input::From(from, output)) => {
                let source = self.known.get(from);
                let output = source.and_then(|source| source.output(output));
                output.map(|output| output.kind)
            }
            Some(typed) => typed.data().map(|data| Kind::of(&data)),
            None => None,
        };
        matches!(
            kind,
            Some(Kind::Number | Kind::Text | Kind::Place | Kind::List)
        )
    }

    /// The call or calculation of a node.
    fn expression(&mut self, id: NodeId) -> String {
        let definition = self.known[&id].clone();
        let values = self.inputs(id);
        if let Op::Api(_, arguments, _) = &definition.op {
            return self.call(&definition, &values, arguments);
        }
        if matches!(definition.op, Op::GetOf | Op::SetOf) {
            let arguments: Vec<Argument> = (0..values.len()).map(Argument::One).collect();
            return self.call(&definition, &values, &arguments);
        }
        let Some(builtin) = builtin::find(&definition.kind) else {
            return self.nil().into();
        };
        let mut template = if self.is_lua { builtin.lua } else { builtin.js };
        if definition.kind == "pick" && self.is_lua && self.is_never_nothing(id, "yes") {
            // The usual way in Lua, which only looks at the one it needs.
            template = "({condition} and {yes} or {no})";
        }
        let mut text = String::new();
        let mut rest = template;
        while let Some((before, after)) = rest.split_once('{') {
            text.push_str(before);
            let socket = after.split_once('}').and_then(|(name, after)| {
                let index = definition.inputs.iter().position(|one| one.name == name)?;
                Some((index, after))
            });
            let Some((index, after)) = socket else {
                text.push('{');
                rest = after;
                continue;
            };
            let mut value = values[index].clone();
            if definition.op_is_send() && index == 1 && value.starts_with('"') {
                let name = message_name(value.trim_matches('"'));
                value = quoted(&self.cased(&name));
            }
            // Text has no functions, and minus binds less than power.
            let is_bare_text = value.starts_with('"') && after.starts_with([':', '[']);
            if is_bare_text || (value.starts_with('-') && template.contains(['^', '-', '*'])) {
                value = format!("({value})");
            }
            text.push_str(&value);
            rest = after;
        }
        text.push_str(rest);
        let nothing = format!(", {}{}", self.nil(), ")");
        while text.contains(&nothing) && !template.starts_with("pick") {
            text = text.replace(&nothing, ")");
        }
        match definition.kind.as_str() {
            "list" => text.replace(&format!("({})", self.nil()), "()"),
            _ => text,
        }
    }

    fn call(&self, definition: &Definition, values: &[String], from: &[Argument]) -> String {
        let nil = self.nil();
        let kind = &definition.kind;
        let is_member = kind.contains("object:") || kind.contains("object.");
        let mut arguments: Vec<String> = Vec::new();
        for argument in from {
            arguments.push(match argument {
                Argument::One(0) if is_member => values[0].clone(),
                Argument::One(index) => without_brackets(values[*index].clone()),
                Argument::Table(fields) => {
                    let given = fields.iter().filter(|(_, index)| values[*index] != nil);
                    let given: Vec<String> = given
                        .map(|(name, index)| match self.is_lua {
                            true => format!("{name} = {}", values[*index]),
                            false => format!("{}: {}", camel_case(name), values[*index]),
                        })
                        .collect();
                    match given.is_empty() {
                        true => nil.into(),
                        false => format!("{{ {} }}", given.join(", ")),
                    }
                }
            });
        }
        while arguments.last().is_some_and(|last| last == nil) && !kind.starts_with("set ") {
            arguments.pop();
        }
        if !is_member {
            let name: Vec<String> = kind.split('.').map(|part| self.cased(part)).collect();
            return format!("{}({})", name.join("."), arguments.join(", "));
        }
        let object = match arguments.is_empty() {
            true => nil.into(),
            false => arguments.remove(0),
        };
        if let Some(name) = kind.strip_prefix("set object.") {
            let value = arguments.first().map_or(nil, |value| value);
            return format!("{object}.{} = {value}", self.cased(name));
        }
        if let Some(name) = kind.strip_prefix("object.") {
            return format!("{object}.{}", self.cased(name));
        }
        let name = self.cased(kind.trim_start_matches("object:"));
        let mark = if self.is_lua { ":" } else { "." };
        format!("{object}{mark}{name}({})", arguments.join(", "))
    }

    /// Writes what a node needs more than once in front of it.
    fn prepare(&mut self, id: NodeId) {
        self.ready.clear();
        let mut counts: BTreeMap<NodeId, usize> = BTreeMap::new();
        let mut order = Vec::new();
        self.count(id, &mut counts, &mut order);
        for value in order {
            let definition = &self.known[&value];
            let is_table = matches!(&definition.op, Op::Api(_, _, Shape::Fields(_)));
            let is_simple = definition.inputs.is_empty()
                || matches!(definition.op, Op::Get | Op::This)
                || definition.group == "Values" && definition.kind != "color";
            if value != id && (counts[&value] > 1 || is_table) && !is_simple {
                let text = self.expression(value);
                let name = self.name_of(value, 0);
                self.local(&name, &text);
                self.ready.insert(value, name);
            }
        }
    }

    /// How often each value below a node is needed, the deepest first.
    fn count(&self, id: NodeId, counts: &mut BTreeMap<NodeId, usize>, order: &mut Vec<NodeId>) {
        for input in self.graph.nodes[&id].inputs.values() {
            let Input::From(from, _) = input else {
                continue;
            };
            let is_value = self.known.get(from).is_some_and(|from| from.is_value());
            if !is_value || self.broken.contains_key(from) {
                continue;
            }
            let count = counts.entry(*from).or_insert(0);
            *count += 1;
            if *count == 1 {
                self.count(*from, counts, order);
                order.push(*from);
            }
        }
    }

    // -------------------------------------------------------------------- steps

    /// Which nodes several ways lead to, and are better written once.
    fn find_parts(&mut self, begin: NodeId) {
        let flow = following(self.graph, self.known, begin);
        let mut ways: BTreeMap<NodeId, usize> = BTreeMap::new();
        for id in &flow {
            for next in self.graph.nodes[id].then.values() {
                *ways.entry(*next).or_default() += 1;
            }
        }
        for (id, count) in ways {
            if !flow.contains(&id) {
                continue;
            }
            let after = &self.graph.nodes[&id].then;
            let mut rest = BTreeSet::new();
            for next in after.values().filter(|next| self.known.contains_key(next)) {
                rest.extend(following(self.graph, self.known, *next));
            }
            let is_circle = rest.contains(&id);
            // Leaving a function or a loop only works from inside of it.
            if count > 1 && (is_circle || (rest.len() > 1 && !self.leaves(id))) {
                self.parts.insert(id);
            }
        }
    }

    /// Whether this way ends a function, or a loop that began before it.
    fn leaves(&self, begin: NodeId) -> bool {
        let mut seen = BTreeSet::new();
        let mut open = vec![(begin, false)];
        while let Some((id, is_inside)) = open.pop() {
            let Some(definition) = self.known.get(&id) else {
                continue;
            };
            match definition.op {
                Op::GiveBack => return true,
                Op::Flow(Flow::StopLoop) if !is_inside => return true,
                _ => {}
            }
            if seen.insert((id, is_inside)) {
                let is_loop = definition.flows.iter().any(|name| name == "each");
                for (name, next) in &self.graph.nodes[&id].then {
                    open.push((*next, is_inside || (is_loop && name == "each")));
                }
            }
        }
        false
    }

    fn way(&mut self, id: NodeId, flow: &str) {
        let next = self.graph.nodes[&id].then.get(flow).copied();
        self.chain(next);
    }

    fn has_way(&self, id: NodeId, flow: &str) -> bool {
        self.graph.nodes[&id].then.contains_key(flow)
    }

    fn chain(&mut self, first: Option<NodeId>) {
        let mut next = first;
        while let Some(id) = next {
            if self.parts.contains(&id) && self.current != Some(id) {
                if self.done_parts.insert(id) {
                    self.open_parts.push(id);
                }
                let call = self.part_call(id);
                self.line(call);
                return;
            }
            self.current = None;
            if self.lines.len() >= MAX_LINES {
                return;
            }
            next = self.step(id);
        }
    }

    fn part_call(&self, id: NodeId) -> String {
        let name = self.cased(&format!("step_{id}"));
        match (self.is_lua, self.waits(id)) {
            (true, _) => format!("self:{name}()"),
            (false, true) => format!("yield* this.{name}();"),
            (false, false) => format!("this.{name}();"),
        }
    }

    /// Writes one step. Returns the next if it follows without a block.
    fn step(&mut self, id: NodeId) -> Option<NodeId> {
        let Some(definition) = self.known.get(&id).cloned() else {
            let kind = &self.graph.nodes[&id].kind;
            self.comment(&format!(
                "Here was a node named `{kind}`, which does not exist"
            ));
            return None;
        };
        if let Some(problem) = self.broken.get(&id) {
            self.comment(&format!("{}: {problem}", definition.title));
            return None;
        }
        let node = &self.graph.nodes[&id];
        let then = node.then.get("then").copied();
        let is_asked_again = matches!(definition.op, Op::Flow(Flow::While | Flow::WaitUntil));
        self.ready.clear();
        if !is_asked_again {
            self.prepare(id);
        }
        let stop = self.stop();
        let this = self.this();
        match &definition.op {
            Op::Flow(flow) => return self.flow(id, *flow, then),
            Op::GiveBack => {
                let value = without_brackets(self.inputs(id).join(""));
                self.line(format!("return {value}").trim_end().to_string() + stop);
                return None;
            }
            Op::Set | Op::Change => {
                let value = without_brackets(self.input(id, 0));
                let place = self.variable(&node.of);
                self.line(match (&definition.op, self.is_lua) {
                    (Op::Set, _) => format!("{place} = {value}{stop}"),
                    (_, true) => format!("{place} = {place} + {value}"),
                    (_, false) => format!("{place} += {value};"),
                });
            }
            Op::Fire => {
                let place = self.variable(&node.of);
                let dot = if self.is_lua { ':' } else { '.' };
                let value = match node.inputs.is_empty() {
                    true => String::new(),
                    false => without_brackets(self.input(id, 0)),
                };
                self.line(format!("{place}{dot}fire({value}){stop}"));
            }
            Op::Call => {
                let name = self.fields.get(&(true, node.of.clone())).cloned();
                let name = name.unwrap_or_default();
                let values = self.inputs(id).join(", ");
                let waits = self.waiting.contains(&node.of);
                let call = match (self.is_lua, waits) {
                    (true, _) => format!("self:{name}({values})"),
                    (false, true) => format!("yield* this.{name}({values})"),
                    (false, false) => format!("{this}.{name}({values})"),
                };
                self.result(id, &call);
            }
            _ => {
                let text = self.expression(id);
                match definition.outputs.is_empty() {
                    true => self.line(format!("{}{stop}", text.trim_end_matches(';'))),
                    false => self.result(id, &text),
                }
            }
        }
        then
    }

    /// A call whose result may be needed.
    fn result(&mut self, id: NodeId, call: &str) {
        let is_needed = self
            .needed
            .range((id, 0)..=(id, usize::MAX))
            .next()
            .is_some();
        if is_needed {
            let name = self.name_of(id, 0);
            self.local(&name, call);
            self.has(id, 0, name);
        } else {
            let stop = self.stop();
            self.line(format!("{call}{stop}"));
        }
    }

    fn condition(&mut self, id: NodeId) -> String {
        let value = self.input(id, 0);
        let node = &self.graph.nodes[&id];
        let is_flag = match node.inputs.values().next() {
            Some(Input::From(from, output)) => {
                let output = self.known.get(from).and_then(|from| from.output(output));
                output.is_none_or(|output| output.kind == Kind::Flag)
            }
            _ => true,
        };
        // Zero and empty text count as yes, as in the nodes.
        let value = match is_flag || self.is_lua {
            true => value,
            false => format!("(({value} ?? false) !== false)"),
        };
        without_brackets(value)
    }

    fn flow(&mut self, id: NodeId, flow: Flow, then: Option<NodeId>) -> Option<NodeId> {
        let (this, stop) = (self.this(), self.stop());
        let memory = |writer: &Self, name: &str| {
            format!("{this}._{}", writer.cased(&format!("{name}_{id}")))
        };
        let not = if self.is_lua { "not " } else { "!" };
        match flow {
            Flow::Branch => {
                let condition = self.condition(id);
                match (self.has_way(id, "yes"), self.has_way(id, "no")) {
                    (false, true) => {
                        self.if_open(&format!("{not}({condition})"));
                        self.way(id, "no");
                    }
                    (_, has_no) => {
                        self.if_open(&condition);
                        self.way(id, "yes");
                        if has_no {
                            self.otherwise();
                            self.way(id, "no");
                        }
                    }
                }
                self.close();
            }
            Flow::Sequence => {
                for name in ["first", "second", "third"] {
                    if let Some(next) = self.graph.nodes[&id].then.get(name) {
                        let leaves = self.leaves(*next);
                        if leaves {
                            self.open("do", "{");
                        }
                        self.way(id, name);
                        if leaves {
                            self.close();
                        }
                    }
                }
            }
            Flow::Together => {
                for name in ["second", "third"] {
                    if self.has_way(id, name) {
                        self.open("self:task(function()", "this.task(function* () {");
                        self.way(id, name);
                        self.close_with("end)", "});");
                    }
                }
                return self.graph.nodes[&id].then.get("first").copied();
            }
            Flow::Repeat => {
                let times = self.input(id, 0);
                let name = self.name_of(id, 0);
                self.open(
                    format!("for {name} = 1, {times} do"),
                    format!("for (let {name} = 1; {name} <= {times}; {name}++) {{"),
                );
                self.has(id, 0, name);
                self.way(id, "each");
                self.close();
                self.way(id, "done");
            }
            Flow::While => {
                let condition = self.condition(id);
                self.open(
                    format!("while {condition} do"),
                    format!("while ({condition}) {{"),
                );
                self.way(id, "each");
                self.close();
                self.way(id, "done");
            }
            Flow::ForEach => {
                let list = self.input(id, 0);
                let item = self.name_of(id, 0);
                let is_counted = self.needed.contains(&(id, 1));
                let number = match is_counted {
                    true => self.name_of(id, 1),
                    false => "_".into(),
                };
                self.open(
                    format!("for {number}, {item} in ipairs({list}) do"),
                    match is_counted {
                        true => format!("for (const [index, {item}] of {list}.entries()) {{"),
                        false => format!("for (const {item} of {list}) {{"),
                    },
                );
                if is_counted && !self.is_lua {
                    self.local(&number, "index + 1");
                }
                self.has(id, 0, item);
                if is_counted {
                    self.has(id, 1, number);
                }
                self.way(id, "each");
                self.close();
                self.way(id, "done");
            }
            Flow::StopLoop => {
                self.line(format!("break{stop}"));
                return None;
            }
            Flow::Once => {
                let done = memory(self, "done");
                self.if_open(&format!("{not}{done}"));
                self.line(format!("{done} = true{stop}"));
                self.chain(then);
                self.close();
            }
            Flow::Pause => {
                let ready = memory(self, "ready");
                let seconds = self.input(id, 0);
                let or = if self.is_lua { "or" } else { "??" };
                self.if_open(&format!("time.now() >= ({ready} {or} 0)"));
                self.line(format!("{ready} = time.now() + {seconds}{stop}"));
                self.chain(then);
                if self.has_way(id, "too soon") {
                    self.otherwise();
                    self.way(id, "too soon");
                }
                self.close();
            }
            Flow::Alternate => {
                let turn = memory(self, "turn");
                self.line(format!("{turn} = {not}{turn}{stop}"));
                self.if_open(&turn);
                self.way(id, "one");
                self.otherwise();
                self.way(id, "other");
                self.close();
            }
            Flow::Wait => {
                let seconds = self.input(id, 0);
                self.line(match self.is_lua {
                    true => format!("wait({seconds})"),
                    false => format!("yield {seconds};"),
                });
                return then;
            }
            Flow::WaitUntil => {
                let condition = self.condition(id);
                self.open(
                    format!("while not ({condition}) do"),
                    format!("while (!({condition})) {{"),
                );
                self.line(if self.is_lua { "wait(0)" } else { "yield 0;" });
                self.close();
                return then;
            }
            Flow::Glide => {
                let (seconds, ease) = (self.input(id, 0), self.input(id, 1));
                let passed = self.free_name("passed");
                let part = self.name_of(id, 0);
                let (word, wait) = match self.is_lua {
                    true => ("local", "wait(0)"),
                    false => ("let", "yield 0;"),
                };
                self.line(format!("{word} {passed} = 0{stop}"));
                self.open("repeat", "do {");
                self.line(wait);
                self.line(format!("{passed} = {passed} + time.delta(){stop}"));
                self.local(&part, &format!("ease({ease}, {passed}, {seconds})"));
                self.has(id, 0, part);
                self.way(id, "each");
                self.close_with(
                    &format!("until {passed} >= {seconds}"),
                    &format!("}} while ({passed} < {seconds});"),
                );
                self.way(id, "done");
            }
        }
        None
    }

    // ------------------------------------------------------------------- script

    /// What follows from an event, with a task around it if it waits.
    fn event(&mut self, id: NodeId) {
        let frames = self.graph.frames.iter();
        let (x, y) = self.graph.nodes[&id].at;
        let mut around = frames.filter(|frame| {
            let (left, top) = frame.at;
            (left..left + frame.size.0).contains(&x) && (top..top + frame.size.1).contains(&y)
        });
        if let Some(text) = around.next().map(|frame| frame.text.clone()) {
            self.comment(&text);
        }
        self.find_parts(id);
        let is_function = matches!(self.known[&id].op, Op::Function);
        let is_task = !is_function && self.waits(id);
        // These would begin again before the last time is over.
        let is_repeated = matches!(
            self.known[&id].op,
            Op::Event(Event::Frame | Event::Step | Event::Every)
        );
        let busy = format!("{}._{}", self.this(), self.cased(&format!("busy_{id}")));
        let not = if self.is_lua { "not " } else { "!" };
        let stop = self.stop();
        if is_task {
            if is_repeated {
                self.if_open(&format!("{not}{busy}"));
                self.line(format!("{busy} = true{stop}"));
            }
            self.open("self:task(function()", "this.task(function* () {");
        }
        let next = self.graph.nodes[&id].then.get("then").copied();
        self.chain(next);
        if is_task {
            if is_repeated {
                self.line(format!("{busy} = false{stop}"));
            }
            self.close_with("end)", "});");
            if is_repeated {
                self.close();
            }
        }
    }

    fn method(&mut self, class: &str, name: &str, takes: &[String], waits: bool) {
        let star = if waits { "*" } else { "" };
        let takes = takes.join(", ");
        self.open(
            format!("function {class}:{name}({takes})"),
            format!("{star}{name}({takes}) {{"),
        );
    }

    fn end_method(&mut self) {
        self.close();
        self.line("");
        self.used.clear();
    }

    fn script(&mut self, file: &str) -> String {
        let class = class_name(file);
        // What begins, by the name of the function that it becomes.
        let mut begins: Vec<(String, Vec<NodeId>)> = Vec::new();
        for (id, definition) in self.known {
            let node = &self.graph.nodes[id];
            let name = match &definition.op {
                Op::Event(Event::Start | Event::Every) => "start".to_string(),
                Op::Event(Event::Frame | Event::Key | Event::Action) => "update".into(),
                Op::Event(Event::Step) => "fixed_update".into(),
                Op::Event(Event::Named(name)) => name.to_string(),
                Op::Event(Event::Message) => match node.inputs.get("message") {
                    Some(Input::Text(name)) => identifier(&message_name(name)),
                    _ => continue,
                },
                Op::Function => match self.broken.contains_key(id) {
                    true => continue,
                    false => format!("\n{}", self.fields[&(true, node.of.clone())]),
                },
                _ => continue,
            };
            match begins.iter_mut().find(|(other, _)| *other == name) {
                Some((_, ids)) => ids.push(*id),
                None => begins.push((name, vec![*id])),
            }
        }
        let hidden: Vec<&Variable> = {
            let all = self.graph.variables.iter();
            all.filter(|one| !one.shown && one.usual_now().is_some())
                .collect()
        };
        if !hidden.is_empty() && !begins.iter().any(|(name, _)| name == "start") {
            begins.push(("start".into(), Vec::new()));
        }
        begins.sort_by_key(|(name, _)| match &**name {
            "start" => 0,
            "update" => 1,
            "fixed_update" => 2,
            _ => 3,
        });

        self.depth = usize::from(!self.is_lua);
        for (name, ids) in begins {
            let is_function = name.starts_with('\n');
            let method = match name.strip_prefix('\n') {
                Some(name) => name.to_string(),
                None => self.cased(&name),
            };
            let waits = is_function && self.waits(ids[0]);
            let outputs = |id: &NodeId| self.known[id].outputs.clone();
            let first = ids.iter().map(outputs).max_by_key(Vec::len);
            let takes: Vec<String> = match &*name {
                "update" | "fixed_update" => vec!["dt".into()],
                "start" => vec![],
                _ => {
                    let outputs = first.into_iter().flatten();
                    outputs.map(|one| self.free_name(&one.name)).collect()
                }
            };
            self.method(&class, &method, &takes, waits);
            if name == "start" {
                for variable in &hidden {
                    let place = self.variable(&variable.name);
                    let value = variable.usual_now().map(|value| Input::of_property(&value));
                    let value = value.map_or(self.nil().into(), |value| self.literal(&value));
                    let stop = self.stop();
                    self.line(format!("{place} = {value}{stop}"));
                }
            }
            for id in &ids {
                let op = self.known[id].op.clone();
                let mut is_open = false;
                if ids.len() > 1
                    && !matches!(op, Op::Event(Event::Key | Event::Action | Event::Every))
                {
                    self.open("do", "{");
                    is_open = true;
                }
                match op {
                    Op::Event(Event::Key) => {
                        self.prepare(*id);
                        let key = self.input(*id, 0);
                        let call = if self.is_lua {
                            "key_pressed"
                        } else {
                            "keyPressed"
                        };
                        self.if_open(&format!("input.{call}({key})"));
                        is_open = true;
                    }
                    Op::Event(Event::Action) => {
                        self.prepare(*id);
                        let action = self.input(*id, 0);
                        self.if_open(&format!("actions.pressed({action})"));
                        is_open = true;
                    }
                    Op::Event(Event::Every) => {
                        self.prepare(*id);
                        let seconds = self.input(*id, 0);
                        self.open(
                            format!("self:every({seconds}, function()"),
                            format!("this.every({seconds}, () => {{"),
                        );
                    }
                    _ => {
                        for (index, name) in takes.iter().enumerate() {
                            if index < self.known[id].outputs.len() {
                                self.has(*id, index, name.clone());
                            }
                        }
                    }
                }
                self.event(*id);
                if matches!(op, Op::Event(Event::Every)) {
                    self.close_with("end)", "});");
                }
                if is_open {
                    self.close();
                }
            }
            self.end_method();
            while !self.open_parts.is_empty() {
                let part = self.open_parts.remove(0);
                self.comment("Several ways lead here");
                let method = self.cased(&format!("step_{part}"));
                let waits = self.waits(part);
                self.method(&class, &method, &[], waits);
                self.current = Some(part);
                self.chain(Some(part));
                self.end_method();
            }
        }
        while self.lines.last().is_some_and(|line| line.trim().is_empty()) {
            self.lines.pop();
        }
        self.whole(file, &class)
    }

    /// Puts the class around the functions, and adds what they use.
    fn whole(&self, file: &str, class: &str) -> String {
        let mut fields = Vec::new();
        for variable in &self.graph.variables {
            let name = &self.fields[&(false, variable.name.clone())];
            let value = match (variable.usual_now(), variable.kind) {
                (Some(_), _) if !variable.shown => continue,
                (Some(value), _) => self.literal(&Input::of_property(&value)),
                (None, Kind::Object) if variable.shown => "object()".into(),
                (None, Kind::Event) => "event()".into(),
                (None, Kind::List) if !self.is_lua => "[]".into(),
                (None, Kind::List | Kind::Table) => "{}".into(),
                (None, _) if self.is_lua => continue,
                (None, _) => "null".into(),
            };
            fields.push((name, value, &variable.about));
        }
        let body = self.lines.join("\n");
        let helpers = helpers_for(&body, self.is_lua);
        let mut text = String::new();
        let mark = if self.is_lua { "--" } else { "//" };
        let short = file.rsplit('/').next().unwrap_or(file);
        writeln!(
            text,
            "{mark} Written from {short}, a script made of nodes.\n"
        )
        .expect(FINE);
        if self.is_lua {
            text.push_str(&helpers);
            match fields.is_empty() {
                true => writeln!(text, "local {class} = {{}}\n").expect(FINE),
                false => {
                    writeln!(text, "local {class} = {{").expect(FINE);
                    for (name, value, about) in fields {
                        if !about.is_empty() {
                            writeln!(text, "    -- {about}").expect(FINE);
                        }
                        writeln!(text, "    {name} = {value},").expect(FINE);
                    }
                    text.push_str("}\n\n");
                }
            }
            if !body.is_empty() {
                writeln!(text, "{body}\n").expect(FINE);
            }
            writeln!(text, "return {class}").expect(FINE);
        } else {
            writeln!(text, "export default class {class} extends Script {{").expect(FINE);
            for (name, value, about) in &fields {
                if !about.is_empty() {
                    writeln!(text, "    /** {about} */").expect(FINE);
                }
                writeln!(text, "    {name} = {value};").expect(FINE);
            }
            if !fields.is_empty() && !body.is_empty() {
                text.push('\n');
            }
            if !body.is_empty() {
                writeln!(text, "{body}").expect(FINE);
            }
            text.push_str("}\n");
            if !helpers.is_empty() {
                write!(text, "\n{}", helpers.trim_end()).expect(FINE);
                text.push('\n');
            }
        }
        // Lines that only hold spaces.
        let lines = text.lines().map(str::trim_end);
        lines.collect::<Vec<_>>().join("\n") + "\n"
    }
}

const FINE: &str = "writing to text never fails";

impl Definition {
    fn op_is_send(&self) -> bool {
        matches!(self.op, Op::Send)
    }
}

impl Variable {
    /// What it holds at first, if that is a simple value.
    fn usual_now(&self) -> Option<Property> {
        self.usual.clone().or(super::usual_of(self.kind))
    }
}

/// "coin counter.nodes.ron" as "CoinCounter".
fn class_name(file: &str) -> String {
    let file = file.rsplit('/').next().unwrap_or(file);
    let name = file.split('.').next().unwrap_or(file);
    let words = name.split(|letter: char| !letter.is_ascii_alphanumeric());
    let name: String = words
        .filter(|word| !word.is_empty())
        .map(|word| word[..1].to_uppercase() + &word[1..])
        .collect();
    match name.chars().next() {
        Some(first) if first.is_ascii_alphabetic() => name,
        _ => format!("Script{name}"),
    }
}

/// A name that code can use.
fn identifier(name: &str) -> String {
    let mut found = String::new();
    for letter in name.chars() {
        match letter {
            'ä' => found.push_str("ae"),
            'ö' => found.push_str("oe"),
            'ü' => found.push_str("ue"),
            'ß' => found.push_str("ss"),
            letter if letter.is_ascii_alphanumeric() => found.push(letter),
            _ if !found.ends_with('_') => found.push('_'),
            _ => {}
        }
    }
    let found = found.trim_matches('_').to_string();
    match found.chars().next() {
        Some(first) if first.is_ascii_alphabetic() => found,
        _ => format!("value_{found}").trim_end_matches('_').into(),
    }
}

fn quoted(text: &str) -> String {
    let mut found = String::from("\"");
    for letter in text.chars() {
        match letter {
            '"' => found.push_str("\\\""),
            '\\' => found.push_str("\\\\"),
            '\n' => found.push_str("\\n"),
            '\r' => found.push_str("\\r"),
            '\t' => found.push_str("\\t"),
            letter => found.push(letter),
        }
    }
    found + "\""
}

/// Takes brackets away that go around everything.
fn without_brackets(text: String) -> String {
    let inner = text
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'));
    let Some(inner) = inner else {
        return text;
    };
    let (mut depth, mut is_quoted, mut is_escaped) = (0, false, false);
    for letter in inner.chars() {
        match letter {
            _ if is_escaped => is_escaped = false,
            '\\' if is_quoted => is_escaped = true,
            '"' => is_quoted = !is_quoted,
            '(' if !is_quoted => depth += 1,
            ')' if !is_quoted && depth == 0 => return text,
            ')' if !is_quoted => depth -= 1,
            _ => {}
        }
    }
    inner.into()
}

/// The small functions that a script uses, and those that they use.
fn helpers_for(body: &str, is_lua: bool) -> String {
    let all = if is_lua { LUA } else { JS };
    let calls = |text: &str, name: &str| {
        text.match_indices(&format!("{name}(")).any(|(at, _)| {
            let before = text[..at].chars().next_back();
            !before.is_some_and(|c| c.is_alphanumeric() || "_.:".contains(c))
                && !text[..at].ends_with("function ")
        })
    };
    let mut wanted: BTreeSet<&str> = BTreeSet::new();
    loop {
        let more = all.iter().filter(|(name, _)| {
            let mut inside = all.iter().filter(|(other, _)| wanted.contains(other));
            calls(body, name) || inside.any(|(other, text)| other != name && calls(text, name))
        });
        let more: BTreeSet<&str> = more.map(|(name, _)| *name).collect();
        if more == wanted {
            break;
        }
        wanted = more;
    }
    let used = all.iter().filter(|(name, _)| wanted.contains(name));
    used.map(|(_, text)| format!("{}\n\n", text.trim()))
        .collect()
}

/// Those that others use come first.
const LUA: &[(&str, &str)] = &[
    (
        "text",
        r#"
-- A value as text, with at most three decimals.
local function text(value)
    if value == nil then return "nothing" end
    if value == true then return "yes" end
    if value == false then return "no" end
    if type(value) == "number" then
        local short = string.format("%.3f", value):gsub("0+$", ""):gsub("%.$", "")
        return short == "-0" and "0" or short
    end
    return tostring(value)
end"#,
    ),
    (
        "exists",
        r#"
local function exists(value)
    if type(value) == "table" and value.exists then return value:exists() end
    return value ~= nil
end"#,
    ),
    (
        "pick",
        r#"
local function pick(condition, yes, no)
    if condition then return yes end
    return no
end"#,
    ),
    (
        "field",
        r#"
local function field(values, name)
    return values and values[name]
end"#,
    ),
    (
        "sign",
        r#"
local function sign(value)
    return value > 0 and 1 or value < 0 and -1 or 0
end"#,
    ),
    (
        "mix",
        r#"
local function mix(a, b, part)
    return a + (b - a) * part
end"#,
    ),
    (
        "change_range",
        r#"
local function change_range(value, low, high, new_low, new_high)
    if high == low then return new_low end
    return new_low + (value - low) / (high - low) * (new_high - new_low)
end"#,
    ),
    (
        "change_place",
        r#"
local function change_place(place, x, y, z)
    return vec(x or place.x, y or place.y, z or place.z)
end"#,
    ),
    (
        "towards",
        r#"
local function towards(from, to, step)
    return from + (to - from):limited(math.max(step, 0))
end"#,
    ),
    (
        "number_text",
        r#"
local function number_text(number, decimals)
    return string.format("%." .. math.floor(decimals) .. "f", number)
end"#,
    ),
    (
        "list",
        r##"
local function list(...)
    local items = {}
    for index = 1, select("#", ...) do
        local item = select(index, ...)
        if item ~= nil then items[#items + 1] = item end
    end
    return items
end"##,
    ),
    (
        "random_item",
        r#"
local function random_item(items)
    if #items > 0 then return items[math.random(#items)] end
end"#,
    ),
    (
        "in_list",
        r#"
local function in_list(items, wanted)
    for _, item in ipairs(items) do
        if item == wanted then return true end
    end
    return false
end"#,
    ),
    (
        "with_item",
        r#"
local function with_item(items, item)
    local new = { table.unpack(items) }
    new[#new + 1] = item
    return new
end"#,
    ),
    (
        "without_item",
        r#"
local function without_item(items, unwanted)
    local new = {}
    for _, item in ipairs(items) do
        if item ~= unwanted then new[#new + 1] = item end
    end
    return new
end"#,
    ),
    (
        "with_field",
        r#"
local function with_field(values, name, value)
    local new = {}
    for key, old in pairs(values or {}) do new[key] = old end
    new[name] = value
    return new
end"#,
    ),
    (
        "color",
        r##"
-- "#ff8000" as red, green, blue and how solid it is.
local function color(text, opacity)
    local parts = {}
    for part in text:gsub("#", ""):gmatch("%x%x") do
        parts[#parts + 1] = tonumber(part, 16) / 255
    end
    return { parts[1] or 1, parts[2] or 1, parts[3] or 1, opacity }
end"##,
    ),
    (
        "ease",
        r#"
-- How far a change is after some of its seconds.
local function ease(name, passed, seconds)
    local t = seconds > 0 and math.min(passed / seconds, 1) or 1
    if t == 1 then return 1 end
    if name == "smooth" then return t * t * (3 - 2 * t) end
    if name == "in" then return t * t * t end
    if name == "out" then return 1 - (1 - t) ^ 3 end
    if name == "back" then return 1 + 2.7 * (t - 1) ^ 3 + 1.7 * (t - 1) ^ 2 end
    if name == "bounce" then
        for _, step in ipairs({ { 1, 0, 0 }, { 2, 1.5, 0.75 }, { 2.5, 2.25, 0.9375 }, { 2.75, 2.625, 0.984375 } }) do
            if t <= step[1] / 2.75 then return 7.5625 * (t - step[2] / 2.75) ^ 2 + step[3] end
        end
    end
    return t
end"#,
    ),
    (
        "component_value",
        r#"
local function component_value(object, component, setting)
    local value = object:get(component)
    for part in setting:gmatch("[^.]+") do value = value and value[part] end
    return value
end"#,
    ),
    (
        "set_component_value",
        r#"
local function set_component_value(object, component, setting, value)
    local parts = {}
    for part in setting:gmatch("[^.]+") do table.insert(parts, 1, part) end
    for _, part in ipairs(parts) do value = { [part] = value } end
    object:set(component, value)
end"#,
    ),
];

const JS: &[(&str, &str)] = &[
    (
        "text",
        r#"
/** A value as text, with at most three decimals. */
function text(value) {
    if (value === null || value === undefined) return "nothing";
    if (value === true) return "yes";
    if (value === false) return "no";
    if (typeof value === "number") return String(Number(value.toFixed(3)));
    return String(value);
}"#,
    ),
    (
        "same",
        r#"
function same(a, b) {
    return (a ?? null) === (b ?? null) || (a instanceof Vector && a.equals(b));
}"#,
    ),
    (
        "exists",
        r#"
function exists(value) {
    return value instanceof Entity ? value.exists : (value ?? null) !== null;
}"#,
    ),
    (
        "remainder",
        r#"
/** Never below zero if `b` is not. */
function remainder(a, b) {
    return ((a % b) + b) % b;
}"#,
    ),
    (
        "mix",
        r#"
function mix(a, b, part) {
    return a + (b - a) * part;
}"#,
    ),
    (
        "changeRange",
        r#"
function changeRange(value, low, high, newLow, newHigh) {
    if (high === low) return newLow;
    return newLow + ((value - low) / (high - low)) * (newHigh - newLow);
}"#,
    ),
    (
        "changePlace",
        r#"
function changePlace(place, x, y, z) {
    return vec(x ?? place.x, y ?? place.y, z ?? place.z);
}"#,
    ),
    (
        "towards",
        r#"
function towards(from, to, step) {
    return from.plus(to.minus(from).limited(Math.max(step, 0)));
}"#,
    ),
    (
        "numberText",
        r#"
function numberText(number, decimals) {
    return number.toFixed(decimals);
}"#,
    ),
    (
        "textNumber",
        r#"
function textNumber(text) {
    const number = text.trim() === "" ? NaN : Number(text);
    return Number.isNaN(number) ? null : number;
}"#,
    ),
    (
        "list",
        r#"
function list(...items) {
    return items.filter((item) => (item ?? null) !== null);
}"#,
    ),
    (
        "randomItem",
        r#"
function randomItem(items) {
    return items[Math.floor(Math.random() * items.length)] ?? null;
}"#,
    ),
    (
        "inList",
        r#"
function inList(items, wanted) {
    return items.some((item) => same(item, wanted));
}"#,
    ),
    (
        "color",
        r##"
/** "#ff8000" as red, green, blue and how solid it is. */
function color(text, opacity) {
    const parts = text.replace("#", "").match(/[0-9a-f]{2}/gi) ?? [];
    const [red = 1, green = 1, blue = 1] = parts.map((part) => parseInt(part, 16) / 255);
    return [red, green, blue, opacity];
}"##,
    ),
    (
        "ease",
        r#"
/** How far a change is after some of its seconds. */
function ease(name, passed, seconds) {
    const t = seconds > 0 ? Math.min(passed / seconds, 1) : 1;
    if (t === 1) return 1;
    if (name === "smooth") return t * t * (3 - 2 * t);
    if (name === "in") return t * t * t;
    if (name === "out") return 1 - (1 - t) ** 3;
    if (name === "back") return 1 + 2.7 * (t - 1) ** 3 + 1.7 * (t - 1) ** 2;
    if (name === "bounce") {
        for (const [end, middle, low] of [[1, 0, 0], [2, 1.5, 0.75], [2.5, 2.25, 0.9375], [2.75, 2.625, 0.984375]]) {
            if (t <= end / 2.75) return 7.5625 * (t - middle / 2.75) ** 2 + low;
        }
    }
    return t;
}"#,
    ),
    (
        "componentValue",
        r#"
function componentValue(object, component, setting) {
    return setting.split(".").reduce((value, part) => value?.[part] ?? null, object.get(component));
}"#,
    ),
    (
        "setComponentValue",
        r#"
function setComponentValue(object, component, setting, value) {
    const changes = setting.split(".").reduceRight((inner, part) => ({ [part]: inner }), value);
    object.set(component, changes);
}"#,
    ),
];
