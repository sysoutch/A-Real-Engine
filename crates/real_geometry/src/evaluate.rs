//! Works a graph out, but only what is not known yet.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use crate::catalogue::{Catalogue, Definition, Usual, GET, RESULT};
use crate::check::{in_circle, look_at, only_one, varying_in, Mistake};
use crate::field::Field;
use crate::graph::{Graph, Input, Node, NodeId};
use crate::nodes::{With, Works};
use crate::shape::Shape;
use crate::simple::{most, simpler};
use crate::value::{Property, Value};

/// What an object of a scene gives to the variables, by their names. Names
/// that the graph does not have, and values of another kind, are left out: the
/// graph may have changed since the scene was saved.
pub type Settings = BTreeMap<String, Property>;

/// Says where a value comes from: the same key always means the same value.
type Key = u128;

/// Why a node could not do its work, and the socket it is about.
type Failure = (Option<String>, String);

/// So many bytes are kept if nobody says otherwise.
const USUAL_BYTES: usize = 64 << 20;

struct Entry {
    values: Arc<Vec<Value>>,
    bytes: usize,
    /// In which round it was needed last.
    used: u64,
}

/// Remembers what nodes made. One cache can serve many objects and graphs:
/// what they have in common is made once.
pub struct Cache {
    entries: HashMap<Key, Entry>,
    bytes: usize,
    most_bytes: usize,
    round: u64,
}

impl Default for Cache {
    fn default() -> Self {
        Self::with_bytes(USUAL_BYTES)
    }
}

/// What came out of every node that was needed.
#[derive(Debug, Default)]
pub struct Evaluated {
    values: BTreeMap<NodeId, Arc<Vec<Value>>>,
    /// The nodes that had to do their work, because the cache did not know
    /// what they give.
    pub made: Vec<NodeId>,
}

impl Evaluated {
    /// What a node gives, in the order of its outputs. For `result` that is
    /// the finished shape.
    pub fn values(&self, node: NodeId) -> Option<&[Value]> {
        self.values.get(&node).map(|values| values.as_slice())
    }
}

/// Two hashes together are too long to be the same by chance.
fn key_of(part: impl Fn(&mut DefaultHasher)) -> Key {
    let half = |start: u8| {
        let mut hasher = DefaultHasher::new();
        start.hash(&mut hasher);
        part(&mut hasher);
        hasher.finish() as Key
    };
    half(0) << 64 | half(1)
}

/// A value on its way into a node, with what tells it apart from others.
struct Given {
    value: Value,
    /// Which node made it, and the number of its output.
    from: Option<(Key, usize)>,
}

impl Given {
    fn hash(&self, hasher: &mut DefaultHasher) {
        // Small values speak for themselves. So nothing after them is made
        // again if another way led to the same number.
        if !self.value.hash_small(hasher) {
            self.from.hash(hasher);
        }
    }
}

