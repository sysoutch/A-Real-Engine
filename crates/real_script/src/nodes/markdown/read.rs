//! Makes a graph out of Markdown.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::parse::{Argument, Formula, Line, Name, Parser};
use super::{behind, Section, COLORS, FUNCTIONS, STEPS, USUAL_COLOR, VARIABLES};
use crate::nodes::catalogue::{
    is_about_function, is_about_variable, Catalogue, Definition, Usual, CALL, CHANGE, FUNCTION,
    GET, GIVE_BACK, SET,
};
use crate::nodes::graph::{usual_of, Function, Graph, Input, Node, NodeId, Variable, THEN};
use crate::nodes::kind::{Kind, Names};

/// Something in the text that has to be corrected.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Problem {
    /// Counted from 1.
    pub line: usize,
    pub text: String,
}

#[derive(Debug, Clone, Default)]
pub struct FromMarkdown {
    /// The first heading, for naming the file.
    pub name: Option<String>,
    /// Without places: all nodes lie on top of each other.
    pub graph: Graph,
    pub sections: Vec<Section>,
    /// Which line made a node.
    pub lines: BTreeMap<NodeId, usize>,
}

/// A bullet with those inside of it.
#[derive(Debug, Clone, Default)]
struct Item {
    line: usize,
    text: String,
    inside: Vec<Item>,
}

enum Part {
    Heading(usize, String, u8),
    /// A line across, which begins something that belongs to nothing.
    Rule,
    Item(Item),
}

/// Leaves out what only makes text bold, outside of quotes.
fn clean(text: &str) -> String {
    let text = text.trim();
    let mut words = String::new();
    let mut quote = false;
    let mut rest = text;
    while let Some(letter) = rest.chars().next() {
        if !quote && rest.starts_with("**") {
            rest = &rest[2..];
            continue;
        }
        if letter == '\\' && quote {
            let end = rest.char_indices().nth(2).map_or(rest.len(), |(at, _)| at);
            words += &rest[..end];
            rest = &rest[end..];
            continue;
        }
        quote ^= letter == '"';
        words.push(letter);
        rest = &rest[letter.len_utf8()..];
    }
    let words = words.trim();
    // The whole line in backticks is only written as code.
    let inner = words
        .strip_prefix('`')
        .and_then(|words| words.strip_suffix('`'));
    match inner {
        Some(inner) if !inner.contains('`') && inner.contains(['(', '=', '"']) => inner.into(),
        _ => words.into(),
    }
}

/// How many brackets are still open at the end.
fn open_brackets(text: &str) -> i32 {
    let (mut open, mut quote, mut skip) = (0, false, false);
    for letter in text.chars() {
        match letter {
            _ if skip => skip = false,
            '\\' if quote => skip = true,
            '"' => quote = !quote,
            '(' | '[' if !quote => open += 1,
            ')' | ']' if !quote => open -= 1,
            _ => {}
        }
    }
    open
}

/// The text behind the sign of a bullet or a number.
fn bullet(text: &str) -> Option<&str> {
    let signs = ["- ", "* ", "+ ", "• "];
    if let Some(rest) = signs.iter().find_map(|sign| text.strip_prefix(sign)) {
        return Some(rest.trim());
    }
    let digits = text.trim_start_matches(|letter: char| letter.is_ascii_digit());
    let is_number = digits.len() < text.len();
    let rest = digits
        .strip_prefix(". ")
        .or_else(|| digits.strip_prefix(") "));
    rest.filter(|_| is_number).map(str::trim)
}

fn comment(text: &str) -> (String, Option<String>) {
    match (text.find("<!--"), text.find("-->")) {
        (Some(from), Some(to)) if from < to => {
            let inside = text[from + 4..to].trim().to_lowercase();
            (
                format!("{}{}", &text[..from], &text[to + 3..]),
                Some(inside),
            )
        }
        _ => (text.into(), None),
    }
}

fn parts(text: &str) -> Vec<Part> {
    let mut parts = Vec::new();
    // The bullets that further ones can go into, with how far in they are.
    let mut open: Vec<(usize, Item)> = Vec::new();
    fn close(open: &mut Vec<(usize, Item)>, indent: usize, parts: &mut Vec<Part>) {
        while open.last().is_some_and(|(at, _)| *at >= indent) {
            let (_, item) = open.pop().expect("there is one");
            match open.last_mut() {
                Some((_, above)) => above.inside.push(item),
                None => parts.push(Part::Item(item)),
            }
        }
    }
    let mut is_note = false;
    for (index, line) in text.lines().enumerate() {
        // Notes over several lines.
        if is_note {
            is_note = !line.contains("-->");
            continue;
        }
        let (line, note) = comment(line);
        if line.trim_start().starts_with("<!--") {
            is_note = true;
            continue;
        }
        let trimmed = line.trim();
        if let Some((_, item)) = open.last_mut() {
            if open_brackets(&item.text) > 0 && !trimmed.is_empty() {
                item.text = format!("{} {trimmed}", item.text);
                continue;
            }
        }
        if trimmed.is_empty() || trimmed.starts_with("```") {
            continue;
        }
        if trimmed.len() >= 3
            && ["-", "*", "_"]
                .iter()
                .any(|one| trimmed.replace(one, "").trim().is_empty())
        {
            close(&mut open, 0, &mut parts);
            parts.push(Part::Rule);
            continue;
        }
        let level = trimmed.len() - trimmed.trim_start_matches('#').len();
        if level > 0 && trimmed[level..].starts_with(' ') {
            close(&mut open, 0, &mut parts);
            let color = COLORS.iter().position(|one| Some(*one) == note.as_deref());
            let title = trimmed[level..].trim().trim_end_matches('#').trim();
            let title = title.trim_matches('*').trim();
            let color = color.map_or(USUAL_COLOR, |color| color as u8);
            parts.push(Part::Heading(level, title.into(), color));
            continue;
        }
        let Some(words) = bullet(trimmed) else {
            continue;
        };
        let before = &line[..line.len() - line.trim_start().len()];
        let indent = before
            .chars()
            .map(|letter| if letter == '\t' { 4 } else { 1 });
        let indent = indent.sum();
        close(&mut open, indent, &mut parts);
        let item = Item {
            line: index + 1,
            text: words.into(),
            inside: Vec::new(),
        };
        open.push((indent, item));
    }
    close(&mut open, 0, &mut parts);
    parts
}

