//! Makes triangles shorter that go on where nobody sees them, such as the lower
//! end of a mast below a deck. Their hidden corners move along their own edges to
//! where they begin to show, so there are never more triangles than before.

use std::collections::HashMap;

use glam::{DVec2, DVec3};

use super::shape::{edge, Face, Shape};

/// A triangle, or two that lie in one plane and are round together. The line
/// between those goes from the first to the third corner.
struct Patch {
    faces: Vec<usize>,
    at: Vec<u32>,
    corners: Vec<real_engine::render::Vertex>,
}

/// Less than this share of a patch is not worth it.
const LEAST: f64 = 0.02;
/// So much of an edge stays at least.
const SHORTEST: f64 = 1e-3;

/// `seen` has for each triangle the corners of all of its pieces that show, or
/// `None` if it shows as a whole. So much more than what shows stays as `margin`
/// says. Gives how many triangles are shorter now.
pub fn shorten(shape: &mut Shape, seen: &[Option<Vec<DVec3>>], margin: f64) -> usize {
    let patches = patches(shape, seen, margin * 0.1);
    // How far a place may move towards another one: as far as all want it that
    // have this edge. So no gap opens between neighbors.
    let mut moves: HashMap<(u32, u32), f64> = HashMap::new();
    for patch in &patches {
        let count = patch.at.len();
        let wanted = wishes(shape, patch, seen, margin);
        for i in 0..count {
            let j = (i + 1) % count;
            for (from, to, wish) in [(i, j, wanted[i][0]), (j, i, wanted[j][1])] {
                let known = moves.entry((patch.at[from], patch.at[to])).or_insert(1.0);
                *known = known.min(wish);
            }
        }
    }
    let mut places: HashMap<(u32, u32), u32> = HashMap::new();
    let mut shortened = 0;
    for patch in &patches {
        let count = patch.at.len();
        let mut changed = false;
        let mut at = patch.at.clone();
        let mut corners = patch.corners.clone();
        for i in 0..count {
            let before = (i + count - 1) % count;
            for other in [(i + 1) % count, before] {
                let key = (patch.at[i], patch.at[other]);
                let share = moves.get(&key).copied().unwrap_or(0.0);
                if share <= 0.0 {
                    continue;
                }
                let place = *places.entry(key).or_insert_with(|| {
                    let [from, to] = [key.0, key.1].map(|at| shape.places[at as usize]);
                    shape.places.push(from.lerp(to, share));
                    shape.places.len() as u32 - 1
                });
                let line = Face {
                    at: [0; 3],
                    corners: [patch.corners[i], patch.corners[other], patch.corners[i]],
                    cover: 0,
                };
                at[i] = place;
                corners[i] = line.blend(DVec3::new(1.0 - share, share, 0.0));
                changed = true;
                break;
            }
        }
        if !changed {
            continue;
        }
        for (step, face) in patch.faces.iter().enumerate() {
            let three = [0, step + 1, step + 2];
            let cover = shape.faces[*face].cover;
            shape.faces[*face] = Face {
                at: three.map(|i| at[i]),
                corners: three.map(|i| corners[i]),
                cover,
            };
            shortened += 1;
        }
    }
    shortened
}

/// All triangles, in twos where they are flat and round together.
fn patches(shape: &Shape, seen: &[Option<Vec<DVec3>>], flat: f64) -> Vec<Patch> {
    let mut around: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    for (index, face) in shape.faces.iter().enumerate() {
        for i in 0..3 {
            let edge = edge(face.at[i], face.at[(i + 1) % 3]);
            around.entry(edge).or_default().push(index);
        }
    }
    let mut taken = vec![false; shape.faces.len()];
    let mut patches = Vec::with_capacity(shape.faces.len());
    for index in 0..shape.faces.len() {
        if taken[index] {
            continue;
        }
        taken[index] = true;
        let face = &shape.faces[index];
        let long = |i: &usize| {
            let [a, b] = [*i, (*i + 1) % 3].map(|i| shape.places[face.at[i] as usize]);
            a.distance_squared(b)
        };
        let mut sides = [0, 1, 2];
        sides.sort_by(|a, b| long(b).total_cmp(&long(a)));
        let pair = sides.into_iter().find_map(|i| {
            seen[index].as_ref()?;
            let both = &around[&edge(face.at[i], face.at[(i + 1) % 3])];
            let [one, two] = both[..] else {
                return None;
            };
            let other = if one == index { two } else { one };
            (!taken[other]).then(|| quad(shape, index, i, other, flat))?
        });
        patches.push(match pair {
            Some(patch) => {
                taken[patch.faces[1]] = true;
                patch
            }
            None => Patch {
                faces: vec![index],
                at: face.at.to_vec(),
                corners: face.corners.to_vec(),
            },
        });
    }
    patches
}

