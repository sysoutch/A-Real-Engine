//! What of a block holds figures up, and what holds up light: joined to as few
//! shapes as possible.

use real_engine::glam::{IVec2, Vec2};
use real_engine::render::Shade2d;

use crate::looks::Look;
use crate::map::{Cell, Layer, Turn, SIDE};
use crate::tileset::Solid;

/// How thick what one can jump through is, for the height of a tile.
const LEDGE: f32 = 0.2;

/// The solid parts of one block, in tiles counted from the middle of the map.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Solids {
    pub cells: Vec<IVec2>,
    /// Tiles of other blocks and slopes that touch those, so that nothing
    /// bumps into edges between them.
    pub border: Vec<IVec2>,
    /// The corners of slopes, against the clock.
    pub slopes: Vec<Vec<Vec2>>,
    /// What figures stand on and jump through: the left lower and the right
    /// upper corner.
    pub ledges: Vec<(Vec2, Vec2)>,
}

impl Solids {
    pub fn is_empty(&self) -> bool {
        self.cells.is_empty() && self.slopes.is_empty() && self.ledges.is_empty()
    }
}

/// What a cell is to others, with how it is turned.
pub(crate) fn solid_of(looks: &[Option<Look>], cell: Cell) -> Solid {
    let look = cell.kind().and_then(|kind| looks.get(kind)?.as_ref());
    look.map_or(Solid::No, |look| look.info.solid)
}

/// The corners of a slope in its tile, against the clock.
fn corners(left: f32, right: f32, turn: Turn) -> Vec<Vec2> {
    let mut points = vec![(0.0, 0.0), (1.0, 0.0)];
    if right > 0.0 {
        points.push((1.0, right));
    }
    if left > 0.0 {
        points.push((0.0, left));
    }
    let mut points: Vec<Vec2> = points.into_iter().map(|at| turn.place(at).into()).collect();
    if turn.mirrored != turn.upside_down {
        points.reverse();
    }
    points
}

/// Whether a slope covers this side of its tile completely.
fn covers(left: f32, right: f32, turn: Turn, side: IVec2) -> bool {
    let points = corners(left, right, turn);
    let side = side.as_vec2();
    let edge = 0.5 + side * 0.5;
    let on_edge = points
        .iter()
        .filter(|point| ((**point - edge) * side.abs()).length_squared() < 1e-6);
    let along = on_edge.map(|point| point.dot(side.perp().abs()));
    let (low, high) = along.fold((1.0f32, 0.0f32), |(low, high), at| {
        (low.min(at), high.max(at))
    });
    high - low > 0.999
}

