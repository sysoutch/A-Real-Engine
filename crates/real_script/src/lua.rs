//! Runs Lua scripts. `prelude.lua` holds the part that is written in Lua.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};

use bevy_ecs::query::QueryState;
use omnilua::{
    Function, HostHooks, Lua, LuaVersion, Sandbox, SandboxConfig, Table, TripReason, Value,
    Variadic,
};
use real_engine::prelude::*;

use crate::api::{Item, Kind, ScriptApi};
use crate::core::{finish, Later};
use crate::data::{map, Data};
use crate::{Property, ScriptEvents, ScriptFiles, Scripts};

/// How much all scripts together may do in one go. Only endless loops get here,
/// after a few tenths of a second.
const MAX_INSTRUCTIONS: u64 = 30_000_000;
const MAX_MEMORY: usize = 512 << 20;
/// Tables inside tables that can be handed to the engine.
const MAX_DEPTH: u32 = 16;

// Calls to the engine that scripts do not see.
const SOURCE: i64 = -1;
const SCRIPTS: i64 = -2;
const REPORT: i64 = -3;
const LOG: i64 = -4;

type LuaResult<T> = omnilua::Result<T>;
type Settings = Result<Vec<(String, Property)>, String>;

/// Stored outside the ECS's shared resources, because Lua stays on one thread.
struct Runtime {
    lua: Lua,
    sandbox: Sandbox,
    items: Vec<Item>,
    /// The functions at the end of `prelude.lua`.
    engine: Table,
    run: Function,
    bind: Function,
    vec: Function,
    entity: Function,
    vec_type: Table,
    entity_type: Table,
    /// Objects whose scripts were created.
    known: RefCell<HashSet<Entity>>,
    scripted: QueryState<Entity, With<Scripts>>,
    /// The version of [`ScriptFiles`] that is loaded.
    version: u64,
    settings: BTreeMap<String, Settings>,
}

