//! Divides faces into triangles.

use real_engine::prelude::*;

use super::across;

/// Divides an outline into triangles, always two fewer than it has corners, so
/// that a closed shape stays closed. Gives numbers of its corners. The outline
/// may have bays, but must not cross itself.
pub fn triangles(outline: &[Vec3]) -> Vec<[usize; 3]> {
    let count = outline.len();
    match count {
        0..=2 => return Vec::new(),
        3 => return vec![[0, 1, 2]],
        _ => {}
    }
    let normal = across(outline.iter().copied()).normalize_or(Vec3::Y);
    if count == 4 {
        return quad(outline, normal);
    }
    let (side, up) = normal.any_orthonormal_pair();
    let flat: Vec<Vec2> = outline
        .iter()
        .map(|at| Vec2::new((*at - outline[0]).dot(side), (*at - outline[0]).dot(up)))
        .collect();
    // Seen from the front, the pair turns counter-clockwise.
    debug_assert!(side.cross(up).dot(normal) > 0.0);
    if is_round(&flat) {
        return strips(count);
    }
    cut_ears(&flat)
}

/// Along the diagonal that leaves two triangles with a front, and along the
/// shorter one if both do.
fn quad(outline: &[Vec3], normal: Vec3) -> Vec<[usize; 3]> {
    let ways = [[[0, 1, 2], [0, 2, 3]], [[1, 2, 3], [1, 3, 0]]];
    let worst = |way: &[[usize; 3]; 2]| {
        let areas = way.map(|three| {
            let [a, b, c] = three.map(|i| outline[i]);
            (b - a).cross(c - a).dot(normal)
        });
        areas[0].min(areas[1])
    };
    let long = [(0, 2), (1, 3)].map(|(a, b)| outline[a].distance_squared(outline[b]));
    let [first, second] = [worst(&ways[0]), worst(&ways[1])];
    let use_second = match (first > 0.0, second > 0.0) {
        // A little shorter is only a rounding error. It must not decide.
        (true, true) => long[1] < long[0] * 0.999,
        (true, false) => false,
        (false, true) => true,
        (false, false) => second > first,
    };
    ways[use_second as usize].to_vec()
}

fn turn(a: Vec2, b: Vec2, c: Vec2) -> f32 {
    (b - a).perp_dot(c - a)
}

fn is_round(flat: &[Vec2]) -> bool {
    let count = flat.len();
    // All corners turn the same way, once around: together with the first
    // corner, no triangle may show its back.
    (0..count).all(|i| turn(flat[i], flat[(i + 1) % count], flat[(i + 2) % count]) > 0.0)
        && (1..count - 1).all(|i| turn(flat[0], flat[i], flat[i + 1]) > 0.0)
}

/// Bands from one side to the other, which are less narrow than a fan.
fn strips(count: usize) -> Vec<[usize; 3]> {
    let mut found = Vec::with_capacity(count - 2);
    let (mut low, mut high) = (0, count - 1);
    while high - low > 1 {
        found.push([low, low + 1, high]);
        low += 1;
        if high - low > 1 {
            found.push([low, high - 1, high]);
            high -= 1;
        }
    }
    found
}

/// Takes off one corner after the other that has nothing in it.
fn cut_ears(flat: &[Vec2]) -> Vec<[usize; 3]> {
    let mut left: Vec<usize> = (0..flat.len()).collect();
    let mut found = Vec::with_capacity(flat.len() - 2);
    while left.len() > 3 {
        let count = left.len();
        let three = |i: usize| {
            [
                left[(i + count - 1) % count],
                left[i],
                left[(i + 1) % count],
            ]
        };
        let mut best: Option<(f32, usize)> = None;
        for i in 0..count {
            let numbers = three(i);
            let [a, b, c] = numbers.map(|i| flat[i]);
            let area = turn(a, b, c);
            if area <= 0.0 {
                continue;
            }
            let is_inside =
                |at: Vec2| turn(a, b, at) >= 0.0 && turn(b, c, at) >= 0.0 && turn(c, a, at) >= 0.0;
            let blocked = left
                .iter()
                .any(|other| !numbers.contains(other) && is_inside(flat[*other]));
            if blocked {
                continue;
            }
            let long = a.distance_squared(b) + b.distance_squared(c) + c.distance_squared(a);
            if best.is_none_or(|(known, _)| area / long > known) {
                best = Some((area / long, i));
            }
        }
        // Only what crosses itself, or is a line, has no such corner.
        let i = best.map_or(1, |(_, i)| i);
        found.push(three(i));
        left.remove(i);
    }
    found.push([left[0], left[1], left[2]]);
    found
}
