//! Runs C# scripts with .NET. The folder `csharp` holds the part that is
//! written in C#; its `Host.cs` is the other side of this file.

use std::any::Any;
use std::cell::Cell;
use std::collections::{BTreeMap, HashSet};
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::ptr::{null, null_mut};
use std::sync::atomic::Ordering;
use std::sync::Arc;

use bevy_ecs::query::QueryState;
use real_engine::prelude::*;

use crate::api::{Item, ScriptApi};
use crate::core::is_resting;
use crate::data::Data;
use crate::dotnet::{self, Build};
use crate::{
    describe, is_csharp, new_resting, post, settings_from, Language, Letters, ScriptEvent,
    ScriptFiles, Scripts, Settings,
};

/// [`Data`] as both sides see it in memory.
#[repr(C)]
#[derive(Clone, Copy)]
pub(crate) struct Raw {
    kind: i32,
    length: i32,
    a: u64,
    b: u64,
}

const NIL: Raw = Raw {
    kind: 0,
    length: 0,
    a: 0,
    b: 0,
};

/// The one function of `Host.cs` that is called from here: the world's number,
/// what to do, arguments and their count, and a place for the answer.
pub(crate) type Enter = unsafe extern "system" fn(i64, i32, *const Raw, i32, *mut Raw) -> i32;

/// What C# is asked to do, in the order of `Host.Op`.
#[derive(Clone, Copy)]
enum Op {
    New,
    Drop,
    Load,
    Create,
    Forget,
    Run,
    Deliver,
    Properties,
    Rest,
}

// Calls to the engine that scripts do not see.
const SCRIPTS: i32 = -1;
const REPORT: i32 = -2;
const LOG: i32 = -3;
const SEND: i32 = -4;
const RESTING: i32 = -5;
const IS_PREFAB: i32 = -6;

const COMPILING: &str = "The C# scripts are being compiled…";

/// The memory of values that were handed to C#.
#[derive(Default)]
struct Held {
    data: Vec<Data>,
    lists: Vec<Vec<Raw>>,
}

impl Held {
    /// The values stay valid as long as this exists and is not used again.
    fn hold(data: Vec<Data>) -> (Self, Vec<Raw>) {
        let mut held = Self {
            data,
            lists: Vec::new(),
        };
        let data = std::mem::take(&mut held.data);
        let raw = data.iter().map(|value| held.write(value)).collect();
        // Moves the list, but not the texts that `raw` points to.
        held.data = data;
        (held, raw)
    }

    fn text(text: &str) -> Raw {
        Raw {
            kind: 3,
            length: text.len() as i32,
            a: text.as_ptr() as u64,
            b: 0,
        }
    }

    fn list(&mut self, kind: i32, length: usize, items: Vec<Raw>) -> Raw {
        let raw = Raw {
            kind,
            length: length as i32,
            a: items.as_ptr() as u64,
            b: 0,
        };
        self.lists.push(items);
        raw
    }

    fn write(&mut self, data: &Data) -> Raw {
        let simple = |kind, a| Raw { kind, a, ..NIL };
        match data {
            Data::Nil => NIL,
            Data::Bool(value) => simple(1, *value as u64),
            Data::Number(value) => simple(2, value.to_bits()),
            Data::Text(text) => Self::text(text),
            Data::Vector(v) => Raw {
                kind: 4,
                length: 0,
                a: v.x.to_bits() as u64 | (v.y.to_bits() as u64) << 32,
                b: v.z.to_bits() as u64,
            },
            Data::Entity(entity) => simple(5, entity.to_bits()),
            Data::List(values) => {
                let items = values.iter().map(|value| self.write(value)).collect();
                self.list(6, values.len(), items)
            }
            Data::Map(values) => {
                let mut items = Vec::with_capacity(values.len() * 2);
                for (key, value) in values {
                    items.push(Self::text(key));
                    items.push(self.write(value));
                }
                self.list(7, values.len(), items)
            }
        }
    }
}

