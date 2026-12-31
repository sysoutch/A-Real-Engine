//! Evens out bumps.

use std::collections::BTreeMap;

use real_engine::prelude::*;

use crate::shape::{edge, sides, Shape};

/// Moves every place towards the middle of its neighbors, several times. Where
/// the surface ends it stays, so that nothing comes apart.
pub fn smooth(shape: &mut Shape, steps: usize, strength: f32) {
    // In a fixed order, because the order of a sum changes its last digits.
    let mut edges: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    for (_, corners) in shape.faces() {
        for (a, b) in sides(corners) {
            *edges.entry(edge(a, b)).or_default() += 1;
        }
    }
    let mut is_end = vec![false; shape.places.len()];
    for ((a, b), _) in edges.iter().filter(|(_, faces)| **faces < 2) {
        is_end[*a as usize] = true;
        is_end[*b as usize] = true;
    }
    for _ in 0..steps {
        let mut sums = vec![(Vec3::ZERO, 0.0); shape.places.len()];
        for (a, b) in edges.keys() {
            for (here, there) in [(*a, *b), (*b, *a)] {
                let sum = &mut sums[here as usize];
                sum.0 += shape.places[there as usize];
                sum.1 += 1.0;
            }
        }
        for (i, (sum, count)) in sums.into_iter().enumerate() {
            if count > 0.0 && !is_end[i] {
                shape.places[i] = shape.places[i].lerp(sum / count, strength);
            }
        }
    }
}