impl Runtime {
    fn new(world: &mut World) -> LuaResult<Self> {
        let lua = Lua::with_hooks_versioned(HostHooks::new(), LuaVersion::V54)?;
        let sandbox = lua.install_sandbox(SandboxConfig {
            instruction_limit: Some(MAX_INSTRUCTIONS),
            memory_limit_bytes: Some(MAX_MEMORY),
            check_interval: 1000,
            remove_globals: Vec::new(),
        })?;
        let items = world.resource::<ScriptApi>().items().to_vec();
        let list = lua.create_table()?;
        for item in &items {
            let entry = lua.create_table()?;
            entry.set("name", item.name)?;
            let kind = match item.kind {
                Kind::Function => "function",
                Kind::Method => "method",
                Kind::Get => "get",
                Kind::Set => "set",
            };
            entry.set("kind", kind)?;
            list.push(entry)?;
        }
        let ops = lua.create_table()?;
        for (name, number) in [
            ("source", SOURCE),
            ("scripts", SCRIPTS),
            ("report", REPORT),
            ("log", LOG),
        ] {
            ops.set(name, number)?;
        }
        let engine: Table = lua
            .load(include_str!("prelude.lua"))
            .set_name("@engine")
            .into_function()?
            .call((list, ops))?;
        // Without this, every run of a game would have the same "random" events.
        let now = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH);
        let seed = now.map_or(0, |time| time.as_micros() as i64);
        let random: Table = lua.globals().get("math")?;
        random
            .get::<_, Function>("randomseed")?
            .call::<_, ()>(seed)?;
        Ok(Self {
            run: engine.get("run")?,
            bind: engine.get("bind")?,
            vec: engine.get("vec")?,
            entity: engine.get("entity")?,
            vec_type: engine.get("vec_type")?,
            entity_type: engine.get("entity_type")?,
            known: RefCell::default(),
            scripted: world.query_filtered(),
            version: world.resource::<ScriptFiles>().version,
            settings: BTreeMap::new(),
            engine,
            items,
            sandbox,
            lua,
        })
    }

    // ------------------------------------------------------------------- values

    fn to_lua(&self, data: Data) -> LuaResult<Value> {
        Ok(match data {
            Data::Nil => Value::Nil,
            Data::Bool(value) => Value::Boolean(value),
            Data::Number(value) => Value::Number(value),
            Data::Text(value) => Value::String(self.lua.create_string(value)?),
            Data::Vector(v) => self.vec.call((v.x as f64, v.y as f64, v.z as f64))?,
            Data::Entity(entity) => self.entity.call(entity.to_bits() as i64)?,
            Data::List(values) => {
                let table = self.lua.create_table()?;
                for value in values {
                    table.push(self.to_lua(value)?)?;
                }
                Value::Table(table)
            }
            Data::Map(values) => {
                let table = self.lua.create_table()?;
                for (key, value) in values {
                    table.raw_set(key, self.to_lua(value)?)?;
                }
                Value::Table(table)
            }
        })
    }

    fn to_data(&self, value: Value, depth: u32) -> Result<Data, String> {
        let text = |error: omnilua::Error| error.to_string();
        Ok(match value {
            Value::Nil => Data::Nil,
            Value::Boolean(value) => Data::Bool(value),
            Value::Integer(value) => Data::Number(value as f64),
            Value::Number(value) => Data::Number(value),
            Value::String(value) => {
                Data::Text(String::from_utf8_lossy(&value.as_bytes().map_err(text)?).into_owned())
            }
            Value::Table(table) => {
                let kind = table.get_metatable().map_err(text)?;
                if kind.as_ref() == Some(&self.vec_type) {
                    let part = |name| match table.raw_get::<_, Value>(name) {
                        Ok(Value::Number(value)) => Ok(value as f32),
                        Ok(Value::Integer(value)) => Ok(value as f32),
                        _ => Err(format!("the `{name}` of a vector is not a number")),
                    };
                    return Ok(Data::Vector(Vec3::new(part("x")?, part("y")?, part("z")?)));
                }
                if kind.as_ref() == Some(&self.entity_type) {
                    let id: i64 = table.raw_get("id").map_err(text)?;
                    return Entity::try_from_bits(id as u64)
                        .map(Data::Entity)
                        .ok_or_else(|| "this is not an object".into());
                }
                if depth == 0 {
                    return Err("there are too many tables inside each other".into());
                }
                let length = table.len().map_err(text)?;
                if length > 0 {
                    let item = |index| {
                        let value = table.raw_get::<_, Value>(index).map_err(text)?;
                        self.to_data(value, depth - 1)
                    };
                    let items: Result<_, _> = (1..=length as i64).map(item).collect();
                    return Ok(Data::List(items?));
                }
                let mut fields = BTreeMap::new();
                for (key, value) in table.raw_pairs().map_err(text)? {
                    let Value::String(key) = key else {
                        return Err("the names in this table have to be text".into());
                    };
                    let key = key.to_str().map_err(text)?;
                    fields.insert(key, self.to_data(value, depth - 1)?);
                }
                Data::Map(fields)
            }
            _ => return Err("functions cannot be used here".into()),
        })
    }

    // -------------------------------------------------------------- calls to Rust

    /// Everything Lua asks the engine for ends up here.
    fn answer(&self, world: &mut World, op: i64, args: Vec<Value>) -> Result<Data, String> {
        let item = match op {
            1.. => Some(self.items.get(op as usize - 1).ok_or("unknown function")?),
            _ => None,
        };
        // Properties are used so often that they have a faster way: objects
        // come as their number, and vectors as three numbers.
        if let (Some(item), Some(Value::Integer(id))) = (item, args.first()) {
            if matches!(item.kind, Kind::Get | Kind::Set) {
                let object = Entity::try_from_bits(*id as u64).ok_or("this is not an object")?;
                let mut data = [Data::Entity(object), Data::Nil];
                if let [_, x, y, z] = args.as_slice() {
                    let number = |value: &Value| match value {
                        Value::Number(value) => Ok(*value as f32),
                        Value::Integer(value) => Ok(*value as f32),
                        _ => Err("a part of the vector is not a number"),
                    };
                    data[1] = Vec3::new(number(x)?, number(y)?, number(z)?).into();
                } else if let Some(value) = args.into_iter().nth(1) {
                    data[1] = self.to_data(value, MAX_DEPTH)?;
                }
                return (item.run)(world, &data);
            }
        }
        let mut data = Vec::with_capacity(args.len());
        for (index, value) in args.into_iter().enumerate() {
            let value = self
                .to_data(value, MAX_DEPTH)
                .map_err(|problem| format!("argument {}: {problem}", index + 1))?;
            data.push(value);
        }
        if let Some(item) = item {
            return (item.run)(world, &data);
        }
        let text = |index: usize| match data.get(index) {
            Some(Data::Text(text)) => text.as_str(),
            _ => "",
        };
        Ok(match op {
            SOURCE => {
                let files = &world.resource::<ScriptFiles>().files;
                find_file(files.keys().map(String::as_str), text(0)).map_or(Data::Nil, |name| {
                    map([("file", name.into()), ("text", (&*files[name].text).into())])
                })
            }
            SCRIPTS => {
                let Some(Data::Entity(entity)) = data.first() else {
                    return Ok(Data::Nil);
                };
                let Some(scripts) = world.get::<Scripts>(*entity) else {
                    return Ok(Data::Nil);
                };
                self.known.borrow_mut().insert(*entity);
                let enabled = scripts.0.iter().filter(|script| script.enabled);
                let describe = |script: &crate::Script| {
                    let values = script.values.clone().into_iter();
                    let values = values.map(|(name, value)| (name, value.into()));
                    map([
                        ("file", script.file.clone().into()),
                        ("values", Data::Map(values.collect())),
                    ])
                };
                Data::List(enabled.map(describe).collect())
            }
            REPORT => {
                let (file, problem) = (text(0), text(1));
                let problem = match self.sandbox.tripped() {
                    Some(reason) => stopped(reason),
                    None => shorten(problem),
                };
                if problem.starts_with(file) {
                    log::error!("{problem}");
                } else {
                    log::error!("{file}: {problem}");
                }
                Data::Nil
            }
            _ => {
                log::info!("{}", text(0));
                Data::Nil
            }
        })
    }

    /// Lends the world to Lua while `body` runs.
    fn enter<R>(&self, world: &mut World, body: impl FnOnce() -> LuaResult<R>) -> LuaResult<R> {
        self.sandbox.reset();
        let world = &RefCell::new(world);
        self.lua.scope(|scope| {
            let host = scope.create_function(
                &self.lua,
                move |_, (op, args): (i64, Variadic<Value>)| -> LuaResult<Variadic<Value>> {
                    let answer = match world.try_borrow_mut() {
                        Ok(mut world) => self.answer(&mut world, op, args.into_vec()),
                        Err(_) => Err("the engine is busy".into()),
                    };
                    let good = Value::Boolean(answer.is_ok());
                    let values = match answer.unwrap_or_else(Data::Text) {
                        Data::Vector(v) => {
                            let [x, y, z] = v.to_array().map(|part| Value::Number(part.into()));
                            vec![good, x, y, z]
                        }
                        data => vec![good, self.to_lua(data)?],
                    };
                    Ok(values.into())
                },
            )?;
            self.bind.call::<_, ()>(&host)?;
            body()
        })
    }

    // ------------------------------------------------------------ calls to Lua

    /// Called when Lua gave up in the middle of a script, which happens when it
    /// used up its time or memory. Returns where to go on.
    fn stopped(&self, error: omnilua::Error) -> LuaResult<i64> {
        let problem = match self.sandbox.tripped() {
            Some(reason) => {
                self.lua.gc_collect();
                stopped(reason)
            }
            None => error.to_string(),
        };
        self.sandbox.reset();
        self.engine
            .get::<_, Function>("blame")?
            .call(problem.as_str())
    }

    /// Calls one of the prelude's functions that take a list of objects.
    fn call_with(&self, function: &str, entities: Vec<Entity>) -> LuaResult<()> {
        let function: Function = self.engine.get(function)?;
        let result = function.call::<_, ()>(self.to_lua(entities.into())?);
        if let Err(error) = result {
            self.stopped(error)?;
        }
        Ok(())
    }

    fn run_all(&self, method: &str, delta: f32) -> LuaResult<()> {
        let mut from = 1;
        while let Err(error) = self.run.call::<_, ()>((method, delta as f64, from)) {
            from = self.stopped(error)?;
        }
        Ok(())
    }

    /// Loads files that changed.
    fn refresh(&mut self, world: &mut World) -> LuaResult<()> {
        let files = world.resource::<ScriptFiles>();
        if files.version == self.version {
            return Ok(());
        }
        let changed: Vec<Data> = files
            .files
            .iter()
            .filter(|(_, file)| file.version > self.version)
            .map(|(name, _)| name.as_str().into())
            .collect();
        self.version = files.version;
        self.settings.clear();
        let reload: Function = self.engine.get("reload")?;
        let this = &*self;
        this.enter(world, || {
            let changed = this.to_lua(Data::List(changed))?;
            if let Err(error) = reload.call::<_, ()>(changed) {
                this.stopped(error)?;
            }
            Ok(())
        })
    }

    fn frame(&mut self, world: &mut World, method: &str, delta: f32) -> LuaResult<()> {
        self.refresh(world)?;
        let mut gone = Vec::new();
        self.known.borrow_mut().retain(|&entity| {
            let stays = world.get::<Scripts>(entity).is_some();
            if !stays {
                gone.push(entity);
            }
            stays
        });
        let known = self.known.borrow();
        let new: Vec<Entity> = self
            .scripted
            .iter(world)
            .filter(|entity| !known.contains(entity))
            .collect();
        drop(known);
        let events = match method {
            "update" => std::mem::take(&mut world.resource_mut::<ScriptEvents>().0),
            _ => Vec::new(),
        };

        let this = &*self;
        this.enter(world, || {
            if !gone.is_empty() {
                this.call_with("drop", gone)?;
            }
            if !new.is_empty() {
                this.call_with("create", new)?;
            }
            this.run_all("start", 0.0)?;
            if !events.is_empty() {
                let deliver: Function = this.engine.get("deliver")?;
                for event in events {
                    let mut values = vec![Data::Entity(event.target), event.name.into()];
                    values.extend(event.arguments);
                    let values: LuaResult<Vec<Value>> =
                        values.into_iter().map(|value| this.to_lua(value)).collect();
                    if let Err(error) = deliver.call::<_, ()>(Variadic::from(values?)) {
                        this.stopped(error)?;
                    }
                }
            }
            this.run_all(method, delta)
        })
    }

    fn settings_of(&mut self, world: &mut World, file: &str) -> LuaResult<Settings> {
        self.refresh(world)?;
        if let Some(settings) = self.settings.get(file) {
            return Ok(settings.clone());
        }
        let read: Function = self.engine.get("properties")?;
        let this = &*self;
        let found = this.enter(world, || match read.call::<_, Value>(file) {
            Ok(found) => Ok(this.to_data(found, MAX_DEPTH)),
            Err(error) => this.stopped(error).map(|_| Err("it was stopped".into())),
        })?;
        let settings = match found {
            Ok(Data::List(list)) => {
                let files = &world.resource::<ScriptFiles>().files;
                let source = files.get(file).map_or("", |file| &*file.text);
                Ok(in_order(list, source))
            }
            // An empty table: nothing to change.
            Ok(Data::Map(_)) => Ok(Vec::new()),
            _ => Err("This script has a mistake, see the console.".to_string()),
        };
        self.settings.insert(file.into(), settings.clone());
        Ok(settings)
    }
}