/// # Safety
/// `raw` must come from C#, during the call that it belongs to.
unsafe fn read(raw: &Raw) -> Data {
    let length = raw.length.max(0) as usize;
    let part = |bits: u64| f32::from_bits(bits as u32);
    match raw.kind {
        1 => Data::Bool(raw.a != 0),
        2 => Data::Number(f64::from_bits(raw.a)),
        3 if length > 0 => {
            let bytes = std::slice::from_raw_parts(raw.a as *const u8, length);
            Data::Text(String::from_utf8_lossy(bytes).into_owned())
        }
        3 => Data::Text(String::new()),
        4 => Data::Vector(Vec3::new(part(raw.a), part(raw.a >> 32), part(raw.b))),
        5 => Entity::try_from_bits(raw.a).map_or(Data::Nil, Data::Entity),
        6 if length > 0 => {
            let items = std::slice::from_raw_parts(raw.a as *const Raw, length);
            Data::List(items.iter().map(|item| read(item)).collect())
        }
        6 => Data::List(Vec::new()),
        7 if length > 0 => {
            let items = std::slice::from_raw_parts(raw.a as *const Raw, length * 2);
            let pair = |pair: &[Raw]| match read(&pair[0]) {
                Data::Text(key) => Some((key, read(&pair[1]))),
                _ => None,
            };
            Data::Map(items.chunks(2).filter_map(pair).collect())
        }
        7 => Data::Map(BTreeMap::new()),
        _ => Data::Nil,
    }
}

/// What the engine lends to C# during a call.
struct Lent<'a> {
    world: &'a mut World,
    items: &'a [Item],
    known: &'a mut HashSet<Entity>,
    /// The last answer, which C# reads after the function returned.
    held: Held,
    /// A crash in the engine must not travel through C#.
    panic: Option<Box<dyn Any + Send>>,
}

thread_local! {
    /// Points to a [`Lent`] while C# runs, except while it is in use.
    static LENT: Cell<*mut Lent<'static>> = const { Cell::new(null_mut()) };
}

/// Everything C# asks the engine for ends up here.
extern "system" fn answer(op: i32, args: *const Raw, count: i32, result: *mut Raw) -> i32 {
    let pointer = LENT.replace(null_mut());
    if pointer.is_null() {
        // Safety: C# always gives a place for the answer.
        unsafe { *result = Held::text("the engine is busy") };
        return 0;
    }
    // Safety: `enter` keeps this alive until C# returns, and taking the pointer
    // away above makes sure that nobody else uses it. The arguments are valid
    // during this call.
    let lent = unsafe { &mut *pointer };
    let data: Vec<Data> = match count {
        1.. => unsafe { std::slice::from_raw_parts(args, count as usize) }
            .iter()
            .map(|raw| unsafe { read(raw) })
            .collect(),
        _ => Vec::new(),
    };
    let answer = catch_unwind(AssertUnwindSafe(|| lent.answer(op, &data)));
    let answer = answer.unwrap_or_else(|panic| {
        lent.panic.get_or_insert(panic);
        Err("the engine crashed".into())
    });
    let good = answer.is_ok();
    let (held, raw) = Held::hold(vec![answer.unwrap_or_else(Data::Text)]);
    lent.held = held;
    unsafe { *result = raw[0] };
    LENT.set(pointer);
    good as i32
}

impl Lent<'_> {
    fn answer(&mut self, op: i32, data: &[Data]) -> Result<Data, String> {
        if op >= 0 {
            let item = self.items.get(op as usize).ok_or("unknown function")?;
            return (item.run)(self.world, data);
        }
        let text = |index: usize| match data.get(index) {
            Some(Data::Text(text)) => text.as_str(),
            _ => "",
        };
        match (op, data) {
            (SCRIPTS, [Data::Entity(entity), ..]) => {
                let Some(scripts) = self.world.get::<Scripts>(*entity) else {
                    return Ok(Data::Nil);
                };
                self.known.insert(*entity);
                return Ok(describe(scripts, Language::CSharp));
            }
            (REPORT, _) => {
                let (file, problem) = (text(0), text(1));
                if problem.starts_with(file) {
                    log::error!("{problem}");
                } else {
                    log::error!("{file}: {problem}");
                }
            }
            (RESTING, _) => {
                let known = self.known.iter().copied();
                let resting = known.filter(|one| is_resting(self.world, *one));
                return Ok(resting.collect::<Vec<_>>().into());
            }
            (IS_PREFAB, _) => {
                let names = self.world.resource::<real_scene::Prefabs>().0.keys();
                let found = real_scene::match_name(names.map(String::as_str), text(0));
                return Ok(found.is_some().into());
            }
            (LOG, _) => log::info!("{}", text(0)),
            (SEND, [Data::Entity(target), Data::Text(name), Data::List(arguments)]) => {
                post(self.world, Language::CSharp, *target, name, arguments);
            }
            _ => {}
        }
        Ok(Data::Nil)
    }
}