/// What a formula stands for.
#[derive(Debug, Clone, PartialEq)]
enum Worth {
    Typed(Input),
    /// A node, and which of its values if that was said.
    Node(NodeId, Option<String>),
    This,
    Nothing,
    /// A name that may still come.
    Later(String),
    /// Something is wrong with it, which was said already.
    Bad,
}

/// Where a white wire can still go on from.
type End = (NodeId, String);

#[derive(Default)]
struct Scope {
    names: BTreeMap<String, Worth>,
    /// Their values can be used by name.
    around: Vec<NodeId>,
}

struct Reader<'a> {
    catalogue: &'a Catalogue,
    made: FromMarkdown,
    known: BTreeMap<NodeId, Arc<Definition>>,
    problems: BTreeSet<Problem>,
    line: usize,
    scopes: Vec<Scope>,
    /// Names from blocks that are over.
    past: BTreeMap<String, Worth>,
    /// Steps inside of a formula, which happen before the step it belongs to.
    before: Vec<NodeId>,
    /// Sockets that wait for a name: node, socket, name and line.
    later: Vec<(NodeId, String, String, usize)>,
    jumps: Vec<(Vec<End>, String, usize)>,
    /// A place is only split once.
    split: BTreeMap<(NodeId, String), NodeId>,
}

pub fn from_markdown(text: &str, catalogue: &Catalogue) -> Result<FromMarkdown, Vec<Problem>> {
    let mut reader = Reader {
        catalogue,
        made: FromMarkdown::default(),
        known: BTreeMap::new(),
        problems: BTreeSet::new(),
        line: 1,
        scopes: vec![Scope::default()],
        past: BTreeMap::new(),
        before: Vec::new(),
        later: Vec::new(),
        jumps: Vec::new(),
        split: BTreeMap::new(),
    };
    reader.document(parts(text));
    match reader.problems.is_empty() {
        true => Ok(reader.made),
        false => Err(reader.problems.into_iter().collect()),
    }
}

