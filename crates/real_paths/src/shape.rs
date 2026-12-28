//! What a path is made of: its line, its surface, stones and painted lines.

use std::f32::consts::{FRAC_PI_2, TAU};

use real_engine::prelude::*;
use real_engine::render::Vertex;

use crate::drape::Ground;
use crate::{PathSide, Pathway, Places, RoadLines};

/// How high the surface is above the ground.
const LIFT: f32 = 0.022;
/// How far apart the rows of points along a path are, for both looks.
const STEP: f32 = 0.3;
const SIMPLE_STEP: f32 = 0.85;

/// Numbers that look random and are the same every time.
struct Dice(u32);

impl Dice {
    fn new(seed: u32) -> Self {
        let mixed = (seed ^ 0x9E37_79B9).wrapping_mul(0x85EB_CA6B);
        Self((mixed ^ (mixed >> 13)).max(1))
    }

    fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    fn about(&mut self, most: f32) -> f32 {
        (self.roll() * 2.0 - 1.0) * most
    }
}

/// Goes smoothly up and down between -1 and 1.
fn wave(at: f32, seed: u32) -> f32 {
    let value =
        |index: f32| Dice::new((index as i32 as u32).wrapping_mul(0x9E37) ^ seed).about(1.0);
    let part = at - at.floor();
    let part = part * part * (3.0 - 2.0 * part);
    value(at.floor()) * (1.0 - part) + value(at.floor() + 1.0) * part
}

/// The line through the middle of a path in the world, in small steps.
pub struct Line {
    points: Vec<Vec3>,
    /// How far each point is from the start.
    far: Vec<f32>,
    /// Which of them are the points of the path.
    corners: Vec<usize>,
    pub closed: bool,
}

fn flat(at: Vec3) -> Vec2 {
    Vec2::new(at.x, at.z)
}

/// The right hand of someone who goes this way.
fn right_of(way: Vec2) -> Vec2 {
    Vec2::new(-way.y, way.x)
}

impl Line {
    pub fn new(path: &Pathway, matrix: Mat4) -> Option<Self> {
        let mut corners: Vec<Vec3> = Vec::new();
        for point in &path.points {
            let place = matrix.transform_point3(*point);
            let new = corners
                .last()
                .is_none_or(|last| flat(*last).distance(flat(place)) > 0.05);
            if place.is_finite() && new {
                corners.push(place);
            }
        }
        let count = corners.len();
        if count < 2 {
            return None;
        }
        let closed = path.closed && count > 2;
        let corner = |index: i64| match closed {
            true => corners[index.rem_euclid(count as i64) as usize],
            false => corners[index.clamp(0, count as i64 - 1) as usize],
        };
        let pieces = if closed { count } else { count - 1 };
        let mut points = vec![corners[0]];
        let mut at_corner = vec![0];
        for piece in 0..pieces as i64 {
            let [before, from, to, after] = [-1, 0, 1, 2].map(|by| corner(piece + by));
            let length = from.distance(to);
            // At most a few thousand, however long the path is.
            let steps = (length / 0.25).ceil().clamp(1.0, 2000.0) as u32;
            // Short pieces next to long ones would make loops otherwise.
            let slope = |a: Vec3, b: Vec3, c: Vec3| {
                // An open path starts and ends without a neighbor.
                if a == b || b == c {
                    return (c - a) / a.distance(c).max(0.01) * length;
                }
                let (first, second) = (a.distance(b).max(0.01), b.distance(c).max(0.01));
                let way = (b - a) / first * second + (c - b) / second * first;
                way / (first + second) * length
            };
            let (start, end) = (slope(before, from, to), slope(from, to, after));
            for step in 1..=steps {
                let t = step as f32 / steps as f32;
                points.push(match path.smooth {
                    true => {
                        let (t2, t3) = (t * t, t * t * t);
                        from * (2.0 * t3 - 3.0 * t2 + 1.0)
                            + start * (t3 - 2.0 * t2 + t)
                            + to * (3.0 * t2 - 2.0 * t3)
                            + end * (t3 - t2)
                    }
                    false => from.lerp(to, t),
                });
            }
            at_corner.push(points.len() - 1);
        }
        let mut far = vec![0.0];
        for pair in points.windows(2) {
            far.push(far[far.len() - 1] + flat(pair[0]).distance(flat(pair[1])));
        }
        Some(Self {
            points,
            far,
            corners: at_corner,
            closed,
        })
    }

    pub fn length(&self) -> f32 {
        self.far[self.far.len() - 1]
    }

    pub fn flat(&self) -> Vec<Vec2> {
        self.points.iter().map(|point| flat(*point)).collect()
    }

    /// The place this far along.
    pub fn at(&self, far: f32) -> Vec3 {
        let far = match self.closed && !(0.0..=self.length()).contains(&far) {
            true => far.rem_euclid(self.length().max(0.001)),
            false => far.clamp(0.0, self.length()),
        };
        let next = self.far.partition_point(|other| *other < far);
        let next = next.clamp(1, self.points.len() - 1);
        let (from, to) = (self.far[next - 1], self.far[next]);
        let part = (far - from) / (to - from).max(1e-6);
        self.points[next - 1].lerp(self.points[next], part.clamp(0.0, 1.0))
    }

