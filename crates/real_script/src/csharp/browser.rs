//! Reaches C# in browsers. .NET and the engine have a memory each there, so what
//! they tell each other is written into bytes. The page of an exported game
//! starts .NET with `web_csharp.js`, which also copies the bytes. The other half
//! is `Browser.cs`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use js_sys::{Function, Reflect, Uint8Array};
use real_engine::prelude::*;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};

use super::Op;
use crate::data::Data;

const MISSING: &str = "C# scripts only run in browsers in games that the editor exported";
/// What the page calls the way to C#.
const NAME: &str = "realCsharp";
/// The library with the game's scripts.
const GAME: &str = "Game";

fn write_text(text: &str, to: &mut Vec<u8>) {
    to.extend((text.len() as u32).to_le_bytes());
    to.extend(text.as_bytes());
}

fn write(data: &Data, to: &mut Vec<u8>) {
    match data {
        Data::Nil => to.push(0),
        Data::Bool(value) => to.extend([1, *value as u8]),
        Data::Number(value) => {
            to.push(2);
            to.extend(value.to_le_bytes());
        }
        Data::Text(text) => {
            to.push(3);
            write_text(text, to);
        }
        Data::Vector(v) => {
            to.push(4);
            for part in [v.x, v.y, v.z] {
                to.extend(part.to_le_bytes());
            }
        }
        Data::Entity(entity) => {
            to.push(5);
            to.extend(entity.to_bits().to_le_bytes());
        }
        Data::List(values) => {
            to.push(6);
            to.extend((values.len() as u32).to_le_bytes());
            values.iter().for_each(|value| write(value, to));
        }
        Data::Map(values) => {
            to.push(7);
            to.extend((values.len() as u32).to_le_bytes());
            for (key, value) in values {
                write_text(key, to);
                write(value, to);
            }
        }
    }
}

/// Takes values off the front of bytes. `None` if they end too early.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (first, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(*first)
    }

    fn length(&mut self) -> Option<usize> {
        self.take().map(|bytes| u32::from_le_bytes(bytes) as usize)
    }

    fn text(&mut self) -> Option<String> {
        let length = self.length()?;
        let (text, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        Some(String::from_utf8_lossy(text).into_owned())
    }

    fn read(&mut self) -> Option<Data> {
        let [kind] = self.take()?;
        Some(match kind {
            1 => Data::Bool(self.take()? != [0]),
            2 => Data::Number(f64::from_le_bytes(self.take()?)),
            3 => Data::Text(self.text()?),
            4 => {
                let mut part = || self.take().map(f32::from_le_bytes);
                Data::Vector(Vec3::new(part()?, part()?, part()?))
            }
            5 => {
                let bits = u64::from_le_bytes(self.take()?);
                Entity::try_from_bits(bits).map_or(Data::Nil, Data::Entity)
            }
            6 => {
                let length = self.length()?;
                Data::List((0..length).map(|_| self.read()).collect::<Option<_>>()?)
            }
            7 => {
                let length = self.length()?;
                let mut pair = || Some((self.text()?, self.read()?));
                let pairs: Option<BTreeMap<_, _>> = (0..length).map(|_| pair()).collect();
                Data::Map(pairs?)
            }
            _ => Data::Nil,
        })
    }
}

thread_local! {
    /// The last answer to C#, which the page copies before anything else runs.
    static ANSWER: RefCell<Vec<u8>> = RefCell::default();
}

/// Everything C# asks the engine for ends up here. The answer starts with 1 if
/// it is good.
fn answer(op: i32, count: u32, bytes: Uint8Array) -> Uint8Array {
    let bytes = bytes.to_vec();
    let mut reader = Reader(&bytes);
    let data: Vec<Data> = (0..count).map_while(|_| reader.read()).collect();
    let answer = super::answer(op, &data);
    ANSWER.with_borrow_mut(|bytes| {
        bytes.clear();
        bytes.push(answer.is_ok() as u8);
        write(&answer.unwrap_or_else(Data::Text), bytes);
        // Safety: the page copies it at once, and nothing changes the memory
        // before that.
        unsafe { Uint8Array::view(bytes) }
    })
}

type Answer = Closure<dyn Fn(i32, u32, Uint8Array) -> Uint8Array>;

/// What the page offers. It stays until the page is closed.
struct Page {
    page: JsValue,
    enter: Function,
    /// C# calls it as long as this exists.
    _answer: Answer,
}

thread_local! {
    static PAGE: Result<Page, String> = Page::find();
}

fn told(problem: JsValue) -> String {
    let error = problem.dyn_ref::<js_sys::Error>();
    error.map_or_else(|| format!("{problem:?}"), |error| error.message().into())
}

impl Page {
    fn find() -> Result<Self, String> {
        let page = Reflect::get(&js_sys::global(), &NAME.into()).unwrap_or_default();
        let enter = Reflect::get(&page, &"enter".into()).ok();
        let enter = enter.and_then(|enter| enter.dyn_into().ok());
        let enter: Function = enter.ok_or(MISSING)?;
        let answer: Answer = Closure::new(answer);
        Reflect::set(&page, &"answer".into(), answer.as_ref()).map_err(told)?;
        Ok(Self {
            page,
            enter,
            _answer: answer,
        })
    }

    fn enter(&self, number: i64, op: Op, args: &[Data]) -> Result<Data, String> {
        let mut bytes = Vec::new();
        args.iter().for_each(|value| write(value, &mut bytes));
        let head = [number as f64, op as i32 as f64, args.len() as f64];
        let [number, op, count] = head.map(JsValue::from_f64);
        // Safety: the page copies it before it does anything else.
        let view = unsafe { Uint8Array::view(&bytes) };
        let answer = self
            .enter
            .call4(&self.page, &number, &op, &count, &view)
            .map_err(told)?;
        let answer = answer.unchecked_into::<Uint8Array>().to_vec();
        let (good, rest) = answer.split_first().ok_or("C# gave no answer")?;
        match (good, Reader(rest).read()) {
            (1, Some(answer)) => Ok(answer),
            (_, Some(Data::Text(problem))) => Err(problem),
            _ => Err("C# gave no reason".into()),
        }
    }
}

pub(super) struct Wire;

impl Wire {
    pub fn start() -> Result<Self, String> {
        PAGE.with(|page| page.as_ref().map(|_| Self).map_err(String::clone))
    }

    pub fn enter(&self, number: i64, op: Op, args: Vec<Data>) -> Result<Data, String> {
        PAGE.with(|page| {
            page.as_ref()
                .map_err(String::clone)?
                .enter(number, op, &args)
        })
    }
}

/// There is nothing to wait for: the page started C# before the game.
pub(super) fn is_ready() -> bool {
    true
}

/// The scripts were compiled when the game was exported.
#[derive(Default)]
pub(super) struct Build {
    pub reported: AtomicBool,
}

impl Build {
    pub fn result(&self, _wait: bool) -> Option<Result<PathBuf, Vec<String>>> {
        Some(Ok(GAME.into()))
    }
}

pub(super) fn build(_files: Vec<(String, Arc<str>)>) -> Arc<Build> {
    Arc::default()
}
