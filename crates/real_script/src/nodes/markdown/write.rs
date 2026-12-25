//! Writes a graph as Markdown, so that reading it makes the same script again.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::{
    behind, literal, Section, COLORS, FUNCTIONS, JOINING, RESERVED, SIGNS, STEPS, USUAL_COLOR,
    VARIABLES,
};
use crate::nodes::catalogue::{
    is_about_function, Catalogue, Definition, CHANGE, FUNCTION, GET, GIVE_BACK, SET,
};
use crate::nodes::compile::definitions;
use crate::nodes::graph::{Graph, Input, Node, NodeId, THEN};
use crate::nodes::kind::Kind;

/// The script as Markdown. `name` becomes its first heading, and the sections
/// are the nodes inside of each frame.
pub fn to_markdown(
    graph: &Graph,
    catalogue: &Catalogue,
    name: &str,
    sections: &[Section],
) -> String {
    let known = definitions(graph, catalogue);
    let mut names = BTreeMap::new();
    // Which nodes need a name shows only while writing.
    loop {
        let mut writer = Writer::new(graph, &known, names.clone());
        let text = writer.script(name, sections);
        if writer.names.len() == names.len() {
            return text;
        }
        names = writer.names;
    }
}

struct Writer<'a> {
    graph: &'a Graph,
    known: &'a BTreeMap<NodeId, Arc<Definition>>,
    /// Nodes that others mention by name.
    names: BTreeMap<NodeId, String>,
    /// Names that mean something else.
    taken: BTreeSet<String>,
    /// How often a value is needed.
    uses: BTreeMap<NodeId, usize>,
    lines: Vec<String>,
    depth: usize,
    /// Steps and named values that are in the text already.
    done: BTreeSet<NodeId>,
    /// Events and loops around the line that is written.
    around: Vec<NodeId>,
    /// Values that are being written, to notice circles.
    open: Vec<NodeId>,
}

/// How a way through the nodes ends.
#[derive(Clone, Copy, PartialEq)]
enum Ending {
    /// At the node that was asked for.
    Arrives,
    /// Something else happened: it gave something back or left a loop.
    Closed,
    Open,
}

/// A name as it can be read again.
fn name(text: &str) -> String {
    let is_letter = |letter: char| letter.is_alphanumeric() || letter == '_';
    let is_word =
        |word: &str| !word.is_empty() && word.chars().all(is_letter) && !JOINING.contains(&word);
    let first = text.split(' ').next().unwrap_or_default();
    let begins = [
        "if",
        "go",
        "set",
        "get",
        "change",
        "call",
        "function",
        "give",
        "else",
        "otherwise",
    ];
    let is_plain = text.split(' ').all(is_word)
        && !first.starts_with(|letter: char| letter.is_ascii_digit())
        && !begins.contains(&&*first.to_lowercase())
        && !RESERVED.contains(&text);
    match is_plain {
        true => text.into(),
        false => format!("`{text}`"),
    }
}

/// Whether something can be put in front of a dot.
fn is_simple(text: &str) -> bool {
    text.chars()
        .all(|letter| letter.is_alphanumeric() || letter == '_')
}

impl<'a> Writer<'a> {
    fn new(
        graph: &'a Graph,
        known: &'a BTreeMap<NodeId, Arc<Definition>>,
        names: BTreeMap<NodeId, String>,
    ) -> Self {
        let mut uses = BTreeMap::new();
        for node in graph.nodes.values() {
            for input in node.inputs.values() {
                if let Input::From(from, _) = input {
                    *uses.entry(*from).or_default() += 1;
                }
            }
        }
        let outputs = known.values().flat_map(|one| &one.outputs);
        let mut taken: BTreeSet<String> = outputs.map(|one| one.name.clone()).collect();
        taken.extend(graph.variables.iter().map(|one| one.name.clone()));
        taken.extend(graph.functions.iter().map(|one| one.name.clone()));
        taken.extend(names.values().cloned());
        // Words that begin something.
        let words = [
            "if",
            "else",
            "otherwise",
            "go",
            "set",
            "get",
            "change",
            "call",
        ];
        taken.extend(words.map(String::from));
        taken.extend(RESERVED.iter().chain(JOINING).map(|word| word.to_string()));
        Self {
            graph,
            known,
            names,
            taken,
            uses,
            lines: Vec::new(),
            depth: 0,
            done: BTreeSet::new(),
            around: Vec::new(),
            open: Vec::new(),
        }
    }