impl Reader<'_> {
    fn wrong(&mut self, text: impl Into<String>) {
        self.problems.insert(Problem {
            line: self.line,
            text: text.into(),
        });
    }

    fn document(&mut self, parts: Vec<Part>) {
        let is = |title: &str, name: &str| title.eq_ignore_ascii_case(name);
        // Variables and functions can be used above the place that lists them.
        let mut title = String::new();
        let mut bodies = Vec::new();
        for part in &parts {
            match part {
                Part::Heading(_, name, _) => title = name.clone(),
                // Steps can follow a list without a heading of their own.
                Part::Item(item) if self.is_event(item) => title = STEPS.into(),
                Part::Item(item) if is(&title, VARIABLES) => self.variable(item),
                Part::Item(item) if is(&title, FUNCTIONS) => {
                    if let Some(name) = self.function(item) {
                        bodies.push((name, item.clone()));
                    }
                }
                _ => {}
            }
        }
        let mut ends = None;
        let mut section = Section::default();
        let mut is_frame = false;
        let mut has_steps = false;
        title = String::new();
        let mut first = 1;
        let close = |reader: &mut Self, section: &mut Section, is_frame: bool, first| {
            let nodes = reader.made.graph.nodes.keys();
            section.nodes = nodes.copied().filter(|id| *id >= first).collect();
            if is_frame && !section.nodes.is_empty() {
                reader.made.sections.push(std::mem::take(section));
            }
            reader.made.graph.free_id()
        };
        let mut parts = parts.into_iter().peekable();
        while let Some(part) = parts.next() {
            match part {
                Part::Heading(level, name, color) => {
                    first = close(self, &mut section, is_frame, first);
                    ends = None;
                    self.leave_flat();
                    if level == 1 && self.made.name.is_none() {
                        self.made.name = Some(name);
                        is_frame = false;
                        title = String::new();
                        continue;
                    }
                    is_frame = ![VARIABLES, FUNCTIONS, STEPS]
                        .iter()
                        .any(|one| is(&name, one));
                    section = Section {
                        title: name.trim_matches('"').into(),
                        color,
                        nodes: Vec::new(),
                    };
                    title = name;
                }
                Part::Rule => {
                    ends = None;
                    self.leave_flat();
                }
                Part::Item(item) => {
                    has_steps = true;
                    if self.is_event(&item)
                        && [VARIABLES, FUNCTIONS].iter().any(|one| is(&title, one))
                    {
                        title = STEPS.into();
                    }
                    let mut items = vec![item];
                    while let Some(Part::Item(item)) = parts
                        .next_if(|part| matches!(part, Part::Item(item) if !self.is_event(item)))
                    {
                        items.push(item);
                    }
                    if !is(&title, VARIABLES) && !is(&title, FUNCTIONS) {
                        ends = self.steps(with_else(items), ends, true);
                    }
                }
            }
        }
        close(self, &mut section, is_frame, first);
        for (name, item) in bodies {
            if !item.inside.is_empty() {
                self.line = item.line;
                let id = self.make(FUNCTION, &name);
                self.inside(id, item.inside);
            }
        }
        if !has_steps {
            self.line = 1;
            self.wrong("there are no bullets, and steps are bullets such as `- on start`");
        }
        self.connect_later();
    }

    /// Whether a line begins something, such as `on touch`.
    fn is_event(&self, item: &Item) -> bool {
        let text = clean(&item.text);
        let name = Parser::new(&text).name();
        let known = name.and_then(|name| self.catalogue.get(name.text()));
        known.is_some_and(|known| known.is_event())
    }

    fn leave_flat(&mut self) {
        self.scopes[0].around.clear();
    }

    fn variable(&mut self, item: &Item) {
        self.line = item.line;
        let mut text = clean(&item.text);
        let mut shown = false;
        for end in ["(shown)", ", shown", "shown"] {
            let is_there = text.to_lowercase().ends_with(end) && text.contains([':', '=']);
            if is_there && !shown {
                text.truncate(text.len() - end.len());
                text = text.trim_end().trim_end_matches(',').into();
                shown = true;
            }
        }
        let (head, first) = match text.split_once('=') {
            Some((head, first)) => (head.trim(), Some(first.trim())),
            None => (&*text, None),
        };
        let (name, kind) = match head.rsplit_once(':') {
            Some((name, kind)) => (name.trim(), Some(kind.trim())),
            None => (head, None),
        };
        let name = name.trim_matches('`').trim().to_string();
        let first = first.filter(|first| !matches!(*first, "" | "nothing" | "null" | "nil"));
        let first = match first.map(|first| Parser::new(first).only()) {
            None => None,
            Some(Err(problem)) => return self.wrong(problem),
            Some(Ok(formula)) => match typed(&formula) {
                Some(input) => Some(input),
                None => {
                    return self.wrong(format!(
                        "the first value of `{name}` has to be a number, a text, true, false or a place"
                    ))
                }
            },
        };
        let of_first = first.as_ref().and_then(Input::data);
        let of_first = of_first.map(|data| Kind::of(&data));
        let kind = match kind.map(|kind| (kind_named(kind), kind)) {
            Some((Some(kind), _)) => kind,
            Some((None, kind)) => {
                let all: Vec<&str> = Kind::ALL.iter().map(|kind| kind.name()).collect();
                return self.wrong(format!(
                    "there is no kind `{kind}`. Kinds: {}",
                    all.join(", ")
                ));
            }
            None => of_first.unwrap_or_default(),
        };
        if name.is_empty() {
            return self.wrong("a variable needs a name, as in `- speed: number = 5`");
        }
        if self.made.graph.variable(&name).is_some() {
            return self.wrong(format!("there are two variables named `{name}`"));
        }
        if of_first.is_some_and(|first| first != kind) {
            let kind = kind.name();
            return self.wrong(format!("the first value of `{name}` is no {kind}"));
        }
        let mut variable = Variable::new(name, kind);
        if let Some(first) = first {
            variable.usual = first.property();
        }
        variable.shown = shown && usual_of(kind).is_some();
        self.made.graph.variables.push(variable);
    }

    fn function(&mut self, item: &Item) -> Option<String> {
        self.line = item.line;
        let text = clean(&item.text);
        let text = text.trim_end_matches(':');
        let (name, rest) = match text.split_once('(') {
            Some((name, rest)) => (name, Some(rest)),
            None => (text, None),
        };
        let name = name.trim();
        let name = name.strip_prefix("function ").unwrap_or(name);
        let name = name.trim_matches('`').trim().to_string();
        let mut function = Function {
            name: name.clone(),
            ..Function::default()
        };
        let mut kinds = Vec::new();
        if let Some(rest) = rest {
            let Some((takes, gives)) = rest.rsplit_once(')') else {
                self.wrong("`)` is missing");
                return None;
            };
            for take in takes.split(',').filter(|take| !take.trim().is_empty()) {
                let (name, kind) = take.split_once(':').unwrap_or((take, "anything"));
                kinds.push(kind.trim().to_string());
                let kind = kind_named(kind).unwrap_or_default();
                let name = name.trim().trim_matches('`').to_string();
                function.takes.push((name, kind));
            }
            let gives = gives.trim().trim_start_matches([':', '-', '>']).trim();
            if !gives.is_empty() {
                kinds.push(gives.into());
                function.gives = kind_named(gives);
            }
        }
        for kind in kinds {
            if kind_named(&kind).is_none() {
                self.wrong(format!("there is no kind `{kind}`"));
            }
        }
        if name.is_empty() || self.made.graph.function(&name).is_some() {
            self.wrong("a function needs a name that no other has");
            return None;
        }
        self.made.graph.functions.push(function);
        Some(name)
    }

    // ------------------------------------------------------------------ steps

    /// Steps one after the other. `None` as ends when nothing comes before.
    fn steps(
        &mut self,
        items: Vec<Item>,
        mut ends: Option<Vec<End>>,
        is_margin: bool,
    ) -> Option<Vec<End>> {
        for item in items {
            self.line = item.line;
            let text = clean(&item.text);
            let text = text.trim_end_matches(':').trim();
            let line = match Parser::new(text).line() {
                Ok(line) => line,
                Err(problem) => {
                    self.wrong(problem);
                    // What is inside may have mistakes as well, but names of
                    // this step are not known, so they are not looked for.
                    continue;
                }
            };
            let first_new = self.made.graph.free_id();
            let id = match line {
                Line::GoTo(name) => {
                    let from = ends.replace(Vec::new()).unwrap_or_default();
                    if from.is_empty() {
                        self.wrong("nothing comes before `go to`");
                    }
                    self.jumps.push((from, name.text().into(), item.line));
                    continue;
                }
                Line::If(condition) => {
                    let id = self.make("branch", "");
                    let worth = self.worth(&condition);
                    self.put(id, "condition", worth);
                    id
                }
                Line::Is(name, value) => match self.assign(&name, &value) {
                    Some(id) => id,
                    None => {
                        ends = self.link_before(ends);
                        self.refuse_inside(&item);
                        continue;
                    }
                },
                Line::Add(name, value, is_minus) => {
                    let Some(id) = self.add_to(&name, &value, is_minus) else {
                        continue;
                    };
                    id
                }
                Line::Only(formula) => match self.step(&formula) {
                    Worth::Node(id, None) if id >= first_new => id,
                    Worth::This => self.make("this", ""),
                    Worth::Bad => continue,
                    Worth::Later(name) => {
                        let similar = self.similar(&name);
                        self.wrong(format!("there is no node named `{name}`{similar}"));
                        continue;
                    }
                    _ => {
                        self.wrong("this does nothing. Use it in a step, or give it a name");
                        continue;
                    }
                },
            };
            ends = self.link_before(ends);
            let known = self.known[&id].clone();
            if known.is_event() {
                if !is_margin {
                    let kind = &known.kind;
                    self.wrong(format!(
                        "`{kind}` begins on its own, so it has to stand at the margin"
                    ));
                }
                self.scopes.last_mut().expect("there is one").around = vec![id];
            } else if known.acts {
                self.link(ends.take(), id);
            } else {
                self.refuse_inside(&item);
                continue;
            }
            ends = Some(self.inside(id, item.inside));
        }
        ends
    }

    fn refuse_inside(&mut self, item: &Item) {
        if let Some(inside) = item.inside.first() {
            self.line = inside.line;
            self.wrong("this stands inside of a value, where no steps can be");
        }
    }

    fn link(&mut self, ends: Option<Vec<End>>, id: NodeId) {
        if ends.as_ref().is_some_and(Vec::is_empty) {
            self.wrong(
                "this is never reached, because every way before it ends or leads somewhere else. \
                 The ways of `sequence` and `together` do not come together again",
            );
        }
        for (from, way) in ends.unwrap_or_default() {
            if let Some(node) = self.made.graph.nodes.get_mut(&from) {
                node.then.insert(way, id);
            }
        }
    }

    /// Steps that stood in a formula come first.
    fn link_before(&mut self, mut ends: Option<Vec<End>>) -> Option<Vec<End>> {
        for id in std::mem::take(&mut self.before) {
            self.link(ends.take(), id);
            ends = Some(vec![(id, THEN.into())]);
        }
        ends
    }

    /// What happens inside of a step. Returns where it goes on after it.
    fn inside(&mut self, id: NodeId, items: Vec<Item>) -> Vec<End> {
        let known = self.known[&id].clone();
        let mut ways: BTreeMap<&str, Vec<Item>> = BTreeMap::new();
        for mut item in items {
            let text = clean(&item.text);
            let is_way = |way: &&String| {
                let start = text.get(..way.len());
                let is_same = start.is_some_and(|start| start.eq_ignore_ascii_case(way));
                let rest = text.get(way.len()..).unwrap_or_default().trim_start();
                is_same && (rest.is_empty() || rest.starts_with(':'))
            };
            match known.flows.iter().find(is_way) {
                Some(way) => {
                    let rest = text[way.len()..]
                        .trim_start()
                        .trim_start_matches(':')
                        .trim();
                    let steps = ways.entry(way).or_default();
                    if !rest.is_empty() {
                        item.text = rest.into();
                        // What stands inside belongs to that step.
                        steps.push(item);
                    } else {
                        steps.append(&mut item.inside);
                    }
                }
                None => match known.flows.first() {
                    Some(first) => ways.entry(first).or_default().push(item),
                    None => {
                        self.line = item.line;
                        let kind = &known.kind;
                        self.wrong(format!("nothing can come inside of `{kind}`"));
                        return Vec::new();
                    }
                },
            }
        }
        let mut found: BTreeMap<&str, Vec<End>> = BTreeMap::new();
        for way in &known.flows {
            let ends = vec![(id, way.clone())];
            let ends = match ways.remove(&**way) {
                None => ends,
                Some(items) => {
                    self.scopes.push(Scope {
                        around: vec![id],
                        ..Scope::default()
                    });
                    let items = with_else(items);
                    let ends = self.steps(items, Some(ends), false).unwrap_or_default();
                    let scope = self.scopes.pop().expect("it was just added");
                    self.past.extend(scope.names);
                    ends
                }
            };
            found.insert(way, ends);
        }
        let mut take = |way: &str| found.remove(way).unwrap_or_default();
        let has = |way: &str| known.flows.iter().any(|one| one == way);
        match () {
            _ if has("done") => take("done"),
            _ if has(THEN) => take(THEN),
            // Both ways come together again.
            _ if has("yes") => [take("yes"), take("no")].concat(),
            _ if has("one") => [take("one"), take("other")].concat(),
            _ => Vec::new(),
        }
    }

    /// `name = value`: into a variable, into a property of an object, or a name
    /// for the value.
    fn assign(&mut self, name: &Name, value: &Formula) -> Option<NodeId> {
        let text = name.text();
        if self.made.graph.variable(text).is_some() {
            let id = self.make(SET, text);
            let worth = self.worth(value);
            self.put(id, "value", worth);
            return Some(id);
        }
        if let Some((object, property)) = text.rsplit_once('.') {
            let kind = format!("set object.{property}");
            let object = self.bare(&Name::Plain(object.into()));
            if self.catalogue.get(&kind).is_some() && !matches!(object, Worth::Later(_)) {
                let id = self.make(&kind, "");
                self.put(id, "object", object);
                let worth = self.worth(value);
                self.put(id, "value", worth);
                return Some(id);
            }
            self.wrong(format!("`{text}` cannot be changed like this"));
            return None;
        }
        let first_new = self.made.graph.free_id();
        let worth = match self.step(value) {
            Worth::Typed(input) => {
                let kind = match &input {
                    Input::Number(_) => "number",
                    Input::Text(_) => "text",
                    Input::Flag(_) => "flag",
                    _ => "place",
                };
                let id = self.make(kind, "");
                match input {
                    Input::Place(x, y, z) => {
                        for (socket, part) in [("x", x), ("y", y), ("z", z)] {
                            let part = Input::Number(part.to_string().parse().unwrap_or_default());
                            self.put(id, socket, Worth::Typed(part));
                        }
                    }
                    input => self.put(id, "value", Worth::Typed(input)),
                }
                Worth::Node(id, None)
            }
            Worth::This => Worth::Node(self.make("this", ""), None),
            Worth::Later(other) => {
                let similar = self.similar(&other);
                self.wrong(format!("there is nothing named `{other}`{similar}"));
                Worth::Bad
            }
            Worth::Nothing => {
                self.wrong(format!(
                    "`{text}` is no variable. List it under `## Variables` to keep something in it"
                ));
                Worth::Bad
            }
            other => other,
        };
        let names = &mut self.scopes.last_mut().expect("there is one").names;
        names.insert(text.into(), worth.clone());
        match worth {
            Worth::Node(id, _) if id >= first_new && !self.known[&id].is_value() => {
                // It is a step already if another one needs it first.
                (!self.before.contains(&id)).then_some(id)
            }
            _ => None,
        }
    }

    fn add_to(&mut self, name: &Name, value: &Formula, is_minus: bool) -> Option<NodeId> {
        let text = name.text();
        let kind = match self.made.graph.variable(text) {
            Some(variable) => variable.kind,
            None => {
                self.wrong(format!(
                    "there is no variable `{text}`. List it under `## Variables`"
                ));
                return None;
            }
        };
        if kind == Kind::Number {
            let id = self.make(CHANGE, text);
            let worth = match (self.worth(value), is_minus) {
                (Worth::Typed(Input::Number(by)), true) => Worth::Typed(Input::Number(-by)),
                (worth, true) => self.minus(worth),
                (worth, false) => worth,
            };
            self.put(id, "by", worth);
            return Some(id);
        }
        let id = self.make(SET, text);
        let get = Worth::Node(self.make(GET, text), None);
        let worth = self.worth(value);
        let whole = self.two(if is_minus { "-" } else { "+" }, get, worth);
        self.put(id, "value", whole);
        Some(id)
    }

    // ----------------------------------------------------------------- values

    fn make(&mut self, kind: &str, of: &str) -> NodeId {
        let node = Node {
            kind: kind.into(),
            of: of.into(),
            ..Node::default()
        };
        let known = self.catalogue.define(&self.made.graph, &node);
        let id = self.made.graph.add(node);
        self.made.lines.insert(id, self.line);
        let known = known.unwrap_or_else(|problem| {
            self.wrong(problem);
            // Something harmless, so that reading can go on.
            self.catalogue
                .get("number")
                .expect("it is always there")
                .clone()
        });
        self.known.insert(id, known);
        id
    }

    /// Puts something into a socket.
    fn put(&mut self, id: NodeId, socket: &str, worth: Worth) {
        let usual = self.known[&id].input(socket).cloned();
        let input = match worth {
            Worth::Typed(Input::Text(text)) => {
                // `Space` is meant as `space`.
                let names = usual.map(|socket| socket.names);
                let same = match names {
                    Some(Names::Choices(all)) => {
                        all.into_iter().find(|one| one.eq_ignore_ascii_case(&text))
                    }
                    _ => None,
                };
                Input::Text(same.unwrap_or(text))
            }
            Worth::Typed(input) => input,
            Worth::This if usual.is_some_and(|socket| socket.usual == Usual::This) => return,
            Worth::This => Input::From(self.make("this", ""), "result".into()),
            Worth::Nothing | Worth::Bad => return,
            Worth::Later(name) => {
                self.later.push((id, socket.into(), name, self.line));
                return;
            }
            Worth::Node(from, output) => match self.output(from, output) {
                Some(output) => Input::From(from, output),
                None => return,
            },
        };
        if let Some(node) = self.made.graph.nodes.get_mut(&id) {
            node.inputs.insert(socket.into(), input);
        }
    }

    /// Which value of a node is meant.
    fn output(&mut self, id: NodeId, output: Option<String>) -> Option<String> {
        if output.is_some() {
            return output;
        }
        let known = self.known[&id].clone();
        match &*known.outputs {
            [only] => Some(only.name.clone()),
            [] => {
                self.wrong(format!("`{}` gives no value", known.kind));
                None
            }
            many => {
                let all: Vec<String> = many.iter().map(|one| format!("`.{}`", one.name)).collect();
                let kind = &known.kind;
                let all = all.join(", ");
                self.wrong(format!(
                    "`{kind}` gives several values. Add which one is meant: {all}"
                ));
                None
            }
        }
    }

    fn kind_of(&self, worth: &Worth) -> Kind {
        match worth {
            Worth::Typed(input) => input.data().map_or(Kind::Any, |data| Kind::of(&data)),
            Worth::This => Kind::Object,
            Worth::Node(id, output) => {
                let known = &self.known[id];
                let output = match output {
                    Some(output) => known.output(output),
                    None => known.outputs.first().filter(|_| known.outputs.len() == 1),
                };
                output.map_or(Kind::Any, |output| output.kind)
            }
            _ => Kind::Any,
        }
    }

    /// A formula that is used in another one. Steps in it come first.
    fn worth(&mut self, formula: &Formula) -> Worth {
        let first_new = self.made.graph.free_id();
        let worth = self.step(formula);
        if let Worth::Node(id, _) = &worth {
            let known = &self.known[id];
            let is_new = *id >= first_new && !self.before.contains(id);
            if is_new && known.acts {
                if known.flows == [THEN] {
                    self.before.push(*id);
                } else {
                    let kind = known.kind.clone();
                    self.wrong(format!("`{kind}` has to be a step of its own"));
                }
            }
        }
        worth
    }

    fn step(&mut self, formula: &Formula) -> Worth {
        match formula {
            Formula::Number(value) => Worth::Typed(Input::Number(*value)),
            Formula::Text(text) => Worth::Typed(Input::Text(text.clone())),
            Formula::Place(parts) => self.place(formula, parts),
            Formula::Name(name) => {
                // Whole lines and values are often only a name.
                self.bare(name)
            }
            Formula::Call(name, arguments) => self.call(name, arguments),
            Formula::Part(of, part) => {
                let of = self.worth(of);
                self.part(of, part)
            }
            Formula::Not(one) => {
                let one = self.worth(one);
                let id = self.make("not", "");
                self.put(id, "a", one);
                Worth::Node(id, None)
            }
            Formula::Minus(one) => {
                let one = self.worth(one);
                self.minus(one)
            }
            Formula::Two(sign, a, b) => {
                let a = self.worth(a);
                let b = self.worth(b);
                self.two(sign, a, b)
            }
        }
    }

    fn minus(&mut self, one: Worth) -> Worth {
        self.two("*", one, Worth::Typed(Input::Number(-1.0)))
    }

    fn two(&mut self, sign: &str, a: Worth, b: Worth) -> Worth {
        if a == Worth::Bad || b == Worth::Bad {
            return Worth::Bad;
        }
        let (of_a, of_b) = (self.kind_of(&a), self.kind_of(&b));
        // Half of a place is half as much of it.
        let is_part = sign == "/" && of_a == Kind::Place;
        let (sign, b) = match (is_part, b) {
            (true, Worth::Typed(Input::Number(by))) if by != 0.0 => {
                ("*", Worth::Typed(Input::Number(1.0 / by)))
            }
            (true, by) => {
                let one = Worth::Typed(Input::Number(1.0));
                ("*", self.two("/", one, by))
            }
            (false, b) => (sign, b),
        };
        let Some((kind, left, right)) = behind(sign, of_a, of_b) else {
            return Worth::Bad;
        };
        let id = self.make(kind, "");
        self.put(id, left, a);
        self.put(id, right, b);
        Worth::Node(id, None)
    }

    fn place(&mut self, whole: &Formula, parts: &[Formula]) -> Worth {
        if let Some(input) = typed(whole) {
            return Worth::Typed(input);
        }
        if !(2..=3).contains(&parts.len()) {
            self.wrong("a place has three numbers: `[x, y, z]`. Make lists with `list(…)`");
            return Worth::Bad;
        }
        let id = self.make("place", "");
        for (socket, part) in ["x", "y", "z"].into_iter().zip(parts) {
            let part = self.worth(part);
            self.put(id, socket, part);
        }
        Worth::Node(id, None)
    }

    /// A value that stands behind a dot.
    fn part(&mut self, of: Worth, part: &str) -> Worth {
        if of == Worth::Bad {
            return Worth::Bad;
        }
        if let Worth::Later(name) = of {
            return Worth::Later(format!("{name}.{part}"));
        }
        if let Worth::Node(id, None) = &of {
            let outputs = &self.known[id].outputs;
            let is_it = |one: &&super::super::Socket| {
                one.name == part || one.label.eq_ignore_ascii_case(part)
            };
            if let Some(output) = outputs.iter().find(is_it) {
                return Worth::Node(*id, Some(output.name.clone()));
            }
            if outputs.len() > 1 {
                self.output(*id, None);
                return Worth::Bad;
            }
        }
        let kind = self.kind_of(&of);
        let property = format!("object.{part}");
        if matches!(kind, Kind::Object | Kind::Any) && self.catalogue.get(&property).is_some() {
            let id = self.make(&property, "");
            self.put(id, "object", of);
            return Worth::Node(id, None);
        }
        let is_letter = matches!(part, "x" | "y" | "z");
        if is_letter && matches!(kind, Kind::Place | Kind::Object | Kind::Any) {
            let from = match &of {
                Worth::Node(id, output) => {
                    let output = self.output(*id, output.clone()).unwrap_or_default();
                    Some((*id, output))
                }
                _ => None,
            };
            let old = from.as_ref().and_then(|from| self.split.get(from));
            let id = match old {
                Some(id) => *id,
                None => {
                    let id = self.make("split place", "");
                    self.put(id, "place", of);
                    if let Some(from) = from {
                        self.split.insert(from, id);
                    }
                    id
                }
            };
            return Worth::Node(id, Some(part.into()));
        }
        if matches!(kind, Kind::Table | Kind::Any) {
            let id = self.make("field", "");
            self.put(id, "table", of);
            self.put(id, "name", Worth::Typed(Input::Text(part.into())));
            return Worth::Node(id, None);
        }
        self.wrong(format!("a {} has no part named `{part}`", kind.name()));
        Worth::Bad
    }

    /// Something that has this name here, from the innermost block outwards.
    fn named(&self, name: &str) -> Option<Worth> {
        for scope in self.scopes.iter().rev() {
            if let Some(worth) = scope.names.get(name) {
                return Some(worth.clone());
            }
            for id in scope.around.iter().rev() {
                if self.known[id].output(name).is_some() {
                    return Some(Worth::Node(*id, Some(name.into())));
                }
            }
        }
        None
    }

    fn variable_named(&mut self, name: &str) -> Option<Worth> {
        self.made.graph.variable(name)?;
        Some(Worth::Node(self.make(GET, name), None))
    }

    /// A name without brackets.
    fn bare(&mut self, name: &Name) -> Worth {
        let text = name.text();
        if let Name::Plain(text) = name {
            match &**text {
                "true" => return Worth::Typed(Input::Flag(true)),
                "false" => return Worth::Typed(Input::Flag(false)),
                "nothing" | "nil" | "null" => return Worth::Nothing,
                "this" => return Worth::This,
                _ => {}
            }
        }
        if let Some(found) = self.named(text).or_else(|| self.variable_named(text)) {
            return found;
        }
        if let Some(found) = self.past.get(text) {
            return found.clone();
        }
        if let Some(found) = self.node_of(name) {
            return Worth::Node(found, None);
        }
        // `other.position.x` is read as one name.
        if let Some((of, part)) = text.rsplit_once('.') {
            let of = self.bare(&Name::Plain(of.into()));
            return self.part(of, part);
        }
        Worth::Later(text.into())
    }

    /// A new node, by the name of its kind or by its title.
    fn node_of(&mut self, name: &Name) -> Option<NodeId> {
        let text = name.text();
        if self.catalogue.get(text).is_some() {
            return Some(self.make(text, ""));
        }
        if text == GIVE_BACK {
            let around = self.scopes.iter().rev().flat_map(|scope| &scope.around);
            let around = around.map(|id| &self.made.graph.nodes[id]);
            let function = around.into_iter().find(|node| node.kind == FUNCTION);
            let Some(of) = function.map(|node| node.of.clone()) else {
                self.wrong("only a function can give something back");
                return Some(self.make("number", ""));
            };
            return Some(self.make(GIVE_BACK, &of));
        }
        if let Name::Plain(text) = name {
            let abouts = ["give back from", GET, SET, CHANGE, CALL, FUNCTION];
            for about in abouts {
                let of = text
                    .strip_prefix(about)
                    .and_then(|rest| rest.strip_prefix(' '));
                if let Some(of) = of {
                    let kind = if about == abouts[0] { GIVE_BACK } else { about };
                    let is_there = match is_about_variable(kind) {
                        true => self.made.graph.variable(of).is_some(),
                        false => self.made.graph.function(of).is_some(),
                    };
                    // A function without anything can be begun without a list.
                    if !is_there && kind == FUNCTION {
                        self.made.graph.functions.push(Function {
                            name: of.into(),
                            ..Function::default()
                        });
                    } else if !is_there && is_about_function(kind) {
                        self.wrong(format!(
                            "there is no function `{of}`. List it under `## Functions`"
                        ));
                        return Some(self.make("number", ""));
                    }
                    return Some(self.make(kind, of));
                }
            }
        }
        if self.made.graph.function(text).is_some() {
            return Some(self.make(CALL, text));
        }
        let mut titled = self.catalogue.iter();
        let titled = titled.find(|one| one.title.eq_ignore_ascii_case(text));
        let kind = titled.map(|one| one.kind.clone());
        kind.map(|kind| self.make(&kind, ""))
    }

    fn call(&mut self, name: &Name, arguments: &[Argument]) -> Worth {
        let text = name.text();
        let mut object = None;
        let id = match self.node_of(name) {
            Some(id) => id,
            None => {
                // `other:destroy()`
                let method = text.rsplit_once(':').or_else(|| text.rsplit_once('.'));
                let kind = method.and_then(|(of, method)| {
                    let kinds = [format!("object:{method}"), format!("object.{method}")];
                    let kinds = kinds.into_iter();
                    let kind = kinds.chain([method.to_string()]);
                    let mut kind = kind.filter(|kind| {
                        let known = self.catalogue.get(kind);
                        known.is_some_and(|known| known.input("object").is_some())
                    });
                    Some((of.to_string(), kind.next()?))
                });
                let Some((of, kind)) = kind else {
                    let similar = self.similar(text);
                    self.wrong(format!("there is no node `{text}`{similar}"));
                    return Worth::Bad;
                };
                object = match self.bare(&Name::Plain(of)) {
                    Worth::Later(of) => {
                        self.wrong(format!("there is nothing named `{of}`"));
                        return Worth::Bad;
                    }
                    found => Some(found),
                };
                self.make(&kind, "")
            }
        };
        let known = self.known[&id].clone();
        let is_method = object.is_some();
        if let Some(object) = object {
            self.put(id, "object", object);
        }
        let mut given = BTreeSet::new();
        let free: Vec<String> = known
            .inputs
            .iter()
            .map(|socket| socket.name.clone())
            .filter(|name| !is_method || name != "object")
            .collect();
        for (index, argument) in arguments.iter().enumerate() {
            let socket = match &argument.name {
                None => free.get(index).cloned(),
                Some(name) => {
                    let mut sockets = known.inputs.iter();
                    let is_it = |one: &&super::super::Socket| {
                        one.name.eq_ignore_ascii_case(name) || one.label.eq_ignore_ascii_case(name)
                    };
                    sockets.find(is_it).map(|one| one.name.clone())
                }
            };
            let Some(socket) = socket else {
                let all: Vec<&str> = known.inputs.iter().map(|one| &*one.name).collect();
                let all = match all.is_empty() {
                    true => "it takes nothing".into(),
                    false => format!("it takes: {}", all.join(", ")),
                };
                let kind = &known.kind;
                self.wrong(match &argument.name {
                    Some(name) => format!("`{kind}` has no `{name}`, {all}"),
                    None => format!("`{kind}` was given too much, {all}"),
                });
                continue;
            };
            if !given.insert(socket.clone()) {
                self.wrong(format!("`{socket}` is given twice"));
            }
            let worth = self.worth(&argument.value);
            self.put(id, &socket, worth);
        }
        Worth::Node(id, None)
    }

    /// Nodes that may be meant.
    fn similar(&self, name: &str) -> String {
        let lower = name.to_lowercase();
        let words: Vec<&str> = lower
            .split(|letter: char| !letter.is_alphanumeric())
            .filter(|word| word.len() > 2 && !matches!(*word, "object" | "set" | "get"))
            .collect();
        let mut found: Vec<(usize, &str)> = Vec::new();
        for one in self.catalogue.iter() {
            let (kind, title) = (one.kind.to_lowercase(), one.title.to_lowercase());
            let count = words
                .iter()
                .filter(|word| kind.contains(**word) || title.contains(**word));
            let count = count.count();
            if count > 0 {
                found.push((words.len() - count, &one.kind));
            }
        }
        found.sort_by_key(|(missing, kind)| (*missing, kind.len()));
        let found: Vec<String> = found
            .iter()
            .take(4)
            .map(|(_, kind)| format!("`{kind}`"))
            .collect();
        match &*found {
            [] => String::new(),
            [only] => format!(". Is {only} meant?"),
            _ => format!(". Is one of these meant: {}?", found.join(", ")),
        }
    }

    // ------------------------------------------------------------------ names

    /// Names that were used before the line that gives them.
    fn connect_later(&mut self) {
        let scope = std::mem::take(&mut self.scopes[0]);
        self.past.extend(scope.names);
        for (id, socket, name, line) in std::mem::take(&mut self.later) {
            self.line = line;
            let found = match (self.past.get(&name), name.rsplit_once('.')) {
                (Some(found), _) => Some(found.clone()),
                (None, Some((of, part))) => {
                    let of = self.past.get(of).cloned();
                    of.map(|of| self.part(of, part))
                }
                (None, None) => None,
            };
            match found {
                Some(found) => self.put(id, &socket, found),
                None => {
                    let similar = self.similar(&name);
                    self.wrong(format!(
                        "there is no variable, value or node named `{name}`{similar}"
                    ));
                }
            }
        }
        for (ends, name, line) in std::mem::take(&mut self.jumps) {
            self.line = line;
            match self.past.get(&name) {
                Some(Worth::Node(id, _)) if self.known[id].acts => {
                    let id = *id;
                    self.link(Some(ends), id);
                }
                _ => self.wrong(format!(
                    "there is no step named `{name}`. Give it one: `{name} = …`"
                )),
            }
        }
    }
}

