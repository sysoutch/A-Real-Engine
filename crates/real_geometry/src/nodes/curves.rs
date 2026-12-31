//! Curves, and shapes made from them.

use std::f32::consts::TAU;

use real_engine::prelude::*;

use super::shapes::{around, steps};
use super::{node, one, room_for, turned, Builtin, With, CURVES, MOST_CORNERS, MOST_POINTS};
use crate::curve::{Curve, Frame};
use crate::edit::{loft, Loft};
use crate::shape::{across, Corner, Look, Shape};
use crate::value::Value;

const MOST_SIDES: usize = 512;
const MOST_STEPS: usize = 100;
/// Filling an outline takes the longer the more places it has.
const MOST_OUTLINE: usize = 512;
/// An outline with less than this, in square meters, is only a line.
const LEAST_AREA: f32 = 1e-10;

#[rustfmt::skip]
pub const ALL: &[Builtin] = &[
    node(("curve", "Curve through places", CURVES),
        "(point_n: place, soft: yes or no = false, closed: yes or no = false, steps: number = 8): curve",
        "A line through all places in their order. Soft goes around bends, with so many steps from one place to the next", curve),
    node(("line", "Line", CURVES), "(from: place, to: place = [0, 0, 1], steps: number = 1): curve",
        "Straight from one place to another", line),
    node(("circle", "Circle", CURVES),
        "(radius: number = 0.5, sides: number = 24, standing: yes or no = false): curve",
        "A closed circle. It lies on the ground as a way to follow. Standing, it is an outline for Sweep", circle),
    node(("rectangle", "Rectangle", CURVES),
        "(width: number = 1, height: number = 1, standing: yes or no = true): curve",
        "A closed rectangle. Standing, it is an outline for Sweep", rectangle),
    node(("spiral", "Spiral", CURVES),
        "(radius: number = 1, end_radius: number = 1, height: number = 2, turns: number = 2, sides: number = 24): curve",
        "Winds up around the upright axis, with so many sides for each turn", spiral),
    node(("move curve", "Move a curve", CURVES),
        "(curve: curve, move: place, turn: place, size: place = [1, 1, 1]): curve",
        "Scales it, turns it in degrees around X, Y and Z, then moves it", move_curve),
    node(("even curve", "Even steps", CURVES), "(curve: curve, apart: number = 0.25): curve",
        "The same way with places at about this distance from each other", even_curve),
    node(("curve length", "Length of a curve", CURVES), "(curve: curve): number",
        "How long the way along a curve is, in meters", curve_length),
    node(("tube", "Tube", CURVES),
        "(curve: curve, radius: number = 0.1, end_radius: number = 0.1, sides: number = 12): shape",
        "A round tube along a curve, such as a cable or a branch. An end radius of 0 makes a tip", tube),
    node(("sweep", "Sweep", CURVES),
        "(outline: curve, along: curve, end_size: number = 1, upright: yes or no = true): shape",
        "Pulls an outline along a curve, such as a rail. X of the outline goes to the side and Y up. Upright keeps it from leaning over", sweep),
    node(("extrude", "Extrude", CURVES), "(outline: curve, by: place = [0, 1, 0]): shape",
        "Pushes a flat closed outline in a direction, such as a wall from its plan", extrude),
    node(("fill", "Fill", CURVES), "(outline: curve): shape",
        "A flat face in a closed outline. The front is where the outline goes around counter-clockwise", fill),
];

fn checked(curve: Curve) -> Result<Vec<Value>, String> {
    room_for(curve.points.len(), MOST_POINTS, "places")?;
    one(curve)
}

fn curve(with: &With) -> Result<Vec<Value>, String> {
    let points = with.many().filter_map(|value| match value {
        Value::Place(place) => Some(*place),
        _ => None,
    });
    let curve = Curve::new(points.collect(), with.flag("closed"));
    let steps = with.whole("steps", 1, MOST_STEPS);
    checked(match with.flag("soft") {
        true => curve.clean().soft(steps),
        false => curve,
    })
}

fn line(with: &With) -> Result<Vec<Value>, String> {
    let (from, to) = (with.place("from"), with.place("to"));
    let parts = steps(with.whole("steps", 1, MOST_POINTS - 1));
    checked(Curve::new(
        parts.iter().map(|part| from.lerp(to, *part)).collect(),
        false,
    ))
}

/// Something flat in X and Y, as it is or lying on the ground. Both go around
/// counter-clockwise, as seen from the front and from above.
fn flat(points: impl Iterator<Item = Vec2>, standing: bool) -> Curve {
    let place = |at: Vec2| match standing {
        true => Vec3::new(at.x, at.y, 0.0),
        false => Vec3::new(at.x, 0.0, -at.y),
    };
    Curve::new(points.map(place).collect(), true)
}

