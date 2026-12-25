//! Finds triangles near a place or along a ray without looking at all of them.

use glam::DVec3;

use super::shape::Shape;

/// Boxes with at most so many triangles are not divided any more.
const LEAF: usize = 4;

#[derive(Clone, Copy)]
struct Node {
    low: DVec3,
    high: DVec3,
    /// The first triangle, or the first of the two boxes in it.
    first: u32,
    /// Zero for a box that holds boxes.
    count: u32,
    /// Along which axis the boxes in it follow each other.
    axis: u32,
}

/// A triangle, ready for rays.
#[derive(Clone, Copy)]
struct Solid {
    corner: DVec3,
    sides: [DVec3; 2],
    normal: DVec3,
    both_sides: bool,
    see_through: bool,
    /// Part of something closed, which has an inside.
    closed: bool,
}

pub struct Tree {
    nodes: Vec<Node>,
    /// The numbers of the triangles in the order of the boxes.
    order: Vec<u32>,
    solids: Vec<Solid>,
}

impl Tree {
    /// `closed` says for each triangle whether it belongs to something closed.
    pub fn new(shape: &Shape, closed: &[bool]) -> Self {
        let boxes: Vec<(DVec3, DVec3)> = shape
            .faces
            .iter()
            .map(|face| super::bounds(shape.corners(face)))
            .collect();
        let middles: Vec<DVec3> = boxes.iter().map(|(low, high)| low + high).collect();
        let mut order: Vec<u32> = (0..shape.faces.len() as u32).collect();
        let mut nodes = vec![Node {
            low: DVec3::INFINITY,
            high: DVec3::NEG_INFINITY,
            first: 0,
            count: order.len() as u32,
            axis: 0,
        }];
        let mut todo = vec![0];
        while let Some(index) = todo.pop() {
            let Node { first, count, .. } = nodes[index];
            let range = first as usize..(first + count) as usize;
            let own = &mut order[range];
            let (mut low, mut high) = (DVec3::INFINITY, DVec3::NEG_INFINITY);
            for face in own.iter() {
                let (from, to) = boxes[*face as usize];
                (low, high) = (low.min(from), high.max(to));
            }
            (nodes[index].low, nodes[index].high) = (low, high);
            if own.len() <= LEAF {
                continue;
            }
            // In half along the longest side.
            let (from, to) = super::bounds(own.iter().map(|face| middles[*face as usize]));
            let axis = (to - from).max_position();
            let half = own.len() / 2;
            own.select_nth_unstable_by(half, |a, b| {
                let [x, y] = [a, b].map(|face| middles[*face as usize][axis]);
                x.total_cmp(&y).then(a.cmp(b))
            });
            let children = nodes.len();
            for (first, count) in [
                (first, half as u32),
                (first + half as u32, count - half as u32),
            ] {
                nodes.push(Node {
                    first,
                    count,
                    ..nodes[index]
                });
            }
            nodes[index].first = children as u32;
            nodes[index].count = 0;
            nodes[index].axis = axis as u32;
            todo.extend([children, children + 1]);
        }
        let solids = order.iter().map(|face| {
            let closed = closed[*face as usize];
            let face = &shape.faces[*face as usize];
            let [a, b, c] = shape.corners(face);
            let cover = shape.covers[face.cover as usize];
            Solid {
                corner: a,
                sides: [b - a, c - a],
                normal: (b - a).cross(c - a),
                both_sides: cover.both_sides,
                see_through: cover.see_through,
                closed,
            }
        });
        Self {
            solids: solids.collect(),
            nodes,
            order,
        }
    }

    /// Whether one who looks at the start of a ray from its far end sees
    /// something else instead. Triangles do not show from behind, so those
    /// that the ray goes into from the front are no obstacle.
    pub fn is_blocked(&self, from: DVec3, way: DVec3) -> bool {
        self.along(from, way, |solid| solid.stops(from, way))
    }

