//! Places, and copies that stand on them.

use std::collections::HashMap;

use glam::IVec3;
use real_engine::dice::Dice;
use real_engine::prelude::*;

use super::curves::places_along;
use super::{node, one, room_for, turned, Builtin, With, MOST_CORNERS, MOST_POINTS, POINTS};
use crate::field::{On, OnPoints};
use crate::points::{Point, Points};
use crate::shape::{across, triangles, Shape};
use crate::stored::blend;
use crate::value::Value;

/// So often it looks for places for all points that have none yet.
const ROUNDS: usize = 20;

#[rustfmt::skip]
pub const ALL: &[Builtin] = &[
    node(("row", "Row", POINTS), "(count: number = 5, step: place = [1, 0, 0], from: place): points",
        "So many places one after the other, each a step further", row),
    node(("grid", "Grid", POINTS),
        "(columns: number = 5, rows: number = 5, apart: number = 1): points",
        "Places in rows on the ground, around the middle", grid),
    node(("points along", "Along a curve", POINTS),
        "(curve: curve, apart: number = 1, upright: yes or no = true): points",
        "Places on a curve at about this distance from each other, from its beginning to its end. They look along it, and upright ones do not lean", along),
    node(("scatter", "Scatter on a surface", POINTS),
        "(shape: shape, count: number = 50, apart: number = 0, steepest: number = 180, density: each number = 1, upright: yes or no = true, seed: number = 1): points",
        "Random places on a surface, evenly spread. Keeps them so far apart, and off slopes that are steeper. Where the density is lower than 1 fewer of them stand, and none at 0. If there is no room, some are left out. Upright ones stand straight, the others as the surface does", scatter),
    node(("vary points", "Vary points", POINTS),
        "(points: points, move: place, turn: place, smallest: number = 1, largest: number = 1, seed: number = 1): points",
        "Moves and turns each one randomly, up to this much to both sides, and gives it a size between these two", vary),
    node(("thin out", "Thin out", POINTS), "(points: points, keep: each number = 0.5, seed: number = 1): points",
        "Keeps a random share of the points: all at 1, half of them at 0.5", thin_out),
    node(("move points", "Move points", POINTS),
        "(points: points, move: each place, turn: each place, size: each number = 1): points",
        "Moves, turns and scales each point, as seen from itself", move_points),
    node(("count points", "How many points", POINTS), "(points: points): number",
        "How many points there are", count),
    node(("place copies", "Place copies", POINTS), "(points: points, shape_n: shape, size: each number = 1, turn: each place, choice: each number = 0, seed: number = 1): shape",
        "A copy of the shape on every point. With several shapes, each point gets a random one, or the one with the number of its choice, counted from 1", place_copies),
];

fn row(with: &With) -> Result<Vec<Value>, String> {
    let count = with.whole("count", 0, usize::MAX);
    room_for(count, MOST_POINTS, "points")?;
    let (from, step) = (with.place("from"), with.place("step"));
    let points = (0..count).map(|i| Point::new(from + step * i as f32));
    one(Points::new(points.collect()))
}

fn grid(with: &With) -> Result<Vec<Value>, String> {
    let [columns, rows] = ["columns", "rows"].map(|name| with.whole(name, 0, MOST_POINTS));
    room_for(columns.saturating_mul(rows), MOST_POINTS, "points")?;
    let apart = with.size("apart");
    let at = |i: usize, count: usize| (i as f32 - (count as f32 - 1.0) * 0.5) * apart;
    let points = (0..rows).flat_map(|row| {
        (0..columns).map(move |column| Vec3::new(at(column, columns), 0.0, at(row, rows)))
    });
    one(Points::new(points.map(Point::new).collect()))
}

fn along(with: &With) -> Result<Vec<Value>, String> {
    let curve = with.curve("curve");
    let count = places_along(curve, with.size("apart"))?;
    let upright = with.flag("upright");
    let points = curve.even(count).into_iter().map(|frame| {
        let turn = match upright {
            // Only the direction on the ground counts.
            true => Quat::from_rotation_y(frame.ahead.x.atan2(frame.ahead.z)),
            false => frame.turn(),
        };
        Point {
            turn,
            ..Point::new(frame.at)
        }
    });
    one(Points::new(points.collect()))
}

/// Places that keep their distance, found by the box they are in.
struct Spread {
    apart: f32,
    boxes: HashMap<IVec3, Vec<Vec3>>,
}

