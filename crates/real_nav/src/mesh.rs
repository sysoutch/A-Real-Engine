//! Tiles next to each other, and everything one can ask them.

use std::collections::HashMap;

use real_engine::glam::{Vec2, Vec3};

use crate::figure::Figure;
use crate::tile::{self, connects, runs, Nowhere, Opening, Tile, NONE, SIDES, SIZE};

/// A rectangle: the place of its tile in `Mesh::tiles`, and its number there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct RectId(pub u32);

impl RectId {
    const NOWHERE: Self = Self(u32::MAX);

    fn new(slot: usize, rect: u16) -> Self {
        Self((slot as u32) << 16 | rect as u32)
    }

    pub fn slot(self) -> usize {
        (self.0 >> 16) as usize
    }

    fn rect(self) -> u16 {
        self.0 as u16
    }
}

impl Nowhere for RectId {
    fn is_nowhere(&self) -> bool {
        *self == Self::NOWHERE
    }
}

/// The most tiles that a mesh can have.
pub(crate) const MOST_TILES: usize = 0xffff;

#[derive(Debug, Clone)]
pub(crate) struct Placed {
    pub at: [i32; 2],
    pub tile: Tile,
    /// Openings of each rectangle to the tiles around.
    outer: Vec<Vec<Opening<RectId>>>,
    /// Which change of the mesh made it.
    pub version: u32,
}

/// Something that leads from one place to another: a jump or a ladder.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Bridge {
    /// Which link it is, and whether it is used the other way round.
    pub link: usize,
    pub back: bool,
    pub from: Vec3,
    pub to: Vec3,
    pub into: RectId,
    pub cost: f32,
}

/// Where figures of one size can walk.
#[derive(Debug, Clone)]
pub struct Mesh {
    pub(crate) figure: Figure,
    pub(crate) cell: f32,
    pub(crate) tiles: Vec<Placed>,
    slots: HashMap<[i32; 2], usize>,
    pub(crate) bridges: HashMap<RectId, Vec<Bridge>>,
    pub(crate) version: u32,
}

/// A place on the mesh.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Spot {
    pub rect: RectId,
    pub place: Vec3,
}

/// Where one rectangle ends and the next one begins.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Gate {
    pub to: RectId,
    pub side: usize,
    /// Its two ends, along the axis that the side does not cross.
    pub a: Vec2,
    pub b: Vec2,
}

/// Four corners against the clock, for showing the mesh.
pub type Quad = [Vec3; 4];

fn flat(place: Vec3) -> Vec2 {
    Vec2::new(place.x, place.z)
}

impl Mesh {
    pub(crate) fn new(figure: Figure) -> Self {
        Self {
            figure,
            cell: figure.cell(),
            tiles: Vec::new(),
            slots: HashMap::new(),
            bridges: HashMap::new(),
            version: 0,
        }
    }

    pub fn figure(&self) -> &Figure {
        &self.figure
    }

    /// Counts the changes.
    pub fn version(&self) -> u32 {
        self.version
    }

    pub(crate) fn tile_size(&self) -> f32 {
        self.cell * SIZE as f32
    }

    pub(crate) fn tile_at(&self, place: Vec3) -> [i32; 2] {
        [place.x, place.z].map(|along| (along / self.tile_size()).floor() as i32)
    }

    pub(crate) fn has(&self, at: [i32; 2]) -> bool {
        self.slots.contains_key(&at)
    }

    // ------------------------------------------------------------------ tiles

    /// Puts a tile in its place, and connects it with those around it.
    pub(crate) fn put(&mut self, at: [i32; 2], tile: Tile) {
        self.version += 1;
        let placed = Placed {
            at,
            outer: Vec::new(),
            tile,
            version: self.version,
        };
        let slot = match self.slots.get(&at) {
            Some(&slot) => {
                self.tiles[slot] = placed;
                slot
            }
            None if self.tiles.len() < MOST_TILES => {
                self.slots.insert(at, self.tiles.len());
                self.tiles.push(placed);
                self.tiles.len() - 1
            }
            None => return,
        };
        self.connect(slot);
        for (right, away) in SIDES {
            if let Some(&beside) = self.slots.get(&[at[0] + right, at[1] + away]) {
                self.connect(beside);
            }
        }
    }