    fn bullet(&mut self, text: &str) {
        let line = format!("{}- {text}", "  ".repeat(self.depth));
        self.lines.push(line);
    }

    fn heading(&mut self, text: &str) {
        if !self.lines.is_empty() {
            self.lines.push(String::new());
        }
        self.lines.push(format!("## {text}"));
    }

    fn script(&mut self, title: &str, sections: &[Section]) -> String {
        self.lines.push(format!("# {title}"));
        if !self.graph.variables.is_empty() {
            self.heading(VARIABLES);
        }
        for one in &self.graph.variables {
            let mut words = format!("{}: {}", name(&one.name), one.kind.name());
            if let Some(first) = &one.usual {
                let first = literal(&Input::of_property(first)).unwrap_or_default();
                words += &format!(" = {first}");
            }
            if one.shown {
                words += ", shown";
            }
            self.bullet(&words);
        }
        if !self.graph.functions.is_empty() {
            self.heading(FUNCTIONS);
        }
        for one in &self.graph.functions {
            let takes = one.takes.iter();
            let takes: Vec<String> = takes
                .map(|(take, kind)| format!("{}: {}", name(take), kind.name()))
                .collect();
            let mut words = format!("{}({})", name(&one.name), takes.join(", "));
            if let Some(gives) = one.gives {
                words += &format!(": {}", gives.name());
            }
            self.bullet(&words);
        }
        let events = self.known.iter().filter(|(_, known)| known.is_event());
        let mut events: Vec<NodeId> = events.map(|(id, _)| *id).collect();
        let mut section_of = BTreeMap::new();
        for (index, section) in sections.iter().enumerate() {
            for id in &section.nodes {
                section_of.entry(*id).or_insert(index);
            }
        }
        let free: Vec<NodeId> = events
            .extract_if(.., |id| !section_of.contains_key(id))
            .collect();
        if !free.is_empty() {
            self.heading(STEPS);
            self.events(&free);
        }
        for (index, section) in sections.iter().enumerate() {
            let inside = events.iter().filter(|id| section_of[id] == index);
            let inside: Vec<NodeId> = inside.copied().collect();
            if inside.is_empty() {
                continue;
            }
            let usual = [VARIABLES, FUNCTIONS, STEPS];
            let title = section.title.replace('\n', " ");
            let is_taken = usual.iter().any(|one| one.eq_ignore_ascii_case(&title));
            let mut title = match is_taken || title.trim().is_empty() {
                true => format!("\"{title}\""),
                false => title,
            };
            if section.color != USUAL_COLOR {
                let color = COLORS.get(section.color as usize).unwrap_or(&COLORS[0]);
                title += &format!(" <!-- {color} -->");
            }
            self.heading(&title);
            self.events(&inside);
        }
        self.loose();
        let mut text = self.lines.join("\n");
        text.push('\n');
        text
    }

    fn events(&mut self, ids: &[NodeId]) {
        for (index, id) in ids.iter().enumerate() {
            if index > 0 {
                self.lines.push(String::new());
            }
            self.chain(*id, None);
        }
    }

    /// Nodes that belong to no event.
    fn loose(&mut self) {
        let led_to: BTreeSet<NodeId> = self
            .graph
            .nodes
            .values()
            .flat_map(|node| node.then.values().copied())
            .collect();
        let acting = self.known.iter().filter(|(_, known)| known.acts);
        let acting: Vec<NodeId> = acting.map(|(id, _)| *id).collect();
        let mut is_first = true;
        for may_be_led_to in [false, true] {
            for id in &acting {
                if self.done.contains(id) || (led_to.contains(id) && !may_be_led_to) {
                    continue;
                }
                self.apart(&mut is_first);
                self.chain(*id, None);
            }
        }
        // Values that nothing needs, then those that need each other.
        let values = self.known.iter().filter(|(_, known)| known.is_value());
        let values: Vec<NodeId> = values.map(|(id, _)| *id).collect();
        for id in values {
            if self.done.contains(&id) || self.uses.contains_key(&id) {
                continue;
            }
            self.apart(&mut is_first);
            let text = self.node(id);
            self.bullet(&text);
        }
    }

