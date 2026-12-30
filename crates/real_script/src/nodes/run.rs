//! Runs scripts made of nodes, on computers and in browsers alike.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use bevy_ecs::query::QueryState;
use real_engine::prelude::*;

use super::builtin::{Event, Flow, Op};
use super::catalogue::{Argument, Catalogue, Shape};
use super::compile::{message_name, Program, Source, Step};
use super::graph::{shown_of, Graph, NodeId};
use super::kind::Kind;
use super::{engine, math};
use crate::core::key_named;
use crate::data::Data;
use crate::{
    is_nodes, new_resting, post, speaks, Field, Language, Letters, Offer, Offered, ScriptApi,
    ScriptEvent, ScriptFiles, Scripts,
};

/// How much one run of a script may do. Only endless loops get here, after a
/// few tenths of a second.
const MAX_STEPS: u32 = 1_000_000;
/// Functions that call each other.
const MAX_CALLS: usize = 200;
/// Scripts that send each other messages while they run.
const MAX_MESSAGES: u32 = 32;
/// What one script does at the same time.
const MAX_THREADS: usize = 1000;

/// What the editor sees of a running script. It names one object and one file,
/// and the engine notes what happens there.
#[derive(Resource, Default, Debug, Clone)]
pub struct NodeWatch {
    pub object: Option<Entity>,
    pub file: String,
    /// When each way on was last taken, in seconds since the game started.
    pub taken: HashMap<(NodeId, usize), f64>,
    /// When each node last did something.
    pub ran: HashMap<NodeId, f64>,
    /// What each output last held.
    pub values: HashMap<(NodeId, usize), Data>,
}

impl NodeWatch {
    pub fn follow(&mut self, object: Option<Entity>, file: &str) {
        if (self.object, &*self.file) != (object, file) {
            *self = Self {
                object,
                file: file.into(),
                ..Self::default()
            };
        }
    }
}

/// A script that had to stop.
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub node: NodeId,
    pub text: String,
}

/// What a finished way leads back to.
#[derive(Debug, Clone)]
enum Open {
    Sequence {
        step: usize,
        next: usize,
    },
    Repeat {
        step: usize,
        done: f64,
        times: f64,
    },
    While {
        step: usize,
    },
    Each {
        step: usize,
        items: Arc<Vec<Data>>,
        done: usize,
    },
    Glide {
        step: usize,
        passed: f64,
        seconds: f64,
        ease: String,
        is_over: bool,
    },
}

impl Open {
    fn step(&self) -> usize {
        match self {
            Self::Sequence { step, .. }
            | Self::Repeat { step, .. }
            | Self::While { step }
            | Self::Each { step, .. }
            | Self::Glide { step, .. } => *step,
        }
    }

    fn step_mut(&mut self) -> &mut usize {
        match self {
            Self::Sequence { step, .. }
            | Self::Repeat { step, .. }
            | Self::While { step }
            | Self::Each { step, .. }
            | Self::Glide { step, .. } => step,
        }
    }
}

/// A routine that is under way.
#[derive(Debug, Clone, Default)]
struct Activation {
    routine: usize,
    values: Vec<Data>,
    /// In which turn each value step was calculated last.
    stamps: Vec<u32>,
    turn: u32,
    at: Option<usize>,
    open: Vec<Open>,
    result: Data,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Waiting {
    Seconds(f64),
    Frame,
}

#[derive(Debug, Clone)]
struct Thread {
    /// Functions that were called are at the end.
    stack: Vec<Activation>,
    waiting: Waiting,
}

struct Instance {
    file: String,
    object: Entity,
    settings: BTreeMap<String, Data>,
    program: Arc<Program>,
    variables: Vec<Data>,
    shared: Vec<Data>,
    /// What nodes such as Only once remember.
    memory: Vec<f64>,
    /// How long until each of the program's events that repeat.
    clocks: Vec<f64>,
    threads: Vec<Thread>,
    /// Those that began right now, by [`Flow::Together`].
    newborn: Vec<Thread>,
    /// Activations to use again, by routine.
    spare: Vec<Option<Activation>>,
    is_started: bool,
    failed: Option<Failure>,
}

impl Instance {
    fn new(
        file: String,
        object: Entity,
        settings: BTreeMap<String, Data>,
        program: Arc<Program>,
    ) -> Self {
        let first = |variable: &super::Variable| match settings.get(&variable.name) {
            Some(value) if variable.shown => value.clone(),
            _ => variable.first(),
        };
        Self {
            variables: program.graph.variables.iter().map(first).collect(),
            shared: vec![Data::Nil; program.shared],
            memory: vec![0.0; program.memory.len()],
            clocks: vec![f64::NAN; program.events.len()],
            spare: vec![None; program.routines.len()],
            threads: Vec::new(),
            newborn: Vec::new(),
            is_started: false,
            failed: None,
            file,
            object,
            settings,
            program,
        }
    }

    /// Goes on with another version of the file. What the script holds stays,
    /// and what it is doing as well, as long as those nodes are still there.
    fn change(&mut self, program: Arc<Program>) {
        let old = std::mem::replace(&mut self.program, program.clone());
        let fresh = Self::new(
            self.file.clone(),
            self.object,
            self.settings.clone(),
            program.clone(),
        );
        let before = std::mem::replace(&mut self.variables, fresh.variables);
        for (variable, value) in old.graph.variables.iter().zip(before) {
            let mut new = program.graph.variables.iter();
            // A value that nobody changed follows the file.
            let is_first = value == variable.first();
            let same =
                |one: &super::Variable| (&one.name, one.kind) == (&variable.name, variable.kind);
            if let (Some(index), false) = (new.position(same), is_first) {
                self.variables[index] = value;
            }
        }
        let before = std::mem::replace(&mut self.memory, fresh.memory);
        for (node, value) in old.memory.iter().zip(before) {
            if let Ok(index) = program.memory.binary_search(node) {
                self.memory[index] = value;
            }
        }
        self.shared = fresh.shared;
        self.clocks = fresh.clocks;
        self.spare = fresh.spare;
        self.threads.retain_mut(|thread| {
            thread
                .stack
                .iter_mut()
                .all(|one| one.follow(&old, &program))
        });
        self.failed = None;
    }
}

impl Activation {
    fn new(program: &Program, routine: usize) -> Self {
        let steps = &program.routines[routine];
        Self {
            routine,
            values: vec![Data::Nil; steps.places],
            stamps: vec![0; steps.steps.len()],
            turn: 0,
            at: None,
            open: Vec::new(),
            result: Data::Nil,
        }
    }

