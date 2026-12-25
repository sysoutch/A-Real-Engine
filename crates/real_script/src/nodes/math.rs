//! What the nodes that only calculate do.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

use real_engine::prelude::Vec3;

use crate::data::Data;

type Answer = Result<Data, String>;

pub const EASES: [&str; 6] = ["smooth", "linear", "in", "out", "back", "bounce"];

/// How far a change is, from the part of the time that has passed. The same as
/// in the preludes of the other languages.
pub fn ease(name: &str, t: f64) -> Result<f64, String> {
    Ok(match name {
        "linear" => t,
        "smooth" => t * t * (3.0 - 2.0 * t),
        "in" => t * t * t,
        "out" => 1.0 - (1.0 - t).powi(3),
        "back" => 1.0 + 2.7 * (t - 1.0).powi(3) + 1.7 * (t - 1.0).powi(2),
        "bounce" => {
            let steps = [
                (1.0, 0.0, 0.0),
                (2.0, 1.5, 0.75),
                (2.5, 2.25, 0.9375),
                (2.75, 2.625, 0.984375),
            ];
            let step = steps.iter().find(|step| t <= step.0 / 2.75);
            step.map_or(1.0, |(_, middle, low)| {
                let rest = t - middle / 2.75;
                7.5625 * rest * rest + low
            })
        }
        other => {
            return Err(format!(
                "there is no ease named `{other}`, only {}",
                EASES.join(", ")
            ))
        }
    })
}

fn get(args: &[Data], index: usize) -> &Data {
    args.get(index).unwrap_or(&Data::Nil)
}

fn wrong(args: &[Data], index: usize, wanted: &str) -> String {
    let found = get(args, index).kind();
    format!("argument {} should be {wanted}, not {found}", index + 1)
}

pub fn number(args: &[Data], index: usize) -> Result<f64, String> {
    match get(args, index) {
        Data::Number(value) => Ok(*value),
        _ => Err(wrong(args, index, "a number")),
    }
}

/// Everything but nothing and no is yes, as in Lua.
pub fn is_true(data: &Data) -> bool {
    !matches!(data, Data::Nil | Data::Bool(false))
}

pub fn flag(args: &[Data], index: usize) -> bool {
    is_true(get(args, index))
}

fn vector(args: &[Data], index: usize) -> Result<Vec3, String> {
    match get(args, index) {
        Data::Vector(value) => Ok(*value),
        _ => Err(wrong(args, index, "a place")),
    }
}

fn text(args: &[Data], index: usize) -> Result<&str, String> {
    match get(args, index) {
        Data::Text(value) => Ok(value),
        _ => Err(wrong(args, index, "text")),
    }
}

fn items(args: &[Data], index: usize) -> Result<&[Data], String> {
    match get(args, index) {
        Data::List(items) => Ok(items),
        // An empty table of another language could be either.
        Data::Map(fields) if fields.is_empty() => Ok(&[]),
        _ => Err(wrong(args, index, "a list")),
    }
}

/// A number as players read it: at most three decimals, and none if it is whole.
pub fn write_number(value: f64) -> String {
    let text = format!("{value:.3}");
    let text = match text.contains('.') {
        true => text.trim_end_matches('0').trim_end_matches('.'),
        false => &text,
    };
    match text {
        "-0" => "0".into(),
        text => text.into(),
    }
}

