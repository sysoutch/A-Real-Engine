//! Keeps figures from walking into each other.
//!
//! Everybody looks which speeds would lead to a collision within the next
//! seconds, and takes the one closest to what it wants that does not. Both
//! sides do half of it. This is ORCA (Jur van den Berg and others,
//! "Reciprocal n-body collision avoidance", 2011), written anew.

use real_engine::glam::Vec2;

/// Someone or something to keep away from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Other {
    pub at: Vec2,
    pub velocity: Vec2,
    pub radius: f32,
    /// How much of the work it leaves to us: a half for those that do the same.
    pub share: f32,
    /// How many seconds to look ahead.
    pub ahead: f32,
}

/// A line that says which speeds are good: those to its left.
#[derive(Debug, Clone, Copy)]
struct Line {
    point: Vec2,
    way: Vec2,
}

/// How quickly two that already touch move apart, in seconds.
const APART: f32 = 0.3;
const TINY: f32 = 1e-5;

fn line(at: Vec2, velocity: Vec2, radius: f32, other: &Other) -> Line {
    let way = other.at - at;
    let relative = velocity - other.velocity;
    let far = way.length_squared();
    let radius = radius + other.radius;
    let square = radius * radius;
    let from_circle = |ahead: f32| {
        let w = relative - way / ahead;
        let length = w.length();
        let unit = if length > TINY { w / length } else { Vec2::X };
        (Vec2::new(unit.y, -unit.x), unit * (radius / ahead - length))
    };
    let (way, change) = if far > square {
        let w = relative - way / other.ahead;
        let along = w.dot(way);
        if along < 0.0 && along * along > square * w.length_squared() {
            from_circle(other.ahead)
        } else {
            // The sides of the cone of speeds that lead to a collision.
            let leg = (far - square).sqrt();
            let side = if way.perp_dot(w) > 0.0 {
                Vec2::new(way.x * leg - way.y * radius, way.x * radius + way.y * leg) / far
            } else {
                -Vec2::new(way.x * leg + way.y * radius, -way.x * radius + way.y * leg) / far
            };
            (side, side * relative.dot(side) - relative)
        }
    } else {
        from_circle(APART)
    };
    Line {
        point: velocity + change * other.share,
        way,
    }
}

/// The best speed on one line that all lines before it allow.
fn on_line(lines: &[Line], index: usize, most: f32, wanted: Vec2, far: bool) -> Option<Vec2> {
    let line = lines[index];
    let along = line.point.dot(line.way);
    let inside = along * along + most * most - line.point.length_squared();
    if inside < 0.0 {
        return None;
    }
    let root = inside.sqrt();
    let (mut left, mut right) = (-along - root, -along + root);
    for other in &lines[..index] {
        let below = line.way.perp_dot(other.way);
        let above = other.way.perp_dot(line.point - other.point);
        if below.abs() <= TINY {
            if above < 0.0 {
                return None;
            }
            continue;
        }
        let part = above / below;
        if below >= 0.0 {
            right = right.min(part);
        } else {
            left = left.max(part);
        }
        if left > right {
            return None;
        }
    }
    let part = if far {
        if wanted.dot(line.way) > 0.0 {
            right
        } else {
            left
        }
    } else {
        line.way.dot(wanted - line.point).clamp(left, right)
    };
    Some(line.point + line.way * part)
}

/// The best speed that all lines allow, or the first line where there is none
/// with the best speed so far.
fn on_all(lines: &[Line], most: f32, wanted: Vec2, far: bool) -> (Vec2, Option<usize>) {
    let mut result = match far {
        true => wanted * most,
        false => wanted.clamp_length_max(most),
    };
    for (index, line) in lines.iter().enumerate() {
        if line.way.perp_dot(line.point - result) > 0.0 {
            match on_line(lines, index, most, wanted, far) {
                Some(better) => result = better,
                None => return (result, Some(index)),
            }
        }
    }
    (result, None)
}

/// How far away something that nobody walks through is, in one direction.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Wall {
    pub way: Vec2,
    pub far: f32,
}

/// How long it may take to come to a wall, in seconds. Longer would keep
/// figures from going around corners.
const AT_WALL: f32 = 0.1;

