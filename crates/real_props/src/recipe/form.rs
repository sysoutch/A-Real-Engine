//! The shapes of parts, in a space of their own. Every point knows where it
//! looks, so edges can be sharp or round.

use std::f32::consts::{FRAC_PI_4, PI};

use real_engine::dice::Dice;
use real_engine::prelude::*;

use super::flat::{area, around, crosses_itself, curve, fill, rows, sides, steps, Row};
use super::{ModelPart, PartShape};

/// How round edges are if nobody says so, as a part of the shortest side.
const ROUND: f32 = 0.12;
/// But never more, in meters.
const MOST_ROUND: f32 = 0.025;
/// Edges that are rounder get more steps.
const LARGE_ROUND: f32 = 0.05;

#[derive(Debug, Clone, Copy)]
pub struct Point {
    pub at: Vec3,
    pub normal: Vec3,
    pub uv: Vec2,
    /// How much lighter it is than the part.
    pub light: f32,
}

#[derive(Debug, Clone, Default)]
pub struct Raw {
    pub points: Vec<Point>,
    pub triangles: Vec<[u32; 3]>,
}

impl Raw {
    /// Adds a triangle, seen from where its corners look, unless it has no size.
    pub fn triangle(&mut self, mut three: [u32; 3]) {
        let [a, b, c] = three.map(|index| self.points[index as usize]);
        let out = (b.at - a.at).cross(c.at - a.at);
        if out.length_squared() < 1e-18 {
            return;
        }
        if out.dot(a.normal + b.normal + c.normal) < 0.0 {
            three.swap(1, 2);
        }
        self.triangles.push(three);
    }

    fn grid(&mut self, rows: usize, columns: usize, point: impl Fn(usize, usize) -> Point) {
        let first = self.points.len() as u32;
        for row in 0..rows {
            for column in 0..columns {
                self.points.push(point(row, column));
            }
        }
        let at = |row: usize, column: usize| first + (row * columns + column) as u32;
        for row in 1..rows {
            for column in 1..columns {
                let [a, b] = [at(row - 1, column - 1), at(row - 1, column)];
                let [c, d] = [at(row, column), at(row, column - 1)];
                self.triangle([a, b, c]);
                self.triangle([a, c, d]);
            }
        }
    }

    pub fn place(&mut self, place: Mat4) {
        let turn = place.inverse().transpose();
        for point in &mut self.points {
            point.at = place.transform_point3(point.at);
            point.normal = turn.transform_vector3(point.normal).normalize_or(Vec3::Y);
        }
        if place.determinant() < 0.0 {
            self.triangles.iter_mut().for_each(|three| three.swap(1, 2));
        }
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        let start = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        self.points.iter().fold(start, |(low, high), point| {
            (low.min(point.at), high.max(point.at))
        })
    }

    /// Moves its corners a little, as if made by hand. Says how much lighter or
    /// darker this one is.
    pub fn shake(&mut self, by: f32, dice: &mut Dice) -> f32 {
        if by <= 0.0 || self.points.is_empty() {
            return 1.0;
        }
        let (low, high) = self.bounds();
        let size = (high - low).max(Vec3::splat(1e-5));
        let most = size.min_element() * by;
        let corners: [Vec3; 8] = std::array::from_fn(|_| dice.way() * most);
        for point in &mut self.points {
            let part = (point.at - low) / size;
            for (corner, off) in corners.iter().enumerate() {
                let side = |bit: usize, part: f32| match corner >> bit & 1 {
                    0 => 1.0 - part,
                    _ => part,
                };
                point.at += *off * side(0, part.x) * side(1, part.y) * side(2, part.z);
            }
        }
        1.0 + dice.about(by)
    }

    fn volume(&self) -> f32 {
        let all = self.triangles.iter().map(|three| {
            let [a, b, c] = three.map(|index| self.points[index as usize].at);
            a.dot(b.cross(c))
        });
        all.sum::<f32>() / 6.0
    }

    /// Lines can be given from either end, and then all of it looks inward.
    fn look_out(&mut self) {
        if self.volume() < 0.0 {
            self.points
                .iter_mut()
                .for_each(|point| point.normal *= -1.0);
            self.triangles.iter_mut().for_each(|three| three.swap(1, 2));
        }
    }
}