    fn apart(&mut self, is_first: &mut bool) {
        if std::mem::take(is_first) {
            self.heading(STEPS);
        } else {
            self.lines.extend(["".into(), "---".into(), "".into()]);
        }
    }

    // ------------------------------------------------------------------ steps

    /// A step and all that come after it, until `stop`.
    fn chain(&mut self, first: NodeId, stop: Option<NodeId>) {
        let mut next = Some(first);
        while let Some(id) = next {
            if Some(id) == stop {
                return;
            }
            let Some(known) = self.known.get(&id).cloned() else {
                return;
            };
            if !self.done.insert(id) {
                let name = self.name_of(id);
                self.bullet(&format!("go to {name}"));
                return;
            }
            let text = self.step(id);
            self.bullet(&text);
            let node = &self.graph.nodes[&id];
            let has = |way: &str| known.flows.iter().any(|one| one == way);
            let to = |way: &str| node.then.get(way).copied();
            if known.is_event() {
                self.way(id, None, to(THEN), None);
                return;
            }
            next = match () {
                _ if has("done") => {
                    self.way(id, None, to("each"), None);
                    to("done")
                }
                _ if has(THEN) => {
                    for way in &known.flows[1..] {
                        self.way(id, Some(way), to(way), None);
                    }
                    to(THEN)
                }
                _ if has("yes") || has("one") => {
                    let (one, other) = (&known.flows[0], &known.flows[1]);
                    let (first, second) = (to(one), to(other));
                    let meets = self.meets(first, second);
                    let stop = meets.or(stop);
                    let is_if = has("yes");
                    let first = first.filter(|first| Some(*first) != stop);
                    let second = second.filter(|second| Some(*second) != stop);
                    // Without steps for yes, there has to be a word for no.
                    let label = if is_if { None } else { Some(&**one) };
                    self.way(id, label, first, stop);
                    if is_if && first.is_some() && second.is_some() {
                        self.bullet("else");
                        self.way(id, None, second, stop);
                    } else {
                        self.way(id, Some(other), second, stop);
                    }
                    meets
                }
                _ => {
                    for way in &known.flows {
                        self.way(id, Some(way), to(way), None);
                    }
                    None
                }
            };
        }
    }

    /// The steps inside of another one, below the name of their way.
    fn way(&mut self, id: NodeId, label: Option<&str>, to: Option<NodeId>, stop: Option<NodeId>) {
        let Some(to) = to else {
            return;
        };
        self.around.push(id);
        let depth = self.depth;
        self.depth += 1;
        if let Some(label) = label {
            self.bullet(&format!("{label}:"));
            self.depth += 1;
        }
        self.chain(to, stop);
        self.depth = depth;
        self.around.pop();
    }

    /// Where two ways come together again.
    fn meets(&self, one: Option<NodeId>, other: Option<NodeId>) -> Option<NodeId> {
        let mut seen = BTreeSet::new();
        let mut waiting: Vec<NodeId> = one.into_iter().chain(other).collect();
        while !waiting.is_empty() {
            let id = waiting.remove(0);
            if !seen.insert(id) || self.done.contains(&id) {
                continue;
            }
            let ending = |from| self.ending(from, id, &mut BTreeSet::new());
            let is_there = match (ending(one), ending(other)) {
                (Ending::Arrives, Ending::Arrives) => true,
                // Leaves early, and otherwise goes on.
                (Ending::Closed, Ending::Arrives) => other == Some(id),
                _ => false,
            };
            if is_there {
                return Some(id);
            }
            waiting.extend(self.goes_on(id).into_iter().flatten());
        }
        None
    }