pub(crate) fn solids(layer: &Layer, looks: &[Option<Look>], block: IVec2) -> Solids {
    let mut found = Solids::default();
    let low = block * SIDE;
    let solid = |at: IVec2| {
        let cell = layer.get(at);
        (solid_of(looks, cell), cell.turn())
    };
    let is_full = |at: IVec2| solid(at).0 == Solid::Full;
    let ways = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y];
    for y in 0..SIDE {
        // Slopes and ledges that go on are one shape: where it began, the
        // height there, and how much it goes up with every tile.
        let mut slope: Option<(i32, f32, f32)> = None;
        let mut ledge: Option<i32> = None;
        for x in 0..=SIDE {
            let at = low + IVec2::new(x, y);
            let (own, turn) = match x < SIDE {
                true => solid(at),
                false => (Solid::No, Turn::default()),
            };
            let row = at.y as f32;
            let (left, right, level) = match own {
                Solid::Slope(left, right) if turn.mirrored => (right, left, true),
                Solid::Slope(left, right) => (left, right, true),
                _ => (0.0, 0.0, false),
            };
            let plain = level && !turn.turned && !turn.upside_down;
            if let Some((from, start, rise)) = slope {
                let height = start + rise * (at.x - from) as f32;
                let goes_on =
                    plain && (left - height).abs() < 1e-3 && (right - left - rise).abs() < 1e-3;
                if !goes_on {
                    let (a, b) = (from as f32, at.x as f32);
                    let mut points = vec![Vec2::new(a, row), Vec2::new(b, row)];
                    if height > 0.0 {
                        points.push(Vec2::new(b, row + height));
                    }
                    if start > 0.0 {
                        points.push(Vec2::new(a, row + start));
                    }
                    found.slopes.push(points);
                    slope = None;
                }
            }
            if plain && slope.is_none() {
                slope = Some((at.x, left, right - left));
            }
            if level && !plain {
                let Solid::Slope(left, right) = own else {
                    continue;
                };
                let points = corners(left, right, turn);
                let points = points.into_iter().map(|point| point + at.as_vec2());
                found.slopes.push(points.collect());
            }
            match (own == Solid::OneWay, ledge) {
                (true, None) => ledge = Some(at.x),
                (false, Some(from)) => {
                    found.ledges.push((
                        Vec2::new(from as f32, row + 1.0 - LEDGE),
                        Vec2::new(at.x as f32, row + 1.0),
                    ));
                    ledge = None;
                }
                _ => {}
            }
            match own {
                Solid::Full => found.cells.push(at),
                // Its high side goes over into the tile next to it. That one
                // must not be a wall for what comes down here, though.
                Solid::Slope(left, right) => {
                    let touching: Vec<_> =
                        ways.into_iter().filter(|way| is_full(at + *way)).collect();
                    let all = touching.iter().all(|way| covers(left, right, turn, *way));
                    if !touching.is_empty() && all {
                        found.border.push(at);
                    }
                }
                _ => {}
            }
        }
    }
    if !found.cells.is_empty() {
        for along in 0..SIDE {
            for at in [
                IVec2::new(-1, along),
                IVec2::new(SIDE, along),
                IVec2::new(along, -1),
                IVec2::new(along, SIDE),
            ] {
                let at = low + at;
                if is_full(at) {
                    found.border.push(at);
                }
            }
        }
    }
    found
}

/// What throws shadows, for tiles of this size in meters.
pub(crate) fn shades(
    layer: &Layer,
    looks: &[Option<Look>],
    block: IVec2,
    size: Vec2,
) -> Vec<Shade2d> {
    let low = block * SIDE;
    let mut found = Vec::new();
    // Boxes that may still grow upwards, by their left and right side.
    let mut open: Vec<(i32, i32, i32)> = Vec::new();
    let shade = |corner: Vec2, wide: Vec2, half: bool| Shade2d {
        corner: corner * size,
        right: Vec2::new(wide.x, 0.0) * size,
        up: Vec2::new(0.0, wide.y) * size,
        half,
    };
    for y in 0..=SIDE {
        let mut runs: Vec<(i32, i32)> = Vec::new();
        for x in 0..SIDE {
            if y == SIDE {
                break;
            }
            let at = low + IVec2::new(x, y);
            let cell = layer.get(at);
            let look = cell.kind().and_then(|kind| looks.get(kind)?.as_ref());
            let Some(look) = look.filter(|look| look.info.casts_shadow()) else {
                continue;
            };
            if let Solid::Slope(left, right) = look.info.solid {
                let (points, at) = (corners(left, right, cell.turn()), at.as_vec2());
                // A fan of triangles from its first corner.
                for index in 1..points.len() - 1 {
                    let [a, b, c] = [points[0], points[index], points[index + 1]];
                    found.push(Shade2d {
                        corner: (at + a) * size,
                        right: (b - a) * size,
                        up: (c - a) * size,
                        half: true,
                    });
                }
                continue;
            }
            match runs.last_mut() {
                Some((_, end)) if *end == at.x => *end += 1,
                _ => runs.push((at.x, at.x + 1)),
            }
        }
        let row = low.y + y;
        let grown: Vec<(i32, i32, i32)> = runs
            .iter()
            .map(|(from, to)| {
                let same = open.iter().find(|(a, b, _)| (a, b) == (from, to));
                (*from, *to, same.map_or(row, |(.., bottom)| *bottom))
            })
            .collect();
        for (from, to, bottom) in open {
            if !runs.contains(&(from, to)) {
                let corner = IVec2::new(from, bottom).as_vec2();
                found.push(shade(
                    corner,
                    IVec2::new(to - from, row - bottom).as_vec2(),
                    false,
                ));
            }
        }
        open = grown;
    }
    found
}