fn above_zero(value: Option<f32>, name: &str) -> Result<f32, String> {
    match value {
        Some(value) if value > 0.0 && value.is_finite() => Ok(value),
        Some(value) => Err(format!("`{name}` has to be above 0 and is {value}")),
        None => Err(format!("this shape needs `{name}`")),
    }
}

fn box_size(part: &ModelPart) -> Result<Vec3, String> {
    let size = part.size.ok_or("this shape needs `size`")?;
    match size.min_element() > 0.0 {
        true => Ok(size),
        false => Err("all numbers of `size` have to be above 0".into()),
    }
}

/// The shape of a part. `worn` is how light its edges are.
pub fn raw(part: &ModelPart, fine: bool, worn: f32) -> Result<Raw, String> {
    if part
        .round
        .is_some_and(|round| !(0.0..100.0).contains(&round))
    {
        return Err("`round` has to be 0 or more".into());
    }
    if part.top.is_some_and(|top| !(0.0..500.0).contains(&top)) {
        return Err("`top` has to be 0 or more".into());
    }
    let round = |shortest: f32| match (fine, part.round) {
        (false, _) => 0.0,
        (_, Some(round)) => round.min(shortest * 0.499),
        (_, None) => (shortest * ROUND).min(MOST_ROUND),
    };
    match part.shape {
        PartShape::Box => {
            let size = box_size(part)?;
            // Something that is round on purpose stays so in the low-poly version.
            Ok(cuboid(
                size,
                round(size.min_element()),
                part.top.unwrap_or(1.0),
                worn,
            ))
        }
        PartShape::Ball => {
            let size = box_size(part)?;
            Ok(ball(
                size,
                sides(part.sides, size.max_element() * 0.5, fine),
            ))
        }
        PartShape::Round => {
            let height = above_zero(part.height, "height")?;
            let radius = above_zero(part.radius, "radius")?;
            let top = part.top.unwrap_or(radius);
            let half = height * 0.5;
            let line = [
                Vec2::new(0.0, -half),
                Vec2::new(radius, -half),
                Vec2::new(top, half),
                Vec2::new(0.0, half),
            ];
            let shortest = height.min(radius * 2.0);
            let sides = sides(part.sides, radius.max(top), fine);
            Ok(lathe(&rows(&line, false, round(shortest)), sides, worn))
        }
        PartShape::Turned => {
            if part.line.len() < 2 {
                return Err(
                    "this shape needs a `line` of 2 or more places [distance, height]".into(),
                );
            }
            if part.line.iter().any(|at| at.x < 0.0) {
                return Err("the distances in `line` have to be 0 or more".into());
            }
            let (first, last) = (part.line[0], part.line[part.line.len() - 1]);
            let is_ring = first.distance(last) < 1e-5 && part.line.len() > 3;
            let given = &part.line[..part.line.len() - is_ring as usize];
            let mut line = curve(given, is_ring, steps(part.smooth, fine));
            line.iter_mut().for_each(|at| at.x = at.x.max(0.0));
            if !is_ring {
                // It is solid, so it is closed at both ends.
                if first.x > 0.0 {
                    line.insert(0, Vec2::new(0.0, first.y));
                }
                if last.x > 0.0 {
                    line.push(Vec2::new(0.0, last.y));
                }
            }
            let widest = line.iter().fold(0.0f32, |most, at| most.max(at.x));
            let gaps = part.line.windows(2).map(|pair| pair[0].distance(pair[1]));
            let shortest = gaps.fold(widest, f32::min);
            let sides = sides(part.sides, widest, fine);
            let mut raw = lathe(&rows(&line, is_ring, round(shortest)), sides, worn);
            raw.look_out();
            Ok(raw)
        }
        PartShape::Tube => {
            if part.points.len() < 2 {
                return Err("this shape needs 2 or more `points`".into());
            }
            let radius = above_zero(part.radius, "radius")?;
            let sides = sides(part.sides, radius, fine);
            let line = curve_of(&part.points, part.smooth, fine);
            tube(&line, radius, part.top.unwrap_or(radius), sides)
        }
        PartShape::Outline => {
            let depth = above_zero(part.depth, "depth")?;
            if part.outline.len() < 3 {
                return Err("this shape needs an `outline` of 3 or more places [x, y]".into());
            }
            let steps = steps(part.smooth, fine);
            let outline = around_to(&curve(&part.outline, true, steps), true);
            let holes: Vec<Vec<Vec2>> = part
                .holes
                .iter()
                .map(|hole| around_to(&curve(hole, true, steps), false))
                .collect();
            if std::iter::once(&outline)
                .chain(&holes)
                .any(|line| crosses_itself(line))
            {
                return Err("the lines of the `outline` or its `holes` cross each other".into());
            }
            if holes.iter().any(|hole| hole.len() < 3) {
                return Err("each of the `holes` needs 3 or more places [x, y]".into());
            }
            plate(&outline, &holes, depth, round(depth), worn)
        }
    }
}

