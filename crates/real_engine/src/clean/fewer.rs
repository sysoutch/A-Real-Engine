//! Takes corners out again that cutting has made, where the shape and its look
//! need none. The corners that a mesh came with all stay.

use std::collections::HashSet;

use glam::{DVec3, Vec3};

use super::shape::{Face, Shape};
use crate::render::Vertex;

/// The places of a shape, to tell later which ones are new.
pub struct Known(HashSet<[u64; 3]>);

fn bits(place: DVec3) -> [u64; 3] {
    place.to_array().map(f64::to_bits)
}

impl Known {
    pub fn new(shape: &Shape) -> Self {
        let all = shape.faces.iter().flat_map(|face| shape.corners(face));
        Self(all.map(bits).collect())
    }
}

/// Every round can lay open what the next one takes.
const ROUNDS: usize = 12;
/// A triangle may not turn further than this, as the cosine.
const TURN: f64 = 0.94;
/// The light on it may not turn further than this, as the cosine.
const LIGHT: f32 = 0.995;
/// The light in a corner may be so much further away from the side that the
/// triangle looks to than in its other corners, as a cosine.
const ASKEW: f32 = 0.03;
/// A thin triangle only gets wide if the light in all of its corners fits it,
/// as a cosine.
const FACING: f32 = 0.75;
/// Places on a picture may be so far off, as a share of the picture.
const PICTURE: f32 = 2e-3;
/// Steps of color that nobody sees.
const COLOR: u8 = 3;

/// `far` is how far the surface may move. Gives how many corners went.
pub fn fewer(shape: &mut Shape, known: &Known, far: f64) -> usize {
    let mut around: Vec<Vec<u32>> = vec![Vec::new(); shape.places.len()];
    for (index, face) in shape.faces.iter().enumerate() {
        for at in face.at {
            around[at as usize].push(index as u32);
        }
    }
    let mut new: Vec<u32> = (0..shape.places.len() as u32)
        .filter(|at| !around[*at as usize].is_empty())
        .filter(|at| !known.0.contains(&bits(shape.places[*at as usize])))
        .collect();
    let mut work = Work {
        moved: vec![0.0; shape.places.len()],
        gone: vec![false; shape.faces.len()],
        around,
        shape,
        far,
    };
    let mut count = 0;
    for _ in 0..ROUNDS {
        let before = new.len();
        new.retain(|at| !work.take_out(*at));
        count += before - new.len();
        if new.len() == before {
            break;
        }
    }
    let gone = work.gone;
    let mut index = 0;
    shape.faces.retain(|_| {
        index += 1;
        !gone[index - 1]
    });
    count
}

struct Work<'a> {
    shape: &'a mut Shape,
    /// The triangles at each place.
    around: Vec<Vec<u32>>,
    gone: Vec<bool>,
    /// How far the surface at a place has moved already.
    moved: Vec<f64>,
    far: f64,
}

/// A corner that goes to one of its neighbors.
struct Change {
    to: u32,
    moved: f64,
    faces: Vec<(u32, Face)>,
}

