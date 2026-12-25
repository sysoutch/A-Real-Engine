//! Works out where a figure can stand in one square of the world.
//!
//! The square is cut into cells. In each one the triangles above it say what is
//! solid from where to where, and what is left are floors, several above each
//! other in a house. Floors too close to a wall go away, and the rest is put
//! together into rectangles, which are what ways lead through.

use real_engine::glam::{Vec2, Vec3};

use crate::figure::Figure;
use crate::solid::{Placed, Triangle};

/// How many cells a tile has along each side.
pub(crate) const SIZE: usize = 32;
/// No floor, or none that leads anywhere.
pub(crate) const NONE: u16 = u16::MAX;
/// Solid things this close above each other are one.
const GAP: f32 = 0.02;
/// How much of a cell may reach into the free space that a figure needs next
/// to a wall. The cells of a wall are always a little wider than the wall.
const TOLERANCE: f32 = 0.35;
/// How much of its radius a figure keeps away from an edge that it could fall
/// from. Less than from walls, so that it walks over narrow bridges.
const LEDGE: f32 = 0.5;

/// To the right, away, to the left and closer, as steps along X and Z.
pub(crate) const SIDES: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

/// A place to stand in the middle of a cell.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Floor {
    pub height: f32,
    /// Where the next thing above begins.
    pub ceiling: f32,
    pub rect: u16,
}

/// Cells next to each other that one can cross in straight lines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rect {
    /// The first cell, and the one after the last.
    pub low: [u8; 2],
    pub high: [u8; 2],
    /// Its floors in `Tile::cells`, row by row.
    cells: u32,
}

/// Where one rectangle leads into another one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Opening<T> {
    pub to: T,
    /// Which side of the first rectangle, as in `SIDES`.
    pub side: u8,
    /// From where to where along that side, in cells of the tile.
    pub from: u8,
    pub until: u8,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct Tile {
    /// Where the floors of each cell begin, and one more at the end.
    columns: Vec<u16>,
    pub floors: Vec<Floor>,
    pub rects: Vec<Rect>,
    cells: Vec<u16>,
    /// Openings to rectangles of the same tile, and where those of each
    /// rectangle begin.
    openings: Vec<Opening<u16>>,
    begins: Vec<u32>,
}

impl Tile {
    pub fn column(&self, x: usize, z: usize) -> &[Floor] {
        if self.columns.is_empty() {
            return &[];
        }
        let index = z * SIZE + x;
        &self.floors[self.columns[index] as usize..self.columns[index + 1] as usize]
    }

    pub fn openings(&self, rect: u16) -> &[Opening<u16>] {
        let rect = rect as usize;
        &self.openings[self.begins[rect] as usize..self.begins[rect + 1] as usize]
    }

    /// The floor of a rectangle in one of its cells.
    pub fn floor(&self, rect: u16, x: usize, z: usize) -> Floor {
        let area = &self.rects[rect as usize];
        let wide = (area.high[0] - area.low[0]) as usize;
        let inside = (z - area.low[1] as usize) * wide + (x - area.low[0] as usize);
        self.floors[self.cells[area.cells as usize + inside] as usize]
    }
}

/// Whether one can step from one floor to the other.
pub(crate) fn connects(figure: &Figure, a: &Floor, b: &Floor) -> bool {
    let room = a.ceiling.min(b.ceiling) - a.height.max(b.height);
    (a.height - b.height).abs() <= figure.climb() && (figure.flat || room >= figure.height)
}

/// What the triangles say about one cell.
#[derive(Clone, Copy)]
struct Piece {
    cell: u32,
    low: f32,
    high: f32,
    /// One can stand on top of it.
    walk: bool,
}

/// Where a triangle passes the middle of a cell.
#[derive(Clone, Copy)]
struct Crossing {
    cell: u32,
    height: f32,
    up: bool,
    closed: bool,
}

/// The cells of a tile and of what is around it.
struct Grid {
    figure: Figure,
    /// Cells on each side that belong to the neighbors.
    border: usize,
    wide: usize,
    cell: f32,
    /// The corner of the first cell.
    corner: Vec2,
}

/// How many cells around a tile matter to it.
fn border(figure: &Figure) -> usize {
    (figure.radius / figure.cell()).ceil() as usize + 1
}