fn curve_of(points: &[Vec3], smooth: bool, fine: bool) -> Vec<Vec3> {
    let is_ring = points[0].distance(points[points.len() - 1]) < 1e-5 && points.len() > 3;
    let given = &points[..points.len() - is_ring as usize];
    let mut line = curve(given, is_ring, steps(smooth, fine));
    if is_ring {
        line.push(line[0]);
    }
    line.dedup_by(|a, b| a.distance(*b) < 1e-5);
    line
}

/// The same places, going around to the left or to the right.
fn around_to(points: &[Vec2], left: bool) -> Vec<Vec2> {
    let mut points = points.to_vec();
    if (area(&points) > 0.0) != left {
        points.reverse();
    }
    points
}

fn cuboid(size: Vec3, round: f32, top: f32, worn: f32) -> Raw {
    let half = size * 0.5;
    let flat = half - round;
    let steps = match round {
        r if r <= 0.0 => 0,
        r if r < LARGE_ROUND => 1,
        _ => 3,
    };
    // Lines close to both ends, where the edges are.
    let lines = |axis: usize| -> Vec<f32> {
        let far = |step: usize| {
            let part = step as f32 / steps.max(1) as f32;
            flat[axis] + round * (part * FRAC_PI_4).tan()
        };
        let mut lines: Vec<f32> = (0..=steps).rev().map(|step| -far(step)).collect();
        lines.extend((0..=steps).map(far));
        lines
    };
    let longest = (0..3)
        .max_by(|a, b| size[*a].total_cmp(&size[*b]))
        .unwrap_or(0);
    let mut raw = Raw::default();
    for axis in 0..3 {
        let (mut u, mut v) = ((axis + 1) % 3, (axis + 2) % 3);
        // Grain runs along the longest side.
        if v == longest || u != longest && size[v] > size[u] {
            std::mem::swap(&mut u, &mut v);
        }
        let (across, along) = (lines(u), lines(v));
        for sign in [-1.0, 1.0] {
            raw.grid(across.len(), along.len(), |row, column| {
                let mut on = Vec3::ZERO;
                on[axis] = half[axis] * sign;
                on[u] = across[row];
                on[v] = along[column];
                let inner = on.clamp(-flat, flat);
                let mut normal = Vec3::ZERO;
                normal[axis] = sign;
                if round > 0.0 {
                    normal = (on - inner).normalize_or(normal);
                }
                let mut at = if round > 0.0 {
                    inner + normal * round
                } else {
                    on
                };
                let light = if normal[axis].abs() > 0.999 {
                    1.0
                } else {
                    worn
                };
                let uv = Vec2::new(at[u], at[v] + (axis as f32 + sign) * 0.37);
                if top != 1.0 {
                    let wide = 1.0 + (top - 1.0) * (at.y / size.y + 0.5);
                    let slope = (top - 1.0) / size.y;
                    normal.y -= (at.x * normal.x + at.z * normal.z) * slope / wide.max(0.05);
                    normal = normal.normalize_or(Vec3::Y);
                    (at.x, at.z) = (at.x * wide, at.z * wide);
                }
                Point {
                    at,
                    normal,
                    uv,
                    light,
                }
            });
        }
    }
    raw
}

