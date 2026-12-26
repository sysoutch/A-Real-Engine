//! Runs JavaScript and TypeScript. `prelude.js` holds the part that is written
//! in JavaScript, and `parse.rs` takes out types and imports before. What runs
//! the code is the only part that differs: the browser itself, or QuickJS on
//! computers. Both offer the same `Host`.

mod canvas;
mod glsl;
mod letters;
mod lex;
mod parse;
#[cfg(test)]
mod tests;
mod three;
#[cfg(test)]
mod three_tests;
mod types;

#[cfg(target_arch = "wasm32")]
#[path = "browser.rs"]
mod host;
#[cfg(not(target_arch = "wasm32"))]
#[path = "quickjs.rs"]
mod host;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashSet};
use std::ptr::null_mut;
use std::rc::Rc;
use std::sync::Arc;

use bevy_ecs::query::QueryState;
use real_engine::prelude::*;

use self::host::Host;
use self::three::{Numbers, Shown};
use crate::api::{Item, Kind, ScriptApi};
use crate::data::{map, Data};
use crate::{
    describe, new_resting, post, settings_from, Language, Letters, ScriptEvent, ScriptFiles,
    Scripts, Settings,
};

pub(crate) use self::types::{camel_case, type_of};
pub use self::types::{signatures, type_definitions, without_types};

/// Fonts for text in the canvases of pages, with the names of their files.
#[derive(Resource, Default)]
pub struct PageFonts(pub Vec<(String, Arc<Vec<u8>>)>);

const PRELUDE: &str = include_str!("prelude.js");

/// The kinds of values that are more than one simple value, as in `prelude.js`.
/// They are lists that start with one of these numbers.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tag {
    Problem = 0,
    Vector = 4,
    Entity = 5,
    List = 6,
    Map = 7,
}

impl Tag {
    fn of(number: f64) -> Option<Self> {
        [
            Self::Problem,
            Self::Vector,
            Self::Entity,
            Self::List,
            Self::Map,
        ]
        .into_iter()
        .find(|tag| *tag as u8 as f64 == number)
    }
}

/// An object's number as two, because numbers in JavaScript only have 53 bits.
fn halves(entity: Entity) -> (f64, f64) {
    let bits = entity.to_bits();
    (bits as u32 as f64, (bits >> 32) as f64)
}

fn whole(low: f64, high: f64) -> Result<Entity, String> {
    let bits = low as u32 as u64 | (high as u32 as u64) << 32;
    Entity::try_from_bits(bits).ok_or_else(|| "this is not an object".into())
}

// Calls to the engine that scripts do not see.
const FIND: i32 = -1;
const CODE: i32 = -2;
const SCRIPTS: i32 = -3;
const REPORT: i32 = -4;
const LOG: i32 = -5;
const SEND: i32 = -6;
const THREE: i32 = -7;
const CANVAS: i32 = -8;

/// What JavaScript is told once, before any script runs: the functions of the
/// engine, and the numbers of the internal ones.
fn introduction(items: &[Item]) -> [Data; 2] {
    let kind = |kind| match kind {
        Kind::Function => "function",
        Kind::Method => "method",
        Kind::Get => "get",
        Kind::Set => "set",
    };
    let items = items
        .iter()
        .map(|item| map([("name", item.name.into()), ("kind", kind(item.kind).into())]));
    let ops = [
        ("find", FIND),
        ("code", CODE),
        ("scripts", SCRIPTS),
        ("report", REPORT),
        ("log", LOG),
        ("send", SEND),
        ("three", THREE),
        ("canvas", CANVAS),
    ];
    [
        Data::List(items.collect()),
        map(ops.map(|(name, op)| (name, Data::Number(op.into())))),
    ]
}

/// What the engine lends to JavaScript during a call.
struct Lent<'a> {
    world: &'a mut World,
    items: &'a [Item],
    known: &'a mut HashSet<Entity>,
}

thread_local! {
    /// Points to a [`Lent`] while JavaScript runs, except while it is in use.
    static LENT: Cell<*mut Lent<'static>> = const { Cell::new(null_mut()) };
}

