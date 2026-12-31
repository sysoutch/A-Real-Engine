//! JavaScript on computers with the feature `v8`: V8 compiles scripts while
//! they run, as Chrome does. Large games are several times faster with it than
//! with QuickJS, but it makes the program a good deal larger.

#[cfg(feature = "profile")]
#[path = "v8/profile.rs"]
mod profile;
#[cfg(feature = "profile")]
#[path = "v8/slow.rs"]
mod slow;

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Once, PoisonError, Weak};
use std::time::{Duration, Instant};

use real_engine::prelude::Vec3;
use v8::script_compiler::{self, CompileOptions, NoCacheReason, Source};
use v8::{
    Array, ArrayBuffer, Context, ContextScope, Float32Array, Function, FunctionCallbackArguments,
    Global, Isolate, IsolateHandle, Local, Object, OwnedIsolate, PinScope, Platform, Promise,
    ReturnValue, ScriptOrigin, Uint32Array, Uint8Array, Value,
};

use super::stack::room_to_call;
use super::three::Numbers;
use super::{answer, halves, whole, Tag, LENT};
use crate::data::Data;

/// For objects. The numbers of typed lists are not part of it.
const MAX_MEMORY: usize = 1 << 30;
/// What a script that used too much gets on top, to come to its end.
const MEMORY_TO_STOP: usize = 64 << 20;

/// How often somebody looks whether a script takes too long.
const LOOK_EVERY: Duration = Duration::from_millis(50);

/// Threads that compile and clean up beside the game. Games need the others.
const HELPERS: u32 = 4;

/// How long V8 may do work of its own after a call. There are a few calls in each picture.
const MOST_WORK: Duration = Duration::from_micros(500);

/// V8 forgets functions that were not called for a while, and compiles them
/// again when they are. A game would stand still then, see `When::Now`.
const KEEP_FUNCTIONS: &str = "--no-flush-bytecode";

/// When the functions of a script are compiled.
#[derive(Clone, Copy)]
enum When {
    /// All of them at once. That takes longer while a game loads, but nothing
    /// has to be compiled in the middle of it, when something first happens.
    Now,
    /// Each when it is first called.
    Called,
}

// ------------------------------------------------------------ scripts that end

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stopped {
    TooLong,
    TooLarge,
}

struct Run {
    /// Nothing runs without it.
    start: Option<Instant>,
    most: Duration,
    stopped: Option<Stopped>,
    /// Set from another thread when nobody needs this any more.
    end: Option<Arc<AtomicBool>>,
}

/// Ends calls from the engine that take too long.
struct Watch {
    run: Mutex<Run>,
    isolate: IsolateHandle,
}

/// All that a thread of its own looks after.
static WATCHED: Mutex<Vec<Weak<Watch>>> = Mutex::new(Vec::new());

/// What is in there is always whole, also after a crash of another thread.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Watch {
    fn new(isolate: IsolateHandle) -> Arc<Self> {
        static LOOKS: Once = Once::new();
        let run = Run {
            start: None,
            most: super::MAX_TIME,
            stopped: None,
            end: None,
        };
        let watch = Arc::new(Self {
            run: Mutex::new(run),
            isolate,
        });
        lock(&WATCHED).push(Arc::downgrade(&watch));
        LOOKS.call_once(|| {
            let thread = std::thread::Builder::new().name("watch over scripts".into());
            let look = || loop {
                std::thread::sleep(LOOK_EVERY);
                lock(&WATCHED).retain(|watch| watch.upgrade().map(|watch| watch.look()).is_some());
            };
            if let Err(problem) = thread.spawn(look) {
                log::warn!("endless loops in scripts are not stopped: {problem}");
            }
        });
        watch
    }

    fn look(&self) {
        let mut run = lock(&self.run);
        let Some(start) = run.start else { return };
        let end = run.end.as_ref();
        let ends = end.is_some_and(|end| end.load(Ordering::Relaxed));
        if ends || start.elapsed() > run.most {
            self.stop(&mut run, Stopped::TooLong);
        }
        #[cfg(feature = "profile")]
        slow::look(&self.isolate, start.elapsed());
    }

    fn stop(&self, run: &mut Run, why: Stopped) {
        run.stopped.get_or_insert(why);
        self.isolate.terminate_execution();
    }

    fn begin(&self) {
        let mut run = lock(&self.run);
        run.start = Some(Instant::now());
        run.stopped = None;
    }

    /// Nobody stops anything after this, so that the next call can run.
    fn finish(&self) -> Option<Stopped> {
        let mut run = lock(&self.run);
        run.start = None;
        if run.stopped.is_some() {
            self.isolate.cancel_terminate_execution();
        }
        run.stopped
    }
}