fn ball(size: Vec3, sides: usize) -> Raw {
    let half = size * 0.5;
    let sides = sides.max(5);
    let rows = (sides / 2).max(4);
    let columns = around(sides.max(7));
    let mut raw = Raw::default();
    raw.grid(rows + 1, columns.len(), |row, column| {
        let up = row as f32 / rows as f32 * PI;
        let (angle, _, share) = columns[column];
        let way = Vec3::new(up.sin() * angle.cos(), -up.cos(), up.sin() * angle.sin());
        Point {
            at: way * half,
            normal: (way / half).normalize_or(Vec3::Y),
            uv: Vec2::new(up * half.y, share * PI * 2.0 * half.x),
            light: 1.0,
        }
    });
    raw
}

fn lathe(rows: &[Row], sides: usize, worn: f32) -> Raw {
    let columns = around(sides);
    let widest = rows.iter().fold(0.0f32, |most, row| most.max(row.at.x));
    let mut raw = Raw::default();
    raw.grid(rows.len(), columns.len(), |row, column| {
        let row = rows[row];
        let (angle, looks, share) = columns[column];
        let out = |angle: f32, far: f32| Vec3::new(angle.cos() * far, 0.0, angle.sin() * far);
        Point {
            at: out(angle, row.at.x).with_y(row.at.y),
            normal: out(looks, row.normal.x).with_y(row.normal.y),
            uv: Vec2::new(row.long, share * (widest * PI * 2.0).max(0.05)),
            light: if row.is_edge { worn } else { 1.0 },
        }
    });
    raw
}

fn tube(line: &[Vec3], radius: f32, end: f32, sides: usize) -> Result<Raw, String> {
    let count = line.len();
    if count < 2 {
        return Err("all `points` are at the same place".into());
    }
    let is_ring = count > 3 && line[0].distance(line[count - 1]) < 1e-5;
    let way = |index: usize| {
        let (before, after) = match (index, is_ring) {
            (0, true) => (count - 2, 1),
            (last, true) if last == count - 1 => (count - 2, 1),
            _ => (index.saturating_sub(1), (index + 1).min(count - 1)),
        };
        let one = (line[index] - line[before]).normalize_or(Vec3::ZERO);
        let two = (line[after] - line[index]).normalize_or(Vec3::ZERO);
        (one + two).normalize_or(two.normalize_or(Vec3::Y))
    };
    // Which way is to its right, carried along so that it does not twist.
    let mut frames = Vec::new();
    let first = way(0);
    let flat = Vec3::Y - first * first.y;
    let mut right = flat.normalize_or(first.any_orthonormal_vector());
    for index in 0..count {
        let ahead = way(index);
        right = (right - ahead * right.dot(ahead)).normalize_or(ahead.any_orthonormal_vector());
        frames.push((ahead, right));
    }
    let twist = match is_ring {
        true => {
            let start = frames[0].1;
            let side = first.cross(start);
            -right.dot(side).atan2(right.dot(start))
        }
        false => 0.0,
    };
    let mut long = vec![0.0];
    for pair in line.windows(2) {
        long.push(long[long.len() - 1] + pair[0].distance(pair[1]));
    }
    let whole = long[count - 1].max(1e-6);
    let columns = around(sides);
    let mut raw = Raw::default();
    let place = |row: usize, column: usize| {
        let (ahead, right) = frames[row];
        let right = Quat::from_axis_angle(ahead, twist * long[row] / whole) * right;
        let up = ahead.cross(right);
        let (angle, looks, share) = columns[column];
        let thick = radius + (end - radius) * long[row] / whole;
        // Wider in a bend, so that it stays as thick as it is.
        let next = line[(row + 1).min(count - 1)] - line[row];
        let bend = next.normalize_or(ahead).dot(ahead).clamp(0.5, 1.0);
        let side = |angle: f32| right * angle.cos() + up * angle.sin();
        Point {
            at: line[row] + side(angle) * thick / if is_ring { 1.0 } else { bend },
            normal: side(looks),
            uv: Vec2::new(long[row], share * (radius * PI * 2.0).max(0.05)),
            light: 1.0,
        }
    };
    raw.grid(count, columns.len(), place);
    for (row, sign) in [(0, -1.0), (count - 1, 1.0)] {
        if is_ring {
            break;
        }
        raw.grid(2, columns.len(), |inner, column| {
            let point = place(row, column);
            Point {
                at: if inner == 0 { line[row] } else { point.at },
                normal: frames[row].0 * sign,
                ..point
            }
        });
    }
    Ok(raw)
}

