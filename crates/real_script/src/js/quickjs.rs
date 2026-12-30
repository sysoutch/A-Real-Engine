//! JavaScript on computers is run by QuickJS, which is part of the program.

use std::cell::{Cell, RefCell};
use std::ffi::CString;
use std::ptr::null_mut;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use real_engine::prelude::Vec3;
use rquickjs::function::{Args, Opt};
use rquickjs::{
    qjs, Array, Context, Ctx, Error, Function, Object, Persistent, Runtime, TypedArray, Value,
};

use super::three::Numbers;
use super::{answer, halves, whole, Tag, LENT};
use crate::data::Data;

/// QuickJS asks after about 10,000 jumps and calls whether to go on. A computer
/// that is busy with other things should not stop a script that did little.
const MIN_QUESTIONS: u32 = 20;
const MAX_MEMORY: usize = 512 << 20;
/// How deep functions may call each other, in bytes. Browsers allow about as
/// much as the higher one. The lower one also fits where little is left: the
/// first thread of a program on Windows only has 1 MB.
const MIN_STACK: usize = 256 << 10;
const MAX_STACK: usize = 2 << 20;

/// Each promise that ends with a mistake interrupts the others.
const MAX_FAILED_JOBS: u32 = 10;

/// Ends calls from the engine that take too long.
struct Watch {
    start: Cell<Instant>,
    questions: Cell<u32>,
    stopped: Cell<bool>,
    most: Cell<Duration>,
    /// Set from another thread when nobody needs this any more.
    end: RefCell<Option<Arc<AtomicBool>>>,
}

impl Watch {
    fn new() -> Self {
        Self {
            start: Cell::new(Instant::now()),
            questions: Cell::new(0),
            stopped: Cell::new(false),
            most: Cell::new(super::MAX_TIME),
            end: RefCell::default(),
        }
    }

    fn restart(&self) {
        self.start.set(Instant::now());
        self.questions.set(0);
        self.stopped.set(false);
    }

    fn stops(&self) -> bool {
        self.questions.set(self.questions.get().saturating_add(1));
        let enough = self.questions.get() >= MIN_QUESTIONS;
        let end = self.end.borrow();
        let ends = end.as_ref().is_some_and(|end| end.load(Ordering::Relaxed));
        self.stopped
            .set(ends || (enough && self.start.get().elapsed() > self.most.get()));
        self.stopped.get()
    }
}

// The order matters: what belongs to the runtime has to go before it.
pub(super) struct Host {
    /// The functions at the end of `prelude.js`.
    engine: Persistent<Object<'static>>,
    context: Context,
    watch: Rc<Watch>,
    /// Promises that ended with a mistake, by their address. Whoever listens to
    /// one later takes it out again.
    rejected: Rejected,
}

type Rejected = Rc<RefCell<Vec<(usize, Persistent<Value<'static>>)>>>;
type Answer<T> = rquickjs::Result<T>;

fn tagged<'js>(ctx: &Ctx<'js>, tag: Tag) -> Answer<Array<'js>> {
    let list = Array::new(ctx.clone())?;
    list.set(0, tag as i32)?;
    Ok(list)
}

fn to_js<'js>(ctx: &Ctx<'js>, data: &Data) -> Answer<Value<'js>> {
    let list = match data {
        Data::Nil => return Ok(Value::new_null(ctx.clone())),
        Data::Bool(value) => return Ok(Value::new_bool(ctx.clone(), *value)),
        Data::Number(value) => return Ok(Value::new_number(ctx.clone(), *value)),
        Data::Text(value) => {
            return rquickjs::String::from_str(ctx.clone(), value).map(|text| text.into_value())
        }
        Data::Vector(v) => {
            let list = tagged(ctx, Tag::Vector)?;
            for (index, part) in v.to_array().into_iter().enumerate() {
                list.set(index + 1, f64::from(part))?;
            }
            list
        }
        Data::Entity(entity) => {
            let list = tagged(ctx, Tag::Entity)?;
            let (low, high) = halves(*entity);
            list.set(1, low)?;
            list.set(2, high)?;
            list
        }
        Data::List(values) => {
            let list = tagged(ctx, Tag::List)?;
            for (index, value) in values.iter().enumerate() {
                list.set(index + 1, to_js(ctx, value)?)?;
            }
            list
        }
        Data::Map(values) => {
            let list = tagged(ctx, Tag::Map)?;
            for (index, (key, value)) in values.iter().enumerate() {
                list.set(index * 2 + 1, key.as_str())?;
                list.set(index * 2 + 2, to_js(ctx, value)?)?;
            }
            list
        }
    };
    Ok(list.into_value())
}