/// Lua tables have no order, so use the one in the file.
fn in_order(list: Vec<Data>, source: &str) -> Vec<(String, Property)> {
    let property = |data| {
        let Data::Map(mut fields) = data else {
            return None;
        };
        let value = match fields.remove("value")? {
            Data::Bool(value) => Property::Bool(value),
            Data::Number(value) => Property::Number(value),
            Data::Text(value) => Property::Text(value),
            Data::Vector(value) => Property::Vector(value),
            _ => return None,
        };
        match fields.remove("name")? {
            Data::Text(name) => Some((name, value)),
            _ => None,
        }
    };
    let mut settings: Vec<_> = list.into_iter().filter_map(property).collect();
    let words: Vec<&str> = source
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .collect();
    settings.sort_by_cached_key(|(name, _)| {
        let place = words.iter().position(|word| word == name);
        (place.unwrap_or(usize::MAX), name.clone())
    });
    settings
}

/// Finds "scripts/util.lua" as "util", "util.lua", "scripts/util" or
/// "scripts.util".
fn find_file<'a>(names: impl Iterator<Item = &'a str> + Clone, wanted: &str) -> Option<&'a str> {
    let slashes = wanted.replace('.', "/");
    let complete = [
        wanted.to_string(),
        format!("{wanted}.lua"),
        format!("{slashes}.lua"),
        format!("scripts/{slashes}.lua"),
    ];
    complete
        .iter()
        .find_map(|wanted| names.clone().find(|name| name == wanted))
}

