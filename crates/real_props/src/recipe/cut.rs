//! Takes a shape without dents out of another one: a window out of a wall, a
//! mouth out of a pumpkin.

use std::f32::consts::PI;

use real_engine::prelude::*;

use super::form::{Point, Raw};

/// Closer than this share of the size is the same place.
const NEAR: f32 = 2e-5;

struct Plane {
    normal: Vec3,
    far: f32,
}

impl Plane {
    fn of([a, b, c]: [Vec3; 3]) -> Self {
        let normal = (b - a).cross(c - a).normalize_or(Vec3::Y);
        let far = normal.dot((a + b + c) / 3.0);
        Self { normal, far }
    }

    fn above(&self, at: Vec3) -> f32 {
        self.normal.dot(at) - self.far
    }
}

fn between(a: Point, b: Point, part: f32) -> Point {
    Point {
        at: a.at.lerp(b.at, part),
        normal: a.normal.lerp(b.normal, part).normalize_or(a.normal),
        uv: a.uv.lerp(b.uv, part),
        light: a.light + (b.light - a.light) * part,
    }
}

/// The parts of a flat piece above and below a plane.
fn split(piece: &[Point], plane: &Plane, near: f32) -> [Vec<Point>; 2] {
    let mut sides = [Vec::new(), Vec::new()];
    for (index, point) in piece.iter().enumerate() {
        let next = &piece[(index + 1) % piece.len()];
        let (own, other) = (plane.above(point.at), plane.above(next.at));
        if own >= -near {
            sides[0].push(*point);
        }
        if own <= near {
            sides[1].push(*point);
        }
        if own.abs() > near && other.abs() > near && own * other < 0.0 {
            let middle = between(*point, *next, own / (own - other));
            sides.iter_mut().for_each(|side| side.push(middle));
        }
    }
    sides.map(|side| if side.len() < 3 { Vec::new() } else { side })
}

fn is_beyond(piece: &[Point], plane: &Plane, near: f32) -> [bool; 2] {
    let far = || piece.iter().map(|point| plane.above(point.at));
    [far().all(|far| far >= -near), far().all(|far| far <= near)]
}

fn corners(raw: &Raw, three: &[u32; 3]) -> [Vec3; 3] {
    three.map(|index| raw.points[index as usize].at)
}

/// Whether a place is inside, by how much of what is around it the shape covers.
fn is_inside(at: Vec3, triangles: &[[Vec3; 3]]) -> bool {
    let covered = triangles.iter().map(|three| {
        let [a, b, c] = three.map(|corner| corner - at);
        let (x, y, z) = (a.length(), b.length(), c.length());
        let down = x * y * z + a.dot(b) * z + b.dot(c) * x + c.dot(a) * y;
        2.0 * a.dot(b.cross(c)).atan2(down)
    });
    covered.sum::<f32>() > 2.0 * PI
}

/// Puts flat pieces together. A corner that lies on the side of another piece
/// becomes a corner of that one too, or there would be a gap.
fn sewn(pieces: Vec<Vec<Point>>, near: f32) -> Raw {
    let corners: Vec<Vec3> = pieces.iter().flatten().map(|point| point.at).collect();
    let mut raw = Raw::default();
    for piece in &pieces {
        let mut whole: Vec<Point> = Vec::new();
        for (index, from) in piece.iter().enumerate() {
            let to = &piece[(index + 1) % piece.len()];
            let (way, long) = (to.at - from.at, from.at.distance(to.at));
            if long <= near {
                continue;
            }
            whole.push(*from);
            let (low, high) = (from.at.min(to.at) - near, from.at.max(to.at) + near);
            let is_close = |at: &&Vec3| at.cmpge(low).all() && at.cmple(high).all();
            let mut found: Vec<f32> = corners
                .iter()
                .filter(is_close)
                .filter_map(|at| {
                    let along = (*at - from.at).dot(way) / long;
                    let away = at.distance(from.at + way * (along / long));
                    let is_on = away <= near && along > near && along < long - near;
                    is_on.then_some(along)
                })
                .collect();
            found.sort_by(f32::total_cmp);
            found.dedup_by(|a, b| (*a - *b).abs() <= near);
            whole.extend(found.iter().map(|along| between(*from, *to, along / long)));
        }
        add(&mut raw, &whole, near);
    }
    raw
}