/// The error is a mistake of the script, or of what QuickJS could not do.
fn to_data(value: &Value) -> Result<Data, String> {
    if value.is_null() || value.is_undefined() {
        return Ok(Data::Nil);
    }
    if let Some(value) = value.as_number() {
        return Ok(Data::Number(value));
    }
    if let Some(value) = value.as_bool() {
        return Ok(Data::Bool(value));
    }
    if let Some(value) = value.as_string() {
        let text = value.to_string_lossy();
        return text.map(Data::Text).map_err(|problem| problem.to_string());
    }
    let list = value.as_array().ok_or("this cannot be used here")?;
    let part = |index: usize| list.get::<f64>(index).unwrap_or(f64::NAN);
    let item = |index: usize| {
        let value: Value = list.get(index).map_err(|problem| problem.to_string())?;
        to_data(&value)
    };
    Ok(match Tag::of(part(0)) {
        Some(Tag::Vector) => {
            Data::Vector(Vec3::new(part(1) as f32, part(2) as f32, part(3) as f32))
        }
        Some(Tag::Entity) => Data::Entity(whole(part(1), part(2))?),
        Some(Tag::List) => Data::List((1..list.len()).map(item).collect::<Result<_, _>>()?),
        Some(Tag::Map) => {
            let pair = |at: usize| match item(at)? {
                Data::Text(key) => Ok((key, item(at + 1)?)),
                _ => Err("this cannot be used here".to_string()),
            };
            let keys = (1..list.len()).step_by(2);
            Data::Map(keys.map(pair).collect::<Result<_, _>>()?)
        }
        _ => return Err("this cannot be used here".into()),
    })
}

fn give<'js>(ctx: &Ctx<'js>, answer: Result<Data, String>) -> Answer<Value<'js>> {
    match answer {
        Ok(data) => to_js(ctx, &data),
        Err(problem) => {
            let list = tagged(ctx, Tag::Problem)?;
            list.set(1, problem)?;
            Ok(list.into_value())
        }
    }
}

fn read<'js>(ctx: Ctx<'js>, op: i32, low: f64, high: f64) -> Answer<Value<'js>> {
    let answer = whole(low, high).and_then(|object| answer(op, &[object.into()]));
    give(&ctx, answer)
}

fn place<'js>(
    ctx: Ctx<'js>,
    op: i32,
    low: f64,
    high: f64,
    x: f64,
    y: f64,
    z: f64,
) -> Answer<Value<'js>> {
    let place = Vec3::new(x as f32, y as f32, z as f32);
    let answer = whole(low, high).and_then(|object| answer(op, &[object.into(), place.into()]));
    give(&ctx, answer)
}

fn call<'js>(ctx: Ctx<'js>, op: i32, values: Array<'js>) -> Answer<Value<'js>> {
    let data: Result<Vec<Data>, String> = values
        .iter::<Value>()
        .map(|value| to_data(&value.map_err(|problem| problem.to_string())?))
        .collect();
    give(&ctx, data.and_then(|data| answer(op, &data)))
}

fn numbers<const SIZE: usize, T>(bytes: &[u8], read: fn([u8; SIZE]) -> T) -> Vec<T> {
    let parts = bytes.chunks_exact(SIZE);
    let parts = parts.filter_map(|part| part.try_into().ok());
    parts.map(read).collect()
}