/// Two triangles as one with four corners, if they fit together over a side of
/// the first.
fn quad(shape: &Shape, index: usize, side: usize, other: usize, flat: f64) -> Option<Patch> {
    let (face, next) = (&shape.faces[index], &shape.faces[other]);
    if face.cover != next.cover {
        return None;
    }
    let (a, b, c) = (side, (side + 1) % 3, (side + 2) % 3);
    // The other one goes along this side the other way.
    let there = (0..3).find(|i| next.at[*i] == face.at[b] && next.at[(i + 1) % 3] == face.at[a])?;
    let same = |x: usize, y: usize| {
        let (x, y) = (&face.corners[x], &next.corners[y]);
        let near = |x: &[f32], y: &[f32]| x.iter().zip(y).all(|(x, y)| (x - y).abs() < 1e-3);
        near(&x.normal, &y.normal) && near(&x.uv, &y.uv) && x.color == y.color
    };
    if !same(b, there) || !same(a, (there + 1) % 3) {
        return None;
    }
    let last = (there + 2) % 3;
    // Around it: b, c, a, and the far corner of the other one.
    let at = vec![face.at[b], face.at[c], face.at[a], next.at[last]];
    let normal = shape.cross(face).normalize_or_zero();
    let places: Vec<DVec3> = at.iter().map(|at| shape.places[*at as usize]).collect();
    if (places[3] - places[0]).dot(normal).abs() > flat {
        return None;
    }
    let round = (0..4).all(|i| {
        let (x, y, z) = (places[i], places[(i + 1) % 4], places[(i + 2) % 4]);
        let turn = (y - x).cross(z - y).dot(normal);
        turn > 1e-6 * (y - x).length() * (z - y).length()
    });
    round.then(|| Patch {
        faces: vec![index, other],
        at,
        corners: vec![
            face.corners[b],
            face.corners[c],
            face.corners[a],
            next.corners[last],
        ],
    })
}

/// For each corner of a patch, how far it wants to move towards the next one and
/// towards the one before.
fn wishes(shape: &Shape, patch: &Patch, seen: &[Option<Vec<DVec3>>], margin: f64) -> Vec<[f64; 2]> {
    let count = patch.at.len();
    let mut wanted = vec![[0.0; 2]; count];
    if patch.faces.iter().all(|face| seen[*face].is_none()) {
        return wanted;
    }
    // Everything in the plane of the patch.
    let first = shape.places[patch.at[0] as usize];
    let normal = shape
        .cross(&shape.faces[patch.faces[0]])
        .normalize_or(DVec3::Y);
    let right = normal.any_orthonormal_vector();
    let up = normal.cross(right);
    let flat = |at: DVec3| DVec2::new((at - first).dot(right), (at - first).dot(up));
    let corners: Vec<DVec2> = (patch.at.iter())
        .map(|at| flat(shape.places[*at as usize]))
        .collect();
    let mut shows = Vec::new();
    for face in &patch.faces {
        match &seen[*face] {
            Some(places) => shows.extend(places.iter().map(|at| flat(*at))),
            None => shows.extend(shape.corners(&shape.faces[*face]).map(flat)),
        }
    }
    let shows = hull(shows);
    if shows.is_empty() {
        return wanted;
    }
    let moved: Vec<Option<Move>> = (0..count)
        .map(|side| side_in(&corners, side, &shows, margin))
        .collect();
    let gain = |sides: &[usize]| -> f64 {
        let sides = sides.iter().filter_map(|side| moved[*side].as_ref());
        sides.map(|one| one.gone).sum()
    };
    // Sides that share a corner cannot both move, but opposite ones can.
    let choices: &[&[usize]] = match count {
        3 => &[&[0], &[1], &[2]],
        _ => &[&[0, 2], &[1, 3]],
    };
    let best = choices.iter().max_by(|a, b| gain(a).total_cmp(&gain(b)));
    let Some(best) = best.filter(|best| gain(best) > area(&corners) * LEAST) else {
        return wanted;
    };
    for side in *best {
        if let Some(one) = &moved[*side] {
            wanted[*side][1] = one.first;
            wanted[(side + 1) % count][0] = one.second;
        }
    }
    // Both ends of an edge may not pass each other.
    for i in 0..count {
        let j = (i + 1) % count;
        if wanted[i][0] + wanted[j][1] > 1.0 - SHORTEST {
            wanted[j][1] = 0.0;
        }
    }
    wanted
}