/// V8 asks for more memory, and would end the whole program without it.
unsafe extern "C" fn needs_memory(watch: *mut c_void, now: usize, _: usize) -> usize {
    // Safety: the host keeps the watch longer than V8.
    let watch = unsafe { &*watch.cast::<Watch>() };
    watch.stop(&mut lock(&watch.run), Stopped::TooLarge);
    now + MEMORY_TO_STOP
}

unsafe extern "C" {
    /// `v8::Isolate::SetStackLimit`, which the library for Rust does not offer.
    /// It has a limit for new isolates, but V8 replaces that with its own.
    #[cfg_attr(
        all(windows, target_env = "msvc"),
        link_name = "?SetStackLimit@Isolate@v8@@QEAAX_K@Z"
    )]
    #[cfg_attr(not(windows), link_name = "_ZN2v87Isolate13SetStackLimitEm")]
    fn set_stack_limit(isolate: v8::UnsafeRawIsolatePtr, limit: usize);
}

/// How deep scripts may go is measured from here, wherever the engine calls from.
fn leave_stack(isolate: &Isolate) {
    let here = 0_u8;
    let limit = (&raw const here as usize).saturating_sub(room_to_call());
    // Safety: the isolate lives and is entered, and the stack goes further down.
    unsafe { set_stack_limit(isolate.as_raw_isolate_ptr(), limit) }
}

// ------------------------------------------------------------------- the engine

type Scope<'s, 'i> = PinScope<'s, 'i>;

fn text<'s>(scope: &Scope<'s, '_>, text: &str) -> Local<'s, v8::String> {
    // Only texts of half a gigabyte are too long.
    v8::String::new(scope, text).unwrap_or_else(|| v8::String::empty(scope))
}

fn number<'s>(scope: &Scope<'s, '_>, value: f64) -> Local<'s, Value> {
    v8::Number::new(scope, value).into()
}

fn tagged<'s>(scope: &Scope<'s, '_>, tag: Tag) -> Local<'s, Value> {
    v8::Integer::new(scope, tag as i32).into()
}

fn to_js<'s>(scope: &Scope<'s, '_>, data: &Data) -> Local<'s, Value> {
    let list = match data {
        Data::Nil => return v8::null(scope).into(),
        Data::Bool(value) => return v8::Boolean::new(scope, *value).into(),
        Data::Number(value) => return number(scope, *value),
        Data::Text(value) => return text(scope, value).into(),
        Data::Vector(v) => {
            let [x, y, z] = v.to_array().map(|part| number(scope, part.into()));
            vec![tagged(scope, Tag::Vector), x, y, z]
        }
        Data::Entity(entity) => {
            let (low, high) = halves(*entity);
            let (low, high) = (number(scope, low), number(scope, high));
            vec![tagged(scope, Tag::Entity), low, high]
        }
        Data::List(values) => {
            let values = values.iter().map(|value| to_js(scope, value));
            std::iter::once(tagged(scope, Tag::List))
                .chain(values)
                .collect()
        }
        Data::Map(values) => {
            let mut list = vec![tagged(scope, Tag::Map)];
            for (key, value) in values {
                list.push(text(scope, key).into());
                list.push(to_js(scope, value));
            }
            list
        }
    };
    Array::new_with_elements(scope, &list).into()
}

