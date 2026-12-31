//! Nodes that take shapes and give others.

use real_engine::prelude::*;

use super::{node, one, room_for, turned, Builtin, With, CHANGE, MOST_CORNERS};
use crate::catalogue::RESULT;
use crate::edit;
use crate::field::OnPlaces;
use crate::shape::Shape;
use crate::value::Value;

/// Each step has four times as many corners.
const MOST_SUBDIVISIONS: usize = 6;
const MOST_CUTS: usize = 3;
const MOST_SMOOTHING: usize = 200;
const MOST_LAYERS: usize = 8;
/// In meters. Zero would find nothing.
const LEAST_WELD: f32 = 1e-6;
/// A cut makes at most so many corners out of one.
const CUT_GROWS: usize = 6;
/// Numbers far from each other, so that the three directions of a noise have
/// nothing in common.
const OTHER_NOISE: [u32; 3] = [0, 0x51ED_270B, 0x3C6E_F372];

#[rustfmt::skip]
pub const ALL: &[Builtin] = &[
    node(("join shapes", "Join shapes", CHANGE), "(shape_n: shape): shape",
        "All of them as one shape. They keep their materials, and what is inside stays inside", join),
    node(("transform", "Move, turn and scale", CHANGE),
        "(shape: shape, move: place, turn: place, size: place = [1, 1, 1]): shape",
        "Scales it, turns it in degrees around X, Y and Z, then moves it", transform),
    node(("put on ground", "Put on the ground", CHANGE), "(shape: shape): shape",
        "Moves it up or down until its lowest place is at height 0", put_on_ground),
    node(("mirror", "Mirror", CHANGE), "(shape: shape, axis: \"x\" | \"y\" | \"z\", keep: yes or no = true): shape",
        "The other way around along an axis, and the first one with it if both are kept. Weld closes the seam", mirror),
    node(("subdivide", "Subdivide", CHANGE), "(shape: shape, steps: number = 1, round: yes or no = false): shape",
        "Divides each face into smaller ones, so that noise has something to move. Round makes a soft shape of it (Catmull-Clark)", subdivide),
    node(("bevel", "Bevel", CHANGE),
        "(shape: shape, width: number = 0.05, steps: number = 1, angle: number = 30): shape",
        "Cuts off the edges that turn more than the angle. More steps make them round. Where there is no room, the cut is narrower", bevel),
    node(("smooth", "Smooth", CHANGE), "(shape: shape, steps: number = 5, strength: number = 0.5): shape",
        "Evens out bumps: each place moves towards the middle of its neighbors. The shape gets a little smaller", smooth),
    node(("noise", "Noise", CHANGE),
        "(shape: shape, strength: each number = 0.1, size: number = 1, layers: number = 3, seed: number = 1, way: \"outwards\" | \"up\" | \"everywhere\"): shape",
        "Moves the places of a shape randomly, but neighbors in a similar way. Size is how wide a hill is in meters, and each layer adds finer ones", noise),
    node(("push", "Push outwards", CHANGE), "(shape: shape, by: each number = 0.1): shape",
        "Moves each place away from the surface, along its normal. Below 0 it goes inwards", push),
    node(("move places", "Move places", CHANGE), "(shape: shape, by: each place): shape",
        "Moves each place of a shape by its own way", move_places),
    node(("twist", "Twist", CHANGE), "(shape: shape, degrees: number = 45): shape",
        "Turns it around the upright axis, more and more from its bottom to its top", twist),
    node(("weld", "Weld", CHANGE), "(shape: shape, distance: number = 0.001): shape",
        "Places that are this close become one, so that parts hang together", weld),
    node(("clean up", "Clean up", CHANGE), "(shape: shape): shape",
        "Makes one surface of parts that go through each other, and takes out what is buried inside. Takes long for large shapes, and stored values are lost", clean_up),
    node(("measure", "Measure", CHANGE), "(shape: shape): { low: place, high: place, size: place }",
        "The box around a shape: its lowest and highest corner, and how large it is", measure),
    node((RESULT, "Result", CHANGE), "(shape: shape): nothing",
        "The finished model. Every graph has one", result),
];

fn result(with: &With) -> Result<Vec<Value>, String> {
    Ok(vec![with.any("shape")])
}

fn join(with: &With) -> Result<Vec<Value>, String> {
    let shapes = with.many_shapes();
    let corners = shapes.iter().map(|shape| shape.corner_count()).sum();
    room_for(corners, MOST_CORNERS, "corners")?;
    let mut all = Shape::default();
    for shape in shapes {
        all.add(&shape, Mat4::IDENTITY);
    }
    one(all)
}