fn circle(with: &With) -> Result<Vec<Value>, String> {
    let sides = with.whole("sides", 3, MOST_SIDES);
    let radius = with.size("radius").abs();
    let points = (0..sides).map(|i| Vec2::from_angle(i as f32 / sides as f32 * TAU) * radius);
    one(flat(points, with.flag("standing")))
}

fn rectangle(with: &With) -> Result<Vec<Value>, String> {
    let half = Vec2::new(with.size("width"), with.size("height")).abs() * 0.5;
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let points = corners.into_iter().map(|corner| Vec2::from(corner) * half);
    one(flat(points, with.flag("standing")))
}

fn spiral(with: &With) -> Result<Vec<Value>, String> {
    let turns = with.size("turns");
    let count = (turns.abs() as f64 * with.whole("sides", 3, MOST_SIDES) as f64).ceil();
    room_for(count as usize, MOST_POINTS - 1, "places")?;
    let (from, to) = (with.size("radius"), with.size("end_radius"));
    let height = with.size("height");
    let points = steps((count as usize).max(1)).into_iter().map(|part| {
        let radius = from + (to - from) * part;
        around(part * turns) * radius + Vec3::Y * height * part
    });
    checked(Curve::new(points.collect(), false))
}

fn move_curve(with: &With) -> Result<Vec<Value>, String> {
    let (size, turn) = (with.place("size"), turned(with.place("turn")));
    let matrix = Mat4::from_scale_rotation_translation(size, turn, with.place("move"));
    let curve = with.curve("curve");
    let points = curve.points.iter();
    let points = points.map(|place| matrix.transform_point3(*place));
    one(Curve::new(points.collect(), curve.closed))
}

/// How many places fit on a curve if they are about so far apart.
pub fn places_along(curve: &Curve, apart: f32) -> Result<usize, String> {
    if apart <= 0.0 {
        return Err("the distance has to be greater than 0".into());
    }
    let curve = curve.clean();
    let gaps = (curve.length() as f64 / apart as f64).round().max(1.0) as usize;
    let count = if curve.closed {
        gaps
    } else {
        gaps.saturating_add(1)
    };
    room_for(count, MOST_POINTS, "places")?;
    Ok(count)
}

fn even_curve(with: &With) -> Result<Vec<Value>, String> {
    let curve = with.curve("curve").clean();
    let least = if curve.closed { 3 } else { 2 };
    let count = places_along(&curve, with.size("apart"))?.max(least);
    let points = curve.even(count).iter().map(|frame| frame.at).collect();
    one(Curve::new(points, curve.closed))
}

fn curve_length(with: &With) -> Result<Vec<Value>, String> {
    one(with.curve("curve").length() as f64)
}

/// The ways along a curve, ready to pull something along it.
fn way(curve: &Curve, keep_up: bool) -> Result<(Curve, Vec<Frame>), String> {
    let curve = curve.clean();
    let frames = curve.frames(keep_up);
    match frames.is_empty() {
        true => Err("the curve needs at least two different places".into()),
        false => Ok((curve, frames)),
    }
}

/// How far up on a picture each place of a curve is, so that the picture is
/// not stretched: `wide` meters show it once.
fn upwards(curve: &Curve, frames: &[Frame], wide: f32) -> Vec<f32> {
    let mut all: Vec<f32> = frames.iter().map(|frame| frame.far / wide).collect();
    if curve.closed {
        // Whole pictures, or there would be a seam.
        let length = curve.length();
        let times = (length / wide).round().max(1.0);
        for (up, frame) in all.iter_mut().zip(frames) {
            *up = frame.far / length * times;
        }
        all.push(times);
    }
    all
}

/// Pulls a flat outline along a curve. `size` is how large it is at each part
/// of the way, from 0 to 1.
fn pull(
    outline: &[Vec2],
    is_closed: bool,
    (curve, frames): &(Curve, Vec<Frame>),
    size: impl Fn(f32) -> f32,
) -> Result<Shape, String> {
    room_for(outline.len() * frames.len() * 4, MOST_CORNERS, "corners")?;
    let length = curve.length();
    let rings: Vec<Vec<Vec3>> = frames
        .iter()
        .map(|frame| {
            let size = size(frame.far / length);
            let places = outline.iter();
            places
                .map(|at| frame.place(at.x * size, at.y * size))
                .collect()
        })
        .collect();
    let mut across = vec![0.0];
    let next = outline.iter().cycle().skip(1);
    for (a, b) in outline.iter().zip(next) {
        across.push(across[across.len() - 1] + a.distance(*b));
    }
    if !is_closed {
        across.pop();
    }
    let wide = across[across.len() - 1].max(f32::MIN_POSITIVE);
    for part in &mut across {
        *part /= wide;
    }
    let ends: Vec<Vec2> = outline
        .iter()
        .map(|at| Vec2::new(at.x, -at.y) / wide)
        .collect();
    Ok(loft(&Loft {
        rings: &rings,
        across: &across,
        upwards: &upwards(curve, frames, wide),
        around: is_closed,
        along: curve.closed,
        ends: (is_closed && !curve.closed).then_some(&ends),
    }))
}

