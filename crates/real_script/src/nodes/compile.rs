//! Finds mistakes in a graph, and turns it into lists of steps that run fast.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::builtin::{Event, Op};
use super::catalogue::{is_about_function, Catalogue, Definition, Usual, CALL, FUNCTION};
use super::graph::{Graph, Input, NodeId};
use super::kind::Kind;
use crate::data::Data;
use crate::snake_case;

/// Values that need each other further than this are taken for a mistake.
const MAX_DEPTH: usize = 400;

#[derive(Debug, Clone, PartialEq)]
pub struct Mistake {
    pub node: NodeId,
    /// The value socket it is about.
    pub socket: Option<String>,
    pub text: String,
    /// The node cannot do its work. The others are only hints.
    pub is_serious: bool,
}

/// The name of a message or function, as all languages write it.
pub fn message_name(name: &str) -> String {
    snake_case(&name.trim().replace([' ', '-'], "_"))
}

type Definitions = BTreeMap<NodeId, Arc<Definition>>;

pub fn definitions(graph: &Graph, catalogue: &Catalogue) -> Definitions {
    let nodes = graph.nodes.iter();
    nodes
        .filter_map(|(id, node)| Some((*id, catalogue.define(graph, node).ok()?)))
        .collect()
}

/// What is wrong with a graph, by node.
pub fn mistakes(graph: &Graph, catalogue: &Catalogue) -> Vec<Mistake> {
    let known = definitions(graph, catalogue);
    let mut found = Vec::new();
    let mut add = |node, socket: Option<&str>, text: String, is_serious| {
        found.push(Mistake {
            node,
            socket: socket.map(String::from),
            text,
            is_serious,
        });
    };
    let led_to: BTreeSet<NodeId> = graph
        .nodes
        .values()
        .flat_map(|node| node.then.values().copied())
        .collect();
    let mut functions = BTreeSet::new();
    for (&id, node) in &graph.nodes {
        let definition = match catalogue.define(graph, node) {
            Ok(definition) => definition,
            Err(problem) => {
                add(id, None, problem, true);
                continue;
            }
        };
        if node.kind == FUNCTION && !functions.insert(&node.of) {
            let text = format!("`{}` already begins somewhere else", node.of);
            add(id, None, text, true);
        }
        for (name, next) in &node.then {
            if !definition.flows.contains(name) {
                add(id, None, format!("it has no way on named `{name}`"), true);
            } else if !known.get(next).is_some_and(|next| next.acts) {
                let text = format!("the wire of `{name}` leads nowhere");
                add(id, None, text, true);
            }
        }
        for (name, input) in &node.inputs {
            let Some(socket) = definition.input(name) else {
                add(id, None, format!("it has no socket named `{name}`"), true);
                continue;
            };
            match input {
                Input::From(from, output) => {
                    let from = known.get(from).and_then(|from| from.output(output));
                    match from {
                        None => {
                            let text = format!("{}: its wire comes from nowhere", socket.label);
                            add(id, Some(name), text, true);
                        }
                        Some(from) if !from.kind.fits(socket.kind) => {
                            let (have, want) = (from.kind.name(), socket.kind.name());
                            let text = format!("{}: this needs {want}, not {have}", socket.label);
                            add(id, Some(name), text, true);
                        }
                        Some(_) if matches!(definition.op, Op::Event(Event::Message)) => {
                            let text = "the name of a message has to be typed in".into();
                            add(id, Some(name), text, true);
                        }
                        Some(_) => {}
                    }
                }
                typed => {
                    let kind = typed.data().map_or(Kind::Any, |data| Kind::of(&data));
                    if !kind.fits(socket.kind) {
                        let text = format!("{}: this needs {}", socket.label, socket.kind.name());
                        add(id, Some(name), text, true);
                    }
                }
            }
        }
        for socket in &definition.inputs {
            let given = node.inputs.get(&socket.name);
            let is_empty = matches!(given, Some(Input::Text(text)) if text.is_empty());
            if socket.usual == Usual::Missing && (given.is_none() || is_empty) {
                let text = format!("{} is missing", socket.label);
                add(id, Some(&socket.name), text, true);
            }
        }
        if definition.acts && !led_to.contains(&id) {
            let text = "Nothing leads here, so it never happens".into();
            add(id, None, text, false);
        }
        if node.kind == CALL {
            let begins = |other: &super::Node| other.kind == FUNCTION && other.of == node.of;
            if !graph.nodes.values().any(begins) {
                let text = format!("`{}` has no node where it begins", node.of);
                add(id, None, text, true);
            }
        }
    }
    for id in in_circles(graph, &known) {
        let text = "its value needs itself. Keep it in a variable instead".into();
        add(id, None, text, true);
    }
    found
}