/// What can be typed into a socket as it is.
fn typed(formula: &Formula) -> Option<Input> {
    Some(match formula {
        Formula::Number(value) => Input::Number(*value),
        Formula::Text(text) => Input::Text(text.clone()),
        Formula::Name(Name::Plain(text)) if text == "true" => Input::Flag(true),
        Formula::Name(Name::Plain(text)) if text == "false" => Input::Flag(false),
        Formula::Place(parts) if (2..=3).contains(&parts.len()) => {
            let part = |index: usize| match parts.get(index) {
                None => Some(0.0),
                Some(Formula::Number(value)) => Some(*value as f32),
                Some(_) => None,
            };
            Input::Place(part(0)?, part(1)?, part(2)?)
        }
        _ => return None,
    })
}

/// Also by the names that other languages have for them.
fn kind_named(name: &str) -> Option<Kind> {
    let name = name.trim().trim_matches('`').to_lowercase();
    Kind::from_name(&name).or_else(|| {
        Some(match &*name {
            "bool" | "boolean" | "flag" | "yes/no" => Kind::Flag,
            "string" => Kind::Text,
            "float" | "int" | "integer" => Kind::Number,
            "vector" | "position" | "direction" => Kind::Place,
            "entity" => Kind::Object,
            "any" => Kind::Any,
            _ => return None,
        })
    })
}