    /// Which way it goes there, seen from above.
    pub fn way(&self, far: f32) -> Vec2 {
        let around = 0.12;
        let way = flat(self.at(far + around)) - flat(self.at(far - around));
        way.normalize_or(Vec2::X)
    }

    /// The same line on the ground, in steps that are good enough for grass.
    pub fn on(&self, place: &Place) -> Vec<Vec3> {
        let count = (self.length() / 0.8).ceil().clamp(1.0, 2000.0) as u32;
        (0..=count)
            .map(|index| {
                let at = self.at(self.length() * index as f32 / count as f32);
                at.with_y(place.height(flat(at), at.y).unwrap_or(at.y))
            })
            .collect()
    }

    /// Where the points of the path are on the ground.
    pub fn places(&self, path: &Pathway, matrix: Mat4, place: &Place) -> Places {
        let down = |at: Vec3| at.with_y(place.height(flat(at), at.y).unwrap_or(at.y));
        let pieces = self.corners.windows(2);
        let middle = |pair: &[usize]| self.at((self.far[pair[0]] + self.far[pair[1]]) * 0.5);
        let wanted = path.points.len() - !self.closed as usize;
        Places {
            points: path
                .points
                .iter()
                .map(|point| down(matrix.transform_point3(*point)))
                .collect(),
            // Points that lie on each other are one, and the numbers of the
            // others would be wrong.
            between: match self.corners.len() - 1 == wanted {
                true => pieces.map(|pair| down(middle(pair))).collect(),
                false => Vec::new(),
            },
            closed: self.closed,
            beyond: path.width * 0.5 + 1.0,
        }
    }

    /// Whether it gets so close to another one.
    pub fn meets(&self, other: &Self, apart: f32) -> bool {
        let around = |line: &Self| {
            let points = || line.points.iter().map(|point| flat(*point));
            let low = points().fold(Vec2::INFINITY, Vec2::min);
            (low, points().fold(Vec2::NEG_INFINITY, Vec2::max))
        };
        let ((low, high), (from, to)) = (around(self), around(other));
        if (low - apart).cmpgt(to).any() || (from - apart).cmpgt(high).any() {
            return false;
        }
        let mut some = self.points.iter().step_by(3);
        some.any(|point| other.distance(flat(*point)) < apart)
    }

    /// How far a place is from the line.
    pub fn distance(&self, at: Vec2) -> f32 {
        let mut least = f32::INFINITY;
        for pair in self.points.windows(2) {
            let (a, b) = (flat(pair[0]), flat(pair[1]));
            let way = b - a;
            let part = ((at - a).dot(way) / way.length_squared().max(1e-9)).clamp(0.0, 1.0);
            least = least.min(at.distance_squared(a + way * part));
        }
        least.sqrt()
    }
}

/// One row of points across a path.
#[derive(Clone, Copy)]
struct Row {
    far: f32,
    middle: Vec2,
    right: Vec2,
    /// From the middle to both borders, left and right.
    half: [f32; 2],
    /// Where the inside of a tight bend is, for the rows that share it as their border.
    inside: [Option<Vec2>; 2],
    height: f32,
}

impl Row {
    /// `side` goes from -1 at the left border to 1 at the right one.
    fn at(&self, side: f32) -> Vec2 {
        let index = (side > 0.0) as usize;
        match self.inside[index] {
            Some(inside) => self.middle.lerp(inside, side.abs()),
            None => self.middle + self.right * (self.half[index] * side),
        }
    }
}

/// How uneven the sides are, in meters.
fn frayed(road: Road) -> f32 {
    match road {
        Road::Concrete | Road::Asphalt => 0.0,
        Road::Cobblestones => 0.05,
        Road::Earth | Road::Snow | Road::Ice => 0.2,
        Road::Gravel | Road::Sand => 0.15,
    }
}

fn is_built(road: Road) -> bool {
    matches!(road, Road::Concrete | Road::Asphalt)
}

