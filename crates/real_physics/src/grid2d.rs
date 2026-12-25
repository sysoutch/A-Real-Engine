//! How things meet grids of filled places in 2D. To Rapier those are boxes with
//! edges between them. Here, those edges are none.

use rapier2d::math::{Pose, Vector};
use rapier2d::parry::bounding_volume::BoundingVolume;
use rapier2d::parry::query::{Contact, ShapeCastHit, ShapeCastOptions};
use rapier2d::parry::shape::Cuboid;
use rapier2d::prelude::{Collider, ColliderHandle, QueryPipeline, Shape};

use crate::dim2::Grids;

/// Like the one of the queries, but smooth on grids.
pub fn cast(
    queries: &QueryPipeline,
    grids: &Grids,
    place: &Pose,
    direction: Vector,
    shape: &dyn Shape,
    options: ShapeCastOptions,
) -> Option<(ColliderHandle, ShapeCastHit)> {
    if grids.is_empty() {
        return queries.cast_shape(place, direction, shape, options);
    }
    let known = queries.filter.predicate;
    let others = |handle: ColliderHandle, collider: &Collider| {
        !grids.contains_key(&handle) && known.is_none_or(|known| known(handle, collider))
    };
    let rest = queries.with_filter(queries.filter.predicate(&others));
    let mut best = rest.cast_shape(place, direction, shape, options);

    let way = Pose::from_translation(direction * options.max_time_of_impact);
    let area = shape.compute_aabb(place);
    let area = area.merged(&shape.compute_aabb(&(way * *place)));
    let area = area.loosened(options.target_distance + 0.01);
    for (handle, collider) in queries.intersect_aabb_conservative(area) {
        let Some(grid) = grids.get(&handle) else {
            continue;
        };
        let near = area.transform_by(&collider.position().inverse());
        let cube = Cuboid::new(grid.size * 0.5);
        for cell in grid.within(near.mins, near.maxs) {
            let at = *collider.position() * Pose::from_translation(grid.center(cell));
            let hit = queries.dispatcher.cast_shapes(
                &at.inv_mul(place),
                at.rotation.inverse() * direction,
                &cube,
                shape,
                options,
            );
            let Ok(Some(mut hit)) = hit else { continue };
            let Some(normal) = grid.outwards(cell, hit.normal1) else {
                continue;
            };
            let normal = at.rotation * normal;
            if normal.dot(direction) > -1.0e-4 {
                continue;
            }
            if best.is_none_or(|(_, best)| hit.time_of_impact < best.time_of_impact) {
                hit.normal1 = normal;
                hit.witness1 = at.transform_point(hit.witness1);
                best = Some((handle, hit));
            }
        }
    }
    best
}

/// The deepest contact of a shape at `place` with a collider, seen from the shape.
pub fn contact(
    queries: &QueryPipeline,
    grids: &Grids,
    (shape, place): (&dyn Shape, &Pose),
    (handle, collider): (ColliderHandle, &Collider),
    reach: f32,
) -> Option<Contact> {
    let relative = place.inv_mul(collider.position());
    let Some(grid) = grids.get(&handle) else {
        let contact = queries
            .dispatcher
            .contact(&relative, shape, collider.shape(), reach);
        return contact.ok().flatten();
    };
    let near = shape.compute_aabb(&relative.inverse()).loosened(reach);
    let cube = Cuboid::new(grid.size * 0.5);
    let mut best: Option<Contact> = None;
    for cell in grid.within(near.mins, near.maxs) {
        let at = relative * Pose::from_translation(grid.center(cell));
        let Ok(Some(mut contact)) = queries.dispatcher.contact(&at, shape, &cube, reach) else {
            continue;
        };
        // The way out of one place must not lead into the next.
        let normal = at.rotation.inverse() * -contact.normal1;
        let way = grid.outwards(cell, normal);
        let Some(way) = way.filter(|way| way.dot(normal) > 0.9) else {
            continue;
        };
        contact.normal1 = -(at.rotation * way);
        contact.normal2 = way;
        if best.is_none_or(|best| contact.dist < best.dist) {
            best = Some(contact);
        }
    }
    best
}