    /// Finds the same places in another version of the script. Returns `false`
    /// if one is gone.
    fn follow(&mut self, old: &Program, new: &Program) -> bool {
        let before = &old.routines[self.routine];
        let begin = before.steps[0].node;
        let mut routines = new.routines.iter();
        let Some(routine) =
            routines.position(|one| one.steps.first().is_some_and(|step| step.node == begin))
        else {
            return false;
        };
        let after = &new.routines[routine];
        let place = |step: usize| {
            let step = &before.steps[step];
            let index = after.step_of(step.node)?;
            (after.steps[index].definition.kind == step.definition.kind).then_some(index)
        };
        if let Some(at) = &mut self.at {
            match place(*at) {
                Some(new) => *at = new,
                None => return false,
            }
        }
        for open in &mut self.open {
            match place(open.step()) {
                Some(new) => *open.step_mut() = new,
                None => return false,
            }
        }
        let mut fresh = Self::new(new, routine);
        for step in &before.steps {
            let Some(other) = after.step_of(step.node) else {
                continue;
            };
            let other = &after.steps[other];
            let count = step.definition.outputs.len();
            if other.definition.outputs.len() == count {
                for index in 0..count {
                    fresh.values[other.out + index] =
                        std::mem::take(&mut self.values[step.out + index]);
                }
            }
        }
        fresh.at = self.at;
        fresh.open = std::mem::take(&mut self.open);
        *self = fresh;
        true
    }
}

/// A message for a script that was busy when it came.
struct Mail {
    target: Entity,
    name: String,
    arguments: Vec<Data>,
}

#[derive(Resource)]
struct Runtime {
    catalogue: Catalogue,
    programs: BTreeMap<String, Arc<Program>>,
    /// Oldest first. Empty while one runs.
    instances: Vec<Option<Box<Instance>>>,
    by_object: HashMap<Entity, Vec<usize>>,
    known: HashSet<Entity>,
    resting: Vec<Entity>,
    scripted: QueryState<Entity, With<Scripts>>,
    version: u64,
    mail: Vec<Mail>,
    /// How many messages are being answered inside of each other.
    depth: u32,
    watch: NodeWatch,
    now: f64,
}

/// How many inputs a node may have before they need memory of their own.
const FEW: usize = 4;

type Step3 = (usize, usize);

impl Runtime {
    fn new(world: &mut World) -> Self {
        Self {
            catalogue: Catalogue::new(world.resource::<ScriptApi>()),
            programs: BTreeMap::new(),
            instances: Vec::new(),
            by_object: HashMap::new(),
            known: HashSet::new(),
            resting: Vec::new(),
            scripted: world.query_filtered(),
            version: world.resource::<ScriptFiles>().version,
            mail: Vec::new(),
            depth: 0,
            watch: NodeWatch::default(),
            now: 0.0,
        }
    }

    fn program(&mut self, world: &World, file: &str) -> Option<Arc<Program>> {
        if let Some(program) = self.programs.get(file) {
            return Some(program.clone());
        }
        let files = &world.resource::<ScriptFiles>().files;
        let graph = match files.get(file) {
            Some(source) => Graph::read(&source.text),
            None => Err("there is no such file".into()),
        };
        match graph {
            Ok(graph) => {
                let program = Arc::new(Program::new(graph, &self.catalogue));
                self.programs.insert(file.into(), program.clone());
                Some(program)
            }
            Err(problem) => {
                log::error!("{file}: {problem}");
                None
            }
        }
    }

    /// Takes over files that changed. One that cannot be read leaves the last
    /// version running.
    fn refresh(&mut self, world: &mut World) {
        let files = world.resource::<ScriptFiles>();
        if files.version == self.version {
            return;
        }
        let since = std::mem::replace(&mut self.version, files.version);
        let changed = files.files.iter();
        let changed: Vec<String> = changed
            .filter(|(name, file)| file.version > since && is_nodes(name))
            .map(|(name, _)| name.clone())
            .collect();
        for file in changed {
            let old = self.programs.remove(&file);
            let Some(program) = self.program(world, &file) else {
                if let Some(old) = old {
                    self.programs.insert(file, old);
                }
                continue;
            };
            for instance in self.instances.iter_mut().flatten() {
                if instance.file == file {
                    instance.change(program.clone());
                }
            }
            // An object whose script could not be read at first.
            let missing: Vec<Entity> = self.known.iter().copied().collect();
            for object in missing {
                let has = self
                    .by_object
                    .get(&object)
                    .is_some_and(|list| !list.is_empty());
                if !has {
                    self.by_object.remove(&object);
                    self.create(world, object);
                }
            }
        }
    }

    /// The scripts of an object. Created now if the object is new.
    fn create(&mut self, world: &mut World, object: Entity) -> Vec<usize> {
        if let Some(list) = self.by_object.get(&object) {
            return list.clone();
        }
        let Some(scripts) = world.get::<Scripts>(object).cloned() else {
            return Vec::new();
        };
        self.known.insert(object);
        let mut list = Vec::new();
        for script in &scripts.0 {
            if !script.enabled || !is_nodes(&script.file) {
                continue;
            }
            if let Some(program) = self.program(world, &script.file) {
                let settings = script.values.iter().map(|(name, value)| {
                    let data = value.data(world, object, name);
                    (name.clone(), data)
                });
                let settings = settings.collect();
                let instance = Instance::new(script.file.clone(), object, settings, program);
                list.push(self.instances.len());
                self.instances.push(Some(Box::new(instance)));
            }
        }
        self.by_object.insert(object, list.clone());
        list
    }

