//! A skin between rings of places: what cylinders, tubes and everything that
//! follows a curve are made of.

use real_engine::prelude::*;

use crate::shape::{Corner, Look, Shape};

pub struct Loft<'a> {
    /// All with the same number of places. Seen from the last ring, they go
    /// around counter-clockwise. A ring whose places are all the same is a tip.
    pub rings: &'a [Vec<Vec3>],
    /// Where each place of a ring lies on a picture from left to right. One
    /// more than there are places if it goes around.
    pub across: &'a [f32],
    /// The same for each ring, from bottom to top. One more if it is `along`.
    pub upwards: &'a [f32],
    /// The last place of a ring is connected to the first one.
    pub around: bool,
    /// The last ring is connected to the first one.
    pub along: bool,
    /// Where the places of a ring lie on the picture of both ends. Without it
    /// the ends stay open.
    pub ends: Option<&'a [Vec2]>,
}

pub fn loft(from: &Loft) -> Shape {
    let mut shape = Shape::default();
    let rings: Vec<Vec<u32>> = from
        .rings
        .iter()
        .map(|ring| {
            let is_tip = ring.iter().all(|place| *place == ring[0]);
            if is_tip && ring.len() > 1 {
                return vec![shape.add_place(ring[0]); ring.len()];
            }
            ring.iter().map(|place| shape.add_place(*place)).collect()
        })
        .collect();
    let look = Look::default();
    let count = rings.first().map_or(0, Vec::len);
    let columns = if from.around {
        count
    } else {
        count.saturating_sub(1)
    };
    let rows = match from.along {
        true => rings.len(),
        false => rings.len().saturating_sub(1),
    };
    for row in 0..rows {
        for column in 0..columns {
            let corner = |right: usize, up: usize| {
                let ring = &rings[(row + up) % rings.len()];
                let uv = Vec2::new(from.across[column + right], from.upwards[row + up]);
                Corner::new(ring[(column + right) % count], uv)
            };
            let corners = [corner(0, 0), corner(1, 0), corner(1, 1), corner(0, 1)];
            shape.add_face(&corners, look);
        }
    }
    if let Some(ends) = from.ends.filter(|_| !rings.is_empty()) {
        let corners = |ring: &[u32]| -> Vec<Corner> {
            let all = ring.iter().zip(ends);
            all.map(|(place, uv)| Corner::new(*place, *uv)).collect()
        };
        let mut first = corners(&rings[0]);
        first.reverse();
        shape.add_face(&first, look);
        shape.add_face(&corners(&rings[rings.len() - 1]), look);
    }
    shape
}