/// The C# scripts of one world.
struct Runtime {
    enter: Enter,
    /// How C# knows this world.
    number: i64,
    items: Vec<Item>,
    /// Objects whose scripts were created.
    known: HashSet<Entity>,
    resting: Vec<Entity>,
    scripted: QueryState<Entity, With<Scripts>>,
    /// The version of [`ScriptFiles`] that was looked at.
    version: u64,
    /// The newest version of the scripts, until it is loaded.
    next: Option<Arc<Build>>,
    /// The newest version did not work.
    broken: bool,
    loaded: bool,
    settings: BTreeMap<String, Settings>,
}

impl Drop for Runtime {
    fn drop(&mut self) {
        // Safety: there are no arguments, and an answer is not used.
        unsafe { (self.enter)(self.number, Op::Drop as i32, null(), 0, &mut { NIL }) };
    }
}

impl Runtime {
    fn new(world: &mut World) -> Result<Self, String> {
        let enter = dotnet::start()?;
        let items = world.resource::<ScriptApi>().items().to_vec();
        let names = items.iter().map(|item| {
            let kind = item.kind as i32 as f64;
            Data::List(vec![item.name.into(), kind.into()])
        });
        let (_held, mut args) = Held::hold(vec![Data::Nil, Data::List(names.collect())]);
        args[0] = Raw {
            kind: 5,
            a: answer as *const () as u64,
            ..NIL
        };
        let mut result = NIL;
        // Safety: the arguments live until the end of this function.
        let number = unsafe {
            let good = enter(0, Op::New as i32, args.as_ptr(), 2, &mut result);
            match (good, read(&result)) {
                (1, Data::Number(number)) => number as i64,
                (_, problem) => return Err(format!("C# did not start: {problem:?}")),
            }
        };
        Ok(Self {
            enter,
            number,
            items,
            known: HashSet::new(),
            resting: Vec::new(),
            scripted: world.query_filtered(),
            version: u64::MAX,
            next: None,
            broken: false,
            loaded: false,
            settings: BTreeMap::new(),
        })
    }

    /// Lends the world to C# while it does something.
    fn enter(&mut self, world: &mut World, op: Op, args: Vec<Data>) -> Result<Data, String> {
        let (_held, args) = Held::hold(args);
        let mut lent = Lent {
            world,
            items: &self.items,
            known: &mut self.known,
            held: Held::default(),
            panic: None,
        };
        let mut result = NIL;
        // A script can never run inside of another world's scripts, but if it
        // did, that world has to be there again afterwards.
        let before = LENT.replace((&raw mut lent).cast());
        // Safety: `args` and `lent` live until C# returned, and its answer is
        // valid until the next call.
        let (good, answer) = unsafe {
            let count = args.len() as i32;
            let good = (self.enter)(self.number, op as i32, args.as_ptr(), count, &mut result);
            (good != 0, read(&result))
        };
        LENT.set(before);
        if let Some(panic) = lent.panic {
            resume_unwind(panic);
        }
        match (good, answer) {
            (true, answer) => Ok(answer),
            (false, Data::Text(problem)) => Err(problem),
            (false, _) => Err("C# gave no reason".into()),
        }
    }

    /// Compiles files that changed, and loads them when that is done. The first
    /// time, a game waits for it.
    fn refresh(&mut self, world: &mut World, wait: bool) -> Result<(), String> {
        let files = world.resource::<ScriptFiles>();
        let changed = files.version != self.version;
        if changed {
            self.version = files.version;
            let files = files.files.iter().filter(|(name, _)| is_csharp(name));
            let files = files.map(|(name, file)| (name.clone(), file.text.clone()));
            self.next = Some(dotnet::build(files.collect()));
        }
        let Some(build) = &self.next else {
            return Ok(());
        };
        let Some(result) = build.result(wait && !self.loaded) else {
            return Ok(());
        };
        let reported = build.reported.swap(true, Ordering::Relaxed);
        self.next = None;
        self.settings.clear();
        self.broken = result.is_err();
        match result {
            Ok(path) => {
                let files = world.resource::<ScriptFiles>().names();
                let files = files.filter(|name| is_csharp(name)).map(Data::from);
                let args = vec![
                    Data::Text(path.to_string_lossy().into_owned()),
                    Data::List(files.collect()),
                ];
                self.enter(world, Op::Load, args)?;
                self.loaded = true;
            }
            Err(problems) if !reported => {
                problems.iter().for_each(|problem| log::error!("{problem}"));
            }
            Err(_) => {}
        }
        Ok(())
    }