    fn forget(&mut self, world: &World) {
        let before = self.known.len();
        self.known
            .retain(|object| world.get::<Scripts>(*object).is_some());
        if self.known.len() == before {
            return;
        }
        let known = &self.known;
        self.instances
            .retain(|one| one.as_ref().is_some_and(|one| known.contains(&one.object)));
        self.by_object = known.iter().map(|object| (*object, Vec::new())).collect();
        for (index, instance) in self.instances.iter().enumerate() {
            if let Some(instance) = instance {
                self.by_object
                    .entry(instance.object)
                    .or_default()
                    .push(index);
            }
        }
    }

    /// Lets one script do something, and lets it rest if that goes wrong.
    fn with(
        &mut self,
        world: &mut World,
        index: usize,
        body: impl FnOnce(&mut Self, &mut World, &mut Instance) -> Result<(), Failure>,
    ) {
        let Some(mut instance) = self.instances.get_mut(index).and_then(Option::take) else {
            return;
        };
        let is_there = |world: &World, object| world.get::<Scripts>(object).is_some();
        if instance.failed.is_none() && is_there(world, instance.object) {
            let result = body(self, world, &mut instance);
            instance.newborn.clear();
            // What goes on after an object removed itself does not matter.
            if let (Err(failure), true) = (result, is_there(world, instance.object)) {
                let node = instance.program.graph.nodes.get(&failure.node);
                let title = node
                    .and_then(|node| self.catalogue.define(&instance.program.graph, node).ok())
                    .map_or("a node".into(), |definition| definition.title.clone());
                let (file, node, text) = (&instance.file, failure.node, &failure.text);
                speaks(Some(&Data::Entity(instance.object)), || {
                    log::error!("{file}: {title} (node {node}): {text}");
                });
                instance.threads.clear();
                instance.failed = Some(failure);
            }
        }
        self.instances[index] = Some(instance);
    }

    /// Calls what a script has for a name.
    fn deliver(
        &mut self,
        world: &mut World,
        instance: &mut Instance,
        name: &str,
        arguments: &[Data],
    ) -> Result<(), Failure> {
        let program = instance.program.clone();
        for (_, routine) in program.names.iter().filter(|(known, _)| known == name) {
            self.begin(world, instance, *routine, arguments)?;
        }
        Ok(())
    }

    /// Tells all scripts of an object made of nodes. One that is in the middle
    /// of something hears it at the end of the frame.
    fn tell(
        &mut self,
        world: &mut World,
        current: &mut Instance,
        target: Entity,
        name: &str,
        arguments: &[Data],
    ) -> Result<(), Failure> {
        for index in self.create(world, target) {
            let is_free = self.instances[index].is_some() && self.depth < MAX_MESSAGES;
            if is_free {
                self.depth += 1;
                self.with(world, index, |this, world, instance| {
                    this.deliver(world, instance, name, arguments)
                });
                self.depth -= 1;
            } else {
                let is_current = current.object == target
                    && self.instances[index].is_none()
                    && self.depth < MAX_MESSAGES
                    && self.busy(target) == 1;
                if is_current {
                    self.depth += 1;
                    let result = self.deliver(world, current, name, arguments);
                    self.depth -= 1;
                    result?;
                } else {
                    self.mail.push(Mail {
                        target,
                        name: name.into(),
                        arguments: arguments.to_vec(),
                    });
                }
            }
        }
        Ok(())
    }

    /// How many scripts of an object are in the middle of something.
    fn busy(&self, object: Entity) -> usize {
        let list = self.by_object.get(&object).into_iter().flatten();
        list.filter(|index| self.instances[**index].is_none())
            .count()
    }

    /// Runs a routine from its beginning.
    fn begin(
        &mut self,
        world: &mut World,
        instance: &mut Instance,
        routine: usize,
        arguments: &[Data],
    ) -> Result<(), Failure> {
        let program = instance.program.clone();
        let spare = instance.spare[routine].take();
        let mut activation = spare.unwrap_or_else(|| Activation::new(&program, routine));
        let step = &program.routines[routine].steps[0];
        check(step)?;
        for index in 0..step.definition.outputs.len() {
            let value = arguments.get(index).cloned().unwrap_or_default();
            self.leave(instance, &mut activation, step, index, value);
        }
        self.note_way(instance, step, 0);
        activation.at = step.next[0];
        let mut thread = Thread {
            stack: vec![activation],
            waiting: Waiting::Frame,
        };
        if self.go(world, instance, &mut thread, 0.0)? {
            self.keep(instance, thread, step.node)?;
        } else if let Some(mut done) = thread.stack.pop() {
            done.open.clear();
            instance.spare[routine] = Some(done);
        }
        self.begin_newborn(world, instance, step.node)
    }

    /// Runs the other ways of [`Flow::Together`] as far as they get.
    fn begin_newborn(
        &mut self,
        world: &mut World,
        instance: &mut Instance,
        node: NodeId,
    ) -> Result<(), Failure> {
        let mut count = 0;
        while !instance.newborn.is_empty() {
            for mut thread in std::mem::take(&mut instance.newborn) {
                count += 1;
                if count > MAX_THREADS {
                    return Err(too_many(node));
                }
                if self.go(world, instance, &mut thread, 0.0)? {
                    self.keep(instance, thread, node)?;
                }
            }
        }
        Ok(())
    }

    fn keep(&self, instance: &mut Instance, thread: Thread, node: NodeId) -> Result<(), Failure> {
        if instance.threads.len() >= MAX_THREADS {
            return Err(too_many(node));
        }
        instance.threads.push(thread);
        Ok(())
    }

    // ----------------------------------------------------------------- watching

    fn is_watched(&self, instance: &Instance) -> bool {
        self.watch.object == Some(instance.object) && self.watch.file == instance.file
    }

    fn note_way(&mut self, instance: &Instance, step: &Step, flow: usize) {
        if self.is_watched(instance) {
            self.watch.ran.insert(step.node, self.now);
            self.watch.taken.insert((step.node, flow), self.now);
        }
    }

    /// Puts a value where other steps find it.
    fn leave(
        &mut self,
        instance: &mut Instance,
        activation: &mut Activation,
        step: &Step,
        index: usize,
        value: Data,
    ) {
        if self.is_watched(instance) {
            self.watch.values.insert((step.node, index), value.clone());
        }
        if let Some(shares) = step.shares {
            instance.shared[shares + index] = value.clone();
        }
        activation.values[step.out + index] = value;
    }

    // ------------------------------------------------------------------- values