    /// Whether a place is inside of something closed.
    pub fn is_inside(&self, place: DVec3) -> bool {
        // Ways that no part is likely to lie along. A ray that meets an edge
        // can count wrong, so most of them have to agree.
        const WAYS: [DVec3; 3] = [
            DVec3::new(0.317, 0.851, 0.419),
            DVec3::new(-0.743, 0.233, 0.627),
            DVec3::new(0.511, -0.389, -0.766),
        ];
        let inside = |way: DVec3| {
            let mut depth = 0;
            self.along(place, way, |solid| {
                if solid.closed && solid.is_hit(place, way, 0.0) {
                    depth += if solid.normal.dot(way) > 0.0 { 1 } else { -1 };
                }
                false
            });
            depth > 0
        };
        let first = inside(WAYS[0]);
        let second = inside(WAYS[1]);
        if first == second {
            first
        } else {
            inside(WAYS[2])
        }
    }

    /// Goes through the triangles whose boxes a ray meets, until one is found.
    fn along(&self, from: DVec3, way: DVec3, mut found: impl FnMut(&Solid) -> bool) -> bool {
        // Never divides by zero, which would hide boxes that lie along the ray.
        let over = DVec3::select(way.cmpeq(DVec3::ZERO), DVec3::splat(1e-200), way).recip();
        let mut stack = [0u32; 64];
        let mut height = 1;
        while height > 0 {
            height -= 1;
            let node = &self.nodes[stack[height] as usize];
            // Both ends of the ray in the box, side by side.
            let (a, b) = ((node.low - from) * over, (node.high - from) * over);
            let (enter, leave) = (a.min(b).max_element(), a.max(b).min_element());
            if leave < 0.0 || enter > leave * (1.0 + 1e-9) {
                continue;
            }
            if node.count == 0 {
                // The closer one first: what is close hides the most.
                let is_back = (way[node.axis as usize] < 0.0) as u32;
                stack[height] = node.first + 1 - is_back;
                stack[height + 1] = node.first + is_back;
                height += 2;
                continue;
            }
            let range = node.first as usize..(node.first + node.count) as usize;
            if self.solids[range].iter().any(&mut found) {
                return true;
            }
        }
        false
    }

    /// The triangles whose boxes touch this one.
    pub fn near(&self, low: DVec3, high: DVec3, found: &mut Vec<u32>) {
        found.clear();
        let mut stack = vec![0u32];
        while let Some(index) = stack.pop() {
            let node = &self.nodes[index as usize];
            if node.low.cmpgt(high).any() || node.high.cmplt(low).any() {
                continue;
            }
            if node.count == 0 {
                stack.extend([node.first, node.first + 1]);
            } else {
                let range = node.first as usize..(node.first + node.count) as usize;
                found.extend(&self.order[range]);
            }
        }
        // In the order of the triangles, whatever the boxes are.
        found.sort_unstable();
    }
}

impl Solid {
    /// Whether it hides what is behind it from one who looks against the ray.
    fn stops(&self, from: DVec3, way: DVec3) -> bool {
        // A ray between two triangles must hit one of them.
        const EDGE: f64 = 1e-9;
        !self.see_through
            && (self.both_sides || self.normal.dot(way) > 0.0)
            && self.is_hit(from, way, EDGE)
    }

    /// `edge` is how far beside it still counts, as a share of its sides.
    fn is_hit(&self, from: DVec3, way: DVec3, edge: f64) -> bool {
        let along = self.normal.dot(way);
        if along == 0.0 {
            return false;
        }
        let over = 1.0 / along;
        let start = self.corner - from;
        if start.dot(self.normal) * over <= 0.0 {
            return false;
        }
        let turned = start.cross(way);
        let u = turned.dot(self.sides[1]) * over;
        let v = -turned.dot(self.sides[0]) * over;
        u >= -edge && v >= -edge && u + v <= 1.0 + edge
    }
}
