//! JavaScript in a browser is run by the browser itself.

use js_sys::{Array, Float32Array, Function, Reflect, Uint32Array, Uint8Array};
use real_engine::prelude::{Entity, Vec3};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};

use super::three::Numbers;
use super::{answer, halves, whole, Tag};
use crate::data::Data;

/// Turns text into a value. If the text has a mistake, the browser only tells
/// the line to the page, and only for code that is part of it. So such code is
/// put into the page, where it cannot run because of its mistake.
const COMPILE: &str = r#"(function (file, code) {
  try {
    return (0, eval)(code + "\n//# sourceURL=" + file);
  } catch (problem) {
    if (problem instanceof SyntaxError && typeof document !== "undefined") {
      const listen = (event) => {
        problem.line = event.lineno;
        event.preventDefault();
        event.stopImmediatePropagation();
      };
      window.addEventListener("error", listen, true);
      const script = document.createElement("script");
      script.textContent = code;
      document.head.append(script);
      script.remove();
      window.removeEventListener("error", listen, true);
    }
    throw problem;
  }
})"#;

type Read = Closure<dyn Fn(i32, f64, f64) -> JsValue>;
type Place = Closure<dyn Fn(i32, f64, f64, f64, f64, f64) -> JsValue>;
type Call = Closure<dyn Fn(i32, Array) -> JsValue>;
type Pull = Closure<dyn Fn(String, String, u32) -> JsValue>;

pub(super) struct Host {
    /// The functions at the end of `prelude.js`.
    engine: JsValue,
    /// JavaScript calls these as long as the scripts exist.
    _calls: (Read, Place, Call, Call, Pull),
}

fn number(value: f32) -> JsValue {
    JsValue::from_f64(value.into())
}

fn tagged(tag: Tag) -> JsValue {
    JsValue::from_f64(tag as u8 as f64)
}

fn to_js(data: &Data) -> JsValue {
    match data {
        Data::Nil => JsValue::NULL,
        Data::Bool(value) => JsValue::from_bool(*value),
        Data::Number(value) => JsValue::from_f64(*value),
        Data::Text(value) => JsValue::from_str(value),
        Data::Vector(v) => Array::of4(
            &tagged(Tag::Vector),
            &number(v.x),
            &number(v.y),
            &number(v.z),
        )
        .into(),
        Data::Entity(entity) => {
            let (low, high) = halves(*entity);
            Array::of3(&tagged(Tag::Entity), &low.into(), &high.into()).into()
        }
        Data::List(values) => {
            let list = Array::of1(&tagged(Tag::List));
            values.iter().for_each(|value| {
                list.push(&to_js(value));
            });
            list.into()
        }
        Data::Map(values) => {
            let list = Array::of1(&tagged(Tag::Map));
            for (key, value) in values {
                list.push(&JsValue::from_str(key));
                list.push(&to_js(value));
            }
            list.into()
        }
    }
}

fn to_data(value: &JsValue) -> Result<Data, String> {
    if value.is_null() || value.is_undefined() {
        return Ok(Data::Nil);
    }
    if let Some(value) = value.as_f64() {
        return Ok(Data::Number(value));
    }
    if let Some(value) = value.as_bool() {
        return Ok(Data::Bool(value));
    }
    if let Some(value) = value.as_string() {
        return Ok(Data::Text(value));
    }
    let list: &Array = value.dyn_ref().ok_or("this cannot be used here")?;
    let part = |index: u32| list.get(index).as_f64().unwrap_or(f64::NAN);
    let rest = || (1..list.length()).map(|index| list.get(index));
    Ok(match Tag::of(part(0)) {
        Some(Tag::Vector) => {
            Data::Vector(Vec3::new(part(1) as f32, part(2) as f32, part(3) as f32))
        }
        Some(Tag::Entity) => Data::Entity(whole(part(1), part(2))?),
        Some(Tag::List) => Data::List(
            rest()
                .map(|value| to_data(&value))
                .collect::<Result<_, _>>()?,
        ),
        Some(Tag::Map) => {
            let values: Vec<JsValue> = rest().collect();
            let pair = |pair: &[JsValue]| {
                let key = pair[0].as_string().unwrap_or_default();
                to_data(&pair[1]).map(|value| (key, value))
            };
            Data::Map(
                values
                    .chunks_exact(2)
                    .map(pair)
                    .collect::<Result<_, String>>()?,
            )
        }
        _ => return Err("this cannot be used here".into()),
    })
}

fn give(op: i32, data: &[Data]) -> JsValue {
    answered(answer(op, data))
}