/// How far around a tile things matter to it, in meters.
pub(crate) fn reach(figure: &Figure) -> f32 {
    border(figure) as f32 * figure.cell()
}

pub(crate) fn build<'a>(
    figure: &Figure,
    at: [i32; 2],
    solids: impl Iterator<Item = &'a Placed>,
) -> Tile {
    let border = border(figure);
    let cell = figure.cell();
    let first = |tile: i32| tile as f32 * SIZE as f32 * cell - border as f32 * cell;
    let grid = Grid {
        figure: *figure,
        border,
        wide: SIZE + border * 2,
        cell,
        corner: Vec2::new(first(at[0]), first(at[1])),
    };
    let mut pieces = Vec::new();
    let mut crossings = Vec::new();
    let end = grid.corner + Vec2::splat(grid.wide as f32 * cell);
    let low = Vec3::new(grid.corner.x, f32::MIN, grid.corner.y);
    let high = Vec3::new(end.x, f32::MAX, end.y);
    let walkable = figure.slope.cos() - 1e-3;
    for solid in solids {
        let outside = solid.high.x < low.x || solid.low.x > high.x;
        if outside || solid.high.z < low.z || solid.low.z > high.z {
            continue;
        }
        solid.triangles(low, high, |triangle| {
            grid.cut(triangle, walkable, &mut pieces);
            if !figure.flat {
                grid.cross(triangle, &mut crossings);
            }
        });
    }
    grid.finish(pieces, crossings)
}

impl Grid {
    /// The cells between two places along one axis, if there are any.
    fn range(&self, low: f32, high: f32, corner: f32) -> Option<(usize, usize)> {
        let last = self.wide as f32 - 1.0;
        let from = ((low - corner) / self.cell).floor();
        let until = ((high - corner) / self.cell).floor();
        // A NaN is not inside either.
        let inside = until >= 0.0 && from <= last;
        inside.then(|| (from.max(0.0) as usize, until.min(last) as usize))
    }

    /// Cuts a triangle along the cells.
    fn cut(&self, triangle: &Triangle, walkable: f32, pieces: &mut Vec<Piece>) {
        let [a, b, c] = triangle.corners;
        let (low, high) = (a.min(b).min(c), a.max(b).max(c));
        let Some(rows) = self.range(low.z, high.z, self.corner.y) else {
            return;
        };
        let walk = triangle.up >= walkable;
        // What only touches a cell from the side is not in it.
        let hair = self.cell * 0.01;
        for row in rows.0..=rows.1 {
            let near = self.corner.y + row as f32 * self.cell;
            let far = near + self.cell;
            let strip = Polygon::from(triangle.corners);
            let strip = strip.keep(|p| p.z - near).keep(|p| far - p.z);
            let Some((from, to)) = strip.bounds() else {
                continue;
            };
            let touches = (to.z - near < hair && low.z < near - hair)
                || (far - from.z < hair && high.z > far + hair);
            if touches {
                continue;
            }
            let Some(columns) = self.range(from.x, to.x, self.corner.x) else {
                continue;
            };
            let single = columns.0 == columns.1 && from.x >= self.corner.x;
            for column in columns.0..=columns.1 {
                let left = self.corner.x + column as f32 * self.cell;
                let right = left + self.cell;
                let bounds = match single && to.x <= right {
                    true => Some((from, to)),
                    false => strip.keep(|p| p.x - left).keep(|p| right - p.x).bounds(),
                };
                let Some((from, to)) = bounds else {
                    continue;
                };
                let touches = (to.x - left < hair && low.x < left - hair)
                    || (right - from.x < hair && high.x > right + hair);
                if !touches {
                    pieces.push(Piece {
                        cell: (row * self.wide + column) as u32,
                        low: from.y,
                        high: to.y,
                        walk,
                    });
                }
            }
        }
    }