    fn input(
        &mut self,
        program: &Program,
        world: &mut World,
        instance: &mut Instance,
        activation: &mut Activation,
        (step, index): Step3,
        budget: &mut u32,
    ) -> Result<Data, Failure> {
        let steps = &program.routines[activation.routine].steps;
        let mut value = match &steps[step].inputs[index] {
            Source::Constant(data) => data.clone(),
            Source::This => Data::Entity(instance.object),
            Source::Left(place) => activation.values[*place].clone(),
            Source::Shared(place) => instance.shared[*place].clone(),
            Source::Value(other, output) => {
                if activation.stamps[*other] != activation.turn {
                    activation.stamps[*other] = activation.turn;
                    self.calculate(program, world, instance, activation, *other, budget)?;
                }
                activation.values[steps[*other].out + output].clone()
            }
        };
        match (steps[step].definition.inputs[index].kind, &value) {
            (Kind::Text, Data::Text(_) | Data::Nil) => {}
            (Kind::Text, other) => value = Data::Text(engine::write(world, other)),
            (Kind::Place, Data::Entity(entity)) if world.get_entity(*entity).is_ok() => {
                value = Data::Vector(engine::place_of(world, *entity));
            }
            _ => {}
        }
        Ok(value)
    }

    fn inputs(
        &mut self,
        program: &Program,
        world: &mut World,
        instance: &mut Instance,
        activation: &mut Activation,
        (step, count): Step3,
        budget: &mut u32,
    ) -> Result<Vec<Data>, Failure> {
        let mut values = Vec::with_capacity(count);
        for index in 0..count {
            values.push(self.input(program, world, instance, activation, (step, index), budget)?);
        }
        Ok(values)
    }

    /// Works out what a node gives. Those that act do it here as well.
    fn calculate(
        &mut self,
        program: &Program,
        world: &mut World,
        instance: &mut Instance,
        activation: &mut Activation,
        index: usize,
        budget: &mut u32,
    ) -> Result<(), Failure> {
        let step = &program.routines[activation.routine].steps[index];
        check(step)?;
        spend(budget, step)?;
        let count = step.inputs.len();
        if matches!(step.definition.op, Op::Get) {
            let value = instance.variables[step.about].clone();
            if self.is_watched(instance) {
                self.watch.ran.insert(step.node, self.now);
            }
            self.leave(instance, activation, step, 0, value);
            return Ok(());
        }
        // Most nodes have few inputs, which need no memory of their own.
        let mut few = [const { Data::Nil }; FEW];
        let mut many = Vec::new();
        let values: &mut [Data] = match count <= FEW {
            true => &mut few[..count],
            false => {
                many.resize(count, Data::Nil);
                &mut many
            }
        };
        match &step.definition.op {
            Op::Lazy(_, needs) => {
                values[0] = self.input(program, world, instance, activation, (index, 0), budget)?;
                if let Some(other) = needs(math::flag(values, 0)) {
                    values[other] =
                        self.input(program, world, instance, activation, (index, other), budget)?;
                }
            }
            _ => {
                for (at, value) in values.iter_mut().enumerate() {
                    *value =
                        self.input(program, world, instance, activation, (index, at), budget)?;
                }
            }
        }
        let values = &*values;
        let fail = |problem: String| Failure {
            node: step.node,
            text: readable_problem(step, &problem),
        };
        if self.is_watched(instance) {
            self.watch.ran.insert(step.node, self.now);
        }
        let results = match &step.definition.op {
            Op::Value(run) | Op::Lazy(run, _) => {
                let value = run(values).map_err(fail)?;
                self.leave(instance, activation, step, 0, value);
                return Ok(());
            }
            Op::Values(run) => run(values).map_err(fail)?,
            Op::World(run) => run(world, instance.object, values).map_err(fail)?,
            Op::This => vec![Data::Entity(instance.object)],
            Op::Set => {
                let value = values.first().cloned().unwrap_or_default();
                instance.variables[step.about] = value.clone();
                vec![value]
            }
            Op::Change => {
                let by = math::number(values, 0).map_err(fail)?;
                let now = match instance.variables[step.about] {
                    Data::Number(now) => now,
                    _ => return Err(fail("the variable does not hold a number".into())),
                };
                instance.variables[step.about] = Data::Number(now + by);
                vec![Data::Number(now + by)]
            }
            Op::Fire => {
                let Data::List(calls) = instance.variables[step.about].clone() else {
                    return Err(fail("the variable does not hold an event".into()));
                };
                let given = values.iter().filter(|value| **value != Data::Nil);
                let given: Vec<Data> = given.cloned().collect();
                for call in calls {
                    let Data::Map(mut call) = call else {
                        continue;
                    };
                    let mut part = |name: &str| call.remove(name).unwrap_or_default();
                    let (Data::Entity(target), Data::Text(name)) =
                        (part("object"), part("function"))
                    else {
                        continue;
                    };
                    let arguments = match part("has_value") {
                        Data::Bool(true) => vec![part("value")],
                        _ => given.clone(),
                    };
                    if world.get_entity(target).is_err() {
                        continue;
                    }
                    self.tell(world, instance, target, &message_name(&name), &arguments)?;
                    post(world, Some(Language::Nodes), target, &name, &arguments);
                }
                vec![]
            }
            Op::GetOf => vec![self
                .variable_of(world, Some(instance), values, None)
                .map_err(fail)?],
            Op::SetOf => {
                let new = values.get(2).cloned().unwrap_or_default();
                self.variable_of(world, Some(instance), values, Some(new))
                    .map_err(fail)?;
                vec![]
            }
            Op::Send => {
                let [Data::Entity(target), Data::Text(name), arguments @ ..] = values else {
                    return Err(fail("it needs an object and a message".into()));
                };
                let given = arguments.iter().rposition(|value| *value != Data::Nil);
                let arguments = &arguments[..given.map_or(0, |last| last + 1)];
                let name = message_name(name);
                self.tell(world, instance, *target, &name, arguments)?;
                post(world, Some(Language::Nodes), *target, &name, arguments);
                vec![]
            }
            Op::Api(run, arguments, shape) => {
                let argument = |argument: &Argument| match argument {
                    Argument::One(index) => values[*index].clone(),
                    Argument::Table(fields) => {
                        let fields = fields.iter();
                        let given = fields.filter(|(_, index)| values[*index] != Data::Nil);
                        Data::Map(
                            given
                                .map(|(name, index)| (name.clone(), values[*index].clone()))
                                .collect(),
                        )
                    }
                };
                let arguments: Vec<Data> = arguments.iter().map(argument).collect();
                let answer = run(world, &arguments).map_err(fail)?;
                match shape {
                    Shape::Nothing => vec![],
                    Shape::One => vec![answer],
                    Shape::Fields(names) => {
                        let mut fields = match answer {
                            Data::Map(fields) => Some(fields),
                            _ => None,
                        };
                        let mut found = vec![Data::Bool(fields.is_some())];
                        found.extend(names.iter().map(|name| {
                            let fields = fields.as_mut();
                            fields.and_then(|f| f.remove(name)).unwrap_or_default()
                        }));
                        found
                    }
                }
            }
            Op::Get | Op::Event(_) | Op::Flow(_) | Op::Function | Op::Call | Op::GiveBack => vec![],
        };
        for (index, value) in results.into_iter().enumerate() {
            self.leave(instance, activation, step, index, value);
        }
        Ok(())
    }

