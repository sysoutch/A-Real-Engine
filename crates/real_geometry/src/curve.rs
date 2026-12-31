//! Lines through places.

use real_engine::prelude::*;
use serde::{Deserialize, Serialize};

/// Straight from place to place. Soft lines have many places.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Curve {
    pub points: Vec<Vec3>,
    /// Leads from the last place back to the first.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub closed: bool,
}

/// Places closer than this are the same. In meters.
const NEAR: f32 = 1e-5;
/// Less upright than this has no direction to the side that can be trusted.
const STEEP: f32 = 1e-3;
/// At a sharp bend, the outer side is drawn out up to so many times.
const LONGEST_MITER: f32 = 2.5;

/// Somewhere on a curve, with the directions there.
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    pub at: Vec3,
    pub side: Vec3,
    pub up: Vec3,
    pub ahead: Vec3,
    /// How far along the curve it is, in meters.
    pub far: f32,
    /// Towards the outside of a bend, and how much further away things are
    /// there, so that the parts before and after it keep their width.
    miter: (Vec3, f32),
}

impl Frame {
    /// A place beside the curve.
    pub fn place(&self, side: f32, up: f32) -> Vec3 {
        let away = self.side * side + self.up * up;
        let (way, longer) = self.miter;
        self.at + away + way * away.dot(way) * (longer - 1.0)
    }

    /// Turns what looks along Z so that it looks along the curve.
    pub fn turn(&self) -> Quat {
        Quat::from_mat3(&glam::Mat3::from_cols(self.side, self.up, self.ahead)).normalize()
    }
}

impl Curve {
    pub fn new(points: Vec<Vec3>, closed: bool) -> Self {
        Self { points, closed }
    }

    /// The same without places that lie on the one before.
    pub fn clean(&self) -> Self {
        let mut points: Vec<Vec3> = Vec::with_capacity(self.points.len());
        for point in &self.points {
            if points
                .last()
                .is_none_or(|last| last.distance(*point) > NEAR)
            {
                points.push(*point);
            }
        }
        while self.closed
            && points.len() > 1
            && points[0].distance(points[points.len() - 1]) <= NEAR
        {
            points.pop();
        }
        // Two places have no way around.
        let closed = self.closed && points.len() > 2;
        Self { points, closed }
    }