const NOT_HERE: &str = "this cannot be used here";

fn to_data(scope: &Scope, value: Local<Value>) -> Result<Data, String> {
    if value.is_null_or_undefined() {
        return Ok(Data::Nil);
    }
    if let Ok(value) = value.try_cast::<v8::Number>() {
        return Ok(Data::Number(value.value()));
    }
    if value.is_boolean() {
        return Ok(Data::Bool(value.is_true()));
    }
    if let Ok(value) = value.try_cast::<v8::String>() {
        return Ok(Data::Text(value.to_rust_string_lossy(scope)));
    }
    let list = value.try_cast::<Array>().map_err(|_| NOT_HERE)?;
    let part = |index: u32| {
        let part = list.get_index(scope, index);
        let part = part.and_then(|part| part.try_cast::<v8::Number>().ok());
        part.map_or(f64::NAN, |part| part.value())
    };
    let item = |index: u32| to_data(scope, list.get_index(scope, index).ok_or(NOT_HERE)?);
    Ok(match Tag::of(part(0)) {
        Some(Tag::Vector) => {
            Data::Vector(Vec3::new(part(1) as f32, part(2) as f32, part(3) as f32))
        }
        Some(Tag::Entity) => Data::Entity(whole(part(1), part(2))?),
        Some(Tag::List) => Data::List((1..list.length()).map(item).collect::<Result<_, _>>()?),
        Some(Tag::Map) => {
            let pair = |at: u32| match item(at)? {
                Data::Text(key) => Ok((key, item(at + 1)?)),
                _ => Err(NOT_HERE.to_string()),
            };
            let keys = (1..list.length()).step_by(2);
            Data::Map(keys.map(pair).collect::<Result<_, _>>()?)
        }
        _ => return Err(NOT_HERE.into()),
    })
}

fn give(scope: &Scope, answer: Result<Data, String>, mut to: ReturnValue) {
    match answer {
        // These need nothing new in the memory of V8.
        Ok(Data::Nil) => to.set_null(),
        Ok(Data::Bool(value)) => to.set_bool(value),
        Ok(Data::Number(value)) => to.set_double(value),
        Ok(data) => to.set(to_js(scope, &data)),
        Err(problem) => {
            let problem = [tagged(scope, Tag::Problem), text(scope, &problem).into()];
            to.set(Array::new_with_elements(scope, &problem).into());
        }
    }
}

/// `read(op, low, high)`
fn read(scope: &mut Scope, given: FunctionCallbackArguments, to: ReturnValue) {
    let [op, low, high] = numbers_of(scope, &given);
    let answer = whole(low, high).and_then(|object| answer(op as i32, &[object.into()]));
    give(scope, answer, to);
}

/// `place(op, low, high, x, y, z)`
fn place(scope: &mut Scope, given: FunctionCallbackArguments, to: ReturnValue) {
    let [op, low, high, x, y, z] = numbers_of(scope, &given);
    let place = Vec3::new(x as f32, y as f32, z as f32);
    let answer =
        whole(low, high).and_then(|object| answer(op as i32, &[object.into(), place.into()]));
    give(scope, answer, to);
}

fn numbers_of<const COUNT: usize>(
    scope: &Scope,
    given: &FunctionCallbackArguments,
) -> [f64; COUNT] {
    std::array::from_fn(|index| {
        given
            .get(index as i32)
            .number_value(scope)
            .unwrap_or(f64::NAN)
    })
}

/// `call(op, values)`
fn call(scope: &mut Scope, given: FunctionCallbackArguments, to: ReturnValue) {
    let [op] = numbers_of(scope, &given);
    let data = values_of(scope, &given)
        .into_iter()
        .map(|value| to_data(scope, value))
        .collect::<Result<Vec<Data>, String>>();
    give(scope, data.and_then(|data| answer(op as i32, &data)), to);
}

