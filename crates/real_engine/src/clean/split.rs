//! Cuts a mesh in two along a plane and closes both halves.

use std::collections::{BTreeMap, HashMap};

use glam::{DVec2, DVec3, Vec3};

use super::cut::{halves, triangles};
use super::hidden::share;
use super::shape::{edge, Face, Shape};
use super::{weld, Part, MOST_NEAR, NEAR};
use crate::render::{Mesh, Vertex};

/// One side of a cut.
#[derive(Debug, Clone, Default)]
pub struct Half {
    pub mesh: Mesh,
    /// What closes it, for a material of its own. Its images are laid on in
    /// meters, and its colors are those of the mesh along the cut.
    pub cap: Mesh,
    /// Whether the mesh had holes there, so that some of the cut stayed open.
    pub is_open: bool,
}

impl Half {
    /// The mesh with its cap.
    pub fn whole(mut self) -> Mesh {
        let first = self.mesh.vertices.len() as u32;
        self.mesh.vertices.extend(self.cap.vertices);
        let indices = self.cap.indices.iter().map(|index| index + first);
        self.mesh.indices.extend(indices);
        self.mesh
    }
}

/// Cuts along the plane through `place`. The first half is the one that
/// `normal` leads to.
pub fn split(mesh: &Mesh, place: Vec3, normal: Vec3) -> [Half; 2] {
    let mut shape = Shape::new(&[Part::new(mesh.clone(), 0)], true, false);
    let size = shape.size();
    let Some(normal) = normal.as_dvec3().try_normalize().filter(|_| size > 0.0) else {
        return Default::default();
    };
    let (place, near) = (place.as_dvec3(), (size * NEAR).min(MOST_NEAR));
    let flat = (near * 0.02).max(size * 5e-7);
    weld::corners(&mut shape, near);
    let mut sides = [(); 2].map(|()| Shape {
        places: shape.places.clone(),
        covers: shape.covers.clone(),
        faces: Vec::new(),
    });
    for face in &shape.faces {
        let corners = shape.corners(face);
        let out = shape.cross(face).normalize_or(DVec3::Y);
        let Some(parts) = halves(&corners, place, normal, flat) else {
            let away = corners.map(|at| (at - place).dot(normal));
            let far = away.into_iter().fold(
                0.0,
                |far: f64, away| {
                    if away.abs() > far.abs() {
                        away
                    } else {
                        far
                    }
                },
            );
            // What lies in the plane closes the side behind it.
            let above = match far.abs() <= flat {
                true => out.dot(normal) < 0.0,
                false => far > 0.0,
            };
            sides[!above as usize].faces.push(*face);
            continue;
        };
        for (side, piece) in sides.iter_mut().zip(parts) {
            let first = side.places.len() as u32;
            for three in triangles(&piece, out) {
                side.faces.push(Face {
                    at: three.map(|i| first + i as u32),
                    corners: three.map(|i| face.blend(share(piece[i], &corners, out))),
                    cover: face.cover,
                });
            }
            side.places.extend(piece);
        }
    }
    let mut out = -normal;
    sides.map(|mut side| {
        weld::corners(&mut side, near);
        side.remove_useless(size * super::FLAT);
        let (cap, is_open) = cap(&side, place, out, near);
        out = normal;
        let mesh = side.meshes().pop();
        Half {
            mesh: mesh.map(|cleaned| cleaned.mesh).unwrap_or_default(),
            cap,
            is_open,
        }
    })
}

/// Closes the open edges that lie in the plane. It looks along `out`.
fn cap(shape: &Shape, place: DVec3, out: DVec3, near: f64) -> (Mesh, bool) {
    let open = shape.open_edges();
    let in_plane = |at: u32| (shape.places[at as usize] - place).dot(out).abs() <= near;
    // The other way around than the triangles that they belong to.
    let mut next: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut colors: HashMap<u32, [u8; 4]> = HashMap::new();
    for face in &shape.faces {
        for i in 0..3 {
            let (a, b) = (face.at[i], face.at[(i + 1) % 3]);
            if in_plane(a) && in_plane(b) && open.contains(&edge(a, b)) {
                next.entry(b).or_default().push(a);
                colors.insert(a, face.corners[i].color);
            }
        }
    }
    let (rings, is_open) = rings(next);
    let right = out.any_orthonormal_vector();
    let up = out.cross(right);
    let flat = |at: u32| {
        let place = shape.places[at as usize];
        DVec2::new(place.dot(right), place.dot(up))
    };
    let mut mesh = Mesh::default();
    let mut known: HashMap<u32, u32> = HashMap::new();
    for ring in with_holes(rings, &flat) {
        for three in ears(&ring, &flat) {
            for at in three {
                let index = *known.entry(at).or_insert_with(|| {
                    let place = shape.places[at as usize].as_vec3();
                    let mut vertex = Vertex::new(place, out.as_vec3(), flat(at).as_vec2());
                    vertex.color = colors.get(&at).copied().unwrap_or([255; 4]);
                    mesh.vertices.push(vertex);
                    mesh.vertices.len() as u32 - 1
                });
                mesh.indices.push(index);
            }
        }
    }
    (mesh, is_open)
}