/// Adds a flat piece without dents, some of whose corners can lie on a line.
fn add(raw: &mut Raw, piece: &[Point], near: f32) {
    if piece.len() < 3 {
        return;
    }
    let area = |ring: &[u32]| {
        let corner = |index: u32| piece[index as usize].at;
        let pairs = ring[1..].windows(2);
        let all = pairs
            .map(|two| (corner(two[0]) - corner(ring[0])).cross(corner(two[1]) - corner(ring[0])));
        all.sum::<Vec3>().length()
    };
    let first = raw.points.len() as u32;
    raw.points.extend(piece);
    let mut ring: Vec<u32> = (0..piece.len() as u32).collect();
    while ring.len() > 3 {
        let count = ring.len();
        // The best corner to cut off, as long as more than a line is left.
        let corner = (0..count).filter_map(|i| {
            let three = [
                ring[(i + count - 1) % count],
                ring[i],
                ring[(i + 1) % count],
            ];
            let [a, b, c] = three.map(|index| piece[index as usize].at);
            let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
            let mut rest = ring.clone();
            rest.remove(i);
            let good = area(&three) / (longest * longest).max(1e-12);
            (area(&rest) > longest * near).then_some((good, i, three))
        });
        let Some((_, i, three)) = corner.max_by(|a, b| a.0.total_cmp(&b.0)) else {
            break;
        };
        raw.triangle(three.map(|index| first + index));
        ring.remove(i);
    }
    raw.triangle([ring[0], ring[1], ring[2]].map(|index| first + index));
}

pub fn take_out(from: Raw, out: &Raw) -> Raw {
    let (low, high) = from.bounds();
    let near = (high - low).length() * NEAR;
    let mut planes: Vec<Plane> = Vec::new();
    for three in &out.triangles {
        let plane = Plane::of(corners(out, three));
        let is_new = |known: &Plane| {
            known.normal.dot(plane.normal) < 0.99999 || (known.far - plane.far).abs() > near
        };
        if planes.iter().all(is_new) {
            planes.push(plane);
        }
    }
    let mut left: Vec<Vec<Point>> = Vec::new();
    let mut solid = Vec::new();
    for three in &from.triangles {
        let own = corners(&from, three);
        solid.push(own);
        let mut piece = three.map(|index| from.points[index as usize]).to_vec();
        let looks = Plane::of(own).normal;
        // What lies on a side of the shape and looks the same way goes with it.
        let is_apart = planes.iter().any(|plane| {
            let [above, below] = is_beyond(&piece, plane, near);
            above && !(below && looks.dot(plane.normal) > 0.0)
        });
        if is_apart {
            left.push(piece);
            continue;
        }
        let mut pieces = Vec::new();
        for plane in &planes {
            let [above, below] = is_beyond(&piece, plane, near);
            if above && below {
                continue;
            }
            let [outer, inner] = split(&piece, plane, near);
            if !above && below {
                continue;
            }
            pieces.push(outer);
            piece = inner;
            if piece.is_empty() {
                break;
            }
        }
        // Whole if the shape only came near.
        match piece.is_empty() {
            true => left.push(three.map(|index| from.points[index as usize]).to_vec()),
            false => left.extend(pieces),
        }
    }
    // The walls of the hole: what of the shape is inside of the part.
    for three in &out.triangles {
        let looks = Plane::of(corners(out, three)).normal;
        let mut pieces = vec![three.map(|index| out.points[index as usize]).to_vec()];
        let own = corners(out, three);
        let box_of = |three: &[Vec3; 3]| {
            let [a, b, c] = *three;
            (a.min(b).min(c) - near, a.max(b).max(c) + near)
        };
        let (from, to) = box_of(&own);
        for other in &solid {
            let (low, high) = box_of(other);
            if low.cmpgt(to).any() || high.cmplt(from).any() {
                continue;
            }
            let plane = Plane::of(*other);
            pieces = pieces
                .into_iter()
                .flat_map(|piece| match is_beyond(&piece, &plane, near) {
                    [false, false] => split(&piece, &plane, near).to_vec(),
                    _ => vec![piece],
                })
                .filter(|piece| !piece.is_empty())
                .collect();
        }
        for mut piece in pieces {
            let middle = piece.iter().map(|point| point.at).sum::<Vec3>() / piece.len() as f32;
            if is_inside(middle + looks * near * 8.0, &solid) {
                piece.iter_mut().for_each(|point| point.normal *= -1.0);
                left.push(piece);
            }
        }
    }
    sewn(left, near * 4.0)
}