    /// The nodes behind the ways that a text goes on from after a step.
    fn goes_on(&self, id: NodeId) -> Vec<Option<NodeId>> {
        let Some(known) = self.known.get(&id) else {
            return Vec::new();
        };
        let ways: &[&str] = match &*known.flows {
            flows if flows.iter().any(|one| one == "done") => &["done"],
            flows if flows.iter().any(|one| one == THEN) => &[THEN],
            flows if flows.iter().any(|one| one == "yes") => &["yes", "no"],
            flows if flows.iter().any(|one| one == "one") => &["one", "other"],
            _ => &[],
        };
        let node = &self.graph.nodes[&id];
        ways.iter()
            .map(|way| node.then.get(*way).copied())
            .collect()
    }

    fn ending(&self, from: Option<NodeId>, goal: NodeId, seen: &mut BTreeSet<NodeId>) -> Ending {
        let Some(id) = from else {
            return Ending::Open;
        };
        if id == goal {
            return Ending::Arrives;
        }
        if self.done.contains(&id) || !seen.insert(id) {
            // Written as `go to`, or looked at on the way here.
            return Ending::Closed;
        }
        let mut all = Ending::Closed;
        for next in self.goes_on(id) {
            match self.ending(next, goal, seen) {
                Ending::Open => return Ending::Open,
                Ending::Arrives => all = Ending::Arrives,
                Ending::Closed => {}
            }
        }
        all
    }

    /// A step in one line. Values that need a name are written before it.
    fn step(&mut self, id: NodeId) -> String {
        let node = &self.graph.nodes[&id];
        let named = self.names.get(&id).cloned();
        let variable = || self.graph.variable(&node.of);
        if named.is_none() {
            match &*node.kind {
                SET if variable().is_some() => {
                    if let Some(value) = node.inputs.get("value") {
                        let value = self.value(value).0;
                        return format!("{} = {}", name(&node.of), without_brackets(&value));
                    }
                }
                CHANGE if variable().is_some() => {
                    let by = node.inputs.get("by").cloned();
                    let by = by.unwrap_or(Input::Number(1.0));
                    let (sign, by) = match by {
                        Input::Number(by) if by < 0.0 => ("-=", Input::Number(-by)),
                        by => ("+=", by),
                    };
                    let by = self.value(&by).0;
                    return format!("{} {sign} {}", name(&node.of), without_brackets(&by));
                }
                "branch" => {
                    if let Some(condition) = node.inputs.get("condition") {
                        let condition = self.value(condition).0;
                        return format!("if {}", without_brackets(&condition));
                    }
                }
                kind => {
                    let property = kind.strip_prefix("set object.");
                    let value = node.inputs.get("value");
                    if let (Some(property), Some(value)) = (property, value) {
                        if let Some(object) = self.object(node) {
                            let value = self.value(value).0;
                            let value = without_brackets(&value);
                            return format!("{object}.{property} = {value}");
                        }
                    }
                }
            }
        }
        let text = self.node(id);
        match named {
            Some(named) => format!("{named} = {text}"),
            None => text,
        }
    }

    // ----------------------------------------------------------------- values

    /// The object of a node, if it can stand in front of a dot.
    fn object(&mut self, node: &Node) -> Option<String> {
        let inputs = &node.inputs;
        match inputs.get("object") {
            None => Some("this".into()),
            Some(input @ Input::From(from, _)) => {
                // A name that comes later is not known when this is read.
                let is_near = self.around.contains(from) || self.done.contains(from);
                let is_get = self
                    .graph
                    .nodes
                    .get(from)
                    .is_some_and(|one| one.kind == GET);
                let text = (is_near || is_get).then(|| self.value(input).0);
                text.filter(|text| is_simple(text))
            }
            Some(_) => None,
        }
    }