/// A new number between 0 and 1 each time.
fn chance_number() -> f64 {
    static STATE: AtomicU64 = AtomicU64::new(0);
    if STATE.load(Ordering::Relaxed) == 0 {
        // Without this, every run of a game would have the same "random" events.
        let now = web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH);
        let seed = now.map_or(1, |time| time.as_nanos() as u64 | 1);
        STATE.store(seed, Ordering::Relaxed);
    }
    const STEP: u64 = 0x9e37_79b9_7f4a_7c15;
    // As "splitmix64" does it.
    let mut mixed = STATE.fetch_add(STEP, Ordering::Relaxed).wrapping_add(STEP);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((mixed ^ (mixed >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

pub fn same_value(args: &[Data]) -> Answer {
    Ok(get(args, 0).clone())
}

pub fn and(args: &[Data]) -> Answer {
    Ok((flag(args, 0) && flag(args, 1)).into())
}

pub fn or(args: &[Data]) -> Answer {
    Ok((flag(args, 0) || flag(args, 1)).into())
}

pub fn not(args: &[Data]) -> Answer {
    Ok((!flag(args, 0)).into())
}

pub fn equal(args: &[Data]) -> Answer {
    Ok((get(args, 0) == get(args, 1)).into())
}

pub fn not_equal(args: &[Data]) -> Answer {
    Ok((get(args, 0) != get(args, 1)).into())
}

pub fn pick(args: &[Data]) -> Answer {
    Ok(get(args, if flag(args, 0) { 1 } else { 2 }).clone())
}

pub fn greater(args: &[Data]) -> Answer {
    let (a, b) = (number(args, 0)?, number(args, 1)?);
    Ok((a > b).into())
}

pub fn less(args: &[Data]) -> Answer {
    let (a, b) = (number(args, 0)?, number(args, 1)?);
    Ok((a < b).into())
}

pub fn at_least(args: &[Data]) -> Answer {
    let (a, b) = (number(args, 0)?, number(args, 1)?);
    Ok((a >= b).into())
}

pub fn at_most(args: &[Data]) -> Answer {
    let (a, b) = (number(args, 0)?, number(args, 1)?);
    Ok((a <= b).into())
}

pub fn add(args: &[Data]) -> Answer {
    let (a, b) = (number(args, 0)?, number(args, 1)?);
    Ok((a + b).into())
}

pub fn subtract(args: &[Data]) -> Answer {
    let (a, b) = (number(args, 0)?, number(args, 1)?);
    Ok((a - b).into())
}

pub fn multiply(args: &[Data]) -> Answer {
    let (a, b) = (number(args, 0)?, number(args, 1)?);
    Ok((a * b).into())
}

pub fn divide(args: &[Data]) -> Answer {
    let (a, b) = (number(args, 0)?, number(args, 1)?);
    Ok((a / b).into())
}

pub fn remainder(args: &[Data]) -> Answer {
    let (a, b) = (number(args, 0)?, number(args, 1)?);
    Ok((a - (a / b).floor() * b).into())
}

pub fn power(args: &[Data]) -> Answer {
    let (a, b) = (number(args, 0)?, number(args, 1)?);
    Ok(a.powf(b).into())
}

pub fn smaller(args: &[Data]) -> Answer {
    let (a, b) = (number(args, 0)?, number(args, 1)?);
    Ok(a.min(b).into())
}

pub fn larger(args: &[Data]) -> Answer {
    let (a, b) = (number(args, 0)?, number(args, 1)?);
    Ok(a.max(b).into())
}

pub fn angle(args: &[Data]) -> Answer {
    let (a, b) = (number(args, 0)?, number(args, 1)?);
    Ok(b.atan2(a).to_degrees().into())
}

pub fn random(args: &[Data]) -> Answer {
    let (a, b) = (number(args, 0)?, number(args, 1)?);
    Ok((a + chance_number() * (b - a)).into())
}

pub fn random_whole(args: &[Data]) -> Answer {
    let (a, b) = (number(args, 0)?, number(args, 1)?);
    Ok((a + (chance_number() * (b - a + 1.0).max(1.0)).floor()).into())
}

pub fn root(args: &[Data]) -> Answer {
    let a = number(args, 0)?;
    Ok(a.sqrt().into())
}

pub fn absolute(args: &[Data]) -> Answer {
    let a = number(args, 0)?;
    Ok(a.abs().into())
}

pub fn sign(args: &[Data]) -> Answer {
    let a = number(args, 0)?;
    Ok((if a == 0.0 { 0.0 } else { a.signum() }).into())
}

pub fn round(args: &[Data]) -> Answer {
    let a = number(args, 0)?;
    Ok((a + 0.5).floor().into())
}

pub fn round_down(args: &[Data]) -> Answer {
    let a = number(args, 0)?;
    Ok(a.floor().into())
}

pub fn round_up(args: &[Data]) -> Answer {
    let a = number(args, 0)?;
    Ok(a.ceil().into())
}

pub fn sine(args: &[Data]) -> Answer {
    let a = number(args, 0)?;
    Ok(a.to_radians().sin().into())
}

pub fn cosine(args: &[Data]) -> Answer {
    let a = number(args, 0)?;
    Ok(a.to_radians().cos().into())
}

pub fn chance(args: &[Data]) -> Answer {
    let a = number(args, 0)?;
    Ok((chance_number() < a).into())
}

pub fn add_places(args: &[Data]) -> Answer {
    let (a, b) = (vector(args, 0)?, vector(args, 1)?);
    Ok((a + b).into())
}

pub fn subtract_places(args: &[Data]) -> Answer {
    let (a, b) = (vector(args, 0)?, vector(args, 1)?);
    Ok((a - b).into())
}

pub fn distance(args: &[Data]) -> Answer {
    let (a, b) = (vector(args, 0)?, vector(args, 1)?);
    Ok(a.distance(b).into())
}

pub fn dot(args: &[Data]) -> Answer {
    let (a, b) = (vector(args, 0)?, vector(args, 1)?);
    Ok(a.dot(b).into())
}

pub fn cross(args: &[Data]) -> Answer {
    let (a, b) = (vector(args, 0)?, vector(args, 1)?);
    Ok(a.cross(b).into())
}

pub fn limit(args: &[Data]) -> Answer {
    let (value, low, high) = (number(args, 0)?, number(args, 1)?, number(args, 2)?);
    Ok(value.min(high).max(low).into())
}

pub fn mix(args: &[Data]) -> Answer {
    let (a, b) = (number(args, 0)?, number(args, 1)?);
    Ok((a + (b - a) * number(args, 2)?).into())
}

pub fn change_range(args: &[Data]) -> Answer {
    let (value, low, high) = (number(args, 0)?, number(args, 1)?, number(args, 2)?);
    let (new_low, new_high) = (number(args, 3)?, number(args, 4)?);
    let part = if high == low {
        0.0
    } else {
        (value - low) / (high - low)
    };
    Ok((new_low + (new_high - new_low) * part).into())
}

/// `#c2410c` as the parts from 0 to 1 that components have.
pub fn color(args: &[Data]) -> Answer {
    let written = text(args, 0)?;
    let digits = written.trim_start_matches('#');
    let parts: Option<Vec<Data>> = (0..3)
        .map(|index| {
            let part = u8::from_str_radix(digits.get(index * 2..index * 2 + 2)?, 16).ok()?;
            Some(Data::Number(part as f64 / 255.0))
        })
        .collect();
    let mut parts = parts
        .filter(|_| digits.len() == 6)
        .ok_or_else(|| format!("`{written}` is not a color such as #c2410c"))?;
    parts.push(number(args, 1)?.into());
    Ok(Data::List(parts))
}

pub fn place(args: &[Data]) -> Answer {
    let (x, y, z) = (number(args, 0)?, number(args, 1)?, number(args, 2)?);
    Ok(Vec3::new(x as f32, y as f32, z as f32).into())
}

pub fn split_place(args: &[Data]) -> Result<Vec<Data>, String> {
    Ok(vector(args, 0)?.to_array().map(Data::from).into())
}

pub fn change_place(args: &[Data]) -> Answer {
    let mut place = vector(args, 0)?;
    for index in 0..3 {
        if *get(args, index + 1) != Data::Nil {
            place[index] = number(args, index + 1)? as f32;
        }
    }
    Ok(place.into())
}

pub fn times_place(args: &[Data]) -> Answer {
    Ok((vector(args, 0)? * number(args, 1)? as f32).into())
}

pub fn length(args: &[Data]) -> Answer {
    Ok(vector(args, 0)?.length().into())
}

pub fn normalized(args: &[Data]) -> Answer {
    Ok(vector(args, 0)?.normalize_or_zero().into())
}

pub fn limited(args: &[Data]) -> Answer {
    let longest = number(args, 1)?.max(0.0) as f32;
    Ok(vector(args, 0)?.clamp_length_max(longest).into())
}

pub fn mix_places(args: &[Data]) -> Answer {
    let (a, b) = (vector(args, 0)?, vector(args, 1)?);
    Ok(a.lerp(b, number(args, 2)? as f32).into())
}

pub fn step_towards(from: Vec3, to: Vec3, step: f32) -> Vec3 {
    let way = to - from;
    match way.length() <= step {
        true => to,
        false => from + way.normalize_or_zero() * step,
    }
}

pub fn towards(args: &[Data]) -> Answer {
    let (from, to) = (vector(args, 0)?, vector(args, 1)?);
    Ok(step_towards(from, to, number(args, 2)? as f32).into())
}

pub fn join(args: &[Data]) -> Answer {
    Ok((text(args, 0)?.to_string() + text(args, 1)? + text(args, 2)?).into())
}

pub fn number_text(args: &[Data]) -> Answer {
    let decimals = number(args, 1)?.clamp(0.0, 12.0) as usize;
    Ok(format!("{:.decimals$}", number(args, 0)?).into())
}

pub fn text_number(args: &[Data]) -> Answer {
    Ok(text(args, 0)?.trim().parse::<f64>().ok().into())
}

pub fn text_length(args: &[Data]) -> Answer {
    Ok((text(args, 0)?.chars().count() as f64).into())
}

pub fn contains(args: &[Data]) -> Answer {
    Ok(text(args, 0)?.contains(text(args, 1)?).into())
}

pub fn large_letters(args: &[Data]) -> Answer {
    Ok(text(args, 0)?.to_uppercase().into())
}

pub fn list(args: &[Data]) -> Answer {
    let there = args.iter().filter(|item| **item != Data::Nil);
    Ok(Data::List(there.cloned().collect()))
}

pub fn count(args: &[Data]) -> Answer {
    Ok((items(args, 0)?.len() as f64).into())
}

pub fn item(args: &[Data]) -> Answer {
    let index = number(args, 1)?;
    let found = (index >= 1.0).then(|| items(args, 0).map(|items| items.get(index as usize - 1)));
    Ok(found.transpose()?.flatten().cloned().unwrap_or_default())
}

pub fn random_item(args: &[Data]) -> Answer {
    let items = items(args, 0)?;
    let index = (chance_number() * items.len() as f64) as usize;
    Ok(items.get(index).cloned().unwrap_or_default())
}

pub fn in_list(args: &[Data]) -> Answer {
    Ok(items(args, 0)?.contains(get(args, 1)).into())
}

pub fn with_item(args: &[Data]) -> Answer {
    let mut items = items(args, 0)?.to_vec();
    items.push(get(args, 1).clone());
    Ok(Data::List(items))
}

pub fn without_item(args: &[Data]) -> Answer {
    let left = items(args, 0)?.iter().filter(|item| *item != get(args, 1));
    Ok(Data::List(left.cloned().collect()))
}

fn table(args: &[Data], index: usize) -> Result<BTreeMap<String, Data>, String> {
    match get(args, index) {
        Data::Map(fields) => Ok(fields.clone()),
        Data::Nil => Ok(BTreeMap::new()),
        Data::List(items) if items.is_empty() => Ok(BTreeMap::new()),
        _ => Err(wrong(args, index, "a table")),
    }
}

pub fn field(args: &[Data]) -> Answer {
    let name = text(args, 1)?;
    Ok(table(args, 0)?.remove(name).unwrap_or_default())
}

pub fn with_field(args: &[Data]) -> Answer {
    let mut fields = table(args, 0)?;
    fields.insert(text(args, 1)?.into(), get(args, 2).clone());
    Ok(Data::Map(fields))
}
