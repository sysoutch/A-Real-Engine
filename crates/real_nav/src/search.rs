//! Finds ways: first which rectangles to go through, then the shortest line
//! inside of them.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};
use std::hash::{BuildHasherDefault, Hasher};

use real_engine::glam::{Vec2, Vec3};

use crate::mesh::{Bridge, Gate, Mesh, RectId, Spot};

/// How many rectangles a search looks at before it gives up. That is about
/// the ground of a large level.
const MOST: usize = 24_000;
/// How many corners the last step looks ahead to leave some out.
const AHEAD: usize = 8;

/// A corner of a way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Corner {
    pub place: Vec3,
    /// The bridge that is taken from here to the next corner.
    pub bridge: Option<usize>,
}

/// A way that was found.
#[derive(Debug, Clone, Default)]
pub(crate) struct Found {
    /// The first is where it starts.
    pub corners: Vec<Corner>,
    /// Whether it leads to the goal, and not only as close as possible.
    pub complete: bool,
    /// Tiles it leads through, with their versions.
    pub tiles: Vec<(usize, u32)>,
    /// Nobody has worked these out yet, and the way may lead through them.
    /// The most promising ones come first.
    pub unknown: Vec<[i32; 2]>,
}

/// The standard one is made for keys that somebody chose to be bad.
#[derive(Default)]
struct Quick(u64);

impl Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|byte| self.write_u64(*byte as u64));
    }

    fn write_u32(&mut self, value: u32) {
        self.write_u64(value as u64);
    }

    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

type QuickMap<K, V> = HashMap<K, V, BuildHasherDefault<Quick>>;

/// A rectangle that was entered somewhere.
struct Node {
    rect: RectId,
    /// Where the way enters it.
    at: Vec2,
    /// How far that is from the start.
    cost: f32,
    from: usize,
    how: How,
}

#[derive(Clone, Copy)]
enum How {
    Start,
    Gate(Gate),
    Bridge(Bridge),
}

struct Open {
    guess: f32,
    node: usize,
}

impl PartialEq for Open {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for Open {}
impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Open {
    fn cmp(&self, other: &Self) -> Ordering {
        // The heap gives the largest one first.
        other.guess.total_cmp(&self.guess)
    }
}

fn flat(place: Vec3) -> Vec2 {
    Vec2::new(place.x, place.z)
}

/// The best place to go through a gate on the way from one place to another.
fn through(gate: &Gate, from: Vec2, to: Vec2) -> Vec2 {
    let across = gate.side % 2;
    let along = 1 - across;
    let way = to - from;
    let line = gate.a[across];
    let mut place = gate.a;
    let part = (line - from[across]) / way[across];
    let wanted = match part {
        part if (0.0..=1.0).contains(&part) => from[along] + way[along] * part,
        // The gate does not lie between them. Somewhere in the middle of both.
        _ => {
            let (a, b) = ((from[across] - line).abs(), (to[across] - line).abs());
            let share = if a + b > 1e-6 { a / (a + b) } else { 0.5 };
            from[along] + way[along] * share
        }
    };
    place[along] = wanted.clamp(gate.a[along], gate.b[along]);
    place
}

/// Finds a way from one place on the mesh to another one.
pub(crate) fn find(mesh: &Mesh, start: Spot, goal: Spot) -> Found {
    let end = flat(goal.place);
    let mut nodes = vec![Node {
        rect: start.rect,
        at: flat(start.place),
        cost: 0.0,
        from: usize::MAX,
        how: How::Start,
    }];
    let mut open = BinaryHeap::new();
    let mut best: QuickMap<(u32, u32), f32> = QuickMap::default();
    let mut unknown: Vec<(f32, [i32; 2])> = Vec::new();
    let distance = |at: Vec2| at.distance(end);
    let mut done: QuickMap<u32, f32> = QuickMap::default();
    // The closest that it came to the goal, if there is no way.
    let mut closest = (f32::MAX, 0, nodes[0].at);
    let mut arrived = None;
    // Bridges may lead nearer to the goal than their length.
    let trusts = if mesh.bridges.is_empty() { 1.0 } else { 0.5 };
    open.push(Open {
        guess: distance(nodes[0].at) * trusts,
        node: 0,
    });
    while let Some(Open { node: index, .. }) = open.pop() {
        let Node { rect, at, cost, .. } = nodes[index];
        if rect == goal.rect {
            arrived = Some(index);
            break;
        }
        // A rectangle may be worth another visit from another side, but only
        // if that is not a detour to everywhere in it.
        let (low, high) = mesh.area(rect);
        let size = low.distance(high);
        let least = done.entry(rect.0).or_insert(f32::MAX);
        if cost > *least + size {
            continue;
        }
        *least = least.min(cost);
        if nodes.len() > MOST {
            break;
        }
        let near = end.clamp(low, high);
        let height = (mesh.height(rect, near) - goal.place.y).abs();
        let missing = near.distance(end) + height * 2.0;
        if missing < closest.0 - 1e-3 {
            closest = (missing, index, near);
        }
        for tile in mesh.unknown_beside(rect) {
            let size = mesh.tile_size();
            let middle = Vec2::new(tile[0] as f32 + 0.5, tile[1] as f32 + 0.5) * size;
            unknown.push((cost + at.distance(middle) + distance(middle), tile));
        }
        let back = nodes[index].from;
        let gates = mesh.gates(rect).map(|gate| {
            let place = through(&gate, at, end);
            (gate.to, place, at.distance(place), How::Gate(gate))
        });
        let bridges = mesh.bridges.get(&rect).into_iter().flatten().map(|bridge| {
            let cost = at.distance(flat(bridge.from)) + bridge.cost;
            (bridge.into, flat(bridge.to), cost, How::Bridge(*bridge))
        });
        for (to, place, way, how) in gates.chain(bridges) {
            if back != usize::MAX && nodes[back].rect == to && matches!(how, How::Gate(_)) {
                continue;
            }
            let cost = cost + way;
            // The same two rectangles can meet in several places.
            let part = match how {
                How::Gate(gate) => gate.a.x.to_bits() ^ gate.a.y.to_bits().rotate_left(16),
                How::Bridge(bridge) => bridge.link as u32 * 2 + bridge.back as u32,
                How::Start => 0,
            };
            let known = best.entry((to.0, part)).or_insert(f32::MAX);
            if cost >= *known - 1e-4 {
                continue;
            }
            *known = cost;
            nodes.push(Node {
                rect: to,
                at: place,
                cost,
                from: index,
                how,
            });
            open.push(Open {
                guess: cost + distance(place) * trusts,
                node: nodes.len() - 1,
            });
        }
    }

    let (last, place) = match arrived {
        Some(index) => (index, end),
        None => (closest.1, closest.2),
    };
    let mut route = Vec::new();
    let mut index = last;
    while index != usize::MAX {
        route.push(index);
        index = nodes[index].from;
    }
    route.reverse();
    let mut found = Found {
        complete: arrived.is_some(),
        ..Default::default()
    };
    for index in &route {
        let slot = nodes[*index].rect.slot();
        if found.tiles.last().is_none_or(|(last, _)| *last != slot) {
            found.tiles.push((slot, mesh.tiles[slot].version));
        }
    }
    if arrived.is_none() {
        unknown.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, tile) in unknown {
            if !found.unknown.contains(&tile) {
                found.unknown.push(tile);
            }
        }
    }

