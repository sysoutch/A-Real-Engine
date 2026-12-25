//! Finds what shows from outside, by looking away from many places on every
//! triangle. If no way leads out, nobody can look in.

use std::f64::consts::PI;

use glam::DVec3;

use super::cut::{meet, triangles, Meeting, Pieces};
use super::shape::{Face, Shape};
use super::shorten::shorten;
use super::tree::Tree;
use super::CleanUp;
use crate::background::each;

pub struct Kept {
    pub shape: Shape,
    pub buried: usize,
    pub cut: usize,
    pub shortened: usize,
}

enum Show {
    All,
    Nothing,
    Some(Vec<Face>, Vec<DVec3>),
}

/// So many triangles are one piece of work for a processor.
const TOGETHER: usize = 128;
/// Ways that are flatter than this along a triangle look at its own neighbors.
const FLATTEST: f64 = 0.03;
/// What is thinner than so many times the exactness is as good as a line.
const THIN: f64 = 24.0;
/// So many times the welded distance stays of what goes on into something else,
/// so that no gap shows where they meet.
const MARGIN: f64 = 5.0;
/// All the ways there are. Every place takes the next ones of them.
const WAYS: usize = 1021;

pub fn look(shape: &Shape, options: &CleanUp, size: f64, near: f64) -> Kept {
    let closed = closed(shape);
    let view = View {
        shape,
        tree: Tree::new(shape, &closed),
        closed,
        ways: ways(),
        rays: (options.rays as usize).clamp(4, WAYS),
        cut: options.cut,
        inner: options.inner,
        size,
        // Positions of meshes have about seven digits.
        flat: (near * 0.02).max(size * 5e-7),
        spare: options.spare as f64 * size,
    };
    let count = shape.faces.len();
    let shown = each(count.div_ceil(TOGETHER), |part| {
        let range = part * TOGETHER..((part + 1) * TOGETHER).min(count);
        range.map(|face| view.show(face)).collect::<Vec<_>>()
    });
    let mut kept = Kept {
        shape: Shape {
            places: shape.places.clone(),
            covers: shape.covers.clone(),
            faces: Vec::with_capacity(count),
        },
        buried: 0,
        cut: 0,
        shortened: 0,
    };
    // The numbers that they had before.
    let mut whole = Vec::with_capacity(count);
    for (index, show) in shown.into_iter().flatten().enumerate() {
        let face = &shape.faces[index];
        match show {
            Show::All => {
                whole.push(Some(index));
                kept.shape.faces.push(*face);
            }
            Show::Nothing => kept.buried += 1,
            Show::Some(faces, places) => {
                kept.cut += 1;
                let first = kept.shape.places.len() as u32;
                kept.shape.places.extend(places);
                kept.shape.faces.extend(faces.into_iter().map(|mut face| {
                    face.at = face.at.map(|at| at + first);
                    whole.push(None);
                    face
                }));
            }
        }
    }
    if options.inner && (!options.cut || options.spare > 0.0) {
        let seen = each(whole.len().div_ceil(TOGETHER), |part| {
            let range = part * TOGETHER..((part + 1) * TOGETHER).min(whole.len());
            range.map(|i| view.seen(whole[i]?)).collect::<Vec<_>>()
        });
        let seen: Vec<_> = seen.into_iter().flatten().collect();
        kept.shortened = shorten(&mut kept.shape, &seen, near * MARGIN);
    }
    kept
}

/// Which triangles belong to something closed that has an inside.
fn closed(shape: &Shape) -> Vec<bool> {
    let (pieces, volumes) = shape.volumes();
    let mut closed: Vec<bool> = volumes
        .iter()
        .map(|volume| volume.is_some_and(|volume| volume > 0.0))
        .collect();
    for (face, piece) in shape.faces.iter().zip(&pieces) {
        closed[*piece] &= !shape.covers[face.cover as usize].see_through;
    }
    pieces.into_iter().map(|piece| closed[piece]).collect()
}

/// Takes out what is closed and lies in a room that nobody can look into. It
/// goes as a whole or not at all, so that nothing opens.
pub fn rooms(shape: &mut Shape, options: &CleanUp, size: f64, near: f64) -> usize {
    let (pieces, volumes) = shape.volumes();
    let mut members = vec![Vec::new(); volumes.len()];
    for (face, piece) in pieces.iter().enumerate() {
        members[*piece].push(face);
    }
    // The walls of such a room look into it, so what is outside is larger.
    let is_room = |volume: &Option<f64>| volume.is_some_and(|volume| volume < 0.0);
    if !volumes.iter().any(is_room) {
        return 0;
    }
    let view = View {
        shape,
        tree: Tree::new(shape, &vec![false; shape.faces.len()]),
        closed: vec![false; shape.faces.len()],
        ways: ways(),
        rays: (options.rays as usize).clamp(4, WAYS),
        cut: false,
        inner: true,
        size,
        flat: (near * 0.02).max(size * 5e-7),
        spare: options.spare as f64 * size,
    };
    let shown = each(members.len(), |piece| {
        // What is not closed was looked at one by one.
        volumes[piece].is_none()
            || members[piece].iter().any(|face| {
                let own = &shape.faces[*face];
                let normal = shape.cross(own).normalize_or(DVec3::Y);
                view.is_seen(*face, &shape.corners(own), normal)
            })
    });
    let before = shape.faces.len();
    let mut piece = pieces.iter();
    shape
        .faces
        .retain(|_| piece.next().is_none_or(|piece| shown[*piece]));
    before - shape.faces.len()
}