/// What is in the list that is given second.
fn values_of<'s>(
    scope: &Scope<'s, '_>,
    given: &FunctionCallbackArguments<'s>,
) -> Vec<Local<'s, Value>> {
    let Ok(list) = given.get(1).try_cast::<Array>() else {
        return Vec::new();
    };
    let values = (0..list.length()).filter_map(|index| list.get_index(scope, index));
    values.collect()
}

fn numbers<const SIZE: usize, T>(bytes: &[u8], read: fn([u8; SIZE]) -> T) -> Vec<T> {
    let parts = bytes.chunks_exact(SIZE);
    let parts = parts.filter_map(|part| part.try_into().ok());
    parts.map(read).collect()
}

/// The numbers of a typed list, if it is one that the engine reads.
fn list_of(value: Local<Value>) -> Option<Numbers> {
    let list = value.try_cast::<v8::ArrayBufferView>().ok()?;
    /// Small ones lie in V8 itself and are copied here first.
    const SMALL: usize = 256;
    let mut small = [0; SMALL];
    let bytes = list.get_contents(&mut small);
    if value.is_float32_array() {
        Some(Numbers::Floats(numbers(bytes, f32::from_ne_bytes)))
    } else if value.is_uint32_array() {
        Some(Numbers::Whole(numbers(bytes, u32::from_ne_bytes)))
    } else if value.is_uint8_array() {
        Some(Numbers::Bytes(bytes.to_vec()))
    } else {
        None
    }
}

/// `pour(op, lists)` hands over many numbers at once.
fn pour(scope: &mut Scope, given: FunctionCallbackArguments, to: ReturnValue) {
    let [op] = numbers_of(scope, &given);
    let lists: Vec<Numbers> = values_of(scope, &given)
        .into_iter()
        .map(|value| list_of(value).unwrap_or(Numbers::Bytes(Vec::new())))
        .collect();
    give(scope, super::pour(op as i32, &lists), to);
}

/// `pull(kind, name, part)`
fn pull(scope: &mut Scope, given: FunctionCallbackArguments, mut to: ReturnValue) {
    let word = |index| given.get(index).to_rust_string_lossy(scope);
    let part = given.get(2).uint32_value(scope).unwrap_or_default();
    let list: Option<Local<Value>> = match super::pull(&word(0), &word(1), part as usize) {
        Ok(Numbers::Floats(list)) => {
            let bytes = list
                .iter()
                .flat_map(|number| number.to_ne_bytes())
                .collect();
            let memory = memory_with(scope, bytes);
            Float32Array::new(scope, memory, 0, list.len()).map(Into::into)
        }
        Ok(Numbers::Whole(list)) => {
            let bytes = list
                .iter()
                .flat_map(|number| number.to_ne_bytes())
                .collect();
            let memory = memory_with(scope, bytes);
            Uint32Array::new(scope, memory, 0, list.len()).map(Into::into)
        }
        Ok(Numbers::Bytes(list)) => {
            let length = list.len();
            let memory = memory_with(scope, list);
            Uint8Array::new(scope, memory, 0, length).map(Into::into)
        }
        Err(problem) => return give(scope, Err(problem), to),
    };
    if let Some(list) = list {
        to.set(list);
    }
}

fn memory_with<'s>(scope: &Scope<'s, '_>, bytes: Vec<u8>) -> Local<'s, ArrayBuffer> {
    let store = ArrayBuffer::new_backing_store_from_vec(bytes).make_shared();
    ArrayBuffer::with_backing_store(scope, &store)
}