/// How far the two ends of a side move along the sides next to it.
struct Move {
    first: f64,
    second: f64,
    /// The area that goes.
    gone: f64,
}

/// Moves a side in, as far as everything that shows stays.
fn side_in(corners: &[DVec2], side: usize, shows: &[DVec2], margin: f64) -> Option<Move> {
    let count = corners.len();
    let (a, b) = (corners[side], corners[(side + 1) % count]);
    let to_a = corners[(side + count - 1) % count];
    let to_b = corners[(side + 2) % count];
    let mut best: Option<Move> = None;
    let mut consider = |first: f64, second: f64| {
        if first.max(second) > 1.0 - SHORTEST || first.max(second) <= 0.0 {
            return;
        }
        let (start, end) = (a.lerp(to_a, first), b.lerp(to_b, second));
        // Everything that shows has to be on the left of the new side. At an end
        // that stays there is no room for more than that.
        let Some(way) = (end - start).try_normalize() else {
            return;
        };
        let room = if first.min(second) > 0.0 {
            margin * 0.5
        } else {
            0.0
        };
        if shows.iter().any(|at| way.perp_dot(*at - start) < room) {
            return;
        }
        let gone = area(&[a, b, end, start]);
        if best.as_ref().is_none_or(|best| gone > best.gone) {
            best = Some(Move {
                first,
                second,
                gone,
            });
        }
    };
    // Where a line that has what stays on its left meets the sides next to it.
    let meet = |at: DVec2, way: DVec2, from: DVec2, to: DVec2| {
        let (start, end) = (way.perp_dot(from - at), way.perp_dot(to - at));
        (end > 0.0).then_some({
            if start < 0.0 {
                start / (start - end)
            } else {
                0.0
            }
        })
    };
    let along = (b - a).try_normalize()?;
    let lowest = shows
        .iter()
        .min_by(|x, y| along.perp_dot(**x - a).total_cmp(&along.perp_dot(**y - a)))?;
    let around = shows.iter().enumerate().filter_map(|(i, from)| {
        let way = (shows[(i + 1) % shows.len()] - *from).try_normalize()?;
        // Only lines that go about the same way as the side.
        (way.dot(along) > 0.1).then_some((*from, way))
    });
    for (at, way) in std::iter::once((*lowest, along)).chain(around) {
        // A little more than what shows stays too.
        let at = at - way.perp() * margin;
        if let (Some(first), Some(second)) = (meet(at, way, a, to_a), meet(at, way, b, to_b)) {
            consider(first, second);
        }
    }
    // One end can also stay where it is.
    let turned = |stays: DVec2, from: DVec2, to: DVec2, side: f64| {
        let all = shows.iter().filter(|at| at.distance(stays) > margin);
        let shares = all.map(|at| {
            let way = (*at - stays) * side;
            meet(stays, way, from, to).unwrap_or(0.0)
        });
        let least = shares.fold(1.0, f64::min);
        least - margin / from.distance(to).max(margin)
    };
    let (first, second) = (turned(b, a, to_a, -1.0), turned(a, b, to_b, 1.0));
    consider(first.max(0.0), 0.0);
    consider(0.0, second.max(0.0));
    best
}

fn area(corners: &[DVec2]) -> f64 {
    let next = corners.iter().cycle().skip(1);
    let twice: f64 = corners.iter().zip(next).map(|(a, b)| a.perp_dot(*b)).sum();
    twice.abs() * 0.5
}

/// What a band around some places would go along, to the left around them.
fn hull(mut places: Vec<DVec2>) -> Vec<DVec2> {
    places.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    places.dedup();
    if places.len() < 3 {
        return places;
    }
    let half = |places: &mut dyn Iterator<Item = &DVec2>| {
        let mut line: Vec<DVec2> = Vec::new();
        for place in places {
            while let [.., a, b] = line[..] {
                if (b - a).perp_dot(*place - b) > 0.0 {
                    break;
                }
                line.pop();
            }
            line.push(*place);
        }
        line.pop();
        line
    };
    let mut around = half(&mut places.iter());
    around.extend(half(&mut places.iter().rev()));
    around
}