    /// Finds how high a triangle is in the middle of cells.
    fn cross(&self, triangle: &Triangle, crossings: &mut Vec<Crossing>) {
        let [a, b, c] = triangle.corners;
        if triangle.up == 0.0 || (triangle.up < 0.0 && !triangle.closed) {
            return;
        }
        let flat = |p: Vec3| Vec2::new(p.x, p.z);
        let (fa, fb, fc) = (flat(a), flat(b), flat(c));
        let area = (fb - fa).perp_dot(fc - fa);
        if area.abs() < 1e-9 {
            return;
        }
        let (low, high) = (fa.min(fb).min(fc), fa.max(fb).max(fc));
        let rows = self.range(low.y, high.y, self.corner.y);
        let columns = self.range(low.x, high.x, self.corner.x);
        let (Some(rows), Some(columns)) = (rows, columns) else {
            return;
        };
        for row in rows.0..=rows.1 {
            for column in columns.0..=columns.1 {
                // Not exactly the middle, so that no point is on the edge of
                // two triangles of something built on whole numbers.
                let at = Vec2::new(column as f32 + 0.5013, row as f32 + 0.5007);
                let at = self.corner + at * self.cell;
                let u = (fc - fb).perp_dot(at - fb) / area;
                let v = (fa - fc).perp_dot(at - fc) / area;
                let w = 1.0 - u - v;
                if u >= 0.0 && v >= 0.0 && w >= 0.0 {
                    crossings.push(Crossing {
                        cell: (row * self.wide + column) as u32,
                        height: a.y * u + b.y * v + c.y * w,
                        up: triangle.up > 0.0,
                        closed: triangle.closed,
                    });
                }
            }
        }
    }

    fn finish(&self, mut pieces: Vec<Piece>, mut crossings: Vec<Crossing>) -> Tile {
        let by_height = |a: &Crossing, b: &Crossing| a.height.total_cmp(&b.height);
        crossings.sort_unstable_by(|a, b| a.cell.cmp(&b.cell).then_with(|| by_height(a, b)));
        // The inside of closed things is solid too.
        for column in crossings.chunk_by(|a, b| a.cell == b.cell) {
            let (mut depth, mut since) = (0, 0.0);
            for crossing in column.iter().filter(|crossing| crossing.closed) {
                if !crossing.up {
                    if depth == 0 {
                        since = crossing.height;
                    }
                    depth += 1;
                } else if depth > 0 {
                    depth -= 1;
                    if depth == 0 {
                        pieces.push(Piece {
                            cell: crossing.cell,
                            low: since,
                            high: crossing.height,
                            walk: false,
                        });
                    }
                }
            }
        }
        pieces.sort_unstable_by(|a, b| a.cell.cmp(&b.cell).then(a.low.total_cmp(&b.low)));
        let floors = self.floors(&pieces, &crossings);
        self.join(floors)
    }

    /// Everything one can stand on, still without looking at what is beside.
    fn floors(&self, pieces: &[Piece], crossings: &[Crossing]) -> Floors {
        let count = self.wide * self.wide;
        let mut all = Floors {
            columns: Vec::with_capacity(count + 1),
            floors: Vec::with_capacity(count),
            solid_columns: Vec::with_capacity(count + 1),
            solids: Vec::with_capacity(count),
        };
        let same = self.figure.step * 0.5;
        let (mut pieces, mut crossings) = (pieces, crossings);
        let mut walks: Vec<bool> = Vec::new();
        for cell in 0..count as u32 {
            all.columns.push(all.floors.len() as u32);
            all.solid_columns.push(all.solids.len() as u32);
            let own = pieces.iter().take_while(|piece| piece.cell == cell).count();
            let (here, rest) = pieces.split_at(own);
            pieces = rest;
            let own = crossings.iter().take_while(|one| one.cell == cell).count();
            let (middles, rest) = crossings.split_at(own);
            crossings = rest;
            if self.figure.flat {
                if here.is_empty() {
                    all.floors.push(Floor {
                        height: 0.0,
                        ceiling: f32::MAX,
                        rect: NONE,
                    });
                } else {
                    all.solids.push((f32::MIN, f32::MAX));
                }
                continue;
            }
            let begin = all.solids.len();
            walks.clear();
            for piece in here {
                let index = all.solids.len() - begin;
                match all.solids.last_mut() {
                    Some((_, high)) if index > 0 && piece.low <= *high + GAP => {
                        let walk = &mut walks[index - 1];
                        if (piece.high - *high).abs() <= same {
                            *walk |= piece.walk;
                        } else if piece.high > *high {
                            *walk = piece.walk;
                        }
                        *high = high.max(piece.high);
                    }
                    _ => {
                        all.solids.push((piece.low, piece.high));
                        walks.push(piece.walk);
                    }
                }
            }
            let solids = &all.solids[begin..];
            for (index, (_, high)) in solids.iter().enumerate() {
                let ceiling = solids.get(index + 1).map_or(f32::MAX, |(low, _)| *low);
                if !walks[index] || ceiling - high < self.figure.height {
                    continue;
                }
                // The piece says where it is highest, which on a slope is not
                // in the middle of the cell.
                let lowest = high - self.figure.climb();
                let middle = middles
                    .iter()
                    .rev()
                    .find(|one| one.up && one.height <= *high + GAP);
                let height = middle.map_or(*high, |one| one.height);
                all.floors.push(Floor {
                    height: if height >= lowest { height } else { *high },
                    ceiling,
                    rect: NONE,
                });
            }
        }
        all.columns.push(all.floors.len() as u32);
        all.solid_columns.push(all.solids.len() as u32);
        all
    }

