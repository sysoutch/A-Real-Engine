//! Flat shapes: lines with corners, soft curves, and filling an outline.

use std::f32::consts::PI;

use real_engine::prelude::*;

/// Lines that turn less than this look round, others get an edge.
const SOFT: f32 = 40.0;
/// So many places for each one on a soft curve.
const STEPS: usize = 5;

/// A place on a line, where it looks there, how far along it is, and whether
/// it is on a rounded edge.
#[derive(Debug, Clone, Copy)]
pub struct Row {
    pub at: Vec2,
    pub normal: Vec2,
    pub long: f32,
    pub is_edge: bool,
}

/// A soft line through all points.
pub fn curve<T>(points: &[T], closed: bool, steps: usize) -> Vec<T>
where
    T: Copy + std::ops::Mul<f32, Output = T> + std::ops::Add<Output = T>,
{
    let count = points.len();
    if count < 3 || steps < 2 {
        return points.into();
    }
    let at = |index: isize| match closed {
        true => points[index.rem_euclid(count as isize) as usize],
        false => points[index.clamp(0, count as isize - 1) as usize],
    };
    let mut line = Vec::new();
    let gaps = if closed { count } else { count - 1 };
    for gap in 0..gaps as isize {
        let [a, b, c, d] = [gap - 1, gap, gap + 1, gap + 2].map(at);
        for step in 0..steps {
            let t = step as f32 / steps as f32;
            let (t2, t3) = (t * t, t * t * t);
            line.push(
                a * (-0.5 * t3 + t2 - 0.5 * t)
                    + b * (1.5 * t3 - 2.5 * t2 + 1.0)
                    + c * (-1.5 * t3 + 2.0 * t2 + 0.5 * t)
                    + d * (0.5 * t3 - 0.5 * t2),
            );
        }
    }
    if !closed {
        line.push(points[count - 1]);
    }
    line
}

/// How many places a soft curve gets.
pub fn steps(smooth: bool, fine: bool) -> usize {
    match (smooth, fine) {
        (false, _) => 1,
        (true, true) => STEPS,
        (true, false) => 2,
    }
}

/// A line with the way each place looks, which is to the right of where it goes.
/// Corners become two rows, or a small bow if they are `round`.
pub fn rows(points: &[Vec2], closed: bool, round: f32) -> Vec<Row> {
    let mut line: Vec<Vec2> = Vec::new();
    for point in points {
        if line.last().is_none_or(|last| last.distance(*point) > 1e-5) {
            line.push(*point);
        }
    }
    if closed && line.len() > 1 && line[0].distance(line[line.len() - 1]) < 1e-5 {
        line.pop();
    }
    let count = line.len();
    if count < 2 {
        return Vec::new();
    }
    let gaps = if closed { count } else { count - 1 };
    let ways: Vec<(Vec2, f32)> = (0..gaps)
        .map(|index| {
            let way = line[(index + 1) % count] - line[index];
            (way.normalize_or(Vec2::X), way.length())
        })
        .collect();
    let right = |way: Vec2| Vec2::new(way.y, -way.x);
    let mut rows = Vec::new();
    let mut add = |at: Vec2, normal: Vec2, long: f32, is_edge: bool| {
        let normal = normal.normalize_or(Vec2::X);
        rows.push(Row {
            at,
            normal,
            long,
            is_edge,
        });
    };
    let mut long = 0.0;
    for (index, at) in line.iter().enumerate() {
        let before = match (index, closed) {
            (0, false) => None,
            (0, true) => Some(ways[gaps - 1]),
            _ => Some(ways[index - 1]),
        };
        match (before, ways.get(index)) {
            (Some((from, before)), Some(&(to, after))) => {
                let (left, next) = (right(from), right(to));
                if from.dot(to) > SOFT.to_radians().cos() {
                    add(*at, left + next, long, false);
                } else if round > 0.0 {
                    let own = round.min(before * 0.45).min(after * 0.45);
                    let (start, end) = (*at - from * own, *at + to * own);
                    let middle = start * 0.25 + *at * 0.5 + end * 0.25;
                    add(start, left, long - own, false);
                    add(middle, left + next, long, true);
                    add(end, next, long + own, false);
                } else {
                    add(*at, left, long, false);
                    add(*at, next, long, false);
                }
            }
            (Some((way, _)), None) | (None, Some(&(way, _))) => {
                add(*at, right(way), long, false);
            }
            (None, None) => {}
        }
        long += ways.get(index).map_or(0.0, |(_, long)| *long);
    }
    if closed {
        // Back to the start, with the picture going on.
        let first = Row {
            long: rows[0].long + long,
            ..rows[0]
        };
        rows.push(first);
    }
    rows
}

pub fn area(points: &[Vec2]) -> f32 {
    let next = points.iter().cycle().skip(1);
    let sum: f32 = points.iter().zip(next).map(|(a, b)| a.perp_dot(*b)).sum();
    sum * 0.5
}

fn is_inside(at: Vec2, [a, b, c]: [Vec2; 3]) -> bool {
    let side = |a: Vec2, b: Vec2| (b - a).perp_dot(at - a);
    side(a, b) >= 0.0 && side(b, c) >= 0.0 && side(c, a) >= 0.0
}

