//! Cuts off sharp edges, once or several times, which makes them round.

use std::collections::HashMap;

use real_engine::prelude::*;

use crate::shape::{edge, Corner, Look, Shape};

/// The second cut takes this much of the first one, and each further one this
/// much of the one before. Then all new faces are about equally wide.
const SECOND: f32 = 0.36;
const FURTHER: f32 = 0.46;
/// Edges at new faces that turn less than this many degrees are round enough.
const ROUND_ENOUGH: f32 = 5.0;
/// So much of an edge can be cut away before it is gone.
const MOST_OF_EDGE: f32 = 0.95;
/// Where two edges meet in a narrow corner, the cut goes this far in at most:
/// one through this, times its width.
const NARROW: f32 = 0.15;

/// Where a face came from.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Origin {
    Before,
    Edge,
    Corner,
}

/// Cuts off all edges that turn more than `angle` degrees, `width` wide on
/// both sides. `steps` is how often. If there is no room for the width, it
/// takes what there is. Edges where the surface ends stay.
pub fn bevel(shape: &Shape, width: f32, angle: f32, steps: usize) -> Shape {
    if width <= 0.0 {
        return shape.clone();
    }
    let sharp = angle.to_radians().cos();
    let origins = vec![Origin::Before; shape.faces.len()];
    let (mut shape, mut origins, mut width) =
        cut(shape, width, &origins, |_, _, turn| turn < sharp);
    let round_enough = ROUND_ENOUGH.to_radians().cos();
    for step in 1..steps {
        width *= if step == 1 { SECOND } else { FURTHER };
        // Only around the new faces. Between two of them along the same rim
        // there is nothing to round.
        (shape, origins, width) = cut(&shape, width, &origins, |a, b, turn| {
            a != b && turn < round_enough
        });
    }
    shape
}

/// Around one place, a part of the surface without a sharp edge in it moves as
/// a whole.
struct Moved {
    /// How it moves for a width of one.
    by: Vec3,
    place: u32,
}