    /// Takes away what is too close to a wall or an edge, and makes rectangles
    /// of the rest.
    fn join(&self, all: Floors) -> Tile {
        let wide = self.wide;
        let links = self.links(&all);
        let free = self.free(&all, &links);

        // Rectangles only cover the cells of the tile itself.
        let mut tile = Tile {
            columns: Vec::with_capacity(SIZE * SIZE + 1),
            ..Default::default()
        };
        // Where each floor went, for the links.
        let mut kept = vec![NONE; all.floors.len()];
        let mut old = Vec::new();
        for z in 0..SIZE {
            for x in 0..SIZE {
                tile.columns.push(tile.floors.len() as u16);
                let cell = (z + self.border) * wide + x + self.border;
                for index in all.column(cell) {
                    if free[index] && tile.floors.len() < NONE as usize - 1 {
                        kept[index] = tile.floors.len() as u16;
                        old.push((index, x, z));
                        tile.floors.push(all.floors[index]);
                    }
                }
            }
        }
        tile.columns.push(tile.floors.len() as u16);
        if tile.floors.is_empty() {
            return Tile::default();
        }
        let next = |floor: u16, side: usize| -> u16 {
            let link = links[old[floor as usize].0][side];
            if link == u32::MAX {
                NONE
            } else {
                kept[link as usize]
            }
        };

        for start in 0..tile.floors.len() as u16 {
            if tile.floors[start as usize].rect != NONE {
                continue;
            }
            let (_, x, z) = old[start as usize];
            let mut rows: Vec<Vec<u16>> = vec![vec![start]];
            let taken = |floor: u16| floor == NONE || tile.floors[floor as usize].rect != NONE;
            let (mut right, mut down) = (true, true);
            // Growing by turns gives rectangles that are not too thin.
            while right || down {
                if right {
                    let column: Vec<u16> =
                        rows.iter().map(|row| next(row[row.len() - 1], 0)).collect();
                    right = x + rows[0].len() < SIZE
                        && !column.iter().any(|floor| taken(*floor))
                        && column.windows(2).all(|pair| next(pair[0], 1) == pair[1]);
                    if right {
                        rows.iter_mut()
                            .zip(column)
                            .for_each(|(row, floor)| row.push(floor));
                    }
                }
                if down {
                    let row: Vec<u16> = rows[rows.len() - 1]
                        .iter()
                        .map(|floor| next(*floor, 1))
                        .collect();
                    down = z + rows.len() < SIZE
                        && !row.iter().any(|floor| taken(*floor))
                        && row.windows(2).all(|pair| next(pair[0], 0) == pair[1]);
                    if down {
                        rows.push(row);
                    }
                }
            }
            let rect = tile.rects.len() as u16;
            tile.rects.push(Rect {
                low: [x as u8, z as u8],
                high: [(x + rows[0].len()) as u8, (z + rows.len()) as u8],
                cells: tile.cells.len() as u32,
            });
            for floor in rows.into_iter().flatten() {
                tile.floors[floor as usize].rect = rect;
                tile.cells.push(floor);
            }
        }

        for rect in 0..tile.rects.len() as u16 {
            tile.begins.push(tile.openings.len() as u32);
            let Rect { low, high, cells } = tile.rects[rect as usize];
            let [across, along] = [(high[0] - low[0]) as usize, (high[1] - low[1]) as usize];
            for side in 0..4 {
                let count = if side % 2 == 0 { along } else { across };
                let first = low[1 - side % 2];
                let leads = |step: usize| {
                    let inside = match side {
                        0 => step * across + across - 1,
                        1 => (along - 1) * across + step,
                        2 => step * across,
                        _ => step,
                    };
                    match next(tile.cells[cells as usize + inside], side) {
                        NONE => NONE,
                        floor => tile.floors[floor as usize].rect,
                    }
                };
                runs(count, leads, |to, from, until| {
                    tile.openings.push(Opening {
                        to,
                        side: side as u8,
                        from: first + from as u8,
                        until: first + until as u8,
                    });
                });
            }
        }
        tile.begins.push(tile.openings.len() as u32);
        tile
    }

