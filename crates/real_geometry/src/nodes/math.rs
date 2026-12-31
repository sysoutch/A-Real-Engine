//! Numbers, places and choices. They are called as in scripts made of nodes,
//! with the same sockets. Only chance has a seed here. All of them also work
//! for each place: then the same function runs once for each.

use real_engine::dice::Dice;
use real_engine::prelude::*;

use super::{node, one, sum, Builtin, With, Works, LOGIC, MATHS, PLACES, VALUES};
use crate::value::Value;

#[rustfmt::skip]
pub const ALL: &[Builtin] = &[
    sum(("number", "Number", VALUES), "(value: number): number", "A number to use in several places",
        |with| Ok(vec![with.any("value")])),
    sum(("text", "Text", VALUES), "(value: text): text", "A text to use in several places, such as a color",
        |with| Ok(vec![with.any("value")])),
    sum(("flag", "Yes or no", VALUES), "(value: yes or no): yes or no", "Yes or no, to use in several places",
        |with| Ok(vec![with.any("value")])),

    sum(("and", "And", LOGIC), "(a: yes or no, b: yes or no): yes or no", "Whether both are true",
        |with| one(with.flag("a") && with.flag("b"))),
    sum(("or", "Or", LOGIC), "(a: yes or no, b: yes or no): yes or no", "Whether at least one is true",
        |with| one(with.flag("a") || with.flag("b"))),
    sum(("not", "Not", LOGIC), "(a: yes or no): yes or no", "Turns yes into no, and no into yes",
        |with| one(!with.flag("a"))),
    sum(("greater", "Is greater", LOGIC), "(a: number, b: number): yes or no", "Whether A is greater than B",
        |with| one(with.number("a") > with.number("b"))),
    sum(("less", "Is less", LOGIC), "(a: number, b: number): yes or no", "Whether A is less than B",
        |with| one(with.number("a") < with.number("b"))),
    sum(("at least", "Is at least", LOGIC), "(a: number, b: number): yes or no", "Whether A is B or greater",
        |with| one(with.number("a") >= with.number("b"))),
    sum(("at most", "Is at most", LOGIC), "(a: number, b: number): yes or no", "Whether A is B or less",
        |with| one(with.number("a") <= with.number("b"))),
    Builtin { works: Works::Choice, ..node(("pick", "Pick one of two", LOGIC), "(condition: yes or no, yes: anything, no: anything): anything",
        "One value if the condition is true, the other if not. Also for shapes, curves and points, if the condition is the same everywhere",
        |with| Ok(vec![with.any(if with.flag("condition") { "yes" } else { "no" })])) },

    sum(("add", "Add", MATHS), "(a: number, b: number): number", "A plus B",
        |with| one(with.number("a") + with.number("b"))),
    sum(("subtract", "Subtract", MATHS), "(a: number, b: number): number", "A minus B",
        |with| one(with.number("a") - with.number("b"))),
    sum(("multiply", "Multiply", MATHS), "(a: number, b: number = 1): number", "A times B",
        |with| one(with.number("a") * with.number("b"))),
    sum(("divide", "Divide", MATHS), "(a: number, b: number = 1): number", "A divided by B", divide),
    sum(("remainder", "Remainder", MATHS), "(a: number, b: number = 2): number",
        "What is left of A after dividing it by B, never below zero if B is not", remainder),
    sum(("power", "Power", MATHS), "(a: number, b: number = 2): number", "A times itself, B times",
        |with| one(with.number("a").powf(with.number("b")))),
    sum(("root", "Square root", MATHS), "(a: number): number", "The number that gives A when multiplied by itself", root),
    sum(("absolute", "Without its sign", MATHS), "(a: number): number", "How far a number is from zero",
        |with| one(with.number("a").abs())),
    sum(("smaller of", "Smaller of two", MATHS), "(a: number, b: number): number", "The smaller of two numbers",
        |with| one(with.number("a").min(with.number("b")))),
    sum(("larger of", "Larger of two", MATHS), "(a: number, b: number): number", "The larger of two numbers",
        |with| one(with.number("a").max(with.number("b")))),
    sum(("limit", "Keep between", MATHS), "(value: number, low: number = 0, high: number = 1): number",
        "The number, but not below or above these two",
        |with| one(with.number("value").min(with.number("high")).max(with.number("low")))),
    sum(("round", "Round", MATHS), "(a: number): number", "The nearest whole number",
        |with| one((with.number("a") + 0.5).floor())),
    sum(("round down", "Round down", MATHS), "(a: number): number", "The next whole number below",
        |with| one(with.number("a").floor())),
    sum(("round up", "Round up", MATHS), "(a: number): number", "The next whole number above",
        |with| one(with.number("a").ceil())),
    sum(("mix", "Between two numbers", MATHS), "(a: number, b: number = 1, part: number = 0.5): number",
        "A at part 0, B at part 1, and what lies between",
        |with| one(with.number("a") + (with.number("b") - with.number("a")) * with.number("part"))),
    sum(("sine", "Wave (sine)", MATHS), "(degrees: number): number",
        "Swings between -1 and 1 while the degrees go from 0 to 360",
        |with| one(with.number("degrees").to_radians().sin())),
    sum(("cosine", "Wave (cosine)", MATHS), "(degrees: number): number", "The same as sine, but it starts at 1",
        |with| one(with.number("degrees").to_radians().cos())),
    sum(("random", "Random number", MATHS), "(low: number = 0, high: number = 1, seed: number = 1): number",
        "Any number between these two. The same seed always gives the same one", random),
    sum(("random whole", "Random whole number", MATHS), "(low: number = 1, high: number = 6, seed: number = 1): number",
        "Like a die: a whole number, these two included. The same seed always gives the same one", random_whole),

    sum(("place", "Make a place", PLACES), "(x: number, y: number, z: number): place",
        "Three numbers as a place, a direction or a size",
        |with| one(Vec3::new(with.size("x"), with.size("y"), with.size("z")))),
    sum(("split place", "Split a place", PLACES), "(place: place): { x: number, y: number, z: number }",
        "The three numbers of a place",
        |with| Ok(with.place("place").to_array().map(|part| Value::Number(part as f64)).to_vec())),
    sum(("add places", "Add places", PLACES), "(a: place, b: place): place", "A plus B, part by part",
        |with| one(with.place("a") + with.place("b"))),
    sum(("subtract places", "Subtract places", PLACES), "(a: place, b: place): place", "A minus B: the way from B to A",
        |with| one(with.place("a") - with.place("b"))),
    sum(("times place", "Place times a number", PLACES), "(place: place, by: number = 1): place",
        "Makes a direction or a size longer or shorter",
        |with| one(with.place("place") * with.size("by"))),
    sum(("length", "Length", PLACES), "(place: place): number", "How long a direction is",
        |with| one(with.place("place").length() as f64)),
    sum(("normalized", "Only the direction", PLACES), "(place: place): place", "The same direction with a length of 1",
        |with| one(with.place("place").normalize_or_zero())),
    sum(("distance", "Distance", PLACES), "(a: place, b: place): number", "How far two places are from each other",
        |with| one(with.place("a").distance(with.place("b")) as f64)),
    sum(("mix places", "Between two places", PLACES), "(a: place, b: place, part: number = 0.5): place",
        "A at part 0, B at part 1, and what lies between",
        |with| one(with.place("a").lerp(with.place("b"), with.size("part")))),
];

fn divider(with: &With) -> Result<f64, String> {
    match with.number("b") {
        0.0 => Err("nothing can be divided by 0".into()),
        value => Ok(value),
    }
}

fn divide(with: &With) -> Result<Vec<Value>, String> {
    one(with.number("a") / divider(with)?)
}

fn remainder(with: &With) -> Result<Vec<Value>, String> {
    let (a, b) = (with.number("a"), divider(with)?);
    one(a - b * (a / b).floor())
}

fn root(with: &With) -> Result<Vec<Value>, String> {
    let value = with.number("a");
    match value < 0.0 {
        true => Err(format!("{value} is below 0 and has no square root")),
        false => one(value.sqrt()),
    }
}

fn random(with: &With) -> Result<Vec<Value>, String> {
    let (low, high) = (with.number("low"), with.number("high"));
    let part = Dice::new(with.seed()).roll() as f64;
    one(low + (high - low) * part)
}

fn random_whole(with: &With) -> Result<Vec<Value>, String> {
    let (low, high) = (with.number("low").round(), with.number("high").round());
    let part = Dice::new(with.seed()).roll() as f64;
    one(low + (part * (high - low + 1.0)).floor())
}