/// Everything JavaScript asks the engine for ends up here.
fn answer(op: i32, data: &[Data]) -> Result<Data, String> {
    // Drawing into memory needs no world, so promises can do it too.
    if op == CANVAS {
        return canvas::command(data);
    }
    let pointer = LENT.replace(null_mut());
    if pointer.is_null() {
        // Showing something needs no world, so promises can do it too.
        if let (LOG, [Data::Text(level), Data::Text(text)]) = (op, data) {
            show(level, text);
            return Ok(Data::Nil);
        }
        if let (REPORT, [Data::Text(file), Data::Text(problem)]) = (op, data) {
            let placed = problem.contains(".js:") || problem.contains(".ts:");
            match placed {
                true => log::error!("{problem}"),
                false => log::error!("{file}: {problem}"),
            }
            return Ok(Data::Nil);
        }
        return Err(
            "the engine does not listen after an `await` or in a promise. Use this.after or \
             this.task instead. A script for three.js does it in its next frame: setTimeout(…) \
             or requestAnimationFrame(…)"
                .into(),
        );
    }
    // Safety: `Runtime::enter` keeps this alive until JavaScript returns, and
    // taking the pointer away above makes sure that nobody else uses it.
    let lent = unsafe { &mut *pointer };
    let answer = lent.answer(op, data);
    LENT.set(pointer);
    // The other languages say nil.
    answer.map_err(|problem| problem.replace("not nil", "not null"))
}

/// The world, for what passes many numbers at once.
fn with_world<R>(run: impl FnOnce(&mut World) -> Result<R, String>) -> Result<R, String> {
    let pointer = LENT.replace(null_mut());
    if pointer.is_null() {
        return Err("the engine only listens while it runs a script".into());
    }
    // Safety: as in `answer`.
    let result = run(unsafe { &mut *pointer }.world);
    LENT.set(pointer);
    result
}

fn pour(op: i32, lists: &[Numbers]) -> Result<Data, String> {
    if op >= canvas::FIRST_OP {
        return canvas::pour(op, lists);
    }
    with_world(|world| three::pour(world, op, lists))
}

fn pull(kind: &str, name: &str, part: usize) -> Result<Numbers, String> {
    if kind == "canvas" {
        return canvas::read(name);
    }
    with_world(|world| three::pull(world, kind, name, part))
}

fn show(level: &str, text: &str) {
    match level {
        "error" => log::error!("{text}"),
        "warn" => log::warn!("{text}"),
        _ => log::info!("{text}"),
    }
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
            (FIND, _) => {
                let files = self.world.resource::<ScriptFiles>();
                let (wanted, user) = (text(0), text(1));
                // Files of the project go first, also when they are called three.
                let own = match three::is_built_in(user) {
                    true => None,
                    false => find_file(files, wanted, user),
                };
                return Ok(own
                    .or_else(|| three::find(wanted, user).map(str::to_string))
                    .into());
            }
            (CODE, _) => {
                let file = text(0);
                let files = &self.world.resource::<ScriptFiles>().files;
                let source = match files.get(file) {
                    Some(source) => &*source.text,
                    None => three::text(file).ok_or("there is no such file")?,
                };
                let typescript = file.to_ascii_lowercase().ends_with(".ts");
                let waits = matches!(data.get(1), Some(Data::Bool(true)));
                return parse::prepare(source, typescript, waits)
                    .map(Data::Text)
                    .map_err(|(line, problem)| format!("{file}:{line}: {problem}"));
            }
            (SCRIPTS, [Data::Entity(entity), ..]) => {
                let Some(scripts) = self.world.get::<Scripts>(*entity) else {
                    return Ok(Data::Nil);
                };
                self.known.insert(*entity);
                return Ok(describe(scripts, Language::JavaScript));
            }
            (REPORT, _) => {
                let (file, problem) = (text(0), text(1));
                // Mistakes can also be in files that this one uses.
                let files = self.world.resource::<ScriptFiles>();
                let placed = files.names().any(|name| {
                    let rest = problem.strip_prefix(name);
                    rest.is_some_and(|rest| rest.starts_with(':'))
                });
                match placed {
                    true => log::error!("{problem}"),
                    false => log::error!("{file}: {problem}"),
                }
            }
            (LOG, _) => show(text(0), text(1)),
            (THREE, _) => return three::command(self.world, data),
            (SEND, [Data::Entity(target), Data::Text(name), arguments @ ..]) => {
                post(self.world, Language::JavaScript, *target, name, arguments);
            }
            _ => {}
        }
        Ok(Data::Nil)
    }
}