    /// Which floor one gets to from each floor to each side.
    fn links(&self, all: &Floors) -> Vec<[u32; 4]> {
        let mut links = vec![[u32::MAX; 4]; all.floors.len()];
        for z in 0..self.wide {
            for x in 0..self.wide {
                for index in all.column(z * self.wide + x) {
                    for (side, link) in links[index].iter_mut().enumerate() {
                        let Some(cell) = self.beside(x, z, side) else {
                            continue;
                        };
                        let floor = &all.floors[index];
                        let near = |a: &usize, b: &usize| {
                            let far = |i: usize| (all.floors[i].height - floor.height).abs();
                            far(*a).total_cmp(&far(*b))
                        };
                        let fits = |i: &usize| connects(&self.figure, floor, &all.floors[*i]);
                        if let Some(best) = all.column(cell).filter(fits).min_by(near) {
                            *link = best as u32;
                        }
                    }
                }
            }
        }
        // Where two floors lead to the same one, only one of them does so back.
        for index in 0..links.len() {
            for side in 0..4 {
                let to = links[index][side];
                if to != u32::MAX && links[to as usize][(side + 2) % 4] != index as u32 {
                    links[index][side] = u32::MAX;
                }
            }
        }
        links
    }

    fn beside(&self, x: usize, z: usize, side: usize) -> Option<usize> {
        let (right, away) = SIDES[side];
        let x = x.checked_add_signed(right as isize)?;
        let z = z.checked_add_signed(away as isize)?;
        (x < self.wide && z < self.wide).then_some(z * self.wide + x)
    }

    /// Whether there is enough room around each floor.
    fn free(&self, all: &Floors, links: &[[u32; 4]]) -> Vec<bool> {
        let figure = &self.figure;
        // The way to the closest wall and to the closest edge, in cells.
        let mut walls = vec![FAR; all.floors.len()];
        let mut edges = vec![FAR; all.floors.len()];
        for z in 0..self.wide {
            for x in 0..self.wide {
                for index in all.column(z * self.wide + x) {
                    for side in 0..4 {
                        let Some(cell) = self.beside(x, z, side) else {
                            continue;
                        };
                        if links[index][side] != u32::MAX {
                            continue;
                        }
                        let floor = all.floors[index].height;
                        let (from, until) = (floor + figure.climb(), floor + figure.height);
                        let mut solids = all.solids_of(cell).iter();
                        let wall =
                            figure.flat || solids.any(|(low, high)| *high > from && *low < until);
                        let way = (SIDES[side].0 as i16, SIDES[side].1 as i16);
                        let nearest = if wall { &mut walls } else { &mut edges };
                        nearest[index] = closer(nearest[index], way);
                    }
                }
            }
        }
        for ways in [&mut walls, &mut edges] {
            let mut pass = |x: usize, z: usize, sides: &[usize]| {
                for index in all.column(z * self.wide + x) {
                    for &side in sides {
                        let to = links[index][side];
                        if to != u32::MAX && ways[to as usize] != FAR {
                            let (right, away) = ways[to as usize];
                            let step = SIDES[side];
                            let way = (right + step.0 as i16, away + step.1 as i16);
                            ways[index] = closer(ways[index], way);
                        }
                    }
                }
            };
            for z in 0..self.wide {
                (0..self.wide).for_each(|x| pass(x, z, &[2, 3]));
                (0..self.wide).rev().for_each(|x| pass(x, z, &[0]));
            }
            for z in (0..self.wide).rev() {
                (0..self.wide).rev().for_each(|x| pass(x, z, &[0, 1]));
                (0..self.wide).for_each(|x| pass(x, z, &[2]));
            }
        }
        let room = |way: (i16, i16), needed: f32| {
            way == FAR || length(way).sqrt() * self.cell >= needed - self.cell * TOLERANCE
        };
        walls
            .into_iter()
            .zip(edges)
            .map(|(wall, edge)| room(wall, figure.radius) && room(edge, figure.radius * LEDGE))
            .collect()
    }
}