/// The value of an expression. A mistake in the text gets its line as `line`,
/// and is thrown.
fn evaluate<'s>(
    scope: &mut Scope<'s, '_>,
    file: &str,
    code: &str,
    when: When,
) -> Option<Local<'s, Value>> {
    let name = text(scope, file).into();
    let origin = ScriptOrigin::new(scope, name, 0, 0, false, 0, None, false, false, false, None);
    let code = text(scope, code);
    let mut source = Source::new(code, Some(&origin));
    let options = match when {
        When::Now => CompileOptions::EagerCompile,
        When::Called => CompileOptions::NoCompileOptions,
    };
    let script = {
        v8::tc_scope!(let tries, scope);
        match script_compiler::compile(tries, &mut source, options, NoCacheReason::NoReason) {
            Some(script) => script,
            None => {
                let line = tries.message().and_then(|at| at.get_line_number(tries));
                let error = tries.exception().map(|error| error.try_cast::<Object>());
                if let (Some(line), Some(Ok(error))) = (line, error) {
                    let key = text(tries, "line").into();
                    let line = number(tries, line as f64);
                    error.set(tries, key, line);
                }
                tries.rethrow();
                return None;
            }
        }
    };
    script.run(scope)
}

/// `compile(file, code, isLoose)`. Scripts of workers are loose, as they are
/// not modules.
fn compile(scope: &mut Scope, given: FunctionCallbackArguments, mut to: ReturnValue) {
    let [file, code] = [0, 1].map(|index| given.get(index).to_rust_string_lossy(scope));
    let (code, when) = match given.get(2).is_true() {
        // A worker is ready sooner, and nobody sees when it takes a moment longer.
        true => (code, When::Called),
        // In front of the first line, so that all lines stay where they are.
        false => (format!("\"use strict\";{code}"), When::Now),
    };
    if let Some(value) = evaluate(scope, &file, &code, when) {
        to.set(value);
    }
}

// -------------------------------------------------------------------- promises

type Rejected = Vec<(Global<Promise>, Global<Value>)>;

thread_local! {
    /// Promises that ended with a mistake. Whoever listens to one later takes
    /// it out again.
    static REJECTED: RefCell<Rejected> = const { RefCell::new(Vec::new()) };
}

unsafe extern "C" fn promise_ended(message: v8::PromiseRejectMessage) {
    use v8::PromiseRejectEvent::*;
    // Safety: V8 calls this with everything in place.
    v8::callback_scope!(unsafe scope, &message);
    let promise = message.get_promise();
    match (message.get_event(), message.get_value()) {
        (PromiseRejectWithNoHandler, Some(reason)) => {
            let entry = (Global::new(scope, promise), Global::new(scope, reason));
            REJECTED.with_borrow_mut(|list| list.push(entry));
        }
        (PromiseHandlerAddedAfterReject, _) => {
            REJECTED.with_borrow_mut(|list| list.retain(|(known, _)| *known != promise));
        }
        _ => {}
    }
}

// -------------------------------------------------------------------- the host

fn begin_v8() {
    static BEGINS: Once = Once::new();
    BEGINS.call_once(|| {
        // Workers and tests are on threads that began before this.
        let platform = v8::new_unprotected_default_platform(HELPERS, false);
        v8::V8::initialize_platform(platform.make_shared());
        v8::V8::set_flags_from_string(KEEP_FUNCTIONS);
        #[cfg(feature = "profile")]
        profile::set_flags();
        v8::V8::initialize();
    });
}

/// The isolate, which is only entered while it is used: a thread can have
/// several, and they go in any order.
struct Own(OwnedIsolate);

impl Drop for Own {
    fn drop(&mut self) {
        // Safety: it is left again when the isolate itself goes, after this.
        unsafe { self.0.enter() };
    }
}

/// Leaves the isolate at the end, also when something crashes.
struct Inside(*const Isolate);

impl Inside {
    fn enter(isolate: &Isolate) -> Self {
        // Safety: it is left when this goes.
        unsafe { isolate.enter() };
        Self(isolate)
    }
}