impl Work<'_> {
    fn take_out(&mut self, at: u32) -> bool {
        let Some(open) = self.open_edges(at) else {
            return false;
        };
        let mut others: Vec<u32> = self.neighbors(at);
        // At the rim of a sheet it can only go along the rim.
        if !open.is_empty() {
            others.retain(|other| open.contains(other));
        }
        let mut best: Option<Change> = None;
        for other in others {
            let most = best.as_ref().map_or(self.far, |best| best.moved);
            if let Some(change) = self.change(at, other, most) {
                best = Some(change);
            }
        }
        let Some(change) = best else {
            return false;
        };
        for face in std::mem::take(&mut self.around[at as usize]) {
            self.gone[face as usize] = true;
        }
        for (index, face) in change.faces {
            self.gone[index as usize] = false;
            self.shape.faces[index as usize] = face;
            self.around[change.to as usize].push(index);
        }
        let gone = &self.gone;
        for near in self.neighbors(change.to).into_iter().chain([change.to]) {
            self.around[near as usize].retain(|face| !gone[*face as usize]);
            let moved = &mut self.moved[near as usize];
            *moved = moved.max(change.moved);
        }
        true
    }

    fn neighbors(&self, at: u32) -> Vec<u32> {
        let faces = self.around[at as usize].iter();
        let faces = faces.filter(|face| !self.gone[**face as usize]);
        let mut all: Vec<u32> = faces
            .flat_map(|face| self.shape.faces[*face as usize].at)
            .filter(|other| *other != at)
            .collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// The other ends of open edges here. `None` where more than one surface
    /// meets.
    fn open_edges(&self, at: u32) -> Option<Vec<u32>> {
        let faces = &self.around[at as usize];
        let (mut to, mut from) = (Vec::new(), Vec::new());
        for face in faces {
            let [_, next, last] = turned(&self.shape.faces[*face as usize], at).0;
            to.push(next);
            from.push(last);
        }
        to.sort_unstable();
        from.sort_unstable();
        let twice = |all: &[u32]| all.windows(2).any(|two| two[0] == two[1]);
        if faces.is_empty() || twice(&to) || twice(&from) {
            return None;
        }
        let only = |all: &[u32], other: &[u32]| -> Vec<u32> {
            let missing = |at: &&u32| other.binary_search(at).is_err();
            all.iter().filter(missing).copied().collect()
        };
        let mut open = only(&to, &from);
        open.extend(only(&from, &to));
        matches!(open.len(), 0 | 2).then_some(open)
    }

    /// What the triangles around a place look like after it went to another one,
    /// if nobody can tell the difference.
    fn change(&self, at: u32, to: u32, most: f64) -> Option<Change> {
        let place = |at: u32| self.shape.places[at as usize];
        let faces = &self.around[at as usize];
        let (mut kept, mut lost) = (Vec::new(), Vec::new());
        for index in faces {
            let face = &self.shape.faces[*index as usize];
            let (at, corners) = turned(face, at);
            match at[1..].contains(&to) {
                true => lost.push((at, corners, face.cover)),
                false => kept.push((*index, at, corners, face.cover)),
            }
        }
        if kept.is_empty() {
            return None;
        }
        // Nothing may fold onto itself.
        let (here, there) = (self.neighbors(at), self.neighbors(to));
        let common = here.iter().filter(|at| there.binary_search(at).is_ok());
        if common.count() != lost.len() {
            return None;
        }
        // Each triangle that stays needs one that goes and looks the same in
        // this corner, which says how it looks in the other one.
        let mut new = Vec::with_capacity(kept.len());
        for (index, old, corners, cover) in &kept {
            let same = |(_, others, other): &&([u32; 3], [Vertex; 3], u32)| {
                other == cover && is_same(&corners[0], &others[0])
            };
            let looks = lost
                .iter()
                .filter(same)
                .map(|(others, looks, _)| looks[if others[1] == to { 1 } else { 2 }]);
            let [a, b, c] = old.map(place);
            let moved = place(to);
            let before = (b - a).cross(c - a);
            let after = (b - moved).cross(c - moved);
            let longest = (b - moved)
                .length()
                .max((c - moved).length())
                .max((c - b).length());
            if after.length() < longest * self.far * 0.5 {
                return None;
            }
            let thin = before.length() < (c - b).length().max((b - a).length()) * self.far * 2.0;
            let up = match thin {
                false => before.normalize(),
                true => corners
                    .iter()
                    .map(|corner| Vec3::from(corner.normal).as_dvec3())
                    .sum::<DVec3>()
                    .normalize_or_zero(),
            };
            let least = if thin { 0.5 } else { TURN };
            if after.normalize().dot(up) < least {
                return None;
            }
            // A triangle that only filled a slit can have the light of what is on
            // its other side.
            let up = after.normalize().as_vec3();
            let light = |corner: &Vertex| up.dot(corner.normal.into());
            let corner = looks.max_by(|a, b| light(a).total_cmp(&light(b)))?;
            let usual = corners.iter().map(light).fold(f32::INFINITY, f32::min);
            if light(&corner) < usual - ASKEW || thin && usual < FACING {
                return None;
            }
            new.push((
                *index,
                Face {
                    at: [to, old[1], old[2]],
                    corners: [corner, corners[1], corners[2]],
                    cover: *cover,
                },
            ));
        }
        // How far away the surface is now, and whether it still looks the same.
        let mut moved: f64 = 0.0;
        let nearest = |from: DVec3, look: Option<(&Vertex, u32)>| {
            let mut best = (f64::INFINITY, None);
            for (_, face) in &new {
                let fits = |(corner, cover): (&Vertex, u32)| {
                    let any = kept.iter().find(|(_, old, ..)| old[1..] == face.at[1..]);
                    cover == face.cover && any.is_some_and(|any| is_same(&any.2[0], corner))
                };
                if !look.is_none_or(fits) {
                    continue;
                }
                let (near, share) = closest(from, face.at.map(place));
                let away = near.distance(from);
                if away < best.0 {
                    best = (away, Some(face.blend(share)));
                }
            }
            best
        };
        let looks = kept
            .iter()
            .map(|(_, _, corners, cover)| (&corners[0], *cover));
        let gone = lost.iter().map(|(_, corners, cover)| (&corners[0], *cover));
        let mut seen: Vec<(&Vertex, u32)> = Vec::new();
        for (corner, cover) in looks.chain(gone) {
            if (seen.iter()).any(|(other, own)| *own == cover && is_same(other, corner)) {
                continue;
            }
            seen.push((corner, cover));
            match nearest(place(at), Some((corner, cover))) {
                (away, Some(now)) => {
                    moved = moved.max(away);
                    if !is_close(corner, &now) {
                        return None;
                    }
                }
                // All of it goes, so it has to be thin.
                (_, None) => {
                    for (old, corners, own) in &lost {
                        if *own == cover && is_same(&corners[0], corner) {
                            let [here, a, b] = old.map(place);
                            moved = moved.max(to_line(here, a, b));
                        }
                    }
                }
            }
        }
        for other in here {
            let middle = place(at).lerp(place(other), 0.5);
            moved = moved.max(nearest(middle, None).0);
        }
        let moved = self.moved[at as usize] + moved;
        (moved < most).then_some(Change {
            to,
            moved,
            faces: new,
        })
    }
}