fn cut(
    shape: &Shape,
    width: f32,
    origins: &[Origin],
    is_sharp: impl Fn(Origin, Origin, f32) -> bool,
) -> (Shape, Vec<Origin>, f32) {
    let faces: Vec<&[Corner]> = shape.faces().map(|(_, corners)| corners).collect();
    let normals: Vec<Vec3> = faces.iter().map(|corners| shape.normal(corners)).collect();
    // Which corner of which face an edge begins at, by its places in order.
    let mut begins: HashMap<(u32, u32), (usize, usize)> = HashMap::new();
    let mut is_fixed = vec![false; shape.places.len()];
    let mut around: Vec<Vec<(usize, usize)>> = vec![Vec::new(); shape.places.len()];
    for (f, corners) in faces.iter().enumerate() {
        for (i, corner) in corners.iter().enumerate() {
            let next = corners[(i + 1) % corners.len()].place;
            around[corner.place as usize].push((f, i));
            if begins.insert((corner.place, next), (f, i)).is_some() {
                // More than two faces hang on this edge.
                is_fixed[corner.place as usize] = true;
                is_fixed[next as usize] = true;
            }
        }
    }
    for (a, b) in begins.keys() {
        if !begins.contains_key(&(*b, *a)) {
            is_fixed[*a as usize] = true;
            is_fixed[*b as usize] = true;
        }
    }
    let sharp = |a: usize, b: usize| is_sharp(origins[a], origins[b], normals[a].dot(normals[b]));

    let mut moved: Vec<Moved> = Vec::new();
    // For each corner of each face, which of those it belongs to.
    let mut moves: Vec<Vec<Option<usize>>> = faces
        .iter()
        .map(|corners| vec![None; corners.len()])
        .collect();
    // The new faces where three or more cuts meet.
    let mut caps: Vec<Vec<(usize, usize)>> = Vec::new();
    for place in 0..shape.places.len() {
        let Some(first) = around[place].first().filter(|_| !is_fixed[place]) else {
            continue;
        };
        // Once around the place, counter-clockwise: the next face begins with
        // the edge that this one ends with.
        let mut fan = vec![*first];
        loop {
            let (f, i) = fan[fan.len() - 1];
            let count = faces[f].len();
            let before = faces[f][(i + count - 1) % count].place;
            let next = begins[&(place as u32, before)];
            if next == *first || fan.len() > around[place].len() {
                break;
            }
            fan.push(next);
        }
        if fan.len() != around[place].len() {
            // Two parts of the surface only touch here.
            continue;
        }
        let after_edge: Vec<usize> = (0..fan.len())
            .filter(|k| sharp(fan[(k + fan.len() - 1) % fan.len()].0, fan[*k].0))
            .collect();
        if after_edge.len() < 2 {
            // Nothing sharp, or an edge that runs out here.
            continue;
        }
        fan.rotate_left(after_edge[0]);
        let starts = after_edge.iter().map(|k| k - after_edge[0]);
        let ends = starts.clone().skip(1).chain([fan.len()]);
        let mut cap = Vec::new();
        for (start, end) in starts.zip(ends) {
            let part = &fan[start..end];
            let here = shape.places[place];
            let way = |(f, i): (usize, usize), by: usize| {
                let corners = faces[f];
                let there = shape.at(&corners[(i + by) % corners.len()]);
                (there - here).normalize_or_zero()
            };
            let (a, b) = (part[0], part[part.len() - 1]);
            // From both edges to the inside of the faces that lie on them.
            let from_first = normals[a.0].cross(way(a, 1));
            let from_last = way(b, faces[b.0].len() - 1).cross(normals[b.0]);
            let narrow = (1.0 + from_first.dot(from_last)).max(NARROW);
            for (f, i) in part {
                moves[*f][*i] = Some(moved.len());
            }
            cap.push(a);
            moved.push(Moved {
                by: (from_first + from_last) / narrow,
                place: 0,
            });
        }
        if cap.len() > 2 {
            caps.push(cap);
        }
    }

    let width = room(shape, &faces, &moves, &moved, width);
    let mut new = shape.empty_like();
    new.places = shape.places.clone();
    // Which place each one came from.
    let mut from: Vec<u32> = (0..shape.places.len() as u32).collect();
    for (corners, moves) in faces.iter().zip(&moves) {
        for (corner, number) in corners.iter().zip(moves) {
            if let Some(number) = number {
                let one = &mut moved[*number];
                if one.place == 0 {
                    one.place = new.add_place(shape.at(corner) + one.by * width);
                    from.push(corner.place);
                }
            }
        }
    }
    let corner = |(f, i): (usize, usize)| {
        let old = faces[f][i];
        let place = moves[f][i].map_or(old.place, |number| moved[number].place);
        Corner { place, ..old }
    };
    let mut new_origins = Vec::new();
    let mut add = |corners: &[Corner], look: Look, origin: Origin| {
        let before = new.faces.len();
        new.add_face(corners, look);
        if new.faces.len() > before {
            new_origins.push(origin);
        }
    };
    for (f, corners) in faces.iter().enumerate() {
        let all: Vec<Corner> = (0..corners.len()).map(|i| corner((f, i))).collect();
        add(&all, shape.faces[f].look, Origin::Before);
    }
    for (f, corners) in faces.iter().enumerate() {
        for i in 0..corners.len() {
            let next = (i + 1) % corners.len();
            let (a, b) = (corners[i].place, corners[next].place);
            // Each edge once.
            let Some(other) = begins.get(&(b, a)).filter(|_| (a, b) == edge(a, b)) else {
                continue;
            };
            if !sharp(f, other.0) {
                continue;
            }
            let count = faces[other.0].len();
            let [here, there] = [corner((f, i)), corner((f, next))];
            let across = |from: Corner, at: usize| Corner {
                place: corner((other.0, at % count)).place,
                ..from
            };
            let corners = [
                there,
                here,
                across(here, other.1 + 1),
                across(there, other.1),
            ];
            add(&corners, shape.faces[f].look, Origin::Edge);
        }
    }
    for cap in caps {
        let first = faces[cap[0].0][cap[0].1];
        let corners: Vec<Corner> = cap
            .iter()
            .map(|one| Corner {
                place: corner(*one).place,
                ..first
            })
            .collect();
        add(&corners, shape.faces[cap[0].0].look, Origin::Corner);
    }
    new.stored = shape.stored.picked(&from);
    (new.without_unused(), new_origins, width)
}

/// The width, or less if an edge would become shorter than nothing.
fn room(
    shape: &Shape,
    faces: &[&[Corner]],
    moves: &[Vec<Option<usize>>],
    moved: &[Moved],
    width: f32,
) -> f32 {
    let mut width = width;
    for (corners, moves) in faces.iter().zip(moves) {
        let by = |i: usize| moves[i].map_or(Vec3::ZERO, |number| moved[number].by);
        for i in 0..corners.len() {
            let next = (i + 1) % corners.len();
            let way = shape.at(&corners[next]) - shape.at(&corners[i]);
            let long = way.length();
            if long <= 0.0 {
                continue;
            }
            let shorter = (by(i) - by(next)).dot(way / long);
            if shorter > 0.0 {
                width = width.min(long * MOST_OF_EDGE / shorter);
            }
        }
    }
    width
}