    /// Reads or changes a variable of the first script that has it.
    fn variable_of(
        &mut self,
        world: &mut World,
        current: Option<&mut Instance>,
        values: &[Data],
        new: Option<Data>,
    ) -> Result<Data, String> {
        let [Data::Entity(target), Data::Text(name), ..] = values else {
            return Err("it needs an object and the name of a variable".into());
        };
        let use_it = |instance: &mut Instance| {
            let mut variables = instance.program.graph.variables.iter();
            // `follow.active` is the one of that script, if several have it.
            let of_this = |name: &'_ str| {
                let (script, variable) = name.rsplit_once('.')?;
                let file = instance.file.rsplit('/').next()?;
                (file.strip_suffix(super::NODES_END)? == script).then(|| variable.to_string())
            };
            let named = of_this(name);
            let index = variables
                .position(|one| one.name == *name || named.as_deref() == Some(&*one.name))?;
            let place = &mut instance.variables[index];
            if let Some(new) = &new {
                place.clone_from(new);
            }
            Some(place.clone())
        };
        if let Some(current) = current.filter(|current| current.object == *target) {
            if let Some(found) = use_it(current) {
                return Ok(found);
            }
        }
        for index in self.create(world, *target) {
            let instance = self.instances[index].as_deref_mut();
            if let Some(found) = instance.and_then(use_it) {
                return Ok(found);
            }
        }
        match new {
            Some(_) => Err(format!(
                "no script made of nodes there has a variable `{name}`"
            )),
            None => Ok(Data::Nil),
        }
    }

    // -------------------------------------------------------------------- steps

    /// Runs until the end, or until something has to wait. Returns whether it
    /// waits.
    fn go(
        &mut self,
        world: &mut World,
        instance: &mut Instance,
        thread: &mut Thread,
        delta: f64,
    ) -> Result<bool, Failure> {
        let program = instance.program.clone();
        let mut budget = MAX_STEPS;
        loop {
            let calls = thread.stack.len();
            let Some(activation) = thread.stack.last_mut() else {
                return Ok(false);
            };
            let steps = &program.routines[activation.routine].steps;
            activation.turn = activation.turn.wrapping_add(1).max(1);
            let Some(at) = activation.at else {
                if activation.open.is_empty() {
                    if calls == 1 {
                        return Ok(false);
                    }
                    self.come_back(instance, thread);
                    continue;
                }
                if self.go_back(world, instance, activation, delta, &mut budget)? {
                    thread.waiting = Waiting::Frame;
                    return Ok(true);
                }
                continue;
            };
            let step = &steps[at];
            spend(&mut budget, step)?;
            check(step)?;
            let mut way = 0;
            match &step.definition.op {
                Op::Flow(flow) => {
                    match self.decide(world, instance, activation, (at, *flow), &mut budget)? {
                        Decision::Way(next) => way = next,
                        Decision::Inside => continue,
                        Decision::Wait(waiting) => {
                            thread.waiting = waiting;
                            return Ok(true);
                        }
                        Decision::Split => {
                            for flow in 1..step.next.len() {
                                if let Some(next) = step.next[flow] {
                                    self.note_way(instance, step, flow);
                                    let mut other = activation.clone();
                                    other.open.clear();
                                    other.at = Some(next);
                                    let other = Thread {
                                        stack: vec![other],
                                        waiting: Waiting::Frame,
                                    };
                                    if instance.newborn.len() >= MAX_THREADS {
                                        return Err(too_many(step.node));
                                    }
                                    instance.newborn.push(other);
                                }
                            }
                        }
                    }
                }
                Op::Call => {
                    let count = step.inputs.len();
                    let values = self.inputs(
                        &program,
                        world,
                        instance,
                        activation,
                        (at, count),
                        &mut budget,
                    )?;
                    let function = program.functions.get(step.about).copied().flatten();
                    let fail = |text: &str| Failure {
                        node: step.node,
                        text: text.into(),
                    };
                    let routine = function.ok_or_else(|| fail("it has no beginning"))?;
                    if calls >= MAX_CALLS {
                        return Err(fail("functions call each other without an end"));
                    }
                    self.note_way(instance, step, 0);
                    let spare = instance.spare[routine].take();
                    let mut called = spare.unwrap_or_else(|| Activation::new(&program, routine));
                    let begin = &program.routines[routine].steps[0];
                    check(begin)?;
                    for (index, value) in values.into_iter().enumerate() {
                        self.leave(instance, &mut called, begin, index, value);
                    }
                    self.note_way(instance, begin, 0);
                    called.at = begin.next[0];
                    called.result = Data::Nil;
                    thread.stack.push(called);
                    continue;
                }
                Op::GiveBack => {
                    if !step.inputs.is_empty() {
                        activation.result = self.input(
                            &program,
                            world,
                            instance,
                            activation,
                            (at, 0),
                            &mut budget,
                        )?;
                    }
                    self.note_way(instance, step, 0);
                    activation.at = None;
                    activation.open.clear();
                    continue;
                }
                _ => self.calculate(&program, world, instance, activation, at, &mut budget)?,
            }
            self.note_way(instance, step, way);
            activation.at = step.next.get(way).copied().flatten();
        }
    }