fn transform(with: &With) -> Result<Vec<Value>, String> {
    let (size, turn) = (with.place("size"), turned(with.place("turn")));
    let matrix = Mat4::from_scale_rotation_translation(size, turn, with.place("move"));
    one(with.shape("shape").moved(matrix))
}

fn put_on_ground(with: &With) -> Result<Vec<Value>, String> {
    let shape = with.shape("shape");
    let low = shape.bounds().0.y;
    one(shape.moved(Mat4::from_translation(Vec3::NEG_Y * low)))
}

fn mirror(with: &With) -> Result<Vec<Value>, String> {
    let shape = with.shape("shape");
    let axis = match with.text("axis") {
        "x" => Vec3::X,
        "y" => Vec3::Y,
        _ => Vec3::Z,
    };
    let other = Mat4::from_scale(Vec3::ONE - axis * 2.0);
    if !with.flag("keep") {
        return one(shape.moved(other));
    }
    room_for(shape.corner_count() * 2, MOST_CORNERS, "corners")?;
    let mut both = shape.clone();
    both.add(shape, other);
    one(both)
}

fn subdivide(with: &With) -> Result<Vec<Value>, String> {
    let mut shape = with.shape("shape").clone();
    let steps = with.whole("steps", 0, MOST_SUBDIVISIONS);
    let corners = shape.corner_count().saturating_mul(1 << (2 * steps));
    room_for(corners, MOST_CORNERS, "corners")?;
    for _ in 0..steps {
        shape = edit::subdivide(&shape, with.flag("round"));
    }
    one(shape)
}

fn bevel(with: &With) -> Result<Vec<Value>, String> {
    let shape = with.shape("shape");
    let steps = with.whole("steps", 1, MOST_CUTS);
    room_for(shape.corner_count() * CUT_GROWS, MOST_CORNERS, "corners")?;
    one(edit::bevel(
        shape,
        with.size("width"),
        with.size("angle"),
        steps,
    ))
}

fn smooth(with: &With) -> Result<Vec<Value>, String> {
    let mut shape = with.shape("shape").clone();
    let strength = with.size("strength").clamp(0.0, 1.0);
    edit::smooth(&mut shape, with.whole("steps", 0, MOST_SMOOTHING), strength);
    one(shape)
}

fn noise(with: &With) -> Result<Vec<Value>, String> {
    let mut shape = with.shape("shape").clone();
    let strength = with.each("strength", &OnPlaces(&shape))?;
    let size = with.size("size");
    if size <= 0.0 {
        return Err("the size of the noise has to be greater than 0".into());
    }
    let (layers, seed) = (with.whole("layers", 1, MOST_LAYERS), with.seed());
    let value = |at: Vec3, i: usize| edit::noise(at / size, layers, seed ^ OTHER_NOISE[i]);
    let way = with.text("way");
    let normals = match way {
        "outwards" => shape.place_normals(),
        _ => Vec::new(),
    };
    for (i, place) in shape.places.iter_mut().enumerate() {
        let at = *place;
        *place += strength.size(i)
            * match way {
                "outwards" => normals[i] * value(at, 0),
                "up" => Vec3::Y * value(at, 0),
                _ => Vec3::new(value(at, 0), value(at, 1), value(at, 2)),
            };
    }
    one(shape)
}

fn push(with: &With) -> Result<Vec<Value>, String> {
    let mut shape = with.shape("shape").clone();
    let by = with.each("by", &OnPlaces(&shape))?;
    let normals = shape.place_normals();
    for (i, place) in shape.places.iter_mut().enumerate() {
        *place += normals[i] * by.size(i);
    }
    one(shape)
}

fn move_places(with: &With) -> Result<Vec<Value>, String> {
    let mut shape = with.shape("shape").clone();
    let by = with.each("by", &OnPlaces(&shape))?;
    for (i, place) in shape.places.iter_mut().enumerate() {
        *place += by.place(i);
    }
    one(shape)
}

fn twist(with: &With) -> Result<Vec<Value>, String> {
    let mut shape = with.shape("shape").clone();
    let (low, high) = shape.bounds();
    let degrees = with.size("degrees");
    for place in &mut shape.places {
        let part = (place.y - low.y) / (high.y - low.y).max(f32::MIN_POSITIVE);
        *place = Quat::from_rotation_y((degrees * part).to_radians()) * *place;
    }
    one(shape)
}

fn weld(with: &With) -> Result<Vec<Value>, String> {
    let distance = with.size("distance").max(LEAST_WELD);
    one(edit::weld(with.shape("shape"), distance))
}

fn clean_up(with: &With) -> Result<Vec<Value>, String> {
    one(edit::clean_up(with.shape("shape")))
}

fn measure(with: &With) -> Result<Vec<Value>, String> {
    let (low, high) = with.shape("shape").bounds();
    Ok(vec![low.into(), high.into(), (high - low).into()])
}