/// The numbers of a typed list, if it is one that the engine reads.
fn list_of(value: &Value) -> Option<Numbers> {
    // Safety: no JavaScript runs while the numbers are copied.
    unsafe {
        if let Ok(list) = TypedArray::<f32>::from_value(value.clone()) {
            let list = numbers(list.as_bytes()?, f32::from_ne_bytes);
            Some(Numbers::Floats(list))
        } else if let Ok(list) = TypedArray::<u32>::from_value(value.clone()) {
            let list = numbers(list.as_bytes()?, u32::from_ne_bytes);
            Some(Numbers::Whole(list))
        } else {
            let list = TypedArray::<u8>::from_value(value.clone()).ok()?;
            Some(Numbers::Bytes(list.as_bytes()?.to_vec()))
        }
    }
}

/// Hands over many numbers at once.
fn pour<'js>(ctx: Ctx<'js>, op: i32, values: Array<'js>) -> Answer<Value<'js>> {
    let mut lists = Vec::with_capacity(values.len());
    for value in values.iter::<Value>() {
        let value = value?;
        lists.push(list_of(&value).unwrap_or(Numbers::Bytes(Vec::new())));
    }
    give(&ctx, super::pour(op, &lists))
}

fn pull<'js>(ctx: Ctx<'js>, kind: String, name: String, part: u32) -> Answer<Value<'js>> {
    Ok(match super::pull(&kind, &name, part as usize) {
        Ok(Numbers::Floats(list)) => TypedArray::new(ctx, list)?.into_value(),
        Ok(Numbers::Whole(list)) => TypedArray::new(ctx, list)?.into_value(),
        Ok(Numbers::Bytes(list)) => TypedArray::new(ctx, list)?.into_value(),
        Err(problem) => give(&ctx, Err(problem))?,
    })
}

/// The value of an expression. `rquickjs` can only name the file of code with
/// one more library, so this asks QuickJS itself.
fn evaluate<'js>(ctx: &Ctx<'js>, file: &str, code: &str, how: u32) -> Answer<Value<'js>> {
    let (file, text) = (CString::new(file)?, CString::new(code)?);
    let length = text.as_bytes().len();
    // Safety: both texts end with a zero and live until the call returns. The
    // new value belongs to this context, and `from_raw` takes it over.
    unsafe {
        let flags = (qjs::JS_EVAL_TYPE_GLOBAL | how) as i32;
        let raw = ctx.as_raw().as_ptr();
        let value = qjs::JS_Eval(raw, text.as_ptr(), length as _, file.as_ptr(), flags);
        match qjs::JS_IsException(value) {
            true => Err(Error::Exception),
            false => Ok(Value::from_raw(ctx.clone(), value)),
        }
    }
}

/// Turns text into a value. A mistake in it gets its line as `line`. `is_loose`
/// is for scripts of workers, which are not modules.
fn compile<'js>(
    ctx: Ctx<'js>,
    file: String,
    code: String,
    is_loose: Opt<bool>,
) -> Answer<Value<'js>> {
    let how = match is_loose.0 {
        Some(true) => 0,
        _ => qjs::JS_EVAL_FLAG_STRICT,
    };
    let result = evaluate(&ctx, &file, &code, how);
    let Err(Error::Exception) = result else {
        return result;
    };
    let problem = ctx.catch();
    if let Some(error) = problem.as_exception() {
        // "    at scripts/player.js:3:7"
        let stack = error.stack().unwrap_or_default();
        let mut parts = stack.lines().next().unwrap_or_default().rsplit(':');
        let line = parts.nth(1).and_then(|line| line.parse::<u32>().ok());
        if let (Some(line), true) = (line, is_syntax_error(&problem)) {
            error.as_object().set("line", line)?;
        }
    }
    Err(ctx.throw(problem))
}

fn is_syntax_error(problem: &Value) -> bool {
    let name = problem
        .as_object()
        .map(|problem| problem.get::<_, String>("name"));
    matches!(name, Some(Ok(name)) if name == "SyntaxError")
}

/// What is wrong, for the console.
fn describe(ctx: &Ctx, problem: Error, watch: &Watch) -> String {
    let Error::Exception = problem else {
        return problem.to_string();
    };
    let problem = ctx.catch();
    if watch.stopped.get() {
        return "this ran for too long and was stopped. Is there an endless loop?".into();
    }
    match problem.as_exception().and_then(|error| error.message()) {
        Some(text) if text == "out of memory" => "this used too much memory and was stopped".into(),
        Some(text) => text,
        None => format!("{problem:?}"),
    }
}