fn rows(path: &Pathway, line: &Line, step: f32) -> Vec<Row> {
    let length = line.length();
    let count = (length / step).ceil().clamp(1.0, 4000.0) as usize;
    let mut places: Vec<f32> = (0..=count)
        .map(|index| length * index as f32 / count as f32)
        .collect();
    let half = path.width * 0.5;
    let round = !line.closed && !is_built(path.surface);
    // How long the round ends are.
    let end = (half * 0.9).min(length * 0.45);
    if round {
        let bend = if step > 0.5 { 2 } else { 5 };
        places.retain(|far| *far >= end && *far <= length - end);
        for index in 0..=bend {
            let part = end * (1.0 - (index as f32 / bend as f32 * FRAC_PI_2).cos());
            places.extend([part, length - part]);
        }
        places.sort_by(f32::total_cmp);
        places.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    }
    // More rows where it turns, or the outside of a tight bend is cut off.
    for _ in 0..4 {
        let turns = |pair: &[f32]| {
            let [a, b] = [line.way(pair[0]), line.way(pair[1])];
            a.angle_to(b).abs() > 0.4 && pair[1] - pair[0] > 0.02
        };
        let more = places.windows(2).filter(|pair| turns(pair));
        let more: Vec<f32> = more.map(|pair| (pair[0] + pair[1]) * 0.5).collect();
        if more.is_empty() {
            break;
        }
        places.extend(more);
        places.sort_by(f32::total_cmp);
    }
    let most = (frayed(path.surface) * path.uneven).min(half * 0.45);
    let rows = places.into_iter().map(|far| {
        let middle = line.at(far);
        let left = far.min(length - far);
        let share = match round && left < end {
            true => (1.0 - (1.0 - left / end).powi(2)).max(0.0).sqrt().max(0.06),
            false => 1.0,
        };
        // A closed path has to meet itself.
        let meet = match line.closed {
            true => (left / 1.5).min(1.0),
            false => 1.0,
        };
        let border = |side: u32| {
            let seed = path.seed.wrapping_mul(97) ^ (side * 7919);
            let coarse = wave(far / 1.7, seed) * 0.65 + wave(far / 0.55, seed ^ 0xA5A5) * 0.35;
            (half + coarse * most * meet) * share
        };
        Row {
            far,
            middle: flat(middle),
            right: right_of(line.way(far)),
            half: [border(0), border(1)],
            inside: [None; 2],
            height: middle.y,
        }
    });
    let mut rows: Vec<Row> = rows.collect();
    // Inside of a tight bend the rows would cross each other. They end where
    // they meet, and the rows before and after the bend cover the rest.
    let mut most = vec![[f32::INFINITY; 2]; rows.len()];
    for index in 1..rows.len() {
        let (a, b) = (rows[index - 1], rows[index]);
        let step = a.middle.distance(b.middle);
        let turned = a.right.perp_dot(b.right);
        let side = (turned > 0.0) as usize;
        let room = step / turned.abs().max(1e-4) * 0.92;
        for row in [index - 1, index] {
            most[row][side] = most[row][side].min(room);
        }
    }
    let is_cut = |row: &Row, index: usize, side: usize| row.half[side] > most[index][side];
    for side in [0, 1] {
        let sign = [-1.0, 1.0][side];
        let mut index = 0;
        while index < rows.len() {
            let from = index;
            while index < rows.len() && is_cut(&rows[index], index, side) {
                index += 1;
            }
            if index == from {
                index += 1;
                continue;
            }
            // They all end in one corner, which lies between the rows before and after
            // them. Cut off one by one, they would leave slits there. Rows that still
            // cross there belong to them too.
            let mut first = from;
            let mut corner = None;
            while let Some(before) = first.checked_sub(1).filter(|_| index < rows.len()) {
                let (a, b) = (&rows[before], &rows[index]);
                let ends = [a.at(sign), b.at(sign)];
                let on = b.middle - a.middle;
                let is_between = |at: &Vec2| {
                    // How far it is in front of a row, seen the way the path goes.
                    let front = |row: &Row| {
                        let way = right_of(row.right);
                        (*at - row.middle).dot(way * way.dot(on).signum())
                    };
                    front(a) > -1e-3 && front(b) < 1e-3
                };
                let places = [ends[0].midpoint(ends[1]), ends[0], ends[1]];
                corner = places.into_iter().find(is_between);
                if corner.is_some() {
                    corner = corner.filter(|_| ends[0].distance(ends[1]) < half * 0.5);
                    break;
                }
                first = before;
                index += 1;
            }
            let from = first;
            for (row, most) in rows[from..index].iter_mut().zip(&most[from..]) {
                row.inside[side] = corner;
                row.half[side] = match corner {
                    Some(corner) => row.middle.distance(corner),
                    None => most[side].max(0.02),
                };
            }
        }
    }
    rows
}

/// Puts things on the ground, or on the line of a path that has none.
pub struct Place<'a> {
    pub ground: Option<&'a Ground>,
    /// From the world to the path's entity.
    pub inverse: Mat4,
    /// Higher ones lie on top of others.
    pub lift: f32,
}