fn tube(with: &With) -> Result<Vec<Value>, String> {
    let sides = with.whole("sides", 3, MOST_SIDES);
    let way = way(with.curve("curve"), false)?;
    let (from, to) = (with.size("radius").abs(), with.size("end_radius").abs());
    let outline = (0..sides).map(|i| Vec2::from_angle(i as f32 / sides as f32 * TAU));
    let outline: Vec<Vec2> = outline.collect();
    // A ring has no end that could be thinner.
    let to = if way.0.closed { from } else { to };
    one(pull(&outline, true, &way, |part| {
        from + (to - from) * part
    })?)
}

fn sweep(with: &With) -> Result<Vec<Value>, String> {
    let line = with.curve("outline").clean();
    let mut outline: Vec<Vec2> = line.points.iter().map(|at| at.truncate()).collect();
    if outline.len() < 2 {
        return Err("the outline needs at least two different places".into());
    }
    room_for(outline.len(), MOST_OUTLINE, "places in the outline")?;
    if line.closed {
        let next = outline.iter().cycle().skip(1);
        let area: f32 = outline.iter().zip(next).map(|(a, b)| a.perp_dot(*b)).sum();
        if area.abs() < LEAST_AREA {
            let text = "the outline is only a line when seen from the front. It has to stand upright, in X and Y";
            return Err(text.into());
        }
        if area < 0.0 {
            outline.reverse();
        }
    }
    let way = way(with.curve("along"), with.flag("upright"))?;
    let end = if way.0.closed {
        1.0
    } else {
        with.size("end_size").abs()
    };
    one(pull(&outline, line.closed, &way, |part| {
        1.0 + (end - 1.0) * part
    })?)
}

/// A closed curve as an outline, and how large and where to its front is.
fn outline(with: &With) -> Result<(Vec<Vec3>, Vec3), String> {
    let line = with.curve("outline").clean();
    if !line.closed {
        return Err("the outline has to be closed, with at least three places".into());
    }
    room_for(line.points.len(), MOST_OUTLINE, "places in the outline")?;
    let front = across(line.points.iter().copied());
    if front.length() < LEAST_AREA {
        return Err("the outline is only a line".into());
    }
    Ok((line.points, front.normalize()))
}

/// Where each place of an outline lies on a picture, one meter for each.
fn on_picture(outline: &[Vec3], front: Vec3) -> Vec<Vec2> {
    // To the right as seen from the front, or for something flat along X.
    let right = Vec3::Y.cross(front);
    let right = if right.length() < 0.01 {
        Vec3::X
    } else {
        right
    };
    let right = right.reject_from_normalized(front).normalize();
    let up = front.cross(right);
    let places = outline.iter();
    places
        .map(|at| Vec2::new(at.dot(right), -at.dot(up)))
        .collect()
}

fn extrude(with: &With) -> Result<Vec<Value>, String> {
    let (mut bottom, front) = outline(with)?;
    let by = with.place("by");
    let along = by.dot(front);
    if along.abs() < f32::EPSILON * by.length().max(1.0) {
        let text = "it has to be pushed away from the outline, not along it";
        return Err(text.into());
    }
    // The sides look outside if the outline goes around the way it is pushed.
    if along < 0.0 {
        bottom.reverse();
    }
    let ends = on_picture(&bottom, front * along.signum());
    let top = bottom.iter().map(|at| *at + by).collect();
    let line = Curve::new(bottom.clone(), true);
    let mut across = vec![0.0];
    for (a, b) in line.pieces() {
        across.push(across[across.len() - 1] + a.distance(b));
    }
    one(loft(&Loft {
        rings: &[bottom, top],
        across: &across,
        upwards: &[by.length(), 0.0],
        around: true,
        along: false,
        ends: Some(&ends),
    }))
}

fn fill(with: &With) -> Result<Vec<Value>, String> {
    let (outline, front) = outline(with)?;
    let mut shape = Shape::default();
    let corners: Vec<Corner> = outline
        .iter()
        .zip(on_picture(&outline, front))
        .map(|(at, uv)| Corner::new(shape.add_place(*at), uv))
        .collect();
    shape.add_face(&corners, Look::default());
    one(shape)
}