/// Puts `else` into the `if` in front of it.
fn with_else(items: Vec<Item>) -> Vec<Item> {
    fn is_if(item: &Item) -> bool {
        let text = clean(&item.text).to_lowercase();
        ["if ", "if(", "branch"]
            .iter()
            .any(|begin| text.starts_with(begin))
    }
    /// The last `if` of a chain with `else if`.
    fn innermost(item: &mut Item) -> &mut Item {
        let goes_on = item.inside.last().is_some_and(|last| {
            last.text == ELSE && last.inside.len() == 1 && is_if(&last.inside[0])
        });
        match goes_on {
            true => innermost(&mut item.inside.last_mut().expect("it was seen").inside[0]),
            false => item,
        }
    }
    const ELSE: &str = "no:";
    let mut all: Vec<Item> = Vec::new();
    for mut item in items {
        let text = clean(&item.text);
        let text = text.trim_end_matches(':').trim().to_lowercase();
        let is_else = text == "else" || text == "otherwise";
        let is_else_if = text.starts_with("else if ");
        match all.last_mut().filter(|before| is_if(before)) {
            Some(before) if is_else => {
                item.text = ELSE.into();
                innermost(before).inside.push(item);
            }
            Some(before) if is_else_if => {
                let at = item.text.to_lowercase().find("if ").unwrap_or_default();
                item.text = item.text[at..].into();
                innermost(before).inside.push(Item {
                    line: item.line,
                    text: ELSE.into(),
                    inside: vec![item],
                });
            }
            _ => all.push(item),
        }
    }
    all
}