/// Finds what a script imports: "./util.js" next to itself, "../util", or from
/// the project's folder, "scripts/util.js" or just "util".
fn find_file(files: &ScriptFiles, wanted: &str, user: &str) -> Option<String> {
    let folder = user.rsplit_once('/').map_or("", |(folder, _)| folder);
    let mut parts: Vec<&str> = Vec::new();
    if wanted.starts_with('.') {
        parts.extend(folder.split('/').filter(|part| !part.is_empty()));
    }
    for part in wanted.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    let path = parts.join("/");
    let mut paths = vec![path.clone()];
    if !wanted.starts_with('.') {
        paths.push(format!("scripts/{path}"));
    }
    // TypeScript files are often imported with the ending they would get.
    let known = |name: &String| {
        files.files.contains_key(name) && Language::of(name) == Language::JavaScript
    };
    paths.iter().find_map(|path| {
        let bare = path.strip_suffix(".js").unwrap_or(path);
        let names = [
            path.clone(),
            format!("{path}.js"),
            format!("{path}.ts"),
            format!("{bare}.ts"),
        ];
        names.into_iter().find(known)
    })
}

/// The JavaScript scripts of one world.
struct Runtime {
    host: Host,
    items: Vec<Item>,
    /// Objects whose scripts were created.
    known: HashSet<Entity>,
    resting: Vec<Entity>,
    scripted: QueryState<Entity, With<Scripts>>,
    /// The version of [`ScriptFiles`] that is loaded.
    version: u64,
    settings: BTreeMap<String, Settings>,
    /// Files for a three.js page are on their way, and making something of them
    /// can take longer than a frame.
    is_loading: bool,
    studio: Rc<RefCell<canvas::Studio>>,
    /// How many of the [`PageFonts`] pages know already.
    fonts: usize,
}

impl Runtime {
    fn new(world: &mut World) -> Result<Self, String> {
        let items = world.resource::<ScriptApi>().items().to_vec();
        Ok(Self {
            host: Host::new(PRELUDE, &introduction(&items))?,
            items,
            known: HashSet::new(),
            resting: Vec::new(),
            scripted: world.query_filtered(),
            version: world.resource::<ScriptFiles>().version,
            settings: BTreeMap::new(),
            is_loading: false,
            studio: Rc::default(),
            fonts: 0,
        })
    }