fn stopped(reason: TripReason) -> String {
    match reason {
        TripReason::Instructions => "ran for too long and was stopped. Is there an endless loop?",
        TripReason::Memory => "used too much memory and was stopped",
    }
    .into()
}

/// Leaves out the engine's own part of a traceback.
fn shorten(problem: &str) -> String {
    let useful = problem
        .lines()
        .filter(|line| !line.contains("engine:") && !line.contains("[C]"));
    let lines: Vec<&str> = useful.collect();
    // The heading alone says nothing.
    let lines = match lines.as_slice() {
        [rest @ .., last] if last.trim() == "stack traceback:" => rest,
        all => all,
    };
    lines.join("\n").replace('\t', "    ")
}

/// Runs `body` with the runtime, which is taken out of the world meanwhile.
fn with_runtime<R>(
    world: &mut World,
    body: impl FnOnce(&mut Runtime, &mut World) -> LuaResult<R>,
) -> Result<R, String> {
    let mut runtime = match world.remove_non_send::<Runtime>() {
        Some(runtime) => runtime,
        None => Runtime::new(world).map_err(|error| error.to_string())?,
    };
    let result = body(&mut runtime, world).map_err(|error| error.to_string());
    world.insert_non_send(runtime);
    result
}

fn run(world: &mut World, method: &str, delta: f32) {
    // Games without scripts do not pay for them.
    if !world.contains_non_send::<Runtime>() {
        let mut scripted = world.query_filtered::<(), With<Scripts>>();
        if scripted.iter(world).next().is_none() {
            world.resource_mut::<ScriptEvents>().0.clear();
            return;
        }
    }
    let result = with_runtime(world, |runtime, world| runtime.frame(world, method, delta));
    if let Err(error) = result {
        log::error!("could not run scripts: {error}");
    }
    finish(world);
}

pub(crate) fn fixed_update(world: &mut World) {
    let delta = world.resource::<Time>().fixed_delta;
    run(world, "fixed_update", delta);
}

pub(crate) fn update(world: &mut World) {
    let delta = world.resource::<Time>().delta;
    run(world, "update", delta);
}

/// The settings that a script offers, with their usual values. For editors.
pub fn properties(world: &mut World, file: &str) -> Settings {
    let known = world.resource::<ScriptFiles>().files.contains_key(file);
    if !known {
        return Err("This file does not exist.".into());
    }
    let settings = with_runtime(world, |runtime, world| runtime.settings_of(world, file));
    // A script could have asked for something while it was loaded.
    *world.resource_mut::<Later>() = Later::default();
    settings.and_then(|settings| settings)
}