    /// Returns from a function to where it was called.
    fn come_back(&mut self, instance: &mut Instance, thread: &mut Thread) {
        let program = instance.program.clone();
        let Some(mut done) = thread.stack.pop() else {
            return;
        };
        let result = std::mem::take(&mut done.result);
        let routine = done.routine;
        instance.spare[routine] = Some(done);
        let Some(caller) = thread.stack.last_mut() else {
            return;
        };
        let steps = &program.routines[caller.routine].steps;
        let Some(step) = caller.at.map(|at| &steps[at]) else {
            return;
        };
        if !step.definition.outputs.is_empty() {
            self.leave(instance, caller, step, 0, result);
        }
        caller.at = step.next[0];
    }

    /// The end of a way inside of a loop or a sequence. Returns whether it goes
    /// on in the next frame.
    fn go_back(
        &mut self,
        world: &mut World,
        instance: &mut Instance,
        activation: &mut Activation,
        delta: f64,
        budget: &mut u32,
    ) -> Result<bool, Failure> {
        let program = instance.program.clone();
        let steps = &program.routines[activation.routine].steps;
        let Some(mut open) = activation.open.pop() else {
            return Ok(false);
        };
        let at = open.step();
        let step = &steps[at];
        spend(budget, step)?;
        // The way to take, whether it leads back here, and a value to leave.
        let (way, again) = match &mut open {
            Open::Sequence { next, .. } => {
                let way = *next;
                *next += 1;
                (way, *next < step.next.len())
            }
            Open::Repeat { done, times, .. } => {
                *done += 1.0;
                match *done <= *times {
                    true => {
                        self.leave(instance, activation, step, 0, Data::Number(*done));
                        (0, true)
                    }
                    false => (1, false),
                }
            }
            Open::While { .. } => {
                let goes = self.input(&program, world, instance, activation, (at, 0), budget)?;
                match math::is_true(&goes) {
                    true => (0, true),
                    false => (1, false),
                }
            }
            Open::Each { items, done, .. } => match items.get(*done).cloned() {
                Some(item) => {
                    *done += 1;
                    let number = Data::Number(*done as f64);
                    self.leave(instance, activation, step, 0, item);
                    self.leave(instance, activation, step, 1, number);
                    (0, true)
                }
                None => (1, false),
            },
            Open::Glide {
                passed,
                seconds,
                ease,
                is_over,
                ..
            } => {
                if *is_over {
                    (1, false)
                } else if activation.stamps[at] != u32::MAX {
                    // Once per frame: the mark is taken away below.
                    activation.stamps[at] = u32::MAX;
                    activation.open.push(open);
                    return Ok(true);
                } else {
                    activation.stamps[at] = 0;
                    *passed += delta;
                    *is_over = *passed >= *seconds;
                    let part = match *is_over {
                        true => 1.0,
                        false => math::ease(ease, *passed / *seconds).map_err(|text| Failure {
                            node: step.node,
                            text,
                        })?,
                    };
                    self.leave(instance, activation, step, 0, Data::Number(part));
                    (0, true)
                }
            }
        };
        if again {
            activation.open.push(open);
        }
        self.note_way(instance, step, way);
        activation.at = step.next.get(way).copied().flatten();
        Ok(false)
    }

    /// What a node that decides about the way on wants.
    fn decide(
        &mut self,
        world: &mut World,
        instance: &mut Instance,
        activation: &mut Activation,
        (at, flow): (usize, Flow),
        budget: &mut u32,
    ) -> Result<Decision, Failure> {
        let program = instance.program.clone();
        let step = &program.routines[activation.routine].steps[at];
        let count = step.inputs.len();
        let values = self.inputs(&program, world, instance, activation, (at, count), budget)?;
        let fail = |problem: String| Failure {
            node: step.node,
            text: readable_problem(step, &problem),
        };
        let number = |index| math::number(&values, index).map_err(fail);
        let is_true = math::is_true(values.first().unwrap_or(&Data::Nil));
        let memory = &mut instance.memory[step.memory];
        let inside = match flow {
            Flow::Branch => return Ok(Decision::Way(if is_true { 0 } else { 1 })),
            Flow::Together => return Ok(Decision::Split),
            Flow::Once => {
                let is_first = *memory == 0.0;
                *memory = 1.0;
                // There is no way for the other times.
                return Ok(Decision::Way(if is_first { 0 } else { usize::MAX }));
            }
            Flow::Pause => {
                // Kept as the time when it goes on again.
                let is_free = self.now >= *memory;
                if is_free {
                    *memory = self.now + number(0)?;
                }
                return Ok(Decision::Way(if is_free { 0 } else { 1 }));
            }
            Flow::Alternate => {
                let way = *memory as usize;
                *memory = 1.0 - *memory;
                return Ok(Decision::Way(way));
            }
            Flow::Wait => {
                let seconds = number(0)?;
                self.note_way(instance, step, 0);
                activation.at = step.next[0];
                return Ok(Decision::Wait(Waiting::Seconds(seconds)));
            }
            Flow::WaitUntil => {
                return Ok(match is_true {
                    true => Decision::Way(0),
                    false => Decision::Wait(Waiting::Frame),
                });
            }
            Flow::StopLoop => {
                let is_loop = |open: &Open| !matches!(open, Open::Sequence { .. });
                let Some(index) = activation.open.iter().rposition(is_loop) else {
                    return Err(fail("there is no loop around it".into()));
                };
                let outer = activation.open[index].step();
                activation.open.truncate(index);
                let outer = &program.routines[activation.routine].steps[outer];
                self.note_way(instance, step, 0);
                self.note_way(instance, outer, 1);
                activation.at = outer.next[1];
                return Ok(Decision::Inside);
            }
            Flow::Sequence => Open::Sequence { step: at, next: 0 },
            Flow::Repeat => Open::Repeat {
                step: at,
                done: 0.0,
                times: number(0)?,
            },
            Flow::While => Open::While { step: at },
            Flow::ForEach => {
                let items = match values.into_iter().next() {
                    Some(Data::List(items)) => items,
                    Some(Data::Nil) | None => Vec::new(),
                    Some(Data::Map(fields)) if fields.is_empty() => Vec::new(),
                    Some(other) => {
                        return Err(fail(format!("it needs a list, not {}", other.kind())))
                    }
                };
                Open::Each {
                    step: at,
                    items: Arc::new(items),
                    done: 0,
                }
            }
            Flow::Glide => {
                activation.stamps[at] = 0;
                Open::Glide {
                    step: at,
                    passed: 0.0,
                    seconds: number(0)?,
                    ease: match values.get(1) {
                        Some(Data::Text(ease)) => ease.clone(),
                        _ => "smooth".into(),
                    },
                    is_over: false,
                }
            }
        };
        activation.open.push(inside);
        activation.at = None;
        Ok(Decision::Inside)
    }