impl Place<'_> {
    fn height(&self, at: Vec2, near: f32) -> Option<f32> {
        match self.ground {
            Some(ground) => ground.height(at, near),
            None => Some(near),
        }
    }

    fn cut(&self, outline: &[Vec2], near: f32, mut piece: impl FnMut(&[(Vec3, Vec3)])) {
        match self.ground {
            Some(ground) => ground.cut(outline, near, piece),
            None => {
                let mut corners: Vec<(Vec3, Vec3)> = outline
                    .iter()
                    .map(|at| (Vec3::new(at.x, near, at.y), Vec3::Y))
                    .collect();
                let size: f32 = (1..corners.len() - 1)
                    .map(|at| (outline[at] - outline[0]).perp_dot(outline[at + 1] - outline[0]))
                    .sum();
                if size > 0.0 {
                    corners.reverse();
                }
                piece(&corners);
            }
        }
    }

    fn push(&self, mesh: &mut Mesh, at: Vec3, normal: Vec3, uv: Vec2, color: Vec3) -> u32 {
        let normal = self.inverse.transform_vector3(normal).normalize_or(Vec3::Y);
        let mut vertex = Vertex::new(self.inverse.transform_point3(at), normal, uv);
        let byte = |part: f32| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
        vertex.color = [byte(color.x), byte(color.y), byte(color.z), 255];
        mesh.vertices.push(vertex);
        mesh.vertices.len() as u32 - 1
    }

    /// A flat piece with corners of its own. Its front is where they go
    /// around to the left.
    fn facet(&self, mesh: &mut Mesh, corners: &[Vec3], color: Vec3) {
        if corners.len() < 3 {
            return;
        }
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
        let normal = normal.normalize_or(Vec3::Y);
        let first = mesh.vertices.len() as u32;
        for at in corners {
            self.push(mesh, *at, normal, Vec2::splat(0.5), color);
        }
        for at in 1..corners.len() as u32 - 1 {
            mesh.indices.extend([first, first + at, first + at + 1]);
        }
    }

    /// Lays the area inside of an outline on the ground.
    fn sheet(
        &self,
        mesh: &mut Mesh,
        outline: &[Vec2],
        near: f32,
        lift: f32,
        look: impl Fn(Vec3) -> (Vec2, Vec3),
    ) {
        self.cut(outline, near, |corners| {
            let first = mesh.vertices.len() as u32;
            for (at, normal) in corners {
                let (uv, color) = look(*at);
                self.push(mesh, *at + Vec3::Y * (lift + self.lift), *normal, uv, color);
            }
            for at in 1..corners.len() as u32 - 1 {
                mesh.indices.extend([first, first + at, first + at + 1]);
            }
        });
    }

    /// A stone with a flat top that stands in the ground. `outline` goes
    /// around it to the right, seen from above.
    fn slab(&self, mesh: &mut Mesh, outline: &[Vec2], near: f32, high: f32, color: Vec3) {
        let middle = outline.iter().sum::<Vec2>() / outline.len() as f32;
        let heights: Vec<f32> = outline
            .iter()
            .filter_map(|at| self.height(*at, near))
            .collect();
        if heights.len() < outline.len() {
            return;
        }
        // Where the ground bulges below it, it stands higher.
        let count = outline.len();
        let mut bulge = self.height(middle, near).unwrap_or(f32::MIN)
            - heights.iter().sum::<f32>() / count as f32;
        for (index, at) in outline.iter().enumerate() {
            let next = (index + 1) % count;
            let between = self.height((*at + outline[next]) * 0.5, near);
            let flat = (heights[index] + heights[next]) * 0.5;
            bulge = bulge.max(between.unwrap_or(f32::MIN) - flat);
        }
        let high = high + bulge.clamp(0.0, 0.12);
        let foot = |index: usize| {
            let at = outline[index % outline.len()];
            Vec3::new(
                at.x,
                heights[index % outline.len()] + self.lift - 0.03,
                at.y,
            )
        };
        let top = |index: usize| {
            let at = middle.lerp(outline[index % outline.len()], 0.89);
            Vec3::new(
                at.x,
                heights[index % outline.len()] + self.lift + high,
                at.y,
            )
        };
        let tops: Vec<Vec3> = (0..outline.len()).rev().map(top).collect();
        self.facet(mesh, &tops, color);
        for side in 0..outline.len() {
            let corners = [foot(side), foot(side + 1), top(side + 1), top(side)];
            let out = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
            let away = flat(corners[0]) + flat(corners[1]) - middle * 2.0;
            match flat(out).dot(away) >= 0.0 {
                true => self.facet(mesh, &corners, color * 0.8),
                false => {
                    let [a, b, c, d] = corners;
                    self.facet(mesh, &[d, c, b, a], color * 0.8);
                }
            }
        }
    }
}

/// The outline between two rows, from one side to another.
fn between(rows: [&Row; 2], sides: [f32; 2]) -> [Vec2; 4] {
    [
        rows[0].at(sides[0]),
        rows[1].at(sides[0]),
        rows[1].at(sides[1]),
        rows[0].at(sides[1]),
    ]
}