fn answered(answer: Result<Data, String>) -> JsValue {
    match answer {
        Ok(data) => to_js(&data),
        Err(problem) => Array::of2(&tagged(Tag::Problem), &problem.into()).into(),
    }
}

fn give_of(op: i32, object: Result<Entity, String>, value: Option<Data>) -> JsValue {
    match (object, value) {
        (Ok(object), Some(value)) => give(op, &[object.into(), value]),
        (Ok(object), None) => give(op, &[object.into()]),
        (Err(problem), _) => Array::of2(&tagged(Tag::Problem), &problem.into()).into(),
    }
}

fn describe(problem: &JsValue) -> String {
    match problem.dyn_ref::<js_sys::Error>() {
        Some(error) => String::from(error.message()),
        None => format!("{problem:?}"),
    }
}

impl Host {
    pub fn new(prelude: &str, introduction: &[Data; 2]) -> Result<Self, String> {
        let start = |code: &str| -> Result<Function, String> {
            let value = js_sys::eval(code).map_err(|problem| {
                let problem = describe(&problem);
                format!("this page does not allow scripts of its own: {problem}")
            })?;
            value
                .dyn_into()
                .map_err(|_| "this is not a function".into())
        };
        let compile = start(COMPILE)?;
        let read: Read = Closure::new(|op, low, high| give_of(op, whole(low, high), None));
        let place: Place = Closure::new(|op, low, high, x: f64, y: f64, z: f64| {
            let value = Vec3::new(x as f32, y as f32, z as f32);
            give_of(op, whole(low, high), Some(value.into()))
        });
        let call: Call = Closure::new(|op, values: Array| {
            let mut data = Vec::with_capacity(values.length() as usize);
            for value in values.iter() {
                match to_data(&value) {
                    Ok(value) => data.push(value),
                    Err(problem) => {
                        return Array::of2(&tagged(Tag::Problem), &problem.into()).into()
                    }
                }
            }
            give(op, &data)
        });
        let [items, ops] = introduction;
        let arguments = Array::new();
        for value in [
            &compile.into(),
            read.as_ref(),
            place.as_ref(),
            call.as_ref(),
        ] {
            arguments.push(value);
        }
        arguments.push(&plain(items));
        arguments.push(&plain(ops));
        let pour: Call = Closure::new(|op, values: Array| {
            let list = |value: JsValue| {
                if let Some(list) = value.dyn_ref::<Float32Array>() {
                    Numbers::Floats(list.to_vec())
                } else if let Some(list) = value.dyn_ref::<Uint32Array>() {
                    Numbers::Whole(list.to_vec())
                } else {
                    let list = value.dyn_ref::<Uint8Array>();
                    Numbers::Bytes(list.map(Uint8Array::to_vec).unwrap_or_default())
                }
            };
            let lists: Vec<Numbers> = values.iter().map(list).collect();
            answered(super::pour(op, &lists))
        });
        let pull: Pull = Closure::new(|kind: String, name: String, part| {
            match super::pull(&kind, &name, part as usize) {
                Ok(Numbers::Floats(list)) => Float32Array::from(&list[..]).into(),
                Ok(Numbers::Whole(list)) => Uint32Array::from(&list[..]).into(),
                Ok(Numbers::Bytes(list)) => Uint8Array::from(&list[..]).into(),
                Err(problem) => answered(Err(problem)),
            }
        });
        arguments.push(&Array::of2(pour.as_ref(), pull.as_ref()));
        let engine = start(prelude)?
            .apply(&JsValue::NULL, &arguments)
            .map_err(|problem| describe(&problem))?;
        Ok(Self {
            engine,
            _calls: (read, place, call, pour, pull),
        })
    }

    /// The browser itself decides how long scripts can take.
    pub fn be_patient(&mut self, _: bool) {}

    /// Calls a function of `prelude.js`.
    pub fn call(&mut self, name: &str, data: &[Data]) -> Result<Data, String> {
        let run = Reflect::get(&self.engine, &name.into()).map_err(|error| describe(&error))?;
        let run: &Function = run.dyn_ref().ok_or("this is not a function")?;
        let arguments: Array = data.iter().map(to_js).collect();
        let answer = run
            .apply(&self.engine, &arguments)
            .map_err(|problem| describe(&problem))?;
        to_data(&answer)
    }
}

/// As ordinary objects and lists, for the introduction.
fn plain(data: &Data) -> JsValue {
    match data {
        Data::List(values) => values.iter().map(plain).collect::<Array>().into(),
        Data::Map(values) => {
            let object = js_sys::Object::new();
            for (key, value) in values {
                Reflect::set(&object, &key.as_str().into(), &plain(value)).ok();
            }
            object.into()
        }
        simple => to_js(simple),
    }
}
