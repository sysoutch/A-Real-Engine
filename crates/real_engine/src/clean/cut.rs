//! Cuts a triangle along the lines where others go through it or touch it.

use glam::DVec3;

/// Where a triangle meets the plane of another: a line, or all of its sides
/// when it lies in that plane.
pub enum Meeting {
    None,
    Line(DVec3, DVec3),
    Flat,
}

/// `normal` is one long, and `place` lies in its plane. What is closer to it
/// than `flat` lies in it.
pub fn meet(place: DVec3, normal: DVec3, other: &[DVec3; 3], flat: f64) -> Meeting {
    let high = other.map(|at| {
        let high = (at - place).dot(normal);
        if high.abs() <= flat {
            0.0
        } else {
            high
        }
    });
    if high.iter().all(|high| *high == 0.0) {
        return Meeting::Flat;
    }
    let mut ends = [DVec3::ZERO; 3];
    let mut count = 0;
    for i in 0..3 {
        let j = (i + 1) % 3;
        if high[i] == 0.0 {
            ends[count] = other[i];
            count += 1;
        } else if high[i] * high[j] < 0.0 {
            // From the same end for both triangles that share this side.
            let (a, b) = if high[i] < high[j] { (i, j) } else { (j, i) };
            ends[count] = other[a].lerp(other[b], high[a] / (high[a] - high[b]));
            count += 1;
        }
    }
    match count {
        2 => Meeting::Line(ends[0], ends[1]),
        _ => Meeting::None,
    }
}

enum Node {
    Piece(Vec<DVec3>),
    Halves(usize, usize),
}

/// A triangle in pieces. Each cut divides one into two, so what is whole after
/// all can be put together again.
pub struct Pieces {
    nodes: Vec<Node>,
    normal: DVec3,
    flat: f64,
}

/// More pieces than this do not make anything better.
const MOST_NODES: usize = 8000;

impl Pieces {
    pub fn new(corners: [DVec3; 3], normal: DVec3, flat: f64) -> Self {
        Self {
            nodes: vec![Node::Piece(corners.to_vec())],
            normal,
            flat,
        }
    }

    pub fn is_whole(&self) -> bool {
        self.nodes.len() == 1
    }

    /// Cuts the pieces that the line from one place to another goes through.
    pub fn cut(&mut self, from: DVec3, to: DVec3) {
        let Some(way) = (to - from).try_normalize() else {
            return;
        };
        let across = way.cross(self.normal);
        for index in 0..self.nodes.len() {
            if self.nodes.len() >= MOST_NODES {
                return;
            }
            let Node::Piece(piece) = &self.nodes[index] else {
                continue;
            };
            if !self.goes_through(piece, from, to) {
                continue;
            }
            let Some([left, right]) = halves(piece, from, across, self.flat) else {
                continue;
            };
            let first = self.nodes.len();
            self.nodes.extend([Node::Piece(left), Node::Piece(right)]);
            self.nodes[index] = Node::Halves(first, first + 1);
        }
    }

    fn goes_through(&self, piece: &[DVec3], from: DVec3, to: DVec3) -> bool {
        let (mut enter, mut leave) = (0.0f64, 1.0f64);
        for (i, a) in piece.iter().enumerate() {
            let b = piece[(i + 1) % piece.len()];
            let Some(inward) = self.normal.cross(b - *a).try_normalize() else {
                continue;
            };
            let [start, end] = [from, to].map(|at| (at - *a).dot(inward) - self.flat);
            if start < 0.0 && end < 0.0 {
                return false;
            }
            if start < 0.0 {
                enter = enter.max(start / (start - end));
            } else if end < 0.0 {
                leave = leave.min(start / (start - end));
            }
        }
        (leave - enter) * from.distance(to) > self.flat
    }

    /// Whether `fits` is true for any piece.
    pub fn any(&self, mut fits: impl FnMut(&[DVec3]) -> bool) -> bool {
        self.nodes.iter().any(|node| match node {
            Node::Piece(piece) => fits(piece),
            Node::Halves(..) => false,
        })
    }

    /// The smallest pieces for which `fits` is true, and whether it is for all.
    pub fn those(&self, mut fits: impl FnMut(&[DVec3]) -> bool) -> (bool, Vec<&[DVec3]>) {
        let mut all = true;
        let mut found = Vec::new();
        for node in &self.nodes {
            if let Node::Piece(piece) = node {
                match fits(piece) {
                    true => found.push(&piece[..]),
                    false => all = false,
                }
            }
        }
        (all, found)
    }