    /// Each straight piece.
    pub fn pieces(&self) -> impl Iterator<Item = (Vec3, Vec3)> + '_ {
        let count = self.points.len();
        let pieces = match self.closed {
            true => count,
            false => count.saturating_sub(1),
        };
        (0..pieces).map(move |i| (self.points[i], self.points[(i + 1) % count]))
    }

    pub fn length(&self) -> f32 {
        self.pieces().map(|(a, b)| a.distance(b)).sum()
    }

    /// A soft line through the same places (a Catmull-Rom spline), with `steps`
    /// pieces from one to the next.
    pub fn soft(&self, steps: usize) -> Self {
        let count = self.points.len();
        if count < 3 || steps < 2 {
            return self.clone();
        }
        let at = |i: isize| match self.closed {
            true => self.points[i.rem_euclid(count as isize) as usize],
            false => self.points[i.clamp(0, count as isize - 1) as usize],
        };
        let gaps = if self.closed { count } else { count - 1 };
        let mut points = Vec::with_capacity(gaps * steps + 1);
        for gap in 0..gaps as isize {
            let [a, b, c, d] = [gap - 1, gap, gap + 1, gap + 2].map(at);
            for step in 0..steps {
                let t = step as f32 / steps as f32;
                let (t2, t3) = (t * t, t * t * t);
                points.push(
                    a * (-0.5 * t3 + t2 - 0.5 * t)
                        + b * (1.5 * t3 - 2.5 * t2 + 1.0)
                        + c * (-1.5 * t3 + 2.0 * t2 + 0.5 * t)
                        + d * (0.5 * t3 - 0.5 * t2),
                );
            }
        }
        if !self.closed {
            points.push(self.points[count - 1]);
        }
        Self::new(points, self.closed)
    }

    /// So many places at the same distance from each other. Those of an open
    /// curve begin and end where it does. They look along the straight piece
    /// that they are on, not into the bend.
    pub fn even(&self, count: usize) -> Vec<Frame> {
        let line = self.clean();
        let mut length = 0.0;
        let pieces: Vec<(f32, Vec3, Vec3)> = line
            .pieces()
            .map(|(a, b)| {
                let start = length;
                length += a.distance(b);
                (start, a, b)
            })
            .collect();
        if pieces.is_empty() {
            return Vec::new();
        }
        let gaps = match line.closed {
            true => count,
            false => count.saturating_sub(1),
        };
        let mut side = Vec3::X;
        (0..count)
            .map(|i| {
                let far = length * i as f32 / gaps.max(1) as f32;
                let before = pieces.partition_point(|(start, ..)| *start <= far);
                let (start, a, b) = pieces[before.max(1) - 1];
                let ahead = (b - a).normalize_or(Vec3::Z);
                // Where it goes straight up, the side stays as it was.
                side = match upright(ahead) {
                    Some((side, _)) => side,
                    None => side
                        .reject_from_normalized(ahead)
                        .normalize_or(ahead.any_orthonormal_vector()),
                };
                let part = ((far - start) / a.distance(b)).clamp(0.0, 1.0);
                Frame {
                    at: a.lerp(b, part),
                    side,
                    up: ahead.cross(side),
                    ahead,
                    far,
                    miter: (Vec3::ZERO, 1.0),
                }
            })
            .collect()
    }

    /// The directions at each place. `keep_up` keeps the up side up, as for a
    /// rail or a road. Otherwise they turn as little as possible, as for a
    /// cable. The curve has to be clean.
    pub fn frames(&self, keep_up: bool) -> Vec<Frame> {
        let count = self.points.len();
        if count < 2 {
            return Vec::new();
        }
        let ways: Vec<Vec3> = self
            .pieces()
            .map(|(a, b)| (b - a).normalize_or(Vec3::Z))
            .collect();
        let mut frames: Vec<Frame> = Vec::with_capacity(count);
        let mut far = 0.0;
        for (i, at) in self.points.iter().enumerate() {
            let (before, after) = match self.closed {
                true => (ways[(i + count - 1) % count], ways[i]),
                false => (ways[i.saturating_sub(1)], ways[i.min(count - 2)]),
            };
            let ahead = (before + after).normalize_or(after);
            let outside = (before - after).reject_from_normalized(ahead);
            // Half of the bend decides how much further its corner is.
            let longer = (1.0 / before.dot(ahead).max(1.0 / LONGEST_MITER)).min(LONGEST_MITER);
            let carried = frames.last().map(|last: &Frame| {
                Quat::from_rotation_arc(last.ahead, ahead).normalize() * last.side
            });
            let kept = if keep_up { upright(ahead) } else { None };
            let (side, up) = kept.unwrap_or_else(|| {
                let side = carried.or(upright(ahead).map(|(side, _)| side));
                let side = side.unwrap_or(Vec3::X).reject_from_normalized(ahead);
                let side = side.normalize_or(ahead.any_orthonormal_vector());
                (side, ahead.cross(side))
            });
            if i > 0 {
                far += at.distance(self.points[i - 1]);
            }
            frames.push(Frame {
                at: *at,
                side,
                up,
                ahead,
                far,
                miter: (outside.normalize_or_zero(), longer),
            });
        }
        if self.closed && !keep_up {
            self.untwist(&mut frames);
        }
        frames
    }

    /// Once around, directions that turn as little as possible come back a
    /// little turned. Every place takes its share of that.
    fn untwist(&self, frames: &mut [Frame]) {
        let (first, last) = (frames[0], frames[frames.len() - 1]);
        let back = Quat::from_rotation_arc(last.ahead, first.ahead).normalize() * last.side;
        let twist = back.dot(first.up).atan2(back.dot(first.side));
        let length = self.length();
        for frame in frames {
            let turn = Quat::from_axis_angle(frame.ahead, -twist * frame.far / length);
            frame.side = turn * frame.side;
            frame.up = turn * frame.up;
        }
    }
}

/// To the side and up, for something that looks ahead and stands upright.
fn upright(ahead: Vec3) -> Option<(Vec3, Vec3)> {
    let side = Vec3::Y.cross(ahead);
    if side.length() < STEEP {
        return None;
    }
    let side = side.normalize();
    Some((side, ahead.cross(side)))
}