/// How much of the stack a script may use from here on. The engine needs the
/// rest for what scripts ask of it.
fn room_to_call() -> usize {
    (stack_left() / 2).clamp(MIN_STACK, MAX_STACK)
}

#[cfg(windows)]
fn stack_left() -> usize {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThreadStackLimits(low: *mut usize, high: *mut usize);
    }
    let (mut low, mut high) = (0, 0);
    // Safety: it only writes two numbers.
    unsafe { GetCurrentThreadStackLimits(&mut low, &mut high) };
    (&raw const low as usize).saturating_sub(low)
}

#[cfg(target_os = "linux")]
fn stack_left() -> usize {
    let here = 0_u8;
    let (mut low, mut size) = (null_mut(), 0);
    // Safety: the attributes are made, read and given back here.
    unsafe {
        let mut about = std::mem::zeroed::<libc::pthread_attr_t>();
        if libc::pthread_getattr_np(libc::pthread_self(), &mut about) != 0 {
            return 0;
        }
        libc::pthread_attr_getstack(&about, &mut low, &mut size);
        libc::pthread_attr_destroy(&mut about);
    }
    (&raw const here as usize).saturating_sub(low as usize)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn stack_left() -> usize {
    0
}

impl Host {
    pub fn new(prelude: &str, introduction: &[Data; 2]) -> Result<Self, String> {
        let text = |problem: Error| problem.to_string();
        let runtime = Runtime::new().map_err(text)?;
        let watch = Rc::new(Watch::new());
        let own = watch.clone();
        runtime.set_interrupt_handler(Some(Box::new(move || own.stops())));
        runtime.set_memory_limit(MAX_MEMORY);
        runtime.set_max_stack_size(MIN_STACK);
        let context = Context::full(&runtime).map_err(text)?;
        let engine = context.with(|ctx| {
            let start = || {
                let start = evaluate(&ctx, "prelude", prelude, qjs::JS_EVAL_FLAG_STRICT)?;
                let start = Function::from_value(start)?;
                let [items, ops] = introduction;
                let numbers = Array::new(ctx.clone())?;
                numbers.set(0, Function::new(ctx.clone(), pour)?)?;
                numbers.set(1, Function::new(ctx.clone(), pull)?)?;
                numbers.set(2, Function::new(ctx.clone(), super::shapes::shapes)?)?;
                numbers.set(3, super::maths::maths(&ctx)?)?;
                let engine: Object = start.call((
                    Function::new(ctx.clone(), compile)?,
                    Function::new(ctx.clone(), read)?,
                    Function::new(ctx.clone(), place)?,
                    Function::new(ctx.clone(), call)?,
                    plain(&ctx, items)?,
                    plain(&ctx, ops)?,
                    numbers,
                ))?;
                Ok(Persistent::save(&ctx, engine))
            };
            start().map_err(|problem| describe(&ctx, problem, &watch))
        })?;
        let rejected = Rejected::default();
        let list = rejected.clone();
        runtime.set_host_promise_rejection_tracker(Some(Box::new(
            move |ctx, promise, reason, is_handled| {
                // Safety: the value is only compared, as an address.
                let address = unsafe { qjs::JS_VALUE_GET_PTR(promise.as_raw()) } as usize;
                let mut list = list.borrow_mut();
                match is_handled {
                    true => list.retain(|(known, _)| *known != address),
                    false => list.push((address, Persistent::save(&ctx, reason))),
                }
            },
        )));
        Ok(Self {
            engine,
            context,
            watch,
            rejected,
        })
    }

    /// How long the next calls may take.
    pub fn wait_for(&mut self, most: Duration) {
        self.watch.most.set(most);
    }

    /// Stops whatever runs once this is set.
    pub fn ends_with(&mut self, end: Arc<AtomicBool>) {
        self.watch.end.replace(Some(end));
    }

    /// Calls a function of `prelude.js`.
    pub fn call(&mut self, name: &str, data: &[Data]) -> Result<Data, String> {
        self.watch.restart();
        self.context.with(|ctx| {
            // The stack is measured from here, wherever the engine calls from.
            // Safety: both belong together, and nothing else runs in them.
            unsafe {
                let runtime = qjs::JS_GetRuntime(ctx.as_raw().as_ptr());
                qjs::JS_UpdateStackTop(runtime);
                qjs::JS_SetMaxStackSize(runtime, room_to_call() as _);
            }
            let run = || {
                let engine = self.engine.clone().restore(&ctx)?;
                let run: Function = engine.get(name)?;
                let mut arguments = Args::new(ctx.clone(), data.len());
                for value in data {
                    arguments.push_arg(to_js(&ctx, value)?)?;
                }
                run.call_arg::<Value>(arguments)
            };
            let answer = match run() {
                Ok(answer) => to_data(&answer),
                Err(problem) => Err(describe(&ctx, problem, &self.watch)),
            };
            // Promises go on now. As in browsers, the engine does not listen
            // to them.
            let lent = LENT.replace(null_mut());
            self.watch.restart();
            for _ in 0..MAX_FAILED_JOBS {
                if ctx.drain_jobs().is_ok() {
                    break;
                }
            }
            let rejected = std::mem::take(&mut *self.rejected.borrow_mut());
            for (_, reason) in rejected {
                let tell = || {
                    let engine = self.engine.clone().restore(&ctx)?;
                    let run: Function = engine.get("rejected")?;
                    run.call::<_, ()>((reason.restore(&ctx)?,))
                };
                if tell().is_err() {
                    ctx.catch();
                }
            }
            LENT.set(lent);
            answer
        })
    }
}

/// As ordinary objects and lists, for the introduction.
fn plain<'js>(ctx: &Ctx<'js>, data: &Data) -> Answer<Value<'js>> {
    match data {
        Data::List(values) => {
            let list = Array::new(ctx.clone())?;
            for (index, value) in values.iter().enumerate() {
                list.set(index, plain(ctx, value)?)?;
            }
            Ok(list.into_value())
        }
        Data::Map(values) => {
            let object = Object::new(ctx.clone())?;
            for (key, value) in values {
                object.set(key.as_str(), plain(ctx, value)?)?;
            }
            Ok(object.into_value())
        }
        simple => to_js(ctx, simple),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Our copy of QuickJS compares numbers with a fraction in a way of its own.
    #[test]
    fn numbers_are_compared_as_the_language_says() {
        let context = Context::full(&Runtime::new().unwrap()).unwrap();
        let wrong: String = context.with(|ctx| {
            ctx.eval(
                r#"
                // The slow way, for things that are no plain numbers, knows the right answers.
                const all = [0, -0, 1, -1, 2, 0.5, 1.5, -1.5, 2 ** 31, 2 ** 53, 1e300, NaN, Infinity, -Infinity];
                const others = [undefined, null, true, "1.5", "x"], wrong = [];
                for (const a of all) for (const b of all) {
                  const [x, y] = [Object(a), Object(b)], text = `${a} ${b}`;
                  if ((a < b) !== (x < y)) wrong.push(`${text} <`);
                  if ((a <= b) !== (x <= y)) wrong.push(`${text} <=`);
                  if ((a > b) !== (x > y)) wrong.push(`${text} >`);
                  if ((a >= b) !== (x >= y)) wrong.push(`${text} >=`);
                  if ((a == b) !== (a == y)) wrong.push(`${text} ==`);
                  if ((a === b) !== (a == y)) wrong.push(`${text} ===`);
                  if ((a != b) === (a === b) || (a !== b) === (a === b)) wrong.push(`${text} !=`);
                }
                for (const b of others) if (1.5 === b || (1.5 == b) !== (b === "1.5") || (1.5 <= b) !== (b === "1.5")) wrong.push(`1.5 ${b}`);
                if (NaN === NaN || !(0 === -0) || 0.5 < null || !(-0.5 < null)) wrong.push("special");
                wrong.join()
                "#,
            )
            .unwrap()
        });
        assert_eq!(wrong, "");
    }
}