/// Value nodes that need their own result, or too long a chain of others.
fn in_circles(graph: &Graph, known: &Definitions) -> Vec<NodeId> {
    /// How deep the values below a node are. `None` while looking.
    fn depth(
        id: NodeId,
        graph: &Graph,
        known: &Definitions,
        done: &mut BTreeMap<NodeId, Option<usize>>,
        bad: &mut Vec<NodeId>,
        above: usize,
    ) -> usize {
        match done.get(&id) {
            Some(Some(depth)) => return *depth,
            Some(None) => {
                bad.push(id);
                return 0;
            }
            None => {}
        }
        if above > MAX_DEPTH {
            bad.push(id);
            return 0;
        }
        done.insert(id, None);
        let mut deepest = 0;
        for input in graph.nodes[&id].inputs.values() {
            if let Input::From(from, _) = input {
                if known.get(from).is_some_and(|from| from.is_value()) {
                    deepest = deepest.max(depth(*from, graph, known, done, bad, above + 1));
                }
            }
        }
        done.insert(id, Some(deepest + 1));
        if deepest + 1 > MAX_DEPTH {
            bad.push(id);
        }
        deepest + 1
    }
    let (mut done, mut bad) = (BTreeMap::new(), Vec::new());
    for (id, definition) in known {
        if definition.is_value() {
            depth(*id, graph, known, &mut done, &mut bad, 0);
        }
    }
    bad.sort_unstable();
    bad.dedup();
    bad
}

/// Where a step gets a value from.
#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Constant(Data),
    This,
    /// Calculated when it is needed: a step of the same routine, and which of
    /// its values.
    Value(usize, usize),
    /// What a step of the same routine left in this place.
    Left(usize),
    /// What a step of another routine left for all.
    Shared(usize),
}

pub struct Step {
    pub node: NodeId,
    pub definition: Arc<Definition>,
    pub inputs: Vec<Source>,
    /// Where its values are in the routine, and in the instance if another
    /// routine needs them.
    pub out: usize,
    pub shares: Option<usize>,
    /// By the order of the definition's flows.
    pub next: Vec<Option<usize>>,
    /// Its place in what the instance remembers for nodes.
    pub memory: usize,
    /// The variable or function it is about.
    pub about: usize,
    /// It cannot work, and why.
    pub broken: Option<String>,
}

/// Everything that follows from one event or function.
#[derive(Default)]
pub struct Routine {
    pub steps: Vec<Step>,
    /// How many values its steps leave.
    pub places: usize,
}

impl Routine {
    pub fn step_of(&self, node: NodeId) -> Option<usize> {
        self.steps.iter().position(|step| step.node == node)
    }
}

pub struct Program {
    pub graph: Graph,
    pub routines: Vec<Routine>,
    /// The routines that events begin.
    pub events: Vec<(Event, usize)>,
    /// The same for those with a name: messages, engine events and functions.
    pub names: Vec<(String, usize)>,
    /// By the order of the graph's functions.
    pub functions: Vec<Option<usize>>,
    pub shared: usize,
    pub memory: Vec<NodeId>,
}

impl Program {
    pub fn new(graph: Graph, catalogue: &Catalogue) -> Self {
        let known = definitions(&graph, catalogue);
        let mut broken: BTreeMap<NodeId, String> = BTreeMap::new();
        for mistake in mistakes(&graph, catalogue) {
            if mistake.is_serious {
                broken.entry(mistake.node).or_insert(mistake.text);
            }
        }
        let begins: Vec<NodeId> = known
            .iter()
            .filter(|(_, definition)| definition.is_event())
            .map(|(id, _)| *id)
            .collect();
        let flows: Vec<BTreeSet<NodeId>> = begins
            .iter()
            .map(|id| following(&graph, &known, *id))
            .collect();

        // What is needed outside of where it happens.
        let mut shared: BTreeMap<NodeId, usize> = BTreeMap::new();
        let mut places = 0;
        for flow in &flows {
            for needed in values_for(&graph, &known, flow).1 {
                shared.entry(needed).or_insert_with(|| {
                    places += known[&needed].outputs.len();
                    places - known[&needed].outputs.len()
                });
            }
        }
        let mut program = Self {
            routines: Vec::new(),
            events: Vec::new(),
            names: Vec::new(),
            functions: vec![None; graph.functions.len()],
            shared: places,
            memory: graph.nodes.keys().copied().collect(),
            graph,
        };
        for (id, flow) in begins.into_iter().zip(&flows) {
            let index = program.routines.len();
            let routine = program.routine(id, flow, &known, &shared, &broken);
            program.routines.push(routine);
            let node = &program.graph.nodes[&id];
            match known[&id].op {
                Op::Event(Event::Named(name)) => program.names.push((name.into(), index)),
                Op::Event(Event::Message) => {
                    if let Some(Input::Text(name)) = node.inputs.get("message") {
                        program.names.push((message_name(name), index));
                    }
                }
                Op::Event(event) => program.events.push((event, index)),
                _ => {
                    program.names.push((message_name(&node.of), index));
                    let mut functions = program.graph.functions.iter();
                    if let Some(about) = functions.position(|one| one.name == node.of) {
                        program.functions[about].get_or_insert(index);
                    }
                }
            }
        }
        program
    }