/// Evenly spread ways, in an order in which any few after each other are
/// spread too.
fn ways() -> Vec<DVec3> {
    let golden = PI * (3.0 - 5f64.sqrt());
    (0..WAYS)
        .map(|index| {
            // 632 of 1021 is the golden share, and meets every number once.
            let index = (index * 632 % WAYS) as f64;
            let up = 1.0 - (index + 0.5) / WAYS as f64 * 2.0;
            let flat = (1.0 - up * up).sqrt();
            let (sin, cos) = (golden * index).sin_cos();
            DVec3::new(cos * flat, up, sin * flat)
        })
        .collect()
}

struct View<'a> {
    shape: &'a Shape,
    tree: Tree,
    /// For each triangle, whether it belongs to something closed.
    closed: Vec<bool>,
    ways: Vec<DVec3>,
    rays: usize,
    cut: bool,
    inner: bool,
    size: f64,
    flat: f64,
    /// Cuts that take less than the square of this away are left out.
    spare: f64,
}

impl View<'_> {
    fn show(&self, index: usize) -> Show {
        let face = &self.shape.faces[index];
        let corners = self.shape.corners(face);
        let normal = self.shape.cross(face).normalize_or(DVec3::Y);
        if !self.cut && self.is_seen(index, &corners, normal) {
            return Show::All;
        }
        let (pieces, over) = self.pieces(index, corners, normal);
        if !self.cut {
            // Without cuts it was looked at already.
            let shows = !pieces.is_whole() && pieces.any(|piece| self.shows(index, piece, normal));
            return if shows { Show::All } else { Show::Nothing };
        }
        let (all, kept) = pieces.keep(|piece| {
            let middle = piece.iter().sum::<DVec3>() / piece.len() as f64;
            !over.iter().any(|over| is_in(middle, over, normal))
                && (!self.inner || self.shows(index, piece, normal))
        });
        if all {
            return Show::All;
        }
        if kept.is_empty() {
            return Show::Nothing;
        }
        if self.spare > 0.0 {
            let left: f64 = kept.iter().map(|piece| area(piece, normal)).sum();
            let all = area(&corners, normal);
            let sides = (0..3).map(|i| corners[i].distance(corners[(i + 1) % 3]));
            let narrow = all * 2.0 < self.spare * sides.fold(0.0, f64::max);
            if narrow || all - left < self.spare * self.spare {
                return Show::All;
            }
        }
        let (mut faces, mut places) = (Vec::new(), Vec::new());
        for piece in kept {
            let first = places.len() as u32;
            for three in triangles(&piece, normal) {
                faces.push(Face {
                    at: three.map(|i| first + i as u32),
                    corners: three.map(|i| face.blend(share(piece[i], &corners, normal))),
                    cover: face.cover,
                });
            }
            places.extend(piece);
        }
        Show::Some(faces, places)
    }

    /// A triangle, cut along all others that go through it or touch it, and those
    /// that lie on it, look the same way, and come first.
    fn pieces(
        &self,
        index: usize,
        corners: [DVec3; 3],
        normal: DVec3,
    ) -> (Pieces, Vec<[DVec3; 3]>) {
        let mut pieces = Pieces::new(corners, normal, self.flat);
        let mut over = Vec::new();
        let (low, high) = super::bounds(corners);
        let mut near = Vec::new();
        self.tree.near(low - self.flat, high + self.flat, &mut near);
        for other in near {
            let other_face = &self.shape.faces[other as usize];
            if other as usize == index || self.shape.covers[other_face.cover as usize].see_through {
                continue;
            }
            let places = self.shape.corners(other_face);
            match meet(corners[0], normal, &places, self.flat) {
                Meeting::None => {}
                Meeting::Line(from, to) => pieces.cut(from, to),
                Meeting::Flat => {
                    for i in 0..3 {
                        pieces.cut(places[i], places[(i + 1) % 3]);
                    }
                    if (other as usize) < index && self.shape.cross(other_face).dot(normal) > 0.0 {
                        over.push(places);
                    }
                }
            }
        }
        (pieces, over)
    }

    /// The corners of all pieces of a triangle that show, or `None` if all of it
    /// does.
    fn seen(&self, index: usize) -> Option<Vec<DVec3>> {
        let face = &self.shape.faces[index];
        let corners = self.shape.corners(face);
        let normal = self.shape.cross(face).normalize_or(DVec3::Y);
        let (pieces, _) = self.pieces(index, corners, normal);
        if pieces.is_whole() {
            return None;
        }
        let (all, found) = pieces.those(|piece| self.shows(index, piece, normal));
        // With none, only looking from more places had found something.
        (!all && !found.is_empty()).then(|| found.concat())
    }

    fn shows(&self, index: usize, piece: &[DVec3], normal: DVec3) -> bool {
        let middle = piece.iter().sum::<DVec3>() / piece.len() as f64;
        if self.tree.is_inside(middle + normal * self.flat * 2.0) {
            return false;
        }
        // Rays could miss a deep corner, which would open what is closed.
        // `rooms` looks at it as a whole.
        self.cut && self.closed[index] || self.is_seen(index, piece, normal)
    }

    /// Whether a way out leads from any place on a piece of a triangle.
    fn is_seen(&self, index: usize, piece: &[DVec3], normal: DVec3) -> bool {
        let both = self.shape.covers[self.shape.faces[index].cover as usize].both_sides;
        // Every place looks along other ways.
        let mut next = index * 37;
        let mut look = |place: DVec3| {
            next += self.rays;
            [normal, -normal][..1 + both as usize]
                .iter()
                .any(|out| self.has_way_out(place + *out * self.flat * 2.0, *out, next))
        };
        // Places in something as thin as a line could lie on the other side of
        // what cut it off, so only its middle counts.
        let is_thin = |three: &[DVec3; 3], longest: f64| {
            let [a, b, c] = *three;
            (b - a).cross(c - a).length() < longest * self.flat * THIN
        };
        let all = (2..piece.len()).map(|i| {
            let three = [piece[0], piece[i - 1], piece[i]];
            let sides = (0..3).map(|i| three[i].distance(three[(i + 1) % 3]));
            (three, sides.fold(0.0, f64::max))
        });
        let wide = all.filter(|(three, longest)| !is_thin(three, *longest));
        // The large middle first: most triangles show, and then one look is
        // enough.
        let mut none = true;
        for (three, _) in wide.clone() {
            none = false;
            if look(three.iter().sum::<DVec3>() / 3.0) {
                return true;
            }
        }
        if none {
            return look(piece.iter().sum::<DVec3>() / piece.len() as f64);
        }
        for (three, longest) in wide {
            // Large ones get more places, so that no gap is missed.
            let steps = ((longest / self.size * 24.0).ceil() as usize).clamp(1, 8);
            for a in 0..=steps {
                for b in 0..=steps - a {
                    // A little away from the sides.
                    let share = DVec3::new(a as f64, b as f64, (steps - a - b) as f64);
                    let share = (share + 0.12) / (steps as f64 + 0.36);
                    let place = three[0] * share.x + three[1] * share.y + three[2] * share.z;
                    if look(place) {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn has_way_out(&self, from: DVec3, out: DVec3, first: usize) -> bool {
        if !self.tree.is_blocked(from, out) {
            return true;
        }
        (0..self.rays).any(|step| {
            let way = self.ways[(first + step) % WAYS];
            // Those that lead into the triangle are turned around.
            let up = way.dot(out);
            let way = if up < 0.0 { -way } else { way };
            up.abs() > FLATTEST && !self.tree.is_blocked(from, way)
        })
    }
}

fn area(piece: &[DVec3], normal: DVec3) -> f64 {
    let all = (2..piece.len()).map(|i| {
        (piece[i - 1] - piece[0])
            .cross(piece[i] - piece[0])
            .dot(normal)
    });
    all.sum::<f64>() * 0.5
}

/// Whether a place in the plane of a triangle lies in it.
fn is_in(place: DVec3, corners: &[DVec3; 3], normal: DVec3) -> bool {
    (0..3).all(|i| {
        let (a, b) = (corners[i], corners[(i + 1) % 3]);
        (b - a).cross(place - a).dot(normal) >= 0.0
    })
}

/// How much of each corner is in a place.
pub fn share(place: DVec3, corners: &[DVec3; 3], normal: DVec3) -> DVec3 {
    let [a, b, c] = *corners;
    let whole = (b - a).cross(c - a).dot(normal);
    let part = |from: DVec3, to: DVec3| {
        ((to - from).cross(place - from).dot(normal) / whole).clamp(0.0, 1.0)
    };
    let (x, y) = (part(b, c), part(c, a));
    DVec3::new(x, y, (1.0 - x - y).max(0.0))
}
