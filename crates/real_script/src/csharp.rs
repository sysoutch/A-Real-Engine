//! Runs C# scripts with .NET. The folder `csharp` holds the part that is
//! written in C#; its `Host.cs` is the other side of this file. How the two reach
//! each other is in `native.rs` on computers and in `browser.rs` in browsers.

#[cfg(target_arch = "wasm32")]
#[path = "csharp/browser.rs"]
mod wire;
#[cfg(not(target_arch = "wasm32"))]
#[path = "csharp/native.rs"]
mod wire;

use std::any::Any;
use std::cell::Cell;
use std::collections::{BTreeMap, HashSet};
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::ptr::null_mut;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use bevy_ecs::query::QueryState;
use real_engine::prelude::*;

use crate::api::{Item, ScriptApi};
use crate::core::is_resting;
use crate::data::Data;
use crate::{
    describe, is_csharp, new_resting, post, settings_from, Language, Letters, ScriptEvent,
    ScriptFiles, Scripts, Settings,
};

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
    /// Only on computers, for exports.
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    Needs,
}

// Calls to the engine that scripts do not see.
const SCRIPTS: i32 = -1;
const REPORT: i32 = -2;
const LOG: i32 = -3;
const SEND: i32 = -4;
const RESTING: i32 = -5;
const IS_PREFAB: i32 = -6;

use wire::{build, is_ready, Build, Wire};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use wire::{needs, Enter};

const COMPILING: &str = "The C# scripts are being compiled…";

/// What the engine lends to C# during a call.
struct Lent<'a> {
    world: &'a mut World,
    items: &'a [Item],
    known: &'a mut HashSet<Entity>,
    /// A crash in the engine must not travel through C#.
    panic: Option<Box<dyn Any + Send>>,
}

thread_local! {
    /// Points to a [`Lent`] while C# runs, except while it is in use.
    static LENT: Cell<*mut Lent<'static>> = const { Cell::new(null_mut()) };
}

/// Answers what C# asks while it runs. Both ways to reach C# come here.
fn answer(op: i32, data: &[Data]) -> Result<Data, String> {
    let pointer = LENT.replace(null_mut());
    if pointer.is_null() {
        return Err("the engine is busy".into());
    }
    // Safety: `enter` keeps this alive until C# returns, and taking the pointer
    // away above makes sure that nobody else uses it.
    let lent = unsafe { &mut *pointer };
    let answer = catch_unwind(AssertUnwindSafe(|| lent.answer(op, data)));
    let answer = answer.unwrap_or_else(|panic| {
        lent.panic.get_or_insert(panic);
        Err("the engine crashed".into())
    });
    LENT.set(pointer);
    answer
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
    wire: Wire,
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
        self.wire.enter(self.number, Op::Drop, Vec::new()).ok();
    }
}

impl Runtime {
    fn new(world: &mut World) -> Result<Self, String> {
        let wire = Wire::start()?;
        let items = world.resource::<ScriptApi>().items().to_vec();
        let names = items.iter().map(|item| {
            let kind = item.kind as i32 as f64;
            Data::List(vec![item.name.into(), kind.into()])
        });
        // The first one is where to reach the engine, which only `wire` knows.
        let args = vec![Data::Nil, Data::List(names.collect())];
        let number = match wire.enter(0, Op::New, args) {
            Ok(Data::Number(number)) => number as i64,
            problem => return Err(format!("C# did not start: {problem:?}")),
        };
        Ok(Self {
            wire,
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
        let mut lent = Lent {
            world,
            items: &self.items,
            known: &mut self.known,
            panic: None,
        };
        // A script can never run inside of another world's scripts, but if it
        // did, that world has to be there again afterwards.
        let before = LENT.replace((&raw mut lent).cast());
        let answer = self.wire.enter(self.number, op, args);
        LENT.set(before);
        if let Some(panic) = lent.panic {
            resume_unwind(panic);
        }
        answer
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
            self.next = Some(build(files.collect()));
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
    if world.resource::<Slot>().0.is_none() && !is_ready() {
        return Err(COMPILING.into());
    }
    with_runtime(world, |runtime, world| runtime.settings_of(world, file))
}