    fn connect(&mut self, slot: usize) {
        let Placed { at, tile, .. } = &self.tiles[slot];
        let mut outer = vec![Vec::new(); tile.rects.len()];
        for (side, (right, away)) in SIDES.into_iter().enumerate() {
            let Some(&beside) = self.slots.get(&[at[0] + right, at[1] + away]) else {
                continue;
            };
            let other = &self.tiles[beside].tile;
            for (index, rect) in tile.rects.iter().enumerate() {
                let along = 1 - side % 2;
                let is_at_edge = match side {
                    0 | 1 => rect.high[side] as usize == SIZE,
                    _ => rect.low[side - 2] == 0,
                };
                if !is_at_edge {
                    continue;
                }
                let first = rect.low[along] as usize;
                let last = SIZE - 1;
                let leads = |step: usize| {
                    let step = first + step;
                    let (own, theirs) = match side {
                        0 => ((last, step), (0, step)),
                        1 => ((step, last), (step, 0)),
                        2 => ((0, step), (last, step)),
                        _ => ((step, 0), (step, last)),
                    };
                    let floor = tile.floor(index as u16, own.0, own.1);
                    let floors = other.column(theirs.0, theirs.1).iter();
                    let far = |one: &&_| {
                        let one: &tile::Floor = one;
                        (one.height - floor.height).abs()
                    };
                    let next = floors
                        .filter(|one| connects(&self.figure, &floor, one))
                        .min_by(|a, b| far(a).total_cmp(&far(b)));
                    next.map_or(RectId::NOWHERE, |next| RectId::new(beside, next.rect))
                };
                let count = rect.high[along] as usize - first;
                runs(count, leads, |to, from, until| {
                    outer[index].push(Opening {
                        to,
                        side: side as u8,
                        from: (first + from) as u8,
                        until: (first + until) as u8,
                    });
                });
            }
        }
        self.tiles[slot].outer = outer;
    }

    // ------------------------------------------------------------- rectangles

    /// The corners of a rectangle, seen from above.
    pub(crate) fn area(&self, id: RectId) -> (Vec2, Vec2) {
        let placed = &self.tiles[id.slot()];
        let rect = &placed.tile.rects[id.rect() as usize];
        let corner = |cells: [u8; 2]| self.corner(placed.at, cells);
        (corner(rect.low), corner(rect.high))
    }

    fn corner(&self, tile: [i32; 2], cells: [u8; 2]) -> Vec2 {
        let along =
            |axis: usize| (tile[axis] as i64 * SIZE as i64 + cells[axis] as i64) as f32 * self.cell;
        Vec2::new(along(0), along(1))
    }

