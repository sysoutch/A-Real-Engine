//! Makes one surface out of several.

use std::collections::HashMap;

use glam::IVec3;
use real_clean::{CleanUp, Part};
use real_engine::prelude::*;

use crate::shape::{Corner, Look, Shape, SMOOTH};

/// Places closer than `near` become the first of them, so that parts that lie
/// against each other hang together.
pub fn weld(shape: &Shape, near: f32) -> Shape {
    let mut new = shape.empty_like();
    // In boxes twice as wide, what is near lies in one of eight.
    let wide = near * 2.0;
    let mut boxes: HashMap<IVec3, Vec<u32>> = HashMap::new();
    let mut now = Vec::with_capacity(shape.places.len());
    // The places that stay.
    let mut first = Vec::new();
    for (i, place) in shape.places.iter().enumerate() {
        let low = ((*place - near) / wide).floor().as_ivec3();
        let high = ((*place + near) / wide).floor().as_ivec3();
        let mut found: Option<u32> = None;
        for x in low.x..=high.x {
            for y in low.y..=high.y {
                for z in low.z..=high.z {
                    for other in boxes.get(&IVec3::new(x, y, z)).into_iter().flatten() {
                        let away = new.places[*other as usize].distance(*place);
                        if away <= near && found.is_none_or(|found| *other < found) {
                            found = Some(*other);
                        }
                    }
                }
            }
        }
        now.push(found.unwrap_or_else(|| {
            let number = new.add_place(*place);
            first.push(i as u32);
            let own = (*place / wide).floor().as_ivec3();
            boxes.entry(own).or_default().push(number);
            number
        }));
    }
    new.stored = shape.stored.picked(&first);
    for (face, corners) in shape.faces() {
        let corners: Vec<Corner> = corners
            .iter()
            .map(|corner| Corner {
                place: now[corner.place as usize],
                ..*corner
            })
            .collect();
        new.add_face(&corners, face.look);
    }
    new.without_unused()
}

/// Takes out everything that is buried inside, and cuts faces where parts
/// cross. What is left is one surface made of triangles, without what was
/// stored.
pub fn clean_up(shape: &Shape) -> Shape {
    let smooth = shape.faces.iter().map(|face| face.look.smooth);
    let smooth = smooth.reduce(f32::max).unwrap_or(SMOOTH);
    let mut new = Shape::default();
    let parts: Vec<Part> = shape
        .parts()
        .into_iter()
        .map(|part| Part::new(part.mesh, new.material(&part.material)))
        .collect();
    // Corners that belonged together lie at exactly the same place.
    let mut known: HashMap<[u32; 3], u32> = HashMap::new();
    for cleaned in real_clean::clean_up(&parts, &CleanUp::exact()).0 {
        let look = Look {
            material: cleaned.material,
            smooth,
        };
        for three in cleaned.mesh.indices.as_chunks::<3>().0 {
            let corners = [0, 1, 2].map(|i| {
                let vertex = &cleaned.mesh.vertices[three[i] as usize];
                // Zero has two ways to be written.
                let place = Vec3::from(vertex.position) + Vec3::ZERO;
                let number = known
                    .entry(place.to_array().map(f32::to_bits))
                    .or_insert_with(|| new.add_place(place));
                Corner {
                    place: *number,
                    uv: vertex.uv.into(),
                    color: vertex.color,
                }
            });
            new.add_face(&corners, look);
        }
    }
    new
}