impl Drop for Inside {
    fn drop(&mut self) {
        // Safety: whoever has this also has the isolate, on the same thread.
        unsafe { (*self.0).exit() };
    }
}

// The order matters: what belongs to the isolate has to go before it.
pub(super) struct Host {
    /// The functions at the end of `prelude.js`.
    engine: Global<Object>,
    context: Global<Context>,
    #[cfg(feature = "profile")]
    profile: Option<profile::Profile>,
    isolate: Own,
    watch: Arc<Watch>,
}

/// What is wrong, for the console.
fn describe(scope: &Scope, problem: Option<Local<Value>>, stopped: Option<Stopped>) -> String {
    match stopped {
        Some(Stopped::TooLong) => {
            return "this ran for too long and was stopped. Is there an endless loop?".into()
        }
        Some(Stopped::TooLarge) => return "this used too much memory and was stopped".into(),
        None => {}
    }
    let Some(problem) = problem else {
        return "this was stopped".into();
    };
    let message = problem.try_cast::<Object>().ok().and_then(|error| {
        let message = error.get(scope, text(scope, "message").into())?;
        message.try_cast::<v8::String>().ok()
    });
    match message {
        Some(message) => message.to_rust_string_lossy(scope),
        None => problem.to_rust_string_lossy(scope),
    }
}

impl Host {
    pub fn new(prelude: &str, introduction: &[Data; 2]) -> Result<Self, String> {
        begin_v8();
        let about = Isolate::create_params().heap_limits(0, MAX_MEMORY);
        let mut isolate = Isolate::new(about);
        isolate.set_microtasks_policy(v8::MicrotasksPolicy::Explicit);
        isolate.set_promise_reject_callback(promise_ended);
        let watch = Watch::new(isolate.thread_safe_handle());
        isolate.add_near_heap_limit_callback(
            needs_memory,
            Arc::as_ptr(&watch).cast_mut().cast::<c_void>(),
        );
        leave_stack(&isolate);
        let begun = begin(&mut isolate, prelude, introduction);
        // Creating it also entered it.
        // Safety: `Own` enters it again before it goes.
        unsafe { isolate.exit() };
        let isolate = Own(isolate);
        let (context, engine) = begun?;
        Ok(Self {
            engine,
            context,
            #[cfg(feature = "profile")]
            profile: profile::Profile::asked(),
            isolate,
            watch,
        })
    }

    /// How long the next calls may take.
    pub fn wait_for(&mut self, most: Duration) {
        lock(&self.watch.run).most = most;
    }

    /// Stops whatever runs once this is set.
    pub fn ends_with(&mut self, end: Arc<AtomicBool>) {
        lock(&self.watch.run).end = Some(end);
    }

    /// Calls a function of `prelude.js`.
    pub fn call(&mut self, name: &str, data: &[Data]) -> Result<Data, String> {
        let isolate = &mut self.isolate.0;
        let _inside = Inside::enter(isolate);
        leave_stack(isolate);
        #[cfg(feature = "profile")]
        if let Some(profile) = &mut self.profile {
            profile.next(isolate, &self.context);
        }
        #[cfg(feature = "profile")]
        let (begin, call) = (Instant::now(), slow::Call::begin());
        let answer = {
            v8::scope_with_context!(let scope, &mut *isolate, &self.context);
            let engine = Local::new(scope, &self.engine);
            let arguments: Vec<_> = data.iter().map(|value| to_js(scope, value)).collect();
            self.watch.begin();
            let answer = run(scope, engine, name, &arguments, &self.watch);
            // Promises go on now. As in browsers, the engine does not listen
            // to them.
            let lent = LENT.replace(null_mut());
            self.watch.begin();
            scope.perform_microtask_checkpoint();
            self.watch.finish();
            for (_, reason) in REJECTED.take() {
                let reason = Local::new(scope, reason);
                // What tells about mistakes makes none.
                let _ = run(scope, engine, "rejected", &[reason], &self.watch);
            }
            LENT.set(lent);
            answer
        };
        #[cfg(feature = "profile")]
        call.done(name, "the script");
        #[cfg(feature = "profile")]
        let own = slow::Call::begin();
        work_a_little(isolate);
        #[cfg(feature = "profile")]
        own.done(name, "the work of V8 after it");
        #[cfg(feature = "profile")]
        if let Some(profile) = &mut self.profile {
            profile.done(name, begin);
        }
        answer
    }
}