/// The surface for the stylized look. Its material paints the details.
pub fn surface(path: &Pathway, line: &Line, place: &Place) -> Mesh {
    let mut mesh = Mesh::default();
    let rows = rows(path, line, STEP);
    let built = is_built(path.surface);
    // Darker at the sides, where it meets the ground around it.
    let dark = if built { 0.82 } else { 0.72 };
    for pair in rows.windows(2) {
        let (from, to) = (&pair[0], &pair[1]);
        let near = (from.height + to.height) * 0.5;
        let way = to.middle - from.middle;
        let look = |at: Vec3| {
            let at = flat(at);
            let part = (at - from.middle).dot(way) / way.length_squared().max(1e-6);
            let part = part.clamp(0.0, 1.0);
            let middle = from.middle.lerp(to.middle, part);
            let across = (at - middle).dot(from.right.lerp(to.right, part).normalize_or_zero());
            let side = (across > 0.0) as usize;
            let half = from.half[side] * (1.0 - part) + to.half[side] * part;
            let out = (across.abs() / half.max(0.01)).min(1.0);
            let edge = ((out - 0.72) / 0.28).clamp(0.0, 1.0);
            let shade = 1.0 - (1.0 - dark) * edge * edge;
            let far = from.far + (to.far - from.far) * part;
            let uv = Vec2::new(far / path.width, 0.5 + across / path.width * 0.5);
            (uv, Vec3::splat(shade))
        };
        // Where rows end in one corner, they have a kink in the middle.
        let bent = [from, to]
            .iter()
            .any(|row| row.inside.iter().any(Option::is_some));
        let middle: &[[f32; 2]] = match bent {
            true => &[[-0.72, 0.0], [0.0, 0.72]],
            false => &[[-0.72, 0.72]],
        };
        for sides in [[-1.0, -0.72]].iter().chain(middle).chain(&[[0.72, 1.0]]) {
            let outline = between([from, to], *sides);
            place.sheet(&mut mesh, &outline, near, LIFT, look);
        }
    }
    skirts(&mut mesh, &rows, line, place, Vec3::splat(dark * 0.8));
    mesh
}

/// Closes the gap between the borders of a path and the ground.
fn skirts(mesh: &mut Mesh, rows: &[Row], line: &Line, place: &Place, color: Vec3) {
    if place.ground.is_none() {
        return;
    }
    let mut wall = |a: (Vec2, f32), b: (Vec2, f32)| {
        let heights = (place.height(a.0, a.1), place.height(b.0, b.1));
        let (Some(from), Some(to)) = heights else {
            return;
        };
        let up = LIFT + place.lift;
        let corner = |at: Vec2, height: f32| Vec3::new(at.x, height, at.y);
        place.facet(
            mesh,
            &[
                corner(a.0, from - 0.02),
                corner(b.0, to - 0.02),
                corner(b.0, to + up),
                corner(a.0, from + up),
            ],
            color,
        );
    };
    for pair in rows.windows(2) {
        let corner = |index: usize, side: f32| (pair[index].at(side), pair[index].height);
        wall(corner(0, 1.0), corner(1, 1.0));
        wall(corner(1, -1.0), corner(0, -1.0));
    }
    if let (false, [first, .., last]) = (line.closed, rows) {
        wall(
            (first.at(-1.0), first.height),
            (first.at(1.0), first.height),
        );
        wall((last.at(1.0), last.height), (last.at(-1.0), last.height));
    }
}

/// How high a path gets above its ground, for one that crosses it.
pub fn thickness(path: &Pathway, simple: bool) -> f32 {
    let surface = match path.surface {
        Road::Cobblestones if simple => 0.062,
        Road::Concrete if simple => 0.032,
        _ => 0.004,
    };
    surface + LIFT
}

/// What a road looks like in plain colors.
pub fn plain_color(path: &Pathway) -> Vec3 {
    match path.surface {
        Road::Earth => path.color,
        Road::Concrete => Vec3::new(0.42, 0.41, 0.38),
        Road::Asphalt => Vec3::new(0.075, 0.078, 0.087),
        Road::Cobblestones => Vec3::new(0.27, 0.265, 0.26),
        Road::Gravel => Vec3::new(0.31, 0.285, 0.25),
        Road::Sand => Vec3::new(0.66, 0.48, 0.27),
        Road::Snow => Vec3::new(0.80, 0.87, 0.97),
        Road::Ice => Vec3::new(0.27, 0.57, 0.77),
    }
}

/// The surface for the low-poly look: large facets that differ a little, and
/// real stones and slabs instead of painted ones.
pub fn simple_surface(path: &Pathway, line: &Line, place: &Place) -> Mesh {
    let mut mesh = Mesh::default();
    let mut dice = Dice::new(path.seed ^ 0x51);
    let color = plain_color(path);
    let laid = matches!(path.surface, Road::Cobblestones | Road::Concrete);
    // What shows between stones.
    let below = match path.surface {
        Road::Cobblestones => path.color * 0.55,
        Road::Concrete => color * 0.38,
        _ => color,
    };
    let rows = rows(path, line, SIMPLE_STEP);
    let across = (path.width / 0.9).round().clamp(2.0, 12.0) as u32;
    let differs = match path.surface {
        Road::Asphalt => 0.05,
        Road::Snow => 0.04,
        Road::Ice => 0.16,
        _ => 0.1,
    };
    // Facets that share corners which are a little out of line.
    let inner: Vec<Vec<Vec2>> = rows
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let is_end = index == 0 || index == rows.len() - 1;
            let corner = |number: u32| {
                let side = number as f32 / across as f32 * 2.0 - 1.0;
                let loose = !is_end && !laid && number > 0 && number < across;
                let by = if loose { 0.16 } else { 0.0 };
                let along = right_of(row.right) * -dice.about(by);
                row.at(side + dice.about(by) * 2.0 / path.width.max(0.5)) + along
            };
            (0..=across).map(corner).collect()
        })
        .collect();
    for (index, pair) in inner.windows(2).enumerate() {
        let near = (rows[index].height + rows[index + 1].height) * 0.5;
        for column in 0..across as usize {
            let corners = [
                pair[0][column],
                pair[1][column],
                pair[1][column + 1],
                pair[0][column + 1],
            ];
            // Which way the square is split changes from one to the next.
            let split = match (index + column) % 2 == 0 {
                true => [[0, 1, 2], [0, 2, 3]],
                false => [[0, 1, 3], [1, 2, 3]],
            };
            for three in split {
                let shade = 1.0 + if laid { 0.0 } else { dice.about(differs) };
                let outline = three.map(|corner: usize| corners[corner]);
                let look = |_: Vec3| (Vec2::splat(0.5), below * shade);
                place.sheet(&mut mesh, &outline, near, LIFT, look);
            }
        }
    }
    skirts(&mut mesh, &rows, line, place, below * 0.75);
    match path.surface {
        Road::Concrete => slabs(&mut mesh, path, line, place, color, &mut dice),
        Road::Cobblestones => stones(&mut mesh, path, line, place, color, &mut dice),
        Road::Earth => pebbles(&mut mesh, path, line, place, (0.45, 0.17), &mut dice),
        Road::Gravel => pebbles(&mut mesh, path, line, place, (2.6, 0.13), &mut dice),
        _ => {}
    }
    mesh
}

