//! Divides every face into smaller ones.

use std::collections::HashMap;

use real_engine::prelude::*;

use crate::shape::{edge, sides, Corner, Shape};
use crate::stored::blend;

/// A rounded surface has no edges any more, unless it had flat facets before.
const ROUND_SMOOTH: f32 = 75.0;

/// What is known of an edge.
struct Middle {
    ends: (u32, u32),
    /// The number of its new place.
    place: u32,
    faces: usize,
    /// The middles of its faces.
    sum: Vec3,
}

/// Divides each face into as many as it has corners, all with four corners.
/// `round` moves the places as Catmull and Clark found out, which makes a soft
/// shape. Otherwise it looks as before.
pub fn subdivide(shape: &Shape, round: bool) -> Shape {
    let mut new = shape.empty_like();
    new.places = shape.places.clone();
    let mut numbers: HashMap<(u32, u32), usize> = HashMap::new();
    let mut middles: Vec<Middle> = Vec::new();
    let faces: Vec<Vec3> = shape
        .faces()
        .map(|(_, corners)| {
            let middle = shape.middle(corners);
            for (a, b) in sides(corners) {
                let number = *numbers.entry(edge(a, b)).or_insert_with(|| {
                    middles.push(Middle {
                        ends: edge(a, b),
                        place: 0,
                        faces: 0,
                        sum: Vec3::ZERO,
                    });
                    middles.len() - 1
                });
                middles[number].faces += 1;
                middles[number].sum += middle;
            }
            middle
        })
        .collect();
    for middle in &mut middles {
        let [a, b] = [middle.ends.0, middle.ends.1].map(|at| shape.places[at as usize]);
        let straight = (a + b) * 0.5;
        middle.place = new.add_place(match round && middle.faces == 2 {
            true => (a + b + middle.sum) * 0.25,
            false => straight,
        });
    }
    for ((face, corners), middle) in shape.faces().zip(&faces) {
        let count = corners.len();
        let mut look = face.look;
        if round && look.smooth > 0.0 {
            look.smooth = look.smooth.max(ROUND_SMOOTH);
        }
        let share = 1.0 / count as f32;
        let all: Vec<(Corner, f32)> = corners.iter().map(|corner| (*corner, share)).collect();
        let center = Corner {
            place: new.add_place(*middle),
            ..Corner::blend(&all)
        };
        let halves: Vec<Corner> = (0..count)
            .map(|i| {
                let (a, b) = (corners[i], corners[(i + 1) % count]);
                Corner {
                    place: middles[numbers[&edge(a.place, b.place)]].place,
                    ..Corner::blend(&[(a, 0.5), (b, 0.5)])
                }
            })
            .collect();
        for i in 0..count {
            let before = halves[(i + count - 1) % count];
            new.add_face(&[corners[i], halves[i], center, before], look);
        }
    }
    new.stored = shape.stored.each(|values| {
        let value = |place: u32| &values[place as usize];
        let halves = middles.iter().map(|middle| {
            let (a, b) = middle.ends;
            blend(&[(value(a), 0.5), (value(b), 0.5)])
        });
        let centers = shape.faces().map(|(_, corners)| {
            let share = 1.0 / corners.len() as f32;
            let all = corners.iter().map(|corner| (value(corner.place), share));
            blend(&all.collect::<Vec<_>>())
        });
        // In the order in which the places were added.
        values
            .iter()
            .cloned()
            .chain(halves)
            .chain(centers)
            .collect()
    });
    if round {
        round_corners(shape, &mut new, &middles, &faces);
    }
    new
}

/// Moves the places that were there before.
fn round_corners(shape: &Shape, new: &mut Shape, middles: &[Middle], faces: &[Vec3]) {
    #[derive(Clone, Copy, Default)]
    struct Around {
        faces: Vec3,
        face_count: f32,
        edges: Vec3,
        edge_count: f32,
        /// Of edges with only one face.
        ends: Vec3,
        end_count: usize,
    }
    let mut arounds = vec![Around::default(); shape.places.len()];
    for ((_, corners), middle) in shape.faces().zip(faces) {
        for corner in corners {
            let around = &mut arounds[corner.place as usize];
            around.faces += *middle;
            around.face_count += 1.0;
        }
    }
    for middle in middles {
        let ends = [middle.ends.0, middle.ends.1];
        let straight: Vec3 = ends.iter().map(|at| shape.places[*at as usize] * 0.5).sum();
        for at in ends {
            let around = &mut arounds[at as usize];
            around.edges += straight;
            around.edge_count += 1.0;
            if middle.faces != 2 {
                around.ends += straight;
                around.end_count += 1;
            }
        }
    }
    for (place, around) in new.places.iter_mut().zip(&arounds) {
        *place = match around.end_count {
            _ if around.face_count == 0.0 => *place,
            0 => {
                let count = around.face_count;
                let faces = around.faces / count;
                let edges = around.edges / around.edge_count;
                (faces + edges * 2.0 + *place * (count - 3.0)) / count
            }
            // Along the end of a surface, as if there was only this line.
            2 => around.ends * 0.25 + *place * 0.5,
            _ => *place,
        };
    }
}