/// An outline as thick as `depth`, standing upright and looking along Z.
fn plate(
    outline: &[Vec2],
    holes: &[Vec<Vec2>],
    depth: f32,
    round: f32,
    worn: f32,
) -> Result<Raw, String> {
    /// How far in the front goes for its edge, so that corners do not cross.
    const IN: f32 = 0.6;
    let loops = || std::iter::once(outline).chain(holes.iter().map(Vec::as_slice));
    let mut round = round;
    let (lines, faces) = loop {
        let lines: Vec<Vec<Row>> = loops().map(|line| rows(line, true, round)).collect();
        // Without the last place, which is the first one again.
        let mut faces = lines.iter().map(|line| -> Vec<Vec2> {
            let line = &line[..line.len().saturating_sub(1)];
            let mut face: Vec<Vec2> = line
                .iter()
                .map(|row| row.at - row.normal * round * IN)
                .collect();
            face.dedup_by(|a, b| a.distance(*b) < 1e-5);
            face
        });
        let front = faces.next().unwrap_or_default();
        let others: Vec<Vec<Vec2>> = faces.collect();
        // It is too round if a side of it turned around.
        let is_sound = lines.iter().all(|line| {
            line.windows(2).all(|two| {
                let (own, inner) = (two[1].at - two[0].at, round * IN);
                let moved = own - (two[1].normal - two[0].normal) * inner;
                own.length() < 1e-5 || own.dot(moved) > -1e-9
            })
        });
        match fill(&front, &others) {
            Ok(triangles) if is_sound || round <= 0.0 => {
                let places: Vec<Vec2> = front
                    .into_iter()
                    .chain(others.into_iter().flatten())
                    .collect();
                break (lines, (places, triangles));
            }
            Err(problem) if round <= 0.0 => return Err(problem),
            _ => round = if round > 1e-3 { round * 0.5 } else { 0.0 },
        }
    };
    let half = depth * 0.5;
    let mut raw = Raw::default();
    let (places, triangles) = faces;
    for sign in [-1.0, 1.0] {
        let first = raw.points.len() as u32;
        raw.points.extend(places.iter().map(|at| Point {
            at: at.extend(half * sign),
            normal: Vec3::Z * sign,
            uv: *at + Vec2::splat(sign * 0.21),
            light: 1.0,
        }));
        for three in &triangles {
            raw.triangle(three.map(|index| first + index));
        }
    }
    // From the back to the front: how far in, how far along, and how much it
    // looks there instead of to the side.
    let bow = 0.3;
    let steps: Vec<(f32, f32, f32)> = match round > 0.0 {
        true => vec![
            (IN, -half, -1.0),
            (IN * bow, -half + round * bow, -0.5),
            (0.0, -half + round, 0.0),
            (0.0, half - round, 0.0),
            (IN * bow, half - round * bow, 0.5),
            (IN, half, 1.0),
        ],
        false => vec![(0.0, -half, 0.0), (0.0, half, 0.0)],
    };
    for line in &lines {
        raw.grid(steps.len(), line.len(), |step, column| {
            let (inner, z, ahead) = steps[step];
            let row = line[column];
            let side = row.normal.extend(0.0) * (1.0 - f32::abs(ahead));
            let is_edge = row.is_edge || ahead.abs() == 0.5;
            let along = Vec2::new(row.long, z);
            Point {
                at: (row.at - row.normal * round * inner).extend(z),
                normal: (side + Vec3::Z * ahead).normalize_or(Vec3::Z),
                uv: if depth > 1.0 {
                    Vec2::new(along.y, along.x)
                } else {
                    along
                },
                light: if is_edge { worn } else { 1.0 },
            }
        });
    }
    Ok(raw)
}
