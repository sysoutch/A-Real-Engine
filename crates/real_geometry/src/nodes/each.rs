//! Values that differ for every place: where they come from, and keeping them.

use real_engine::dice::Dice;

use super::{node, one, source, sum, Builtin, With, EACH};
use crate::edit;
use crate::field::{Field, OnPlaces, OnPoints, Source};
use crate::value::{Kind, Value};

/// Finer layers than this are smaller than any place.
const MOST_LAYERS: usize = 8;
/// Neighboring numbers must not give similar values.
const MIX_NUMBERS: u32 = 0x9E37_79B9;

#[rustfmt::skip]
pub const ALL: &[Builtin] = &[
    source(("position", "Position", EACH), "(): place",
        "Where each place, face or point is", |_| here(Source::Position)),
    source(("normal", "Normal", EACH), "(): place",
        "The direction that the surface looks to at each place. Its Y is 1 on flat ground and 0 on a wall. For points it is their up direction", |_| here(Source::Normal)),
    source(("place number", "Number of the place", EACH), "(): number",
        "Which place, face or point it is, counted from 0", |_| here(Source::Number)),
    sum(("noise at", "Noise at a place", EACH),
        "(place: place = position, size: number = 1, low: number = 0, high: number = 1, layers: number = 2, seed: number = 1): number",
        "A random number between low and high that is similar at neighboring places. Size is how wide a hill is in meters", noise_at),
    sum(("random each", "Random for each", EACH),
        "(low: number = 0, high: number = 1, seed: number = 1, number: number = place number): number",
        "Another random number between these two for every place, face or point", random_each),
    node(("store", "Store in a shape", EACH), "(shape: shape, name: text = \"value\", value: each anything): shape",
        "Works a value out for each place of a shape and keeps it under a name, also when the shape is changed later", store),
    node(("store on points", "Store on points", EACH), "(points: points, name: text = \"value\", value: each anything): points",
        "Works a value out for each point and keeps it under a name. Copies that are placed on them get it too", store_on_points),
    source(("stored number", "Stored number", EACH), "(name: text = \"value\"): number",
        "The number that was stored for each place under this name", |with| stored(with, Kind::Number)),
    source(("stored flag", "Stored yes or no", EACH), "(name: text = \"value\"): yes or no",
        "The yes or no that was stored for each place under this name", |with| stored(with, Kind::Flag)),
    source(("stored place", "Stored place", EACH), "(name: text = \"value\"): place",
        "The place that was stored for each place under this name, such as where it was before", |with| stored(with, Kind::Place)),
    source(("stored color", "Stored color", EACH), "(name: text = \"value\"): text",
        "The color that was stored for each place under this name", |with| stored(with, Kind::Text)),
];

fn here(source: Source) -> Result<Vec<Value>, String> {
    one(source.field())
}

fn stored(with: &With, kind: Kind) -> Result<Vec<Value>, String> {
    one(Field::stored(with.text("name"), kind))
}

fn noise_at(with: &With) -> Result<Vec<Value>, String> {
    let size = with.size("size");
    if size <= 0.0 {
        return Err("the size of the noise has to be greater than 0".into());
    }
    let layers = with.whole("layers", 1, MOST_LAYERS);
    let part = edit::noise(with.place("place") / size, layers, with.seed()) * 0.5 + 0.5;
    let (low, high) = (with.number("low"), with.number("high"));
    one(low + (high - low) * part as f64)
}

fn random_each(with: &With) -> Result<Vec<Value>, String> {
    let number = with.number("number").round() as i64 as u32;
    let part = Dice::new(with.seed() ^ number.wrapping_mul(MIX_NUMBERS)).roll() as f64;
    let (low, high) = (with.number("low"), with.number("high"));
    one(low + (high - low) * part)
}

/// Texts are only kept as colors, because between two colors lies another one.
fn checked(values: Vec<Value>) -> Result<Vec<Value>, String> {
    for value in &values {
        match value {
            Value::Text(text) => {
                crate::color::light(text)?;
            }
            Value::Shape(_) | Value::Curve(_) | Value::Points(_) => {
                let kind = value.kind().name();
                return Err(format!("{kind} cannot be stored for each place"));
            }
            _ => {}
        }
    }
    Ok(values)
}

fn store(with: &With) -> Result<Vec<Value>, String> {
    let mut shape = with.shape("shape").clone();
    let values = with.each("value", &OnPlaces(&shape))?;
    let values = (0..shape.places().len()).map(|i| values.at(i).clone());
    let values = checked(values.collect())?;
    shape.stored.set(with.text("name"), values);
    one(shape)
}

fn store_on_points(with: &With) -> Result<Vec<Value>, String> {
    let mut points = with.points("points").clone();
    let values = with.each("value", &OnPoints(&points))?;
    let values = (0..points.len()).map(|i| values.at(i).clone());
    let values = checked(values.collect())?;
    points.stored.set(with.text("name"), values);
    one(points)
}