    /// Everywhere a rectangle leads to.
    pub(crate) fn gates(&self, id: RectId) -> impl Iterator<Item = Gate> + '_ {
        let placed = &self.tiles[id.slot()];
        let rect = placed.tile.rects[id.rect() as usize];
        let inner = placed.tile.openings(id.rect()).iter();
        let inner = inner.map(move |one| Opening {
            to: RectId::new(id.slot(), one.to),
            side: one.side,
            from: one.from,
            until: one.until,
        });
        let outer = placed.outer[id.rect() as usize].iter().copied();
        inner.chain(outer).map(move |opening| {
            let side = opening.side as usize;
            let edge = match side {
                0 | 1 => rect.high[side],
                _ => rect.low[side - 2],
            };
            let corner = |along: u8| {
                let cells = if side.is_multiple_of(2) {
                    [edge, along]
                } else {
                    [along, edge]
                };
                self.corner(placed.at, cells)
            };
            Gate {
                to: opening.to,
                side,
                a: corner(opening.from),
                b: corner(opening.until),
            }
        })
    }

    /// Tiles around a rectangle that nobody has worked out yet.
    pub(crate) fn unknown_beside(&self, id: RectId) -> impl Iterator<Item = [i32; 2]> + '_ {
        let placed = &self.tiles[id.slot()];
        let rect = placed.tile.rects[id.rect() as usize];
        let sides = SIDES
            .into_iter()
            .enumerate()
            .filter(move |(side, _)| match side {
                0 | 1 => rect.high[*side] as usize == SIZE,
                _ => rect.low[side - 2] == 0,
            });
        sides
            .map(|(_, (right, away))| [placed.at[0] + right, placed.at[1] + away])
            .filter(|at| !self.has(*at))
    }

    /// The cell of the rectangle that a place is in, or the closest one.
    fn cell_in(&self, id: RectId, place: Vec2) -> (usize, usize) {
        let placed = &self.tiles[id.slot()];
        let rect = placed.tile.rects[id.rect() as usize];
        let inside = (place - self.corner(placed.at, [0, 0])) / self.cell;
        let along = |value: f32, axis: usize| {
            let (low, high) = (rect.low[axis] as i64, rect.high[axis] as i64 - 1);
            (value.floor() as i64).clamp(low, high) as usize
        };
        (along(inside.x, 0), along(inside.y, 1))
    }

    /// How high the ground is at a place of a rectangle. Between the middles
    /// of the cells it goes on evenly.
    pub(crate) fn height(&self, id: RectId, place: Vec2) -> f32 {
        if self.figure.flat {
            return 0.0;
        }
        let (x, z) = self.cell_in(id, place);
        let placed = &self.tiles[id.slot()];
        let own = placed.tile.floor(id.rect(), x, z).height;
        let inside = (place - self.corner(placed.at, [x as u8, z as u8])) / self.cell - 0.5;
        let (right, away) = (inside.x.clamp(-0.5, 0.5), inside.y.clamp(-0.5, 0.5));
        let beside = |dx: i64, dz: i64| {
            let climb = self.figure.climb() * (dx.abs() + dz.abs()) as f32;
            let near = |height: &f32| (height - own).abs() <= climb;
            let floors = self.floors_at(placed.at, x as i64 + dx, z as i64 + dz);
            let heights = floors.iter().map(|floor| floor.height).filter(near);
            let far = |a: &f32, b: &f32| (a - own).abs().total_cmp(&(b - own).abs());
            heights.min_by(far).unwrap_or(own)
        };
        let (dx, dz) = (right.signum() as i64, away.signum() as i64);
        let (right, away) = (right.abs(), away.abs());
        let near = own + (beside(dx, 0) - own) * right;
        let (a, b) = (beside(0, dz), beside(dx, dz));
        let far = a + (b - a) * right;
        near + (far - near) * away
    }

    /// The floors of a cell that may be in the next tile.
    fn floors_at(&self, tile: [i32; 2], x: i64, z: i64) -> &[tile::Floor] {
        let size = SIZE as i64;
        let at = [
            tile[0] + x.div_euclid(size) as i32,
            tile[1] + z.div_euclid(size) as i32,
        ];
        let Some(&slot) = self.slots.get(&at) else {
            return &[];
        };
        let (x, z) = (x.rem_euclid(size), z.rem_euclid(size));
        self.tiles[slot].tile.column(x as usize, z as usize)
    }

    // ---------------------------------------------------------------- questions

    /// The closest place to stand within `reach` meters. What is below a place
    /// is closer than what is above it, as places are often in the middle of
    /// something that stands.
    pub(crate) fn nearest(&self, place: Vec3, reach: f32) -> Option<Spot> {
        if !place.is_finite() {
            return None;
        }
        let at = flat(place) / self.cell;
        let (cx, cz) = (at.x.floor() as i64, at.y.floor() as i64);
        let rings = (reach / self.cell).ceil().clamp(0.0, 400.0) as i64;
        let size = SIZE as i64;
        let mut best: Option<(f32, Spot)> = None;
        let look = |best: &mut Option<(f32, Spot)>, x: i64, z: i64| {
            let tile = [x.div_euclid(size) as i32, z.div_euclid(size) as i32];
            let Some(&slot) = self.slots.get(&tile) else {
                return;
            };
            let (own_x, own_z) = (x.rem_euclid(size), z.rem_euclid(size));
            let floors = self.tiles[slot].tile.column(own_x as usize, own_z as usize);
            if floors.is_empty() {
                return;
            }
            let low = Vec2::new(x as f32, z as f32) * self.cell;
            let spot = flat(place).clamp(low, low + self.cell);
            for floor in floors.iter().filter(|floor| floor.rect != NONE) {
                let up = floor.height - place.y;
                let up = if up <= self.figure.step {
                    up.abs() * 0.5
                } else {
                    up * 2.0
                };
                let aside = spot.distance(flat(place));
                let cost = aside + if self.figure.flat { 0.0 } else { up };
                let near = aside <= reach && (self.figure.flat || up <= reach * 2.0);
                if near && best.as_ref().is_none_or(|(least, _)| cost < *least) {
                    let rect = RectId::new(slot, floor.rect);
                    let place = Vec3::new(spot.x, floor.height, spot.y);
                    *best = Some((cost, Spot { rect, place }));
                }
            }
        };
        for ring in 0..=rings {
            if ring == 0 {
                look(&mut best, cx, cz);
            } else {
                for step in -ring..ring {
                    look(&mut best, cx + step, cz - ring);
                    look(&mut best, cx + ring, cz + step);
                    look(&mut best, cx - step, cz + ring);
                    look(&mut best, cx - ring, cz - step);
                }
            }
            // Everything in the rings after this one is farther away.
            let least = best.as_ref().map(|(least, _)| *least);
            if least.is_some_and(|least| least <= ring as f32 * self.cell) {
                break;
            }
        }
        let (_, mut spot) = best?;
        spot.place.y = self.height(spot.rect, flat(spot.place));
        Some(spot)
    }

    /// Goes straight from a place on the mesh towards another one. Gives where
    /// it ends, and whether it got there.
    pub(crate) fn straight(&self, from: Spot, to: Vec2) -> (Spot, bool) {
        const HAIR: f32 = 1e-4;
        let mut rect = from.rect;
        let (low, high) = self.area(rect);
        let mut at = flat(from.place).clamp(low, high);
        let end = |rect: RectId, at: Vec2| {
            let place = Vec3::new(at.x, self.height(rect, at), at.y);
            Spot { rect, place }
        };
        // Never comes to this, unless numbers are too large to be exact.
        for _ in 0..10_000 {
            let (low, high) = self.area(rect);
            let inside = |at: Vec2| at.cmpge(low - HAIR).all() && at.cmple(high + HAIR).all();
            if inside(to) {
                return (end(rect, to.clamp(low, high)), true);
            }
            let way = to - at;
            let part = |way: f32, at: f32, low: f32, high: f32| match way {
                way if way > 0.0 => ((high - at) / way).max(0.0),
                way if way < 0.0 => ((low - at) / way).max(0.0),
                _ => f32::MAX,
            };
            let across = part(way.x, at.x, low.x, high.x);
            let along = part(way.y, at.y, low.y, high.y);
            let first = across.min(along);
            let edge = (at + way * first.min(1.0)).clamp(low, high);
            let is_out = |side: usize| match side {
                0 => way.x > 0.0 && across <= along + HAIR,
                1 => way.y > 0.0 && along <= across + HAIR,
                2 => way.x < 0.0 && across <= along + HAIR,
                _ => way.y < 0.0 && along <= across + HAIR,
            };
            let next = self.gates(rect).find(|gate| {
                is_out(gate.side)
                    && edge.cmpge(gate.a - HAIR).all()
                    && edge.cmple(gate.b + HAIR).all()
            });
            let Some(gate) = next else {
                return (end(rect, edge), false);
            };
            rect = gate.to;
            at = edge;
        }
        (end(rect, at), false)
    }

    /// Goes on along walls instead of stopping at them.
    pub(crate) fn slide(&self, from: Spot, to: Vec2) -> Spot {
        let (mut spot, arrived) = self.straight(from, to);
        if !arrived {
            let rest = to - flat(spot.place);
            // The edges of the mesh all go along X or Z.
            for only in [Vec2::new(rest.x, 0.0), Vec2::new(0.0, rest.y)] {
                spot = self.straight(spot, flat(spot.place) + only).0;
            }
        }
        spot
    }

    // ----------------------------------------------------------------- showing

    /// Whether anything at all can be walked on.
    pub fn is_empty(&self) -> bool {
        self.tiles.iter().all(|placed| placed.tile.rects.is_empty())
    }

    /// How many square meters figures can walk on.
    pub fn ground(&self) -> f32 {
        let cells = self.tiles.iter().map(|placed| placed.tile.floors.len());
        cells.sum::<usize>() as f32 * self.cell * self.cell
    }

    /// Where the ground that figures can walk on ends, as lines in the world,
    /// for showing it. `layer` is the Z of a flat world.
    pub fn rims(&self, layer: f32, mut add: impl FnMut(Vec3, Vec3)) {
        for (slot, placed) in self.tiles.iter().enumerate() {
            for (index, rect) in placed.tile.rects.iter().enumerate() {
                let id = RectId::new(slot, index as u16);
                let gates: Vec<Gate> = self.gates(id).collect();
                for side in 0..4 {
                    let across = side % 2;
                    let along = 1 - across;
                    let edge = match side {
                        0 | 1 => rect.high[across],
                        _ => rect.low[across],
                    };
                    let place = |cell: u8| {
                        let mut cells = [edge; 2];
                        cells[along] = cell;
                        self.corner(placed.at, cells)
                    };
                    let is_open = |cell: u8| {
                        let middle = (place(cell)[along] + place(cell + 1)[along]) * 0.5;
                        let mut there = gates.iter().filter(|gate| gate.side == side);
                        there.any(|gate| gate.a[along] < middle && middle < gate.b[along])
                    };
                    let up = |at: Vec2| {
                        let hair = self.cell * 0.02;
                        let (low, high) = self.area(id);
                        let inside = at.clamp(low + hair, high - hair);
                        let place = Vec3::new(at.x, self.height(id, inside), at.y);
                        self.figure.stand_up(place, layer)
                    };
                    // Pieces that go on straight become one line.
                    let mut line: Option<(Vec3, Vec3)> = None;
                    for cell in rect.low[along]..rect.high[along] {
                        if is_open(cell) {
                            line.take().into_iter().for_each(|(a, b)| add(a, b));
                            continue;
                        }
                        let (a, b) = (up(place(cell)), up(place(cell + 1)));
                        line = Some(match line {
                            Some((from, to))
                                if (to - from)
                                    .normalize_or_zero()
                                    .dot((b - a).normalize_or_zero())
                                    > 0.9999 =>
                            {
                                (from, b)
                            }
                            before => {
                                before.into_iter().for_each(|(a, b)| add(a, b));
                                (a, b)
                            }
                        });
                    }
                    line.into_iter().for_each(|(a, b)| add(a, b));
                }
            }
        }
    }

    /// The whole mesh as pieces of the ground, in the world, for showing it.
    /// What is even is one piece. `layer` is the Z of a flat world.
    pub fn quads(&self, layer: f32, mut add: impl FnMut(Quad)) {
        for placed in &self.tiles {
            let tile = &placed.tile;
            for (index, rect) in tile.rects.iter().enumerate() {
                let index = index as u16;
                let id = RectId::new(self.slots[&placed.at], index);
                let (left, right) = (rect.low[0] as usize, rect.high[0] as usize);
                let (near, far) = (rect.low[1] as usize, rect.high[1] as usize);
                let first = tile.floor(index, left, near).height;
                let even = (near..far)
                    .flat_map(|z| (left..right).map(move |x| (x, z)))
                    .all(|(x, z)| (tile.floor(index, x, z).height - first).abs() < 0.01);
                let mut piece = |low: [u8; 2], high: [u8; 2]| {
                    let (low, high) = (self.corner(placed.at, low), self.corner(placed.at, high));
                    let hair = self.cell * 0.02;
                    add([
                        (low.x, low.y),
                        (low.x, high.y),
                        (high.x, high.y),
                        (high.x, low.y),
                    ]
                    .map(|(x, z)| {
                        let inside = Vec2::new(x, z).clamp(low + hair, high - hair);
                        let place = Vec3::new(x, self.height(id, inside), z);
                        self.figure.stand_up(place, layer)
                    }));
                };
                if even {
                    piece(rect.low, rect.high);
                    continue;
                }
                for z in near..far {
                    for x in left..right {
                        let (x, z) = (x as u8, z as u8);
                        piece([x, z], [x + 1, z + 1]);
                    }
                }
            }
        }
    }
}