/// Slabs of concrete that follow the ground.
fn slabs(
    mesh: &mut Mesh,
    path: &Pathway,
    line: &Line,
    place: &Place,
    color: Vec3,
    dice: &mut Dice,
) {
    const GAP: f32 = 0.035;
    let along = (line.length() / 1.5).round().clamp(1.0, 2000.0);
    let long = line.length() / along;
    let across = (path.width / 1.5).round().max(1.0);
    let wide = path.width / across;
    for index in 0..along as u32 {
        let (from, to) = (index as f32 * long + GAP, (index + 1) as f32 * long - GAP);
        let corner = |far: f32, side: f32| {
            let middle = line.at(far);
            flat(middle) + right_of(line.way(far)) * side
        };
        let near = line.at((from + to) * 0.5).y;
        for column in 0..across as u32 {
            let left = column as f32 * wide - path.width * 0.5 + GAP;
            let right = left + wide - GAP * 2.0;
            let shade = 1.0 + dice.about(0.09);
            let outline = [
                corner(from, left),
                corner(to, left),
                corner(to, right),
                corner(from, right),
            ];
            let look = |_: Vec3| (Vec2::splat(0.5), color * shade);
            place.sheet(mesh, &outline, near, LIFT + 0.03, look);
        }
    }
}

/// Cut stones in rows, each one a little different.
fn stones(
    mesh: &mut Mesh,
    path: &Pathway,
    line: &Line,
    place: &Place,
    color: Vec3,
    dice: &mut Dice,
) {
    let along = (line.length() / 0.52).round().clamp(1.0, 1500.0);
    let long = line.length() / along;
    let across = (path.width / 0.55).round().max(1.0);
    let wide = path.width / across;
    for row in 0..along as u32 {
        let far = (row as f32 + 0.5) * long;
        let middle = line.at(far);
        // Every other row is half a stone off.
        let odd = row % 2 == 1;
        let columns = across as u32 + odd as u32;
        for column in 0..columns {
            let start =
                column as f32 * wide - path.width * 0.5 - if odd { wide * 0.5 } else { 0.0 };
            let (left, end) = (
                start.max(-path.width * 0.5),
                (start + wide).min(path.width * 0.5),
            );
            // Wider at the outside of a bend, so that no gaps open there.
            let mut corner = |x: f32, side: f32| {
                let far = far + x * (long * 0.5 - 0.012) + dice.about(0.016);
                let side = side + dice.about(0.016);
                flat(line.at(far)) + right_of(line.way(far)) * side
            };
            let (left, end) = (left + 0.012, end - 0.012);
            let outline = [
                corner(-1.0, left),
                corner(1.0, left),
                corner(1.0, end),
                corner(-1.0, end),
            ];
            let tone = 1.0 + dice.about(0.24);
            let warm = Vec3::new(1.0 + dice.about(0.05), 1.0, 1.0 - dice.about(0.05));
            let high = LIFT + 0.045 + dice.about(0.014);
            place.slab(mesh, &outline, middle.y, high, color * tone * warm);
        }
    }
}

/// Small stones that lie about: so many on a square meter, and how large.
fn pebbles(
    mesh: &mut Mesh,
    path: &Pathway,
    line: &Line,
    place: &Place,
    (amount, size): (f32, f32),
    dice: &mut Dice,
) {
    let count = (line.length() * path.width * amount).min(4000.0) as u32;
    for _ in 0..count {
        let far = dice.roll() * line.length();
        let middle = line.at(far);
        let side = dice.about(path.width * 0.42);
        let center = flat(middle) + right_of(line.way(far)) * side;
        let size = size * (0.55 + 0.6 * dice.roll());
        let turn = dice.roll() * TAU;
        let sides = 5;
        let outline: Vec<Vec2> = (0..sides)
            .map(|index| {
                let angle = turn + index as f32 / sides as f32 * TAU;
                center + Vec2::from_angle(angle) * size * (0.8 + 0.3 * dice.roll())
            })
            .collect();
        let gray = Vec3::new(0.36, 0.34, 0.31) * (0.8 + 0.45 * dice.roll());
        place.slab(mesh, &outline, middle.y, LIFT + size * 0.35, gray);
    }
}

