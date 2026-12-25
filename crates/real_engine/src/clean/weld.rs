//! Makes corners that lie on each other or on an edge one.

use std::collections::{BTreeMap, HashMap};

use glam::{DVec3, I64Vec3};

use super::cut::triangles;
use super::hidden::share;
use super::shape::{edge, Face, Shape};
use super::split::rings;

/// Places that are closer than `near` become the first of them. Those that
/// nothing uses go.
pub fn corners(shape: &mut Shape, near: f64) {
    const UNKNOWN: u32 = u32::MAX;
    // In boxes twice as wide, what is near lies in one of eight.
    let wide = near * 2.0;
    let mut boxes: HashMap<I64Vec3, Vec<u32>> = HashMap::new();
    let mut places: Vec<DVec3> = Vec::new();
    let mut now = vec![UNKNOWN; shape.places.len()];
    for face in &mut shape.faces {
        for at in &mut face.at {
            let index = *at as usize;
            if now[index] == UNKNOWN {
                let place = shape.places[index];
                let low = ((place - near) / wide).floor().as_i64vec3();
                let high = ((place + near) / wide).floor().as_i64vec3();
                let mut found: Option<u32> = None;
                for x in low.x..=high.x {
                    for y in low.y..=high.y {
                        for z in low.z..=high.z {
                            let known = boxes.get(&I64Vec3::new(x, y, z));
                            for other in known.into_iter().flatten() {
                                let away = places[*other as usize].distance_squared(place);
                                if away <= near * near && found.is_none_or(|found| *other < found) {
                                    found = Some(*other);
                                }
                            }
                        }
                    }
                }
                now[index] = found.unwrap_or_else(|| {
                    let number = places.len() as u32;
                    places.push(place);
                    let own = (place / wide).floor().as_i64vec3();
                    boxes.entry(own).or_default().push(number);
                    number
                });
            }
            *at = now[index];
        }
    }
    shape.places = places;
}

/// So often it looks again, because a new corner can lie on another edge.
const ROUNDS: usize = 8;

/// Puts places that lie on an open edge into it. Gives how many.
pub fn into_edges(shape: &mut Shape, near: f64) -> usize {
    let mut count = 0;
    for _ in 0..ROUNDS {
        let open = shape.open_edges();
        if open.is_empty() {
            break;
        }
        // Only what lies on an open edge itself can close one. Sorted along
        // each axis, so that an edge asks where it is shortest.
        let mut rim: Vec<u32> = open.iter().flat_map(|(a, b)| [*a, *b]).collect();
        rim.sort_unstable();
        rim.dedup();
        let sorted = [0, 1, 2].map(|axis| {
            let mut all: Vec<(f64, u32)> = rim
                .iter()
                .map(|at| (shape.places[*at as usize][axis], *at))
                .collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            all
        });
        let on_edge = |a: u32, b: u32| -> Vec<(f64, u32)> {
            let [from, to] = [a, b].map(|at| shape.places[at as usize]);
            let (low, high) = (from.min(to) - near, from.max(to) + near);
            let axis = (high - low).min_position();
            let start = sorted[axis].partition_point(|(value, _)| *value < low[axis]);
            let way = to - from;
            let length = way.length();
            let mut found: Vec<(f64, u32)> = sorted[axis][start..]
                .iter()
                .take_while(|(value, _)| *value <= high[axis])
                .filter(|(_, at)| *at != a && *at != b)
                .filter_map(|(_, at)| {
                    let place = shape.places[*at as usize];
                    let along = (place - from).dot(way) / length;
                    let away = place.distance_squared(from + way * (along / length));
                    let is_on =
                        away <= near * near && along > near * 0.5 && along < length - near * 0.5;
                    is_on.then_some((along, *at))
                })
                .collect();
            found.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            found
        };
        let mut faces = Vec::with_capacity(shape.faces.len());
        let mut changed = 0;
        for face in &shape.faces {
            let mut around = Vec::new();
            let mut is_line = false;
            for i in 0..3 {
                let (a, b) = (face.at[i], face.at[(i + 1) % 3]);
                around.push(a);
                if open.contains(&edge(a, b)) {
                    let found = on_edge(a, b);
                    // Its own third corner on the edge: it only is a line.
                    is_line |= found.iter().any(|(_, at)| face.at.contains(at));
                    around.extend(found.iter().map(|(_, at)| *at));
                }
            }
            if is_line {
                changed += 1;
                continue;
            }
            if around.len() == 3 {
                faces.push(*face);
                continue;
            }
            changed += around.len() - 3;
            let corners = shape.corners(face);
            let normal = shape.cross(face).normalize_or(DVec3::Y);
            let places: Vec<DVec3> = around.iter().map(|at| shape.places[*at as usize]).collect();
            for three in triangles(&places, normal) {
                faces.push(Face {
                    at: three.map(|i| around[i]),
                    corners: three.map(|i| face.blend(share(places[i], &corners, normal))),
                    cover: face.cover,
                });
            }
        }
        shape.faces = faces;
        if changed == 0 {
            break;
        }
        count += changed;
    }
    count
}

/// Closes holes that are thinner than `thin`, and takes out triangles as thin
/// that are one too many.
pub fn close_slits(shape: &mut Shape, thin: f64) {
    let mut edges = shape.edges();
    let mut faces = std::mem::take(&mut shape.faces);
    faces.retain(|face| {
        let [a, b, c] = shape.corners(face);
        let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
        if shape.cross(face).length() >= longest * thin {
            return true;
        }
        let sides = [0, 1, 2].map(|i| {
            let (a, b) = (face.at[i], face.at[(i + 1) % 3]);
            (edge(a, b), (a > b) as usize)
        });
        let is_extra = |(edge, way): &((u32, u32), usize)| {
            let uses = edges[edge];
            uses[*way] > uses[1 - way]
        };
        if !sides.iter().all(is_extra) {
            return true;
        }
        for (edge, way) in sides {
            if let Some(uses) = edges.get_mut(&edge) {
                uses[way] -= 1;
            }
        }
        false
    });
    shape.faces = faces;
    // The other way around than the triangles beside a hole. How it looks there
    // is as in one of these.
    let mut next: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut looks = HashMap::new();
    for face in &shape.faces {
        for i in 0..3 {
            let (a, b) = (face.at[i], face.at[(i + 1) % 3]);
            let way = (a > b) as usize;
            let Some(uses) = edges.get_mut(&edge(a, b)) else {
                continue;
            };
            if uses[way] > uses[1 - way] {
                uses[way] -= 1;
                next.entry(b).or_default().push(a);
                looks.insert(a, (face.corners[i], face.cover));
            }
        }
    }
    for ring in rings(next).0 {
        let places: Vec<DVec3> = ring.iter().map(|at| shape.places[*at as usize]).collect();
        let first = places[0];
        let around = (2..places.len()).map(|i| (places[i - 1] - first).cross(places[i] - first));
        let normal: DVec3 = around.sum();
        let longest = places.iter().map(|place| place.distance(first));
        let longest = longest.fold(0.0, f64::max);
        if normal.length() >= longest * thin {
            continue;
        }
        let cover = looks[&ring[0]].1;
        for three in triangles(&places, normal.normalize_or(DVec3::Y)) {
            let at = three.map(|i| ring[i]);
            let corners = at.map(|at| looks[&at].0);
            shape.faces.push(Face { at, corners, cover });
        }
    }
}