/// A triangle that begins at one of its corners.
fn turned(face: &Face, at: u32) -> ([u32; 3], [Vertex; 3]) {
    let first = face.at.iter().position(|other| *other == at).unwrap_or(0);
    let order = [first, (first + 1) % 3, (first + 2) % 3];
    (order.map(|i| face.at[i]), order.map(|i| face.corners[i]))
}

/// Whether two triangles go on into each other in a corner.
fn is_same(a: &Vertex, b: &Vertex) -> bool {
    let near = |a: &[f32], b: &[f32], most: f32| a.iter().zip(b).all(|(a, b)| (a - b).abs() < most);
    near(&a.normal, &b.normal, 2e-3) && near(&a.uv, &b.uv, 1e-4) && has_color_of(a, b, 1)
}

fn has_color_of(a: &Vertex, b: &Vertex, most: u8) -> bool {
    (a.color.iter().zip(b.color)).all(|(a, b)| a.abs_diff(b) <= most)
}

/// Whether nobody could tell them apart.
fn is_close(a: &Vertex, b: &Vertex) -> bool {
    let light = Vec3::from(a.normal).dot(b.normal.into()) > LIGHT;
    let picture = (a.uv.iter().zip(b.uv)).all(|(a, b)| (a - b).abs() < PICTURE);
    light && picture && has_color_of(a, b, COLOR)
}

fn to_line(at: DVec3, a: DVec3, b: DVec3) -> f64 {
    let way = b - a;
    let along = ((at - a).dot(way) / way.length_squared().max(f64::MIN_POSITIVE)).clamp(0.0, 1.0);
    at.distance(a + way * along)
}

/// The place of a triangle that is closest, and its share of each corner. After
/// "Real-Time Collision Detection" by Christer Ericson.
fn closest(at: DVec3, [a, b, c]: [DVec3; 3]) -> (DVec3, DVec3) {
    let (ab, ac) = (b - a, c - a);
    let share = |x: f64, y: f64| (a + ab * x + ac * y, DVec3::new(1.0 - x - y, x, y));
    let from = at - a;
    let (d1, d2) = (ab.dot(from), ac.dot(from));
    if d1 <= 0.0 && d2 <= 0.0 {
        return share(0.0, 0.0);
    }
    let from = at - b;
    let (d3, d4) = (ab.dot(from), ac.dot(from));
    if d3 >= 0.0 && d4 <= d3 {
        return share(1.0, 0.0);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return share(d1 / (d1 - d3), 0.0);
    }
    let from = at - c;
    let (d5, d6) = (ab.dot(from), ac.dot(from));
    if d6 >= 0.0 && d5 <= d6 {
        return share(0.0, 1.0);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return share(0.0, d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let along = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return share(1.0 - along, along);
    }
    let whole = va + vb + vc;
    share(vb / whole, vc / whole)
}