    fn routine(
        &self,
        begin: NodeId,
        flow: &BTreeSet<NodeId>,
        known: &Definitions,
        shared: &BTreeMap<NodeId, usize>,
        broken: &BTreeMap<NodeId, String>,
    ) -> Routine {
        let graph = &self.graph;
        // The beginning is always step 0.
        let mut ids = vec![begin];
        ids.extend(flow.iter().copied().filter(|id| *id != begin));
        ids.extend(values_for(graph, known, flow).0);
        let index: BTreeMap<NodeId, usize> = ids.iter().copied().zip(0..).collect();
        let mut out = Vec::new();
        let mut places = 0;
        for id in &ids {
            out.push(places);
            places += known
                .get(id)
                .map_or(0, |definition| definition.outputs.len());
        }
        let steps = ids.iter().filter_map(|&id| {
            let (node, definition) = (&graph.nodes[&id], known.get(&id)?);
            let inputs = definition.inputs.iter().map(|socket| {
                let Some(Input::From(from, output)) = node.inputs.get(&socket.name) else {
                    let typed = socket.typed(node).and_then(|typed| typed.data());
                    return match (typed, &socket.usual) {
                        (Some(data), _) => Source::Constant(data),
                        (None, Usual::This) => Source::This,
                        (None, _) => Source::Constant(Data::Nil),
                    };
                };
                let outputs = known.get(from).map(|from| (from, &from.outputs));
                let found = outputs.and_then(|(definition, outputs)| {
                    let place = outputs.iter().position(|one| one.name == *output)?;
                    Some((definition.is_value(), place))
                });
                match (found, index.get(from), shared.get(from)) {
                    (Some((true, place)), Some(step), _) => Source::Value(*step, place),
                    (Some((false, place)), Some(step), _) => Source::Left(out[*step] + place),
                    (Some((false, place)), None, Some(first)) => Source::Shared(first + place),
                    _ => Source::Constant(Data::Nil),
                }
            });
            let flows = definition.flows.iter();
            let next = flows.map(|name| index.get(node.then.get(name)?).copied());
            let about = match is_about_function(&node.kind) {
                true => graph.functions.iter().position(|one| one.name == node.of),
                false => graph.variables.iter().position(|one| one.name == node.of),
            };
            Some(Step {
                node: id,
                definition: definition.clone(),
                inputs: inputs.collect(),
                out: out[index[&id]],
                shares: shared.get(&id).copied(),
                next: next.collect(),
                memory: self.memory.binary_search(&id).unwrap_or_default(),
                about: about.unwrap_or_default(),
                broken: broken.get(&id).cloned(),
            })
        });
        Routine {
            steps: steps.collect(),
            places,
        }
    }
}

/// The nodes that white wires lead to from a beginning, itself included.
pub(super) fn following(graph: &Graph, known: &Definitions, begin: NodeId) -> BTreeSet<NodeId> {
    let mut found = BTreeSet::from([begin]);
    let mut open = vec![begin];
    while let Some(id) = open.pop() {
        for next in graph.nodes[&id].then.values() {
            let acts = known.get(next).is_some_and(|next| next.acts);
            if acts && found.insert(*next) {
                open.push(*next);
            }
        }
    }
    found
}

/// The value nodes that these need, and what they need of steps elsewhere.
fn values_for(
    graph: &Graph,
    known: &Definitions,
    flow: &BTreeSet<NodeId>,
) -> (BTreeSet<NodeId>, BTreeSet<NodeId>) {
    let (mut values, mut elsewhere) = (BTreeSet::new(), BTreeSet::new());
    let mut open: Vec<NodeId> = flow.iter().copied().collect();
    while let Some(id) = open.pop() {
        for input in graph.nodes[&id].inputs.values() {
            let Input::From(from, _) = input else {
                continue;
            };
            match known.get(from) {
                Some(definition) if definition.is_value() => {
                    if values.insert(*from) {
                        open.push(*from);
                    }
                }
                Some(_) if !flow.contains(from) => {
                    elsewhere.insert(*from);
                }
                _ => {}
            }
        }
    }
    (values, elsewhere)
}