/// Follows edges until they come back to where they were.
pub fn rings(mut next: BTreeMap<u32, Vec<u32>>) -> (Vec<Vec<u32>>, bool) {
    let mut found = Vec::new();
    let mut is_open = false;
    while let Some((&start, _)) = next.first_key_value() {
        let mut way = vec![start];
        while let Some(&here) = way.last() {
            let Some(after) = next.get_mut(&here).and_then(Vec::pop) else {
                // The way ends here, or all of it was closed.
                next.remove(&here);
                is_open |= way.len() > 1;
                way.pop();
                continue;
            };
            if let Some(back) = way.iter().position(|at| *at == after) {
                let ring: Vec<u32> = way.drain(back..).collect();
                if ring.len() > 2 {
                    found.push(ring);
                }
            }
            way.push(after);
        }
    }
    (found, is_open)
}

type Flat<'a> = &'a dyn Fn(u32) -> DVec2;

fn area(ring: &[u32], flat: Flat) -> f64 {
    let sides = (0..ring.len()).map(|i| flat(ring[i]).perp_dot(flat(ring[(i + 1) % ring.len()])));
    sides.sum()
}

fn is_in(place: DVec2, ring: &[u32], flat: Flat) -> bool {
    let mut inside = false;
    for i in 0..ring.len() {
        let (a, b) = (flat(ring[i]), flat(ring[(i + 1) % ring.len()]));
        if (a.y > place.y) != (b.y > place.y)
            && place.x < (b.x - a.x) * (place.y - a.y) / (b.y - a.y) + a.x
        {
            inside = !inside;
        }
    }
    inside
}

/// Rings that go around the other way are holes. Each is joined to the ring
/// around it by a line there and back.
fn with_holes(rings: Vec<Vec<u32>>, flat: Flat) -> Vec<Vec<u32>> {
    let (mut outer, mut holes): (Vec<_>, Vec<_>) =
        rings.into_iter().partition(|ring| area(ring, flat) > 0.0);
    let most_right = |ring: &[u32]| {
        let all = ring.iter().map(|at| flat(*at).x);
        all.fold(f64::NEG_INFINITY, f64::max)
    };
    // From the right, so that no line has to go through another hole's.
    holes.sort_by(|a, b| most_right(b).total_cmp(&most_right(a)));
    let sizes: Vec<f64> = outer.iter().map(|ring| area(ring, flat)).collect();
    for index in 0..holes.len() {
        let hole = holes[index].clone();
        let place = flat(hole[0]);
        let around = (0..outer.len())
            .filter(|ring| is_in(place, &outer[*ring], flat))
            .min_by(|a, b| sizes[*a].total_cmp(&sizes[*b]));
        let Some(around) = around else {
            continue;
        };
        let mut lines: Vec<(f64, usize, usize)> = Vec::new();
        for (i, a) in hole.iter().enumerate() {
            for (j, b) in outer[around].iter().enumerate() {
                lines.push((flat(*a).distance_squared(flat(*b)), i, j));
            }
        }
        lines.sort_by(|a, b| a.0.total_cmp(&b.0));
        let is_free = |&&(_, i, j): &&(f64, usize, usize)| {
            let (a, b) = (flat(hole[i]), flat(outer[around][j]));
            let ring = |ring: &[u32]| {
                (0..ring.len()).any(|k| {
                    let (c, d) = (flat(ring[k]), flat(ring[(k + 1) % ring.len()]));
                    crosses(a, b, c, d)
                })
            };
            !ring(&outer[around]) && !holes[index..].iter().any(|other| ring(other))
        };
        let Some(&(_, i, j)) = lines.iter().find(is_free) else {
            continue;
        };
        let mut joined = outer[around][..=j].to_vec();
        joined.extend((0..=hole.len()).map(|step| hole[(i + step) % hole.len()]));
        joined.extend_from_slice(&outer[around][j..]);
        outer[around] = joined;
    }
    outer
}

/// Whether two lines cross between their ends.
fn crosses(a: DVec2, b: DVec2, c: DVec2, d: DVec2) -> bool {
    let side = |a: DVec2, b: DVec2, at: DVec2| (b - a).perp_dot(at - a);
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

/// Cuts off one corner after the other.
fn ears(ring: &[u32], flat: Flat) -> Vec<[u32; 3]> {
    let mut left = ring.to_vec();
    let mut found = Vec::with_capacity(ring.len());
    let mut i = 0;
    let mut missed = 0;
    while left.len() > 2 && missed <= left.len() {
        let count = left.len();
        i %= count;
        let three = [
            left[(i + count - 1) % count],
            left[i],
            left[(i + 1) % count],
        ];
        let [a, b, c] = three.map(flat);
        let size = (b - a).perp_dot(c - a);
        let longest = a.distance_squared(b).max(b.distance_squared(c));
        let is_line = size.abs() <= longest * 1e-9;
        // A corner that is needed on the way must not get lost, so a line is
        // only cut off when nothing else is left.
        let is_ear = size > 0.0
            && !is_line
            && !left.iter().any(|at| {
                let place = flat(*at);
                let sides = [(a, b), (b, c), (c, a)];
                place != a
                    && place != b
                    && place != c
                    && sides
                        .iter()
                        .all(|(from, to)| (*to - *from).perp_dot(place - *from) >= 0.0)
            });
        if is_ear {
            found.push(three);
            left.remove(i);
            missed = 0;
            // On to the next one, or everything would hang at one corner.
            i += 1;
        } else {
            missed += 1;
            i += 1;
        }
    }
    // Only a line is left, which still closes what is around it.
    found.extend((2..left.len()).map(|i| [left[0], left[i - 1], left[i]]));
    found
}