    /// A name for a node, which others use.
    fn name_of(&mut self, id: NodeId) -> String {
        if let Some(name) = self.names.get(&id) {
            return name.clone();
        }
        let kind = &self.graph.nodes[&id].kind;
        let words: Vec<&str> = kind
            .split(|letter: char| !letter.is_alphanumeric() && letter != '_')
            .filter(|word| !matches!(*word, "" | "object" | "set" | "on"))
            .collect();
        let base = match words.last() {
            // Events by what happens, engine functions by their last word.
            Some(_) if kind.contains(' ') => words.join("_"),
            Some(last) => last.to_string(),
            None => "node".into(),
        };
        let numbered = (2..).map(|number| format!("{base}{number}"));
        let mut all = std::iter::once(base.clone()).chain(numbered);
        let name = all.find(|name| !self.taken.contains(name));
        let name = name.expect("numbers never run out");
        self.taken.insert(name.clone());
        self.names.insert(id, name.clone());
        name
    }

    /// What goes into a socket, and its kind as far as a reader knows it.
    fn value(&mut self, input: &Input) -> (String, Kind) {
        let Input::From(id, output) = input else {
            let kind = input.data().map_or(Kind::Any, |data| Kind::of(&data));
            return (literal(input).expect("it is no wire"), kind);
        };
        let Some(known) = self.known.get(id).cloned() else {
            return ("nothing".into(), Kind::Any);
        };
        let node = &self.graph.nodes[id];
        let kind = known.output(output).map_or(Kind::Any, |one| one.kind);
        // What events and loops give has a name inside of them.
        let near = self.around.iter().rev();
        let mut near = near.filter(|id| self.known[*id].output(output).is_some());
        if near.next() == Some(id) && !self.names.values().any(|name| name == output) {
            return (name(output), kind);
        }
        if node.kind == GET {
            let is_hidden = self
                .around
                .iter()
                .any(|id| self.known[id].output(&node.of).is_some());
            let of = name(&node.of);
            let text = if is_hidden { format!("get {of}") } else { of };
            return (text, kind);
        }
        if node.kind == "this" {
            return ("this".into(), kind);
        }
        let is_circle = self.open.contains(id);
        let is_shared = self.uses.get(id).is_some_and(|uses| *uses > 1);
        let with_output = |text: String| match known.outputs.len() {
            0 | 1 => text,
            _ => format!("{text}.{output}"),
        };
        if !known.is_value() || is_circle || is_shared || self.names.contains_key(id) {
            let name = self.name_of(*id);
            if known.is_value() && !is_circle && self.done.insert(*id) {
                let text = self.node(*id);
                self.bullet(&format!("{name} = {}", without_brackets(&text)));
            }
            // A reader does not know the kind of what comes later.
            let is_known = self.done.contains(id) && !is_circle;
            return (with_output(name), if is_known { kind } else { Kind::Any });
        }
        let text = self.node(*id);
        self.done.insert(*id);
        (with_output(text), kind)
    }

    /// A node with everything that goes into it.
    fn node(&mut self, id: NodeId) -> String {
        self.open.push(id);
        let text = self.closed_node(id);
        self.open.pop();
        text
    }

    fn closed_node(&mut self, id: NodeId) -> String {
        let node = &self.graph.nodes[&id];
        let known = self.known[&id].clone();
        let given: Vec<&str> = known
            .inputs
            .iter()
            .map(|one| &*one.name)
            .filter(|name| node.inputs.contains_key(*name))
            .collect();
        if known.is_value() {
            if let Some(text) = self.formula(node, &given) {
                return text;
            }
        }
        // `other.position` and `other:destroy()`
        if let Some(rest) = node.kind.strip_prefix("object") {
            let is_property = rest.starts_with('.') && given.iter().all(|one| *one == "object");
            if is_property || rest.starts_with(':') {
                if let Some(object) = self.object(node) {
                    if is_property {
                        return format!("{object}{rest}");
                    }
                    let given: Vec<&str> =
                        given.into_iter().filter(|one| *one != "object").collect();
                    let arguments = self.arguments(node, &given);
                    return format!("{object}{rest}({arguments})");
                }
            }
        }
        let of = match &*node.of {
            "" => String::new(),
            of => format!(" {}", name(of)),
        };
        let is_inside = || {
            let around = self.around.iter().rev();
            let mut around = around.map(|id| &self.graph.nodes[id]);
            let function = around.find(|one| one.kind == FUNCTION);
            function.is_some_and(|one| one.of == node.of)
        };
        let begin = match &*node.kind {
            GIVE_BACK if is_inside() => GIVE_BACK.into(),
            GIVE_BACK => format!("give back from{of}"),
            kind => format!("{kind}{of}"),
        };
        if given.is_empty() {
            // Something else may have the same name.
            let is_free = !self.taken.contains(&*node.kind) || is_about_function(&node.kind);
            let is_free = is_free || begin.contains(' ') || begin == "this";
            return if is_free { begin } else { format!("{begin}()") };
        }
        let arguments = self.arguments(node, &given);
        format!("{begin}({arguments})")
    }