/// The speed closest to `wanted` that hits nobody.
pub(crate) fn steer(
    at: Vec2,
    velocity: Vec2,
    radius: f32,
    wanted: Vec2,
    most: f32,
    walls: &[Wall],
    others: &[Other],
) -> Vec2 {
    let hard = walls.iter().map(|wall| Line {
        point: wall.way * (wall.far / AT_WALL),
        way: Vec2::new(-wall.way.y, wall.way.x),
    });
    let others = others.iter().map(|other| line(at, velocity, radius, other));
    let lines: Vec<Line> = hard.chain(others).collect();
    let (mut result, failed) = on_all(&lines, most, wanted, false);
    let Some(failed) = failed else {
        return result;
    };
    // It is too crowded for everybody to be happy. Take what is the least bad.
    let mut worst = 0.0;
    for index in failed..lines.len() {
        let line = lines[index];
        if line.way.perp_dot(line.point - result) <= worst {
            continue;
        }
        // Others can be touched if there is no other way, but walls stay.
        let mut between = Vec::with_capacity(index);
        between.extend_from_slice(&lines[..walls.len().min(index)]);
        for other in &lines[between.len()..index] {
            let turn = line.way.perp_dot(other.way);
            let point = if turn.abs() <= TINY {
                if line.way.dot(other.way) > 0.0 {
                    continue;
                }
                (line.point + other.point) * 0.5
            } else {
                let part = other.way.perp_dot(line.point - other.point) / turn;
                line.point + line.way * part
            };
            let way = (other.way - line.way).normalize_or(line.way);
            between.push(Line { point, way });
        }
        let left = Vec2::new(-line.way.y, line.way.x);
        if let (better, None) = on_all(&between, most, left, true) {
            result = better;
        }
        worst = line.way.perp_dot(line.point - result);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_that_meet_go_around_each_other() {
        let mut at = [Vec2::new(-4.0, 0.0), Vec2::new(4.0, 0.05)];
        let goals = [Vec2::new(4.0, 0.0), Vec2::new(-4.0, 0.0)];
        let mut speeds = [Vec2::ZERO; 2];
        let mut closest = f32::MAX;
        for _ in 0..300 {
            let old = (at, speeds);
            for me in 0..2 {
                let other = Other {
                    at: old.0[1 - me],
                    velocity: old.1[1 - me],
                    radius: 0.5,
                    share: 0.5,
                    ahead: 1.5,
                };
                let wanted = (goals[me] - old.0[me]).clamp_length_max(3.0);
                speeds[me] = steer(old.0[me], old.1[me], 0.5, wanted, 3.0, &[], &[other]);
                at[me] += speeds[me] / 60.0;
            }
            closest = closest.min(at[0].distance(at[1]));
        }
        assert!(closest > 0.98, "{closest}");
        assert!(
            at[0].distance(goals[0]) < 0.2 && at[1].distance(goals[1]) < 0.2,
            "{at:?}"
        );
    }

    #[test]
    fn a_circle_changes_sides() {
        const COUNT: usize = 40;
        let mut at = [Vec2::ZERO; COUNT];
        for (index, at) in at.iter_mut().enumerate() {
            *at = Vec2::from_angle(index as f32 * std::f32::consts::TAU / COUNT as f32) * 10.0;
        }
        let goals = at.map(|at| -at);
        let mut speeds = [Vec2::ZERO; COUNT];
        let mut closest = f32::MAX;
        for _ in 0..1800 {
            let old = (at, speeds);
            for me in 0..COUNT {
                let others = (0..COUNT).filter(|other| *other != me).map(|other| Other {
                    at: old.0[other],
                    velocity: old.1[other],
                    radius: 0.4,
                    share: 0.5,
                    ahead: 1.4,
                });
                let others: Vec<Other> = others.collect();
                let wanted = (goals[me] - old.0[me]).clamp_length_max(3.0);
                let wanted = wanted + wanted.perp() * 0.02;
                speeds[me] = steer(old.0[me], old.1[me], 0.4, wanted, 3.0, &[], &others);
                at[me] += speeds[me] / 60.0;
            }
            for a in 0..COUNT {
                for b in 0..a {
                    closest = closest.min(at[a].distance(at[b]));
                }
            }
        }
        let there = (0..COUNT)
            .filter(|me| at[*me].distance(goals[*me]) < 0.5)
            .count();
        assert!(closest > 0.6 && there == COUNT, "{closest} {there}");
    }
}