/// Nothing is near.
const FAR: (i16, i16) = (i16::MAX, i16::MAX);

/// The square of how far the edge of a cell is away.
fn length((right, away): (i16, i16)) -> f32 {
    let side = |cells: i16| (cells.unsigned_abs() as f32 - 0.5).max(0.0);
    side(right).powi(2) + side(away).powi(2)
}

fn closer(a: (i16, i16), b: (i16, i16)) -> (i16, i16) {
    if a == FAR || length(b) < length(a) {
        b
    } else {
        a
    }
}

/// Calls `found` for all steps in a row that lead to the same place.
pub(crate) fn runs<T: Copy + PartialEq + Nowhere>(
    count: usize,
    leads: impl Fn(usize) -> T,
    mut found: impl FnMut(T, usize, usize),
) {
    let mut from = 0;
    while from < count {
        let to = leads(from);
        let mut until = from + 1;
        while until < count && leads(until) == to {
            until += 1;
        }
        if !to.is_nowhere() {
            found(to, from, until);
        }
        from = until;
    }
}

pub(crate) trait Nowhere {
    fn is_nowhere(&self) -> bool;
}

impl Nowhere for u16 {
    fn is_nowhere(&self) -> bool {
        *self == NONE
    }
}

struct Floors {
    columns: Vec<u32>,
    floors: Vec<Floor>,
    solid_columns: Vec<u32>,
    /// From where to where something is solid.
    solids: Vec<(f32, f32)>,
}

impl Floors {
    fn column(&self, cell: usize) -> std::ops::Range<usize> {
        self.columns[cell] as usize..self.columns[cell + 1] as usize
    }

    fn solids_of(&self, cell: usize) -> &[(f32, f32)] {
        &self.solids[self.solid_columns[cell] as usize..self.solid_columns[cell + 1] as usize]
    }
}

/// A triangle that was cut a few times.
#[derive(Clone, Copy)]
struct Polygon {
    corners: [Vec3; 8],
    count: usize,
}

impl From<[Vec3; 3]> for Polygon {
    fn from([a, b, c]: [Vec3; 3]) -> Self {
        let mut corners = [Vec3::ZERO; 8];
        corners[..3].copy_from_slice(&[a, b, c]);
        Self { corners, count: 3 }
    }
}

impl Polygon {
    /// The part where `inside` is not negative.
    fn keep(&self, inside: impl Fn(Vec3) -> f32) -> Self {
        let mut result = Self {
            corners: [Vec3::ZERO; 8],
            count: 0,
        };
        let mut add = |corner: Vec3| {
            if result.count < 8 {
                result.corners[result.count] = corner;
                result.count += 1;
            }
        };
        for index in 0..self.count {
            let from = self.corners[index];
            let to = self.corners[(index + 1) % self.count];
            let (a, b) = (inside(from), inside(to));
            if a >= 0.0 {
                add(from);
            }
            if (a > 0.0 && b < 0.0) || (a < 0.0 && b > 0.0) {
                add(from + (to - from) * (a / (a - b)));
            }
        }
        result
    }

    fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let corners = self.corners[..self.count].iter();
        (self.count > 0).then(|| {
            corners.fold((Vec3::MAX, Vec3::MIN), |(low, high), corner| {
                (low.min(*corner), high.max(*corner))
            })
        })
    }
}