    fn arguments(&mut self, node: &Node, given: &[&str]) -> String {
        let mut words = Vec::new();
        for socket in given {
            let value = self.value(&node.inputs[*socket]).0;
            words.push(format!("{}: {}", name(socket), without_brackets(&value)));
        }
        words.join(", ")
    }

    /// `(a + b)` and the like, if reading that makes the same node.
    fn formula(&mut self, node: &Node, given: &[&str]) -> Option<String> {
        if node.kind == "not" && given == ["a"] {
            let one = self.value(&node.inputs["a"]).0;
            return Some(format!("(not {one})"));
        }
        if node.kind == "place" {
            let parts: Vec<Input> = ["x", "y", "z"]
                .iter()
                .map(|part| node.inputs.get(*part).cloned())
                .map(|part| part.unwrap_or(Input::Number(0.0)))
                .collect();
            if parts.iter().all(|part| matches!(part, Input::Number(_))) {
                return None;
            }
            let parts: Vec<String> = parts
                .iter()
                .map(|part| without_brackets(&self.value(part).0).to_string())
                .collect();
            return Some(format!("[{}]", parts.join(", ")));
        }
        let mut signs = SIGNS.iter().filter_map(|sign| {
            let kinds = [Kind::Any, Kind::Text, Kind::Place, Kind::Object];
            let mut pairs = kinds.iter().flat_map(|a| kinds.map(|b| (*a, b)));
            pairs.find_map(|(a, b)| {
                behind(sign, a, b).filter(|(kind, ..)| *kind == node.kind)?;
                Some(*sign)
            })
        });
        let sign = signs.next()?;
        if given.len() != 2 {
            return None;
        }
        // `times place` has its place on the left where both are possible.
        let (left, right) = (given[0], given[1]);
        let (a, of_a) = self.value(&node.inputs[left]);
        let (b, of_b) = self.value(&node.inputs[right]);
        let is_same = behind(sign, of_a, of_b) == Some((known_kind(&node.kind)?, left, right));
        is_same.then(|| format!("({a} {sign} {b})"))
    }
}

/// The kinds that signs stand for, as they are in [`behind`].
fn known_kind(kind: &str) -> Option<&'static str> {
    let kinds = [Kind::Any, Kind::Text, Kind::Place, Kind::Object];
    for sign in SIGNS {
        for a in kinds {
            for b in kinds {
                match behind(sign, a, b) {
                    Some((found, ..)) if found == kind => return Some(found),
                    _ => {}
                }
            }
        }
    }
    None
}

/// Takes brackets away that stand around the whole.
fn without_brackets(text: &str) -> &str {
    let Some(inner) = text
        .strip_prefix('(')
        .and_then(|text| text.strip_suffix(')'))
    else {
        return text;
    };
    let (mut depth, mut quote, mut skip) = (0, false, false);
    for letter in inner.chars() {
        match letter {
            _ if skip => skip = false,
            '\\' if quote => skip = true,
            '"' => quote = !quote,
            '(' if !quote => depth += 1,
            ')' if !quote => {
                depth -= 1;
                if depth < 0 {
                    return text;
                }
            }
            _ => {}
        }
    }
    inner
}