    /// Calls one of the functions at the end of `prelude.js`, and lends the
    /// world to JavaScript meanwhile.
    fn enter(&mut self, world: &mut World, name: &str, data: &[Data]) -> Result<Data, String> {
        canvas::enter(&self.studio);
        let mut lent = Lent {
            world,
            items: &self.items,
            known: &mut self.known,
        };
        /// Puts back what was there before, also when something crashes.
        struct Before(*mut Lent<'static>);
        impl Drop for Before {
            fn drop(&mut self) {
                LENT.set(self.0);
            }
        }
        let _before = Before(LENT.replace((&raw mut lent).cast()));
        let starts = matches!(data.first(), Some(Data::Text(method)) if method == "start");
        self.host.be_patient(starts || self.is_loading);
        self.host.call(name, data)
    }

    /// Calls it, and lets the script rest that had to be stopped if there was
    /// one. Returns where to go on in that case.
    fn try_enter(
        &mut self,
        world: &mut World,
        name: &str,
        data: &[Data],
    ) -> Result<Option<f64>, String> {
        let Err(problem) = self.enter(world, name, data) else {
            return Ok(None);
        };
        match self.enter(world, "blame", &[problem.into()])? {
            Data::Number(from) => Ok(Some(from)),
            _ => Ok(None),
        }
    }

    fn run_all(&mut self, world: &mut World, method: &str, delta: f32) -> Result<(), String> {
        let mut from = 0.0;
        while let Some(next) =
            self.try_enter(world, "run", &[method.into(), delta.into(), from.into()])?
        {
            from = next;
        }
        Ok(())
    }

    /// Loads files that changed.
    fn refresh(&mut self, world: &mut World) -> Result<(), String> {
        let files = world.resource::<ScriptFiles>();
        if files.version == self.version {
            return Ok(());
        }
        let version = self.version;
        let changed: Vec<Data> = files
            .files
            .iter()
            .filter(|(name, file)| {
                file.version > version && Language::of(name) == Language::JavaScript
            })
            .map(|(name, _)| name.as_str().into())
            .collect();
        self.version = files.version;
        self.settings.clear();
        self.try_enter(world, "reload", &changed).map(|_| ())
    }

    fn frame(
        &mut self,
        world: &mut World,
        method: &str,
        delta: f32,
        events: &[ScriptEvent],
    ) -> Result<(), String> {
        self.refresh(world)?;
        if let Some(fonts) = world.get_resource::<PageFonts>() {
            for (file, bytes) in fonts.0.iter().skip(self.fonts) {
                letters::add(file, bytes.clone());
            }
            self.fonts = fonts.0.len();
        }
        let mut gone: Vec<Data> = Vec::new();
        self.known.retain(|&entity| {
            let stays = world.get::<Scripts>(entity).is_some();
            if !stays {
                gone.push(entity.into());
            }
            stays
        });
        let new: Vec<Data> = self
            .scripted
            .iter(world)
            .filter(|entity| !self.known.contains(entity))
            .map(Data::from)
            .collect();
        let events = events
            .iter()
            .map(|event| (event.target, event.name.into(), event.arguments.clone()));
        let letters = Letters::take(world, Language::JavaScript).into_iter();
        let letters = letters.map(|letter| (letter.target, letter.name, letter.arguments));
        let events: Vec<_> = events.chain(letters).collect();

        if !gone.is_empty() {
            self.try_enter(world, "drop", &gone)?;
        }
        if !new.is_empty() {
            self.try_enter(world, "create", &new)?;
        }
        if let Some(resting) = new_resting(world, &self.known, &mut self.resting) {
            let resting: Vec<Data> = resting.into_iter().map(Data::from).collect();
            self.try_enter(world, "rest", &resting)?;
        }
        self.run_all(world, "start", 0.0)?;
        for (target, name, arguments) in events {
            let mut data = vec![Data::Entity(target), Data::Text(name)];
            data.extend(arguments);
            self.try_enter(world, "deliver", &data)?;
        }
        self.run_all(world, method, delta)?;
        // Only if some script uses three.js.
        if method == "update" && world.contains_resource::<Shown>() {
            match self.enter(world, "page", &[]) {
                Ok(loads) => self.is_loading = matches!(loads, Data::Bool(true)),
                Err(problem) => {
                    self.enter(world, "blame", &[problem.into()])?;
                }
            }
            three::draw(world);
        }
        Ok(())
    }

    fn settings_of(&mut self, world: &mut World, file: &str) -> Settings {
        self.refresh(world)?;
        if let Some(settings) = self.settings.get(file) {
            return settings.clone();
        }
        let settings = match self.enter(world, "properties", &[file.into()]) {
            Ok(answer @ Data::List(_)) => Ok(settings_from(world, file, answer)),
            Ok(_) => Err("This script has a mistake, see the console.".to_string()),
            Err(problem) => {
                log::error!("{file}: {problem}");
                self.enter(world, "blame", &[problem.into()])?;
                Err("It was stopped, see the console.".into())
            }
        };
        self.settings.insert(file.into(), settings.clone());
        settings
    }
}

/// Runs `body` with the runtime, which is taken out of the world meanwhile.
fn with_runtime<R>(
    world: &mut World,
    body: impl FnOnce(&mut Runtime, &mut World) -> Result<R, String>,
) -> Result<R, String> {
    let mut runtime = match world.remove_non_send::<Runtime>() {
        Some(runtime) => runtime,
        None => Runtime::new(world)?,
    };
    let result = body(&mut runtime, world);
    world.insert_non_send(runtime);
    result
}

pub(crate) fn run(world: &mut World, method: &str, delta: f32, events: &[ScriptEvent]) {
    // Games without JavaScript do not pay for it.
    if !world.contains_non_send::<Runtime>() {
        let used = |scripts: &Scripts| scripts.use_language(Language::JavaScript);
        let mut scripted = world.query::<&Scripts>();
        if !scripted.iter(world).any(used) {
            return;
        }
    }
    let result = with_runtime(world, |runtime, world| {
        runtime.frame(world, method, delta, events)
    });
    if let Err(problem) = result {
        log::error!("could not run JavaScript: {problem}");
    }
}

pub(crate) fn properties(world: &mut World, file: &str) -> Settings {
    with_runtime(world, |runtime, world| runtime.settings_of(world, file))
}