    /// The largest pieces of which every part fits. `true` if that is all of it.
    pub fn keep(&self, mut fits: impl FnMut(&[DVec3]) -> bool) -> (bool, Vec<Vec<DVec3>>) {
        // What a piece is divided into always comes after it.
        let mut good = vec![false; self.nodes.len()];
        let mut whole = vec![Vec::new(); self.nodes.len()];
        for index in (0..self.nodes.len()).rev() {
            match &self.nodes[index] {
                Node::Piece(piece) => {
                    good[index] = fits(piece);
                    if good[index] {
                        whole[index] = piece.clone();
                    }
                }
                Node::Halves(a, b) => {
                    good[index] = good[*a] && good[*b];
                    if good[index] {
                        whole[index] = together(&whole[*a], &whole[*b], self.normal);
                        // Rounding can leave a piece that is not round any more.
                        good[index] = !whole[index].is_empty();
                    }
                }
            }
        }
        let mut found = Vec::new();
        let mut todo = vec![0];
        while let Some(index) = todo.pop() {
            match &self.nodes[index] {
                _ if good[index] => found.push(std::mem::take(&mut whole[index])),
                Node::Halves(a, b) => todo.extend([*b, *a]),
                Node::Piece(_) => {}
            }
        }
        (good[0], found)
    }
}

/// Both sides of a line, which go around in the same way.
pub fn halves(piece: &[DVec3], at: DVec3, across: DVec3, flat: f64) -> Option<[Vec<DVec3>; 2]> {
    let away: Vec<f64> = piece
        .iter()
        .map(|place| {
            let away = (*place - at).dot(across);
            if away.abs() <= flat {
                0.0
            } else {
                away
            }
        })
        .collect();
    if !away.iter().any(|away| *away > 0.0) || !away.iter().any(|away| *away < 0.0) {
        return None;
    }
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for (i, place) in piece.iter().enumerate() {
        let j = (i + 1) % piece.len();
        if away[i] >= 0.0 {
            left.push(*place);
        }
        if away[i] <= 0.0 {
            right.push(*place);
        }
        if away[i] * away[j] < 0.0 {
            let (a, b) = if away[i] < away[j] { (i, j) } else { (j, i) };
            let between = piece[a].lerp(piece[b], away[a] / (away[a] - away[b]));
            left.push(between);
            right.push(between);
        }
    }
    (left.len() > 2 && right.len() > 2).then_some([left, right])
}

/// Two pieces that were one before. Their common line has the same places in
/// both, one after the other.
fn together(a: &[DVec3], b: &[DVec3], normal: DVec3) -> Vec<DVec3> {
    for i in 0..a.len() {
        let next = (i + 1) % a.len();
        let start = b.iter().position(|place| *place == a[next]);
        let Some(start) = start.filter(|start| b[(start + 1) % b.len()] == a[i]) else {
            continue;
        };
        // Around the first one from `next` to `i`, then on around the other.
        let first = (0..a.len()).map(|step| a[(next + step) % a.len()]);
        let second = (2..b.len()).map(|step| b[(start + step) % b.len()]);
        let all: Vec<DVec3> = first.chain(second).collect();
        // Places where only the line ended lie straight between two others.
        let turns = |i: usize| {
            let (before, here) = (all[(i + all.len() - 1) % all.len()], all[i]);
            let after = all[(i + 1) % all.len()];
            let (x, y) = ((here - before).normalize(), (after - here).normalize());
            x.cross(y).dot(normal) > 1e-9
        };
        let needed = (0..all.len()).filter(|i| turns(*i)).map(|i| all[i]);
        let needed: Vec<DVec3> = needed.collect();
        return if needed.len() > 2 { needed } else { Vec::new() };
    }
    Vec::new()
}

/// Divides something round, whose places may also lie on its straight sides,
/// into triangles that all have a size. Gives numbers of its places.
pub fn triangles(around: &[DVec3], normal: DVec3) -> Vec<[usize; 3]> {
    let mut left: Vec<usize> = (0..around.len()).collect();
    let mut found = Vec::with_capacity(around.len());
    let area = |a: usize, b: usize, c: usize| {
        let [a, b, c] = [a, b, c].map(|i| around[i]);
        (b - a).cross(c - a).dot(normal)
    };
    let largest = around
        .iter()
        .map(|place| place.distance_squared(around[0]))
        .fold(0.0, f64::max);
    let least = largest * 1e-12;
    while left.len() > 3 {
        let count = left.len();
        let mut best: Option<(f64, usize)> = None;
        for i in 0..count {
            let (a, b, c) = (
                left[(i + count - 1) % count],
                left[i],
                left[(i + 1) % count],
            );
            let size = area(a, b, c);
            if size <= least {
                continue;
            }
            // Nothing that is left may lie on the new side.
            let blocked = left.iter().any(|&other| {
                other != a && other != b && other != c && area(c, a, other).abs() <= least
            });
            if blocked && count > 4 || count == 4 && area(a, c, left[(i + 2) % count]) <= least {
                continue;
            }
            let [x, y, z] = [a, b, c].map(|i| around[i]);
            let sides = x.distance_squared(y) + y.distance_squared(z) + z.distance_squared(x);
            let shape = size / sides;
            if best.is_none_or(|(known, _)| shape > known) {
                best = Some((shape, i));
            }
        }
        let Some((_, i)) = best else {
            break;
        };
        found.push([
            left[(i + count - 1) % count],
            left[i],
            left[(i + 1) % count],
        ]);
        left.remove(i);
    }
    // What has no good corner any more is almost a line. It still closes what
    // is around it.
    found.extend((2..left.len()).map(|i| [left[0], left[i - 1], left[i]]));
    found
}