    // Bridges part the way into pieces, each with its own shortest line.
    let mut from = start;
    let mut gates: Vec<Gate> = Vec::new();
    for index in route.into_iter().skip(1) {
        match nodes[index].how {
            How::Gate(gate) => gates.push(gate),
            How::Bridge(bridge) => {
                add_piece(mesh, from, &gates, flat(bridge.from), &mut found.corners);
                if let Some(corner) = found.corners.last_mut() {
                    corner.place = bridge.from;
                    corner.bridge = Some(bridge.link);
                }
                gates.clear();
                from = Spot {
                    rect: bridge.into,
                    place: bridge.to,
                };
            }
            How::Start => {}
        }
    }
    add_piece(mesh, from, &gates, place, &mut found.corners);
    found
}

/// Adds the shortest line through some gates, with its start and its end.
fn add_piece(mesh: &Mesh, from: Spot, gates: &[Gate], to: Vec2, corners: &mut Vec<Corner>) {
    let last = gates.last().map_or(from.rect, |gate| gate.to);
    let mut spots = vec![from];
    spots.extend(
        tighten(flat(from.place), gates, to)
            .into_iter()
            .map(|(at, gate)| {
                let rect = gates[gate].to;
                Spot {
                    rect,
                    place: Vec3::new(at.x, mesh.height(rect, at), at.y),
                }
            }),
    );
    spots.push(Spot {
        rect: last,
        place: Vec3::new(to.x, mesh.height(last, to), to.y),
    });
    // The rectangles were chosen by a guess, so a straight line past some
    // corners may be free as well.
    let mut index = 0;
    while index < spots.len() {
        corners.push(Corner {
            place: spots[index].place,
            bridge: None,
        });
        let far = (index + 2..spots.len().min(index + 2 + AHEAD)).rev();
        let mut far = far.filter(|&next| {
            let (end, free) = mesh.straight(spots[index], flat(spots[next].place));
            let climb = mesh.figure.climb();
            free && (end.place.y - spots[next].place.y).abs() <= climb
        });
        index = far.next().unwrap_or(index + 1);
    }
}

/// Pulls a string tight that goes through all gates. Gives its corners, each
/// with the gate it is at.
fn tighten(start: Vec2, gates: &[Gate], end: Vec2) -> Vec<(Vec2, usize)> {
    let mut corners = Vec::new();
    let turn = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);
    // Left and right of whoever walks through.
    let ends = |index: usize| match gates.get(index) {
        Some(gate) => match gate.side {
            0 | 3 => (gate.b, gate.a),
            _ => (gate.a, gate.b),
        },
        None => (end, end),
    };
    // With Z closer to the viewer, "left" is only a name here. What matters is
    // that it is the same side for all gates.
    let mut apex = start;
    let (mut left, mut right) = (start, start);
    let (mut left_at, mut right_at) = (0, 0);
    let mut index = 0;
    let same = |a: Vec2, b: Vec2| a.distance_squared(b) < 1e-8;
    let mut rounds = 0;
    while index <= gates.len() {
        rounds += 1;
        if rounds > 20 * (gates.len() + 4) {
            // Only broken numbers lead here.
            break;
        }
        let (new_left, new_right) = ends(index);
        if turn(apex, right, new_right) >= 0.0 {
            if same(apex, right) || turn(apex, left, new_right) < 0.0 {
                (right, right_at) = (new_right, index);
            } else {
                corners.push((left, left_at.min(gates.len() - 1)));
                (apex, right) = (left, left);
                index = left_at + 1;
                right_at = left_at;
                continue;
            }
        }
        if turn(apex, left, new_left) <= 0.0 {
            if same(apex, left) || turn(apex, right, new_left) > 0.0 {
                (left, left_at) = (new_left, index);
            } else {
                corners.push((right, right_at.min(gates.len() - 1)));
                (apex, left) = (right, right);
                index = right_at + 1;
                left_at = right_at;
                continue;
            }
        }
        index += 1;
    }
    corners.dedup_by(|a, b| same(a.0, b.0));
    corners
}