    // -------------------------------------------------------------------- frame

    /// Goes on with everything that waited, and with events that repeat.
    fn wake(
        &mut self,
        world: &mut World,
        instance: &mut Instance,
        delta: f64,
    ) -> Result<(), Failure> {
        for mut thread in std::mem::take(&mut instance.threads) {
            if let Waiting::Seconds(left) = &mut thread.waiting {
                *left -= delta;
                if *left > 0.0 {
                    instance.threads.push(thread);
                    continue;
                }
            }
            let first = &instance.program.routines[thread.stack[0].routine];
            let node = first.steps[0].node;
            if self.go(world, instance, &mut thread, delta)? {
                instance.threads.push(thread);
            }
            self.begin_newborn(world, instance, node)?;
        }
        let program = instance.program.clone();
        for (index, (event, routine)) in program.events.iter().enumerate() {
            if *event != Event::Every {
                continue;
            }
            let mut activation = Activation::new(&program, *routine);
            activation.turn = 1;
            check(&program.routines[*routine].steps[0])?;
            let mut budget = MAX_STEPS;
            let seconds = self.input(
                &program,
                world,
                instance,
                &mut activation,
                (0, 0),
                &mut budget,
            )?;
            let node = program.routines[*routine].steps[0].node;
            let seconds = math::number(&[seconds], 0).map_err(|_| Failure {
                node,
                text: "the seconds are not a number".into(),
            })?;
            let clock = &mut instance.clocks[index];
            if clock.is_nan() {
                *clock = seconds;
            }
            *clock -= delta;
            if *clock <= 0.0 {
                // After a long frame, skip what was missed.
                *clock = (*clock + seconds).max(0.0);
                self.begin_alone(world, instance, *routine, &[])?;
            }
        }
        Ok(())
    }

    /// Begins it, unless the last time is not over yet because it waits.
    fn begin_alone(
        &mut self,
        world: &mut World,
        instance: &mut Instance,
        routine: usize,
        arguments: &[Data],
    ) -> Result<(), Failure> {
        let waits = |thread: &Thread| thread.stack[0].routine == routine;
        if instance.threads.iter().any(waits) {
            return Ok(());
        }
        self.begin(world, instance, routine, arguments)
    }

