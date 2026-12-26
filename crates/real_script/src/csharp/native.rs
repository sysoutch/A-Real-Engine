//! Reaches C# on computers, where both sides use the same memory. The other half
//! is `Native.cs`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;

use real_engine::prelude::*;

use super::Op;
use crate::data::Data;
use crate::dotnet;
pub(super) use crate::dotnet::{build, is_ready, Build};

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

thread_local! {
    /// The last answer, which C# reads after the function returned.
    static ANSWER: RefCell<Held> = RefCell::default();
}

/// Everything C# asks the engine for ends up here.
extern "system" fn answer(op: i32, args: *const Raw, count: i32, result: *mut Raw) -> i32 {
    let data: Vec<Data> = match count {
        // Safety: the arguments are valid during this call.
        1.. => unsafe { std::slice::from_raw_parts(args, count as usize) }
            .iter()
            .map(|raw| unsafe { read(raw) })
            .collect(),
        _ => Vec::new(),
    };
    let answer = super::answer(op, &data);
    let good = answer.is_ok();
    let (held, raw) = Held::hold(vec![answer.unwrap_or_else(Data::Text)]);
    ANSWER.replace(held);
    // Safety: C# always gives a place for the answer.
    unsafe { *result = raw[0] };
    good as i32
}

pub(super) struct Wire(Enter);

impl Wire {
    pub fn start() -> Result<Self, String> {
        dotnet::start().map(Self)
    }

    pub fn enter(&self, number: i64, op: Op, args: Vec<Data>) -> Result<Data, String> {
        let (_held, mut args) = Held::hold(args);
        if let (Op::New, Some(first)) = (op, args.first_mut()) {
            *first = Raw {
                kind: 5,
                a: answer as *const () as u64,
                ..NIL
            };
        }
        let mut result = NIL;
        // Safety: the arguments live until C# returned, and its answer is valid
        // until the next call.
        let (good, answer) = unsafe {
            let count = args.len() as i32;
            let good = (self.0)(number, op as i32, args.as_ptr(), count, &mut result);
            (good != 0, read(&result))
        };
        match (good, answer) {
            (true, answer) => Ok(answer),
            (false, Data::Text(problem)) => Err(problem),
            (false, _) => Err("C# gave no reason".into()),
        }
    }
}

/// The names of all libraries in a folder that some files use, also through others.
pub(crate) fn needs(folder: &Path, files: &[&Path]) -> Result<Vec<String>, String> {
    let text = |path: &Path| Data::Text(path.to_string_lossy().into_owned());
    let files = files.iter().map(|path| text(path)).collect();
    let args = vec![text(folder), Data::List(files)];
    match Wire::start()?.enter(0, Op::Needs, args)? {
        Data::List(names) => Ok(names
            .into_iter()
            .filter_map(|name| match name {
                Data::Text(name) => Some(name),
                _ => None,
            })
            .collect()),
        other => Err(format!("C# answered {other:?}")),
    }
}