impl Cache {
    /// Keeps about this much at most.
    pub fn with_bytes(most_bytes: usize) -> Self {
        Self {
            entries: HashMap::new(),
            bytes: 0,
            most_bytes,
            round: 0,
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.bytes = 0;
    }

    /// How much it holds, in bytes.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// The finished model: what goes into the node `result`.
    pub fn build(
        &mut self,
        graph: &Graph,
        settings: &Settings,
    ) -> Result<Arc<Shape>, Vec<Mistake>> {
        let last = result_of(graph)?;
        let evaluated = self.evaluate(graph, settings, last)?;
        Ok(finished(&evaluated, last))
    }

    /// The same model with fewer sides on what is round, for the low-poly look.
    /// `None` if it would be no other one.
    pub fn build_simple(&mut self, graph: &Graph, settings: &Settings) -> Option<Arc<Shape>> {
        let last = result_of(graph).ok()?;
        let simpler = simpler(graph, &graph.order(last).ok()?);
        if simpler.is_empty() {
            return None;
        }
        let evaluated = self.evaluate_with(graph, settings, last, &simpler).ok()?;
        Some(finished(&evaluated, last))
    }

    /// Works out a node and everything it needs. Mistakes elsewhere in the
    /// graph do not matter.
    pub fn evaluate(
        &mut self,
        graph: &Graph,
        settings: &Settings,
        last: NodeId,
    ) -> Result<Evaluated, Vec<Mistake>> {
        self.evaluate_with(graph, settings, last, &BTreeSet::new())
    }
    /// Those among `simpler` get less round.
    fn evaluate_with(
        &mut self,
        graph: &Graph,
        settings: &Settings,
        last: NodeId,
        simpler: &BTreeSet<NodeId>,
    ) -> Result<Evaluated, Vec<Mistake>> {
        let order = graph
            .order(last)
            .map_err(|circle| vec![in_circle(graph, &circle)])?;
        if order.is_empty() {
            let text = format!("there is no node with the number {last}");
            return Err(vec![Mistake::serious(last, None, text)]);
        }
        let mut found = Vec::new();
        let varying = varying_in(graph, &order);
        for id in &order {
            look_at(graph, &varying, *id, &graph.nodes[id], &mut found);
        }
        if !found.is_empty() {
            return Err(found);
        }
        self.round += 1;
        let mut done = Evaluated::default();
        let mut keys = BTreeMap::new();
        for id in order {
            let node = &graph.nodes[&id];
            let (key, values) = self
                .one(
                    graph,
                    settings,
                    node,
                    &mut done,
                    &keys,
                    (id, simpler.contains(&id)),
                )
                .map_err(|(socket, text)| vec![Mistake::serious(id, socket.as_deref(), text)])?;
            keys.insert(id, key);
            done.values.insert(id, values);
        }
        self.forget();
        Ok(done)
    }

    fn one(
        &mut self,
        graph: &Graph,
        settings: &Settings,
        node: &Node,
        done: &mut Evaluated,
        keys: &BTreeMap<NodeId, Key>,
        (id, is_simpler): (NodeId, bool),
    ) -> Result<(Key, Arc<Vec<Value>>), Failure> {
        let catalogue = Catalogue::get();
        let whole = |text| (None, text);
        if node.kind == GET {
            let variable = graph.variable(&node.of).expect("it was just checked");
            let own = settings.get(&node.of);
            let own = own.filter(|own| own.kind() == variable.kind);
            let usual = Property::usual_of(variable.kind);
            let property = own.or(variable.usual.as_ref()).or(usual.as_ref());
            let value = property.expect("it was just checked").value();
            if !value.is_finite() {
                return Err(whole(format!("`{}` is not a number", node.of)));
            }
            let key = key_of(|hasher| {
                value.hash_small(hasher);
            });
            return Ok((key, Arc::new(vec![value])));
        }
        let definition = catalogue.define(graph, node).map_err(whole)?;
        let mut given = gather(graph, &definition, node, done, keys)?;
        if is_simpler {
            less_round(&definition, &mut given);
        }
        let key = key_of(|hasher| {
            definition.kind.hash(hasher);
            for given in &given {
                given.is_some().hash(hasher);
                if let Some(given) = given {
                    given.hash(hasher);
                }
            }
        });
        if let Some(known) = self.entries.get_mut(&key) {
            known.used = self.round;
            return Ok((key, known.values.clone()));
        }
        let values = given.into_iter().map(|given| Some(given?.value));
        let values = run(&definition, values.collect()).map_err(whole)?;
        if !values.iter().all(Value::is_finite) {
            let text = "what comes out is too large, or not a number any more".into();
            return Err(whole(text));
        }
        done.made.push(id);
        let values = Arc::new(values);
        let bytes = values.iter().map(Value::bytes).sum();
        self.bytes += bytes;
        self.entries.insert(
            key,
            Entry {
                values: values.clone(),
                bytes,
                used: self.round,
            },
        );
        Ok((key, values))
    }

    /// Lets go of what was not needed for the longest time, until the rest is
    /// small enough.
    fn forget(&mut self) {
        if self.bytes <= self.most_bytes {
            return;
        }
        let entries = self.entries.iter();
        let mut old: Vec<(u64, Key)> = entries.map(|(key, entry)| (entry.used, *key)).collect();
        old.sort_unstable();
        for (_, key) in old {
            if self.bytes <= self.most_bytes {
                break;
            }
            if let Some(entry) = self.entries.remove(&key) {
                self.bytes -= entry.bytes;
            }
        }
    }
}

/// The one node that the finished model goes into.
fn result_of(graph: &Graph) -> Result<NodeId, Vec<Mistake>> {
    let results = graph.nodes.iter().filter(|(_, node)| node.kind == RESULT);
    let results: Vec<NodeId> = results.map(|(id, _)| *id).collect();
    match results[..] {
        [last] => Ok(last),
        [] => {
            let text = "the graph has no node `result`, so nothing comes out of it".into();
            Err(vec![Mistake::serious(0, None, text)])
        }
        [_, other, ..] => {
            let text = "there is another result already, and a graph has only one".into();
            Err(vec![Mistake::serious(other, None, text)])
        }
    }
}

fn finished(evaluated: &Evaluated, last: NodeId) -> Arc<Shape> {
    match evaluated.values(last) {
        Some([Value::Shape(shape)]) => shape.clone(),
        _ => unreachable!("`result` only takes shapes"),
    }
}

/// Lets a node do its work, or gives the rule for it if it has to be done for
/// each place.
fn run(definition: &Arc<Definition>, values: Vec<Option<Value>>) -> Result<Vec<Value>, String> {
    let is_each = |value: &Option<Value>| matches!(value, Some(Value::Field(_)));
    let for_each = match definition.works {
        Works::Once | Works::Source => false,
        Works::Each => values.iter().any(is_each),
        // The condition is the first one.
        Works::Choice => values.first().is_some_and(is_each),
    };
    match for_each {
        true => Field::calculated(definition, values),
        false => (definition.op)(&With::new(definition, values)),
    }
}

/// Takes sides away from what makes a shape round.
fn less_round(definition: &Definition, given: &mut [Option<Given>]) {
    for (socket, given) in definition.inputs.iter().zip(given) {
        let (Some(most), Some(given)) = (most(&definition.kind, &socket.name), given) else {
            continue;
        };
        if let Value::Number(sides) = &mut given.value {
            if *sides > most {
                *sides = most;
                given.from = None;
            }
        }
    }
}

/// What goes into each socket of a node.
fn gather(
    graph: &Graph,
    definition: &Definition,
    node: &Node,
    done: &Evaluated,
    keys: &BTreeMap<NodeId, Key>,
) -> Result<Vec<Option<Given>>, Failure> {
    let sockets = definition.inputs.iter();
    let given = sockets.map(|socket| {
        let input = match (node.inputs.get(&socket.name), &socket.usual) {
            (Some(input), _) => input,
            (None, Usual::Value(input)) => input,
            (None, Usual::Here(source)) => {
                return Ok(Some(Given {
                    value: Value::Field(Arc::new(source.field())),
                    // The same for all nodes that start from it.
                    from: Some((key_of(|hasher| source.hash(hasher)), 0)),
                }));
            }
            (None, _) => return Ok(None),
        };
        let given = match input {
            Input::From(from, name) => {
                let other = Catalogue::get().define(graph, &graph.nodes[from]);
                let outputs = other.map(|other| other.outputs.clone()).unwrap_or_default();
                let number = outputs.iter().position(|output| output.name == *name);
                let number = number.expect("it was just checked");
                Given {
                    value: done.values[from][number].clone(),
                    from: Some((keys[from], number)),
                }
            }
            typed => Given {
                value: typed.value().expect("only wires have none"),
                from: None,
            },
        };
        // Only now is it known what `pick` chose.
        let (have, want) = (given.value.kind(), socket.kind);
        if !have.fits(want) {
            let (have, want) = (have.name(), want.name());
            let text = format!("{}: this needs {want}, not {have}", socket.label);
            return Err((Some(socket.name.clone()), text));
        }
        if matches!(given.value, Value::Field(_)) && !socket.each {
            return Err((Some(socket.name.clone()), only_one(&socket.label)));
        }
        if !given.value.is_finite() {
            let text = format!("{}: this is not a number", socket.label);
            return Err((Some(socket.name.clone()), text));
        }
        Ok(Some(given))
    });
    given.collect()
}