    fn frame(
        &mut self,
        world: &mut World,
        method: &str,
        delta: f32,
        events: &[ScriptEvent],
    ) -> Result<(), String> {
        self.refresh(world, true)?;
        let letters = Letters::take(world, Language::CSharp);
        if !self.loaded {
            return Ok(());
        }
        let gone: Vec<Entity> = self.known.iter().copied().collect();
        let gone: Vec<Entity> = gone
            .into_iter()
            .filter(|&entity| world.get::<Scripts>(entity).is_none())
            .collect();
        if !gone.is_empty() {
            gone.iter().for_each(|entity| {
                self.known.remove(entity);
            });
            self.enter(world, Op::Forget, vec![gone.into()])?;
        }
        let new: Vec<Entity> = self
            .scripted
            .iter(world)
            .filter(|entity| !self.known.contains(entity))
            .collect();
        if !new.is_empty() {
            self.enter(world, Op::Create, vec![new.into()])?;
        }
        if let Some(resting) = new_resting(world, &self.known, &mut self.resting) {
            self.enter(world, Op::Rest, vec![resting.into()])?;
        }
        let run = |method: &str, delta: f32| vec![method.into(), delta.into()];
        self.enter(world, Op::Run, run("start", 0.0))?;
        let events = events
            .iter()
            .map(|event| (event.target, event.name, &event.arguments));
        let letters = letters
            .iter()
            .map(|letter| (letter.target, letter.name.as_str(), &letter.arguments));
        for (target, name, arguments) in events.chain(letters) {
            let args = vec![target.into(), name.into(), Data::List(arguments.clone())];
            self.enter(world, Op::Deliver, args)?;
        }
        self.enter(world, Op::Run, run(method, delta))?;
        Ok(())
    }

    fn settings_of(&mut self, world: &mut World, file: &str) -> Settings {
        self.refresh(world, false)?;
        if self.next.is_some() && !self.loaded {
            return Err(COMPILING.into());
        }
        if self.broken {
            return Err("There is a mistake in the C# scripts, see the console.".into());
        }
        if let Some(settings) = self.settings.get(file) {
            return settings.clone();
        }
        let found = self.enter(world, Op::Properties, vec![file.into()]);
        let settings = found.map(|found| settings_from(world, file, found));
        self.settings.insert(file.into(), settings.clone());
        settings
    }
}

/// Taken out while it is in use. `Err` if .NET does not work, which is only
/// reported once.
#[derive(Resource, Default)]
pub(crate) struct Slot(Option<Result<Runtime, String>>);

fn with_runtime<R>(
    world: &mut World,
    body: impl FnOnce(&mut Runtime, &mut World) -> Result<R, String>,
) -> Result<R, String> {
    let runtime = world.resource_mut::<Slot>().0.take();
    let mut runtime = runtime.unwrap_or_else(|| {
        let runtime = Runtime::new(world);
        if let Err(problem) = &runtime {
            log::error!("{problem}");
        }
        runtime
    });
    let result = match &mut runtime {
        Ok(runtime) => body(runtime, world),
        Err(problem) => Err(problem.clone()),
    };
    world.resource_mut::<Slot>().0 = Some(runtime);
    result
}

pub(crate) fn run(world: &mut World, method: &str, delta: f32, events: &[ScriptEvent]) {
    // Games without C# do not pay for it.
    if world.resource::<Slot>().0.is_none() {
        let files = world.resource::<ScriptFiles>();
        let exists = files.names().any(is_csharp);
        if !exists {
            return;
        }
        let used = |scripts: &Scripts| scripts.use_language(Language::CSharp);
        let mut all = world.query::<&Scripts>();
        if !all.iter(world).any(used) {
            return;
        }
    }
    let works = !matches!(world.resource::<Slot>().0, Some(Err(_)));
    let result = with_runtime(world, |runtime, world| {
        runtime.frame(world, method, delta, events)
    });
    if let (true, Err(problem)) = (works, result) {
        log::error!("could not run C# scripts: {problem}");
    }
}

pub(crate) fn properties(world: &mut World, file: &str) -> Settings {
    if world.resource::<Slot>().0.is_none() && !dotnet::is_ready() {
        return Err(COMPILING.into());
    }
    with_runtime(world, |runtime, world| runtime.settings_of(world, file))
}