fn cross(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let side = |a: Vec2, b: Vec2, at: Vec2| (b - a).perp_dot(at - a);
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

/// Whether a closed line crosses itself.
pub fn crosses_itself(line: &[Vec2]) -> bool {
    let end = |index: usize| line[(index + 1) % line.len()];
    (0..line.len()).any(|a| (0..a).any(|b| cross(line[a], end(a), line[b], end(b))))
}

/// Fills an outline that goes around to the left and leaves out holes, which go
/// around to the right. The triangles count through the outline and then
/// through the holes.
pub fn fill(outline: &[Vec2], holes: &[Vec<Vec2>]) -> Result<Vec<[u32; 3]>, String> {
    let all: Vec<Vec2> = outline
        .iter()
        .chain(holes.iter().flatten())
        .copied()
        .collect();
    let mut ring: Vec<u32> = (0..outline.len() as u32).collect();
    let mut first = outline.len() as u32;
    let mut left: Vec<Vec<u32>> = Vec::new();
    for hole in holes {
        let next = first + hole.len() as u32;
        left.push((first..next).collect());
        first = next;
    }
    let at = |index: u32| all[index as usize];
    // The hole farthest to the right first, so that a way to it is free.
    let reach = |hole: &Vec<u32>| hole.iter().map(|i| at(*i).x).fold(f32::MIN, f32::max);
    left.sort_by(|a, b| reach(b).total_cmp(&reach(a)));
    while !left.is_empty() {
        let hole = left.remove(0);
        let mut best: Option<(f32, usize, usize)> = None;
        for (i, from) in ring.iter().enumerate() {
            for (j, to) in hole.iter().enumerate() {
                let far = at(*from).distance_squared(at(*to));
                if best.is_some_and(|(least, ..)| least <= far) {
                    continue;
                }
                let lines = std::iter::once(&ring).chain([&hole]).chain(&left);
                let is_free = lines.into_iter().all(|line| {
                    let next = line.iter().cycle().skip(1);
                    let mut pairs = line.iter().zip(next);
                    pairs.all(|(a, b)| !cross(at(*from), at(*to), at(*a), at(*b)))
                });
                if is_free {
                    best = Some((far, i, j));
                }
            }
        }
        let (_, i, j) = best.ok_or("a hole of the `outline` is not inside of it")?;
        let around = hole[j..].iter().chain(&hole[..=j]).copied();
        let bridge: Vec<u32> = around.chain([ring[i]]).collect();
        ring.splice(i + 1..i + 1, bridge);
    }
    let mut triangles = Vec::new();
    while ring.len() > 3 {
        let count = ring.len();
        let three = |i: usize| {
            [
                ring[(i + count - 1) % count],
                ring[i],
                ring[(i + 1) % count],
            ]
        };
        // The ear whose smallest angle is the largest, for good triangles.
        let mut best: Option<(f32, usize)> = None;
        for i in 0..count {
            let corners = three(i);
            let [a, b, c] = corners.map(at);
            let twice = (b - a).perp_dot(c - a);
            if twice < -1e-9 {
                continue;
            }
            let is_free = ring.iter().all(|other| {
                let place = at(*other);
                let is_corner = [a, b, c]
                    .iter()
                    .any(|own| own.distance_squared(place) < 1e-12);
                corners.contains(other) || is_corner || !is_inside(place, [a, b, c])
            });
            if !is_free {
                continue;
            }
            let longest = (a - b).length().max((b - c).length()).max((c - a).length());
            let good = twice / (longest * longest).max(1e-12);
            if best.is_none_or(|(most, _)| good > most) {
                best = Some((good, i));
            }
        }
        let (_, i) = best.ok_or("the lines of the `outline` or its `holes` cross each other")?;
        triangles.push(three(i));
        ring.remove(i);
    }
    triangles.push([ring[0], ring[1], ring[2]]);
    Ok(triangles)
}

/// How many sides something round gets.
pub fn sides(wanted: Option<usize>, radius: f32, fine: bool) -> usize {
    /// Fewer are meant as corners.
    const CORNERS: usize = 8;
    let usual = match radius {
        r if r < 0.02 => 8,
        r if r < 0.08 => 12,
        r if r < 0.3 => 18,
        r if r < 1.0 => 24,
        _ => 32,
    };
    let sides = wanted.unwrap_or(usual).clamp(3, 96);
    match fine || sides <= CORNERS && wanted.is_some() {
        true => sides,
        false => (sides / 3).clamp(5, 10),
    }
}

/// The angles around something round, and where each looks. Few sides are flat.
pub fn around(sides: usize) -> Vec<(f32, f32, f32)> {
    const FLAT: usize = 6;
    let angle = |side: f32| side / sides as f32 * 2.0 * PI;
    let mut all = Vec::new();
    for side in 0..=sides {
        let (own, share) = (side as f32, side as f32 / sides as f32);
        if sides > FLAT {
            all.push((angle(own), angle(own), share));
            continue;
        }
        // Turned so that a flat side looks to the front.
        for (looks, is_there) in [(own - 0.5, side > 0), (own + 0.5, side < sides)] {
            if is_there {
                all.push((angle(own + 0.5), angle(looks + 0.5), share));
            }
        }
    }
    all
}