impl Spread {
    fn is_free(&self, at: Vec3) -> bool {
        let own = self.own(at);
        for x in -1..=1 {
            for y in -1..=1 {
                for z in -1..=1 {
                    let near = self.boxes.get(&own.wrapping_add(IVec3::new(x, y, z)));
                    let mut near = near.into_iter().flatten();
                    if near.any(|other| other.distance(at) < self.apart) {
                        return false;
                    }
                }
            }
        }
        true
    }

    fn own(&self, at: Vec3) -> IVec3 {
        (at / self.apart).floor().as_ivec3()
    }

    fn add(&mut self, at: Vec3) {
        self.boxes.entry(self.own(at)).or_default().push(at);
    }
}

/// A triangle of a surface that points can stand on.
struct Ground {
    /// The area of all triangles up to this one, to find one by chance.
    until: f64,
    places: [u32; 3],
    normal: Vec3,
}

/// A place that chance chose, which may become a point.
struct Try {
    at: Vec3,
    normal: Vec3,
    /// The places around it, and how near it is to each.
    around: [(u32, f32); 3],
}

struct OnTries<'a> {
    tries: &'a [Try],
    shape: &'a Shape,
}

impl OnTries<'_> {
    /// What the surface stored, at each of them.
    fn blended(&self, values: &[Value]) -> Vec<Value> {
        let tries = self.tries.iter().map(|one| {
            let around = one.around;
            blend(&around.map(|(place, share)| (&values[place as usize], share)))
        });
        tries.collect()
    }
}

impl On for OnTries<'_> {
    fn name(&self) -> &'static str {
        "this shape"
    }

    fn count(&self) -> usize {
        self.tries.len()
    }

    fn positions(&self) -> Vec<Vec3> {
        self.tries.iter().map(|one| one.at).collect()
    }

    fn normals(&self) -> Vec<Vec3> {
        self.tries.iter().map(|one| one.normal).collect()
    }

    fn stored(&self, name: &str) -> Option<Vec<Value>> {
        let values = self.shape.stored.get(name)?;
        Some(self.blended(values))
    }
}

/// Every triangle that is flat enough.
fn grounds(shape: &Shape, steepest: f32) -> Vec<Ground> {
    let flattest = steepest.clamp(0.0, 180.0).to_radians().cos();
    let mut found = Vec::new();
    let mut area = 0.0;
    for (_, corners) in shape.faces() {
        let outline: Vec<Vec3> = corners.iter().map(|corner| shape.at(corner)).collect();
        for three in triangles(&outline) {
            let across = across(three.map(|i| outline[i]).into_iter());
            let normal = across.normalize_or_zero();
            // A little more, so that a flat face counts as flat.
            if normal == Vec3::ZERO || normal.y < flattest - 1e-5 {
                continue;
            }
            area += across.length() as f64;
            found.push(Ground {
                until: area,
                places: three.map(|i| corners[i].place),
                normal,
            });
        }
    }
    found
}

fn scatter(with: &With) -> Result<Vec<Value>, String> {
    let shape = with.shape("shape");
    let count = with.whole("count", 0, usize::MAX);
    room_for(count, MOST_POINTS, "points")?;
    let (apart, upright) = (with.size("apart"), with.flag("upright"));
    let grounds = grounds(shape, with.size("steepest"));
    let Some(area) = grounds.last().map(|last| last.until) else {
        return one(Points::default());
    };
    let mut dice = Dice::new(with.seed());
    let mut spread = (apart > 0.0).then(|| Spread {
        apart,
        boxes: HashMap::new(),
    });
    let mut kept: Vec<Try> = Vec::new();
    // Some do not find a place. As many are tried again, but not forever.
    for _ in 0..ROUNDS {
        if kept.len() == count {
            break;
        }
        let tries: Vec<Try> = (0..count)
            .map(|_| {
                let wanted = dice.roll() as f64 * area;
                let number = grounds.partition_point(|ground| ground.until <= wanted);
                let ground = &grounds[number.min(grounds.len() - 1)];
                // The root makes every place on it as likely as any other.
                let (out, side) = (dice.roll().sqrt(), dice.roll());
                let shares = [1.0 - out, out * (1.0 - side), out * side];
                let around = [0, 1, 2].map(|i| (ground.places[i], shares[i]));
                let parts = around.map(|(place, share)| shape.places()[place as usize] * share);
                Try {
                    at: parts.into_iter().sum(),
                    normal: ground.normal,
                    around,
                }
            })
            .collect();
        let on = OnTries {
            tries: &tries,
            shape,
        };
        let density = with.each("density", &on)?;
        for (i, one) in tries.into_iter().enumerate() {
            let is_wanted = dice.roll() < density.size(i);
            let mut free = spread.iter().map(|spread| spread.is_free(one.at));
            if kept.len() == count || !is_wanted || free.any(|is_free| !is_free) {
                continue;
            }
            if let Some(spread) = &mut spread {
                spread.add(one.at);
            }
            kept.push(one);
        }
    }
    let points = kept.iter().map(|one| Point {
        turn: match upright {
            true => Quat::IDENTITY,
            false => Quat::from_rotation_arc(Vec3::Y, one.normal).normalize(),
        },
        ..Point::new(one.at)
    });
    let mut points = Points::new(points.collect());
    let on = OnTries {
        tries: &kept,
        shape,
    };
    points.stored = shape.stored.each(|values| on.blended(values));
    one(points)
}