/// What V8 has to do on this thread, such as cleaning up. That comes in hundreds
/// of small steps, and each one asks for the next: all at once, a game would stand
/// still for 25 ms. What is left waits for the next call.
fn work_a_little(isolate: &mut OwnedIsolate) {
    let platform = v8::V8::get_current_platform();
    let begin = Instant::now();
    while Platform::pump_message_loop(&platform, isolate, false) && begin.elapsed() < MOST_WORK {}
}

fn run<'s>(
    scope: &mut Scope<'s, '_>,
    engine: Local<'s, Object>,
    name: &str,
    arguments: &[Local<'s, Value>],
    watch: &Watch,
) -> Result<Data, String> {
    v8::tc_scope!(let tries, scope);
    let name = text(tries, name).into();
    let function = engine.get(tries, name);
    let function = function.and_then(|function| function.try_cast::<Function>().ok());
    let function = function.ok_or("this is not a function")?;
    let answer = function.call(tries, engine.into(), arguments);
    let stopped = watch.finish();
    match answer {
        Some(answer) => to_data(tries, answer),
        None => {
            let problem = tries.exception();
            Err(describe(tries, problem, stopped))
        }
    }
}

/// Runs `prelude.js`.
fn begin(
    isolate: &mut OwnedIsolate,
    prelude: &str,
    [items, ops]: &[Data; 2],
) -> Result<(Global<Context>, Global<Object>), String> {
    v8::scope!(let scope, isolate);
    let context = Context::new(scope, Default::default());
    let scope = &mut ContextScope::new(scope, context);
    v8::tc_scope!(let tries, scope);
    let engine = 'begin: {
        let Some(start) = evaluate(tries, "prelude", prelude, When::Called) else {
            break 'begin None;
        };
        let numbers = [Function::new(tries, pour), Function::new(tries, pull)];
        let calls = [
            Function::new(tries, compile),
            Function::new(tries, read),
            Function::new(tries, place),
            Function::new(tries, call),
        ];
        let numbers: Vec<Local<Value>> = numbers.into_iter().flatten().map(Into::into).collect();
        let mut arguments: Vec<Local<Value>> =
            calls.into_iter().flatten().map(Into::into).collect();
        arguments.push(plain(tries, items));
        arguments.push(plain(tries, ops));
        arguments.push(Array::new_with_elements(tries, &numbers).into());
        let nothing = v8::undefined(tries).into();
        let start = start.try_cast::<Function>().ok();
        let engine = start.and_then(|start| start.call(tries, nothing, &arguments));
        engine.and_then(|engine| engine.try_cast::<Object>().ok())
    };
    match engine {
        Some(engine) => Ok((Global::new(tries, context), Global::new(tries, engine))),
        None => {
            let problem = tries.exception();
            Err(describe(tries, problem, None))
        }
    }
}

/// As ordinary objects and lists, for the introduction.
fn plain<'s>(scope: &Scope<'s, '_>, data: &Data) -> Local<'s, Value> {
    match data {
        Data::List(values) => {
            let values: Vec<_> = values.iter().map(|value| plain(scope, value)).collect();
            Array::new_with_elements(scope, &values).into()
        }
        Data::Map(values) => {
            let object = Object::new(scope);
            for (key, value) in values {
                object.set(scope, text(scope, key).into(), plain(scope, value));
            }
            object.into()
        }
        simple => to_js(scope, simple),
    }
}