/// White lines on a road.
pub fn lines(path: &Pathway, line: &Line, place: &Place, simple: bool) -> Option<Mesh> {
    const WIDE: f32 = 0.12;
    const DASH: f32 = 1.5;
    const CROSSED: f32 = 0.04;
    if path.lines == RoadLines::None {
        return None;
    }
    let mut mesh = Mesh::default();
    let length = line.length();
    // Also above slabs and stones.
    let laid = if simple { thickness(path, true) } else { LIFT };
    let lift = laid + 0.008;
    let mut stripe = |from: f32, to: f32, side: f32| {
        let steps = ((to - from) / 0.5).ceil().max(1.0) as u32;
        for step in 0..steps {
            let far = |by: u32| from + (to - from) * by as f32 / steps as f32;
            let corner = |far: f32, out: f32| {
                let middle = flat(line.at(far));
                middle + right_of(line.way(far)) * (side + out * WIDE * 0.5)
            };
            let (from, to) = (far(step), far(step + 1));
            // In a bend that is tighter than the line is far out, it would cross itself.
            if line.distance(corner((from + to) * 0.5, 0.0)) < side.abs() - CROSSED {
                continue;
            }
            let outline = [
                corner(from, -1.0),
                corner(to, -1.0),
                corner(to, 1.0),
                corner(from, 1.0),
            ];
            let near = line.at((from + to) * 0.5).y;
            let look = |_: Vec3| (Vec2::splat(0.5), Vec3::ONE);
            place.sheet(&mut mesh, &outline, near, lift, look);
        }
    };
    let count = (length / (DASH * 2.0)).round().max(1.0);
    let part = length / count;
    for index in 0..count as u32 {
        let from = (index as f32 + 0.25) * part;
        stripe(from, from + part * 0.5, 0.0);
    }
    if path.lines == RoadLines::MiddleAndSides {
        // What lies along the sides reaches in a little.
        let room = if matches!(path.sides, PathSide::None | PathSide::Curbs) {
            1.6
        } else {
            3.6
        };
        let side = path.width * 0.5 - WIDE * room;
        stripe(0.0, length, side);
        stripe(0.0, length, -side);
    }
    Some(mesh)
}

/// How far curbs reach beyond the border of a road.
pub const CURB_WIDTH: f32 = 0.55;

/// A row across a curb.
enum Piece {
    Row([(Vec3, Vec2); 4]),
    /// It would lie on the road, on the inside of a tight bend.
    Folded,
    /// Another path or no ground is there.
    Nothing,
}