fn vary(with: &With) -> Result<Vec<Value>, String> {
    let mut points = with.points("points").clone();
    let (most, turn) = (with.place("move"), with.place("turn"));
    let (smallest, largest) = (with.size("smallest"), with.size("largest"));
    let mut dice = Dice::new(with.seed());
    for point in points.iter_mut() {
        // Always as many numbers for each, so that changing one setting does
        // not change what the others do.
        let mut about = |most: Vec3| most.map(|most| dice.about(1.0) * most);
        let (by, turn) = (about(most), about(turn));
        point.at += by;
        point.turn = (point.turn * turned(turn)).normalize();
        point.size *= dice.between(smallest, largest);
    }
    one(points)
}

fn thin_out(with: &With) -> Result<Vec<Value>, String> {
    let points = with.points("points");
    let keep = with.each("keep", &OnPoints(points))?;
    let mut dice = Dice::new(with.seed());
    let kept = (0..points.len()).filter(|i| dice.roll() < keep.size(*i));
    let kept: Vec<u32> = kept.map(|i| i as u32).collect();
    one(points.picked(&kept))
}

fn move_points(with: &With) -> Result<Vec<Value>, String> {
    let mut points = with.points("points").clone();
    let on = OnPoints(&points);
    let (by, turn) = (with.each("move", &on)?, with.each("turn", &on)?);
    let size = with.each("size", &on)?;
    for (i, point) in points.iter_mut().enumerate() {
        point.at += point.turn * (point.size * by.place(i));
        point.turn = (point.turn * turned(turn.place(i))).normalize();
        point.size *= size.size(i);
    }
    one(points)
}

fn count(with: &With) -> Result<Vec<Value>, String> {
    one(with.points("points").len() as f64)
}

fn place_copies(with: &With) -> Result<Vec<Value>, String> {
    let (points, shapes) = (with.points("points"), with.many_shapes());
    if shapes.is_empty() {
        return Err("connect at least one shape to copy".into());
    }
    let on = OnPoints(points);
    let (size, turn) = (with.each("size", &on)?, with.each("turn", &on)?);
    let choice = with.each("choice", &on)?;
    let mut dice = Dice::new(with.seed());
    let mut chosen: Vec<&Shape> = Vec::with_capacity(points.len());
    for i in 0..points.len() {
        let by_chance = (dice.roll() * shapes.len() as f32) as usize;
        let number = match choice.number(i).round() {
            0.0 => by_chance.min(shapes.len() - 1),
            wanted if wanted >= 1.0 && wanted <= shapes.len() as f64 => wanted as usize - 1,
            wanted => {
                let most = shapes.len();
                return Err(format!("there is no shape {wanted}, only 1 to {most}"));
            }
        };
        chosen.push(&shapes[number]);
    }
    let corners = chosen.iter().map(|shape| shape.corner_count()).sum();
    room_for(corners, MOST_CORNERS, "corners")?;
    let mut all = Shape::default();
    for (i, shape) in chosen.into_iter().enumerate() {
        let point = Point {
            turn: (points[i].turn * turned(turn.place(i))).normalize(),
            size: points[i].size * size.size(i),
            ..points[i]
        };
        if points.stored.is_empty() {
            all.add(shape, point.matrix());
            continue;
        }
        let mut copy = shape.clone();
        let theirs = points.stored.repeated(i, copy.places().len());
        copy.stored = copy.stored.or(theirs);
        all.add(&copy, point.matrix());
    }
    one(all)
}