    fn happen(
        &mut self,
        world: &mut World,
        instance: &mut Instance,
        method: &str,
        delta: f32,
    ) -> Result<(), Failure> {
        if method == "update" {
            self.wake(world, instance, delta.into())?;
        }
        let program = instance.program.clone();
        for &(event, routine) in &program.events {
            match (event, method) {
                (Event::Frame, "update") | (Event::Step, "fixed_update") => {
                    self.begin_alone(world, instance, routine, &[delta.into()])?;
                }
                (Event::Key | Event::Action, "update") => {
                    let mut activation = Activation::new(&program, routine);
                    activation.turn = 1;
                    let mut budget = MAX_STEPS;
                    let node = program.routines[routine].steps[0].node;
                    let key = self.input(
                        &program,
                        world,
                        instance,
                        &mut activation,
                        (0, 0),
                        &mut budget,
                    )?;
                    let Data::Text(name) = key else {
                        let text = "it needs the name of a key or an action".into();
                        return Err(Failure { node, text });
                    };
                    let pressed = match event {
                        Event::Key => {
                            key_named(&name).map(|key| world.resource::<Input>().key_pressed(key))
                        }
                        _ => action_pressed(world, name),
                    };
                    if pressed.map_err(|text| Failure { node, text })? {
                        self.begin(world, instance, routine, &[])?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn frame(&mut self, world: &mut World, method: &str, delta: f32, events: &[ScriptEvent]) {
        self.now = world.resource::<Time>().elapsed;
        self.refresh(world);
        self.forget(world);
        let new: Vec<Entity> = self
            .scripted
            .iter(world)
            .filter(|object| !self.known.contains(object))
            .collect();
        for object in new {
            self.create(world, object);
            self.known.insert(object);
        }
        if let Some(resting) = new_resting(world, &self.known, &mut self.resting) {
            self.resting = resting;
        }
        for index in 0..self.instances.len() {
            if self.rests(index) {
                continue;
            }
            self.with(world, index, |this, world, instance| {
                if std::mem::replace(&mut instance.is_started, true) {
                    return Ok(());
                }
                let program = instance.program.clone();
                for (event, routine) in &program.events {
                    if *event == Event::Start {
                        this.begin(world, instance, *routine, &[])?;
                    }
                }
                Ok(())
            });
        }
        let events = events.iter().map(|event| Mail {
            target: event.target,
            name: event.name.into(),
            arguments: event.arguments.clone(),
        });
        let letters = Letters::take(world, Language::Nodes).into_iter();
        let letters = letters.map(|letter| Mail {
            target: letter.target,
            name: message_name(&letter.name),
            arguments: letter.arguments,
        });
        let mail: Vec<Mail> = events.chain(letters).collect();
        self.sort_out(world, mail);
        for index in 0..self.instances.len() {
            let is_started = self.instances[index]
                .as_ref()
                .is_some_and(|instance| instance.is_started);
            if is_started && !self.rests(index) {
                self.with(world, index, |this, world, instance| {
                    this.happen(world, instance, method, delta)
                });
            }
        }
        let mail = std::mem::take(&mut self.mail);
        self.sort_out(world, mail);
    }

    fn sort_out(&mut self, world: &mut World, mail: Vec<Mail>) {
        for mail in mail {
            let list = self.by_object.get(&mail.target).cloned();
            for index in list.unwrap_or_default() {
                if !self.rests(index) {
                    self.with(world, index, |this, world, instance| {
                        this.deliver(world, instance, &mail.name, &mail.arguments)
                    });
                }
            }
        }
    }

    fn rests(&self, index: usize) -> bool {
        let instance = self.instances[index].as_ref();
        instance.is_none_or(|one| self.resting.binary_search(&one.object).is_ok())
    }
}

enum Decision {
    /// Goes on there.
    Way(usize),
    /// Everything is noted already.
    Inside,
    Wait(Waiting),
    Split,
}

fn too_many(node: NodeId) -> Failure {
    let text = format!("more than {MAX_THREADS} of these run at the same time");
    Failure { node, text }
}

fn check(step: &Step) -> Result<(), Failure> {
    match &step.broken {
        None => Ok(()),
        Some(text) => Err(Failure {
            node: step.node,
            text: text.clone(),
        }),
    }
}

fn spend(budget: &mut u32, step: &Step) -> Result<(), Failure> {
    *budget = budget.checked_sub(1).ok_or_else(|| Failure {
        node: step.node,
        text: "ran for too long and was stopped. Does a loop need a Wait?".into(),
    })?;
    Ok(())
}

/// "argument 2 should be text, not nil" with the name of the socket.
fn readable_problem(step: &Step, problem: &str) -> String {
    // Said to those who write code. Here a wire brought nothing.
    if problem.starts_with("call this on an object") {
        return "There is no object. What comes into Object is nothing, for example \
                because Find an object did not find it"
            .into();
    }
    let rest = problem.strip_prefix("argument ").and_then(|rest| {
        let (number, rest) = rest.split_once(' ')?;
        // The functions of objects do not count the object itself.
        let is_member = step.definition.kind.contains("object");
        let index = number.parse::<usize>().ok()? - 1 + is_member as usize;
        let socket = step.definition.inputs.get(index)?;
        Some(format!("{} {rest}", socket.label))
    });
    let text = rest.unwrap_or_else(|| problem.into());
    text.replace("not nil", "not nothing")
}

pub(crate) fn run(world: &mut World, method: &str, delta: f32, events: &[ScriptEvent]) {
    let mut runtime = match world.remove_resource::<Runtime>() {
        Some(runtime) => runtime,
        None => {
            // Games without nodes do not pay for them.
            let used = |scripts: &Scripts| scripts.use_language(Language::Nodes);
            let mut scripted = world.query::<&Scripts>();
            if !scripted.iter(world).any(used) {
                return;
            }
            Runtime::new(world)
        }
    };
    runtime.watch = std::mem::take(&mut *world.resource_mut::<NodeWatch>());
    runtime.frame(world, method, delta, events);
    *world.resource_mut::<NodeWatch>() = std::mem::take(&mut runtime.watch);
    world.insert_resource(runtime);
}

pub(crate) fn offer(world: &World, file: &str) -> Offered {
    let files = &world.resource::<ScriptFiles>().files;
    let text = files.get(file).map_or("", |file| &*file.text);
    let graph =
        Graph::read(text).map_err(|problem| format!("This file cannot be read: {problem}"))?;
    let shown = graph.variables.into_iter().filter(|one| one.shown);
    let fields = shown.filter_map(|variable| {
        Some(Field {
            usual: variable.usual.or(shown_of(variable.kind))?,
            name: variable.name,
            about: variable.about,
        })
    });
    let functions = graph.functions.into_iter().map(|function| function.name);
    Ok(Offer {
        fields: fields.collect(),
        functions: functions.collect(),
    })
}

/// Why a script made of nodes had to stop on an object, if it did.
pub fn failure_of(world: &World, object: Entity, file: &str) -> Option<Failure> {
    let runtime = world.get_resource::<Runtime>()?;
    let list = runtime.by_object.get(&object)?.iter();
    let mut found = list.filter_map(|index| runtime.instances[*index].as_ref());
    found.find(|one| one.file == file)?.failed.clone()
}

/// What the variables of a script made of nodes hold now, by their names.
pub fn variables_of(world: &World, object: Entity, file: &str) -> Option<Vec<(String, Data)>> {
    let runtime = world.get_resource::<Runtime>()?;
    let list = runtime.by_object.get(&object)?.iter();
    let mut found = list.filter_map(|index| runtime.instances[*index].as_ref());
    let instance = found.find(|one| one.file == file)?;
    let names = instance.program.graph.variables.iter();
    let names = names.map(|variable| variable.name.clone());
    Some(names.zip(instance.variables.iter().cloned()).collect())
}

/// How the other languages reach what a script made of nodes holds.
pub(crate) fn register(api: &mut ScriptApi) {
    fn use_variable(
        world: &mut World,
        object: Entity,
        name: &str,
        new: Option<Data>,
    ) -> Result<Data, String> {
        let mut runtime = match world.remove_resource::<Runtime>() {
            Some(runtime) => runtime,
            None => Runtime::new(world),
        };
        let values = [Data::Entity(object), Data::Text(name.into())];
        let result = runtime.variable_of(world, None, &values, new);
        world.insert_resource(runtime);
        result
    }
    api.method("variable", "name", "What a variable of a script made of nodes on the object holds, or nil: `door:variable(\"is open\")`. If several scripts have one of that name: `door:variable(\"lock.is open\")`", |world, entity, args| {
        use_variable(world, entity, args.text(0)?, None)
    })
    .method("set_variable", "name, [value]", "Changes a variable of a script made of nodes on the object: `door:set_variable(\"is open\", true)`", |world, entity, args| {
        use_variable(world, entity, args.text(0)?, Some(args.get(1).clone())).map(|_| ())
    });
}

/// Actions belong to another crate, which only registers its functions here.
fn action_pressed(world: &mut World, name: String) -> Result<bool, String> {
    let mut items = world.resource::<ScriptApi>().items().iter();
    let found = items.find(|item| item.name == "actions.pressed");
    let run = found.map(|item| item.run.clone());
    let run = run.ok_or("this game has no actions")?;
    Ok(run(world, &[name.into()])? == Data::Bool(true))
}