/// Red and white stones along both sides of every bend, as one strip that follows it.
/// `taken` is that of [`edges`].
pub fn curbs(path: &Pathway, line: &Line, place: &Place, taken: impl Fn(Vec2) -> bool) -> Mesh {
    const STONE: f32 = 1.3;
    /// Where the road turns more than this in a meter, in radians, it has them.
    const BEND: f32 = 0.032;
    /// How many stones before and after a bend.
    const MORE: i32 = 2;
    const STEPS: usize = 6;
    /// How much closer that is, in meters. Bends are made of short straight pieces.
    const FOLDED: f32 = 0.01;
    const COLORS: [Vec3; 2] = [Vec3::new(0.62, 0.022, 0.018), Vec3::new(0.80, 0.80, 0.78)];
    /// From the road outward, and how high: a slope, a top and the back.
    const PROFILE: [(f32, f32); 4] = [
        (0.0, 0.004),
        (0.16, 0.055),
        (CURB_WIDTH - 0.04, 0.07),
        (CURB_WIDTH, -0.06),
    ];
    let mut mesh = Mesh::default();
    let length = line.length();
    // An even number, so that the colors also change where a closed road begins.
    let count = ((length / STONE * 0.5).round().max(1.0) * 2.0) as i32;
    let each = length / count as f32;
    let bends = |stone: i32| {
        let from = stone as f32 * each;
        if !line.closed && !(0.0..length).contains(&from) {
            return false;
        }
        let turn = line.way(from).angle_to(line.way(from + each));
        turn.abs() > BEND * each
    };
    let has = |stone: i32| {
        let inside = line.closed || (0..count).contains(&stone);
        inside && (-MORE..=MORE).any(|near| bends(stone + near))
    };
    let base = if path.on_ground {
        LIFT + place.lift
    } else {
        LIFT
    };
    // The last row on both sides. Over those that would fold, the strip goes
    // straight on from it to the next good one.
    let mut last: [Option<[(Vec3, Vec2); 4]>; 2] = [None; 2];
    for stone in 0..count {
        if !has(stone) {
            last = [None; 2];
            continue;
        }
        let color = COLORS[stone.rem_euclid(2) as usize];
        // The first and the last one rise out of the ground.
        let ends = [has(stone - 1), has(stone + 1)];
        let high = |step: usize| {
            let part = step as f32 / STEPS as f32;
            let first = if ends[0] { 1.0 } else { part };
            let last = if ends[1] { 1.0 } else { 1.0 - part };
            first.min(last)
        };
        for (side, last) in [-1.0, 1.0].into_iter().zip(&mut last) {
            // Rows across the stone, one behind the other.
            let row = |step: usize| -> Piece {
                let far = (stone as f32 + step as f32 / STEPS as f32) * each;
                let middle = line.at(far);
                let out = right_of(line.way(far)) * side;
                let border = flat(middle) + out * path.width * 0.5;
                let outer = border + out * CURB_WIDTH;
                // On the inside of a tight bend, the strip would fold over itself. Its end is then
                // closer to another part of the road than to its own.
                let least = path.width * 0.5 + CURB_WIDTH - FOLDED;
                if taken(outer) {
                    return Piece::Nothing;
                }
                if line.distance(outer) < least {
                    return Piece::Folded;
                }
                let mut corners = [(Vec3::ZERO, out); 4];
                for (corner, (away, up)) in corners.iter_mut().zip(PROFILE) {
                    let at = border + out * away;
                    let Some(ground) = place.height(at, middle.y) else {
                        return Piece::Nothing;
                    };
                    let up = if up > 0.0 { up * high(step) } else { up };
                    corner.0 = Vec3::new(at.x, ground + base + up, at.y);
                }
                Piece::Row(corners)
            };
            for step in 0..=STEPS {
                // The stone before ended here.
                if step == 0 && last.is_some() {
                    continue;
                }
                let to = match row(step) {
                    Piece::Row(row) => row,
                    Piece::Folded => continue,
                    Piece::Nothing => {
                        *last = None;
                        continue;
                    }
                };
                let Some(from) = last.replace(to) else {
                    continue;
                };
                for part in 0..PROFILE.len() - 1 {
                    let across = PROFILE[part + 1].0 - PROFILE[part].0;
                    let up = PROFILE[part + 1].1 - PROFILE[part].1;
                    let normal = |out: Vec2| Vec3::new(-out.x * up, across, -out.y * up);
                    let corners = [from[part], from[part + 1], to[part + 1], to[part]];
                    let [a, b, c, d] = corners.map(|(at, out)| {
                        place.push(&mut mesh, at, normal(out), Vec2::splat(0.5), color)
                    });
                    match side > 0.0 {
                        true => mesh.indices.extend([a, b, c, a, c, d]),
                        false => mesh.indices.extend([a, c, b, a, d, c]),
                    }
                }
            }
        }
    }
    mesh
}

/// What lies along both sides of a path. `taken` says where nothing may lie,
/// because another path goes there.
pub fn edges(
    path: &Pathway,
    kind: PathEdge,
    line: &Line,
    place: &Place,
    simple: bool,
    taken: impl Fn(Vec2) -> bool,
) -> Mesh {
    let mut mesh = Mesh::default();
    let count = (line.length() / 0.35).ceil().clamp(2.0, 4000.0) as usize;
    let border = |side: f32| -> Vec<Vec2> {
        let far = |index: usize| line.length() * index as f32 / count as f32;
        let out = path.width * 0.5 + 0.04;
        (0..=count)
            .map(|index| {
                let far = far(index);
                flat(line.at(far)) + right_of(line.way(far)) * (side * out)
            })
            .collect()
    };
    // The path is at the right hand of someone who follows each of them.
    let left = border(-1.0);
    let mut right = border(1.0);
    right.reverse();
    let middles: Vec<Vec3> = (0..=count)
        .map(|index| line.at(line.length() * index as f32 / count as f32))
        .collect();
    for side in [left, right] {
        let near = |at: Vec2| {
            let away = |middle: &Vec3| flat(*middle).distance_squared(at);
            let next = middles.iter().min_by(|a, b| away(a).total_cmp(&away(b)));
            next.map_or(0.0, |middle| middle.y)
        };
        let ground = |x: f32, z: f32| {
            let at = Vec2::new(x, z);
            // The inside of a tight bend is on the path itself.
            if taken(at) || line.distance(at) < path.width * 0.38 {
                return None;
            }
            place.height(at, near(at)).map(|height| height + place.lift)
        };
        let made = match simple {
            true => Mesh::simple_path_edge(kind, &side, ground).faceted(),
            false => Mesh::path_edge(kind, &side, ground),
        };
        let first = mesh.vertices.len() as u32;
        mesh.vertices
            .extend(made.vertices.into_iter().map(|mut vertex| {
                let at = place.inverse.transform_point3(Vec3::from(vertex.position));
                let normal = place.inverse.transform_vector3(Vec3::from(vertex.normal));
                vertex.position = at.into();
                vertex.normal = normal.normalize_or(Vec3::Y).into();
                vertex
            }));
        mesh.indices
            .extend(made.indices.into_iter().map(|index| index + first));
    }
    mesh
}
