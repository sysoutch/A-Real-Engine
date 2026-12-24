//! Heat inside of a body: how it spreads, cools and runs down, and what it
//! leaves behind. Works on the processor, because browsers with WebGL2 have
//! nothing else that could do it, and only where something is hot.

use std::collections::BTreeSet;
use std::sync::Arc;

use real_engine::glam::{IVec3, Vec3};

use crate::body::{Body, Grid};
use crate::noise::{noise, smoothstep};

/// Heat is worked out in bricks of so many places along each side.
const BRICK: i32 = 8;
/// The surface is made in blocks of so many cells along each side.
pub(crate) const BLOCK: i32 = 16;
/// How far around a change the surface looks different, in cells.
const MARGIN: i32 = 2;

/// White hot.
pub const HOTTEST: f32 = 3.0;
/// Below this, heat neither shows nor does anything.
const COLD: f32 = 0.02;
/// Heat only spreads so far into the air, in cells.
const AIR: f32 = -2.5;
/// Heat that makes rock soft.
const MELTS_AT: f32 = 1.5;
/// How much rock melts in a second for each step of heat above that.
const MELT_RATE: f32 = 0.8;
/// Rock is gone where this much of it has melted.
pub(crate) const GONE: f32 = 0.9;
const MOST_MELT: f32 = 1.5;
/// Share of the heat that goes over to the neighbors in a second.
const SPREADS: f32 = 3.0;
const COOLS: f32 = 0.25;
/// Lets heat really come to an end.
const COOLS_ALWAYS: f32 = 0.02;
const GLASS_AT: f32 = 1.0;
const SCORCH_FADES: f32 = 0.005;
/// Heat at which lava starts to run, how fast it does in cells per second, and
/// how much it cools on the way.
const RUNS_AT: f32 = 0.55;
const RUNS: f32 = 12.0;
const RUN_COOLS: f32 = 0.25;
/// Lava runs in thin streaks: how fine they are, and how much they cover.
const STREAKS: f32 = 0.3;
const STREAKS_COVER: f32 = 0.42;
/// How uneven the edges of holes are.
const EDGE: f32 = 0.12;
/// Walls of craters meet the old surface in a round edge, in cells.
const BEVEL: f32 = 1.5;
/// How steeply rock ends where it is gone, in cells for all of the melt.
const STEEP: f32 = 3.0;
/// Pieces smaller than this share of the rock do not stay in the air.
const CRUMB: f32 = 0.02;

/// How a rock takes heat. 1 is usual everywhere.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Nature {
    /// Harder rock melts more slowly.
    pub hardness: f32,
    pub cooling: f32,
    pub spreading: f32,
    pub dripping: f32,
}

impl Default for Nature {
    fn default() -> Self {
        Self {
            hardness: 1.0,
            cooling: 1.0,
            spreading: 1.0,
            dripping: 1.0,
        }
    }
}

/// Heat along a line, in the space of the body.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Hit {
    pub from: Vec3,
    pub to: Vec3,
    pub radius: f32,
    pub heat: f32,
    /// Share of the heat at the end of the line.
    pub end: f32,
    /// Rock that is gone at once.
    pub melt: f32,
}

/// Everything that heat did to one body.
pub(crate) struct Melt {
    pub body: Arc<Body>,
    pub heat: Vec<f32>,
    next: Vec<f32>,
    pub melt: Vec<f32>,
    pub scorch: Vec<f32>,
    pub glass: Vec<f32>,
    /// How deep a place lies in what is left of the rock, in cells.
    pub density: Vec<f32>,
    /// How easily lava runs through each place.
    streaks: Vec<f32>,
    /// The bricks that are hot, and those with known streaks.
    hot: Vec<bool>,
    known: Vec<bool>,
    down: Vec3,
    seed: f32,
    /// Blocks that have another shape, and those that only look different.
    pub changed: BTreeSet<usize>,
    pub warm: BTreeSet<usize>,
    /// Rock went away since the last look for crumbs.
    is_carved: bool,
}

fn round_up(a: i32, b: i32) -> i32 {
    (a + b - 1) / b
}

pub(crate) fn blocks_of(grid: &Grid) -> IVec3 {
    grid.size.map(|size| round_up(size - 1, BLOCK))
}

fn bricks_of(grid: &Grid) -> IVec3 {
    grid.size.map(|size| round_up(size, BRICK))
}

fn number(at: IVec3, size: IVec3) -> usize {
    (at.x + (at.y + at.z * size.y) * size.x) as usize
}

fn place_of(number: usize, size: IVec3) -> IVec3 {
    let (number, rest) = (number as i32, number as i32 / size.x);
    IVec3::new(number % size.x, rest % size.y, rest / size.y)
}

pub(crate) fn block_at(block: usize, grid: &Grid) -> IVec3 {
    place_of(block, blocks_of(grid))
}

/// Smaller of two depths, with a round edge between them.
fn round_min(a: f32, b: f32) -> f32 {
    let share = (0.5 + 0.5 * (b - a) / BEVEL).clamp(0.0, 1.0);
    b + (a - b) * share - BEVEL * share * (1.0 - share)
}

impl Melt {
    pub fn new(body: Arc<Body>, seed: f32) -> Self {
        let count = body.grid.count();
        let bricks = bricks_of(&body.grid).element_product() as usize;
        Self {
            heat: vec![0.0; count],
            next: vec![0.0; count],
            melt: vec![0.0; count],
            scorch: vec![0.0; count],
            glass: vec![0.0; count],
            density: body.depth.clone(),
            streaks: vec![0.0; count],
            hot: vec![false; bricks],
            known: vec![false; bricks],
            down: Vec3::NEG_Y,
            seed,
            changed: BTreeSet::new(),
            warm: BTreeSet::new(),
            is_carved: false,
            body,
        }
    }

    pub fn is_hot(&self) -> bool {
        self.hot.contains(&true)
    }

    /// The number of blocks that exist.
    pub fn block_count(&self) -> usize {
        blocks_of(&self.body.grid).element_product() as usize
    }

    /// Marks everything whose surface needs what lies between two places.
    fn touch(&mut self, low: IVec3, high: IVec3, has_shape: bool) {
        let blocks = blocks_of(&self.body.grid);
        let low = ((low - MARGIN).max(IVec3::ZERO)) / BLOCK;
        let high = ((high + MARGIN) / BLOCK).min(blocks - 1);
        for z in low.z..=high.z {
            for y in low.y..=high.y {
                for x in low.x..=high.x {
                    let block = number(IVec3::new(x, y, z), blocks);
                    if has_shape {
                        self.changed.insert(block);
                    }
                    self.warm.insert(block);
                }
            }
        }
    }

    /// Works out anew how much rock is left at a place.
    fn carve(&mut self, index: usize, at: Vec3) {
        let (depth, melt) = (self.body.depth[index], self.melt[index]);
        // The surface of whole rock stays exactly where it was.
        if melt <= 0.0 {
            self.density[index] = depth;
            return;
        }
        let size = self.body.grid.size.max_element() as f32;
        let uneven = (noise(at * (14.0 / size) + self.seed) - 0.5) * EDGE;
        let left = (GONE - melt - uneven * (melt * 4.0).min(1.0)) * STEEP;
        self.density[index] = match left - depth >= BEVEL {
            true => depth,
            false => round_min(depth, left),
        };
    }

    pub fn add(&mut self, hit: &Hit, nature: &Nature) {
        let grid = self.body.grid;
        let (from, to) = (grid.cells_at(hit.from), grid.cells_at(hit.to));
        let radius = (hit.radius / grid.cell).max(1.0);
        let low = (from.min(to) - radius).ceil().as_ivec3().max(IVec3::ONE);
        let high = (from.max(to) + radius).floor().as_ivec3();
        let high = high.min(grid.size - 2);
        if low.cmpgt(high).any() {
            return;
        }
        let way = to - from;
        let long = way.length_squared().max(1e-6);
        let bricks = bricks_of(&grid);
        let melt = hit.melt / nature.hardness.max(0.05);
        for z in low.z..=high.z {
            for y in low.y..=high.y {
                for x in low.x..=high.x {
                    let place = IVec3::new(x, y, z);
                    let at = place.as_vec3();
                    let along = ((at - from).dot(way) / long).clamp(0.0, 1.0);
                    let far = at.distance(from + way * along);
                    if far >= radius {
                        continue;
                    }
                    let index = grid.index(place);
                    if self.body.depth[index] < AIR {
                        continue;
                    }
                    let near = 1.0 - smoothstep(0.0, radius, far);
                    let share = near * near * (1.0 + (hit.end - 1.0) * along);
                    self.heat[index] = (self.heat[index] + hit.heat * share).min(HOTTEST);
                    if self.heat[index] > COLD {
                        self.hot[number(place / BRICK, bricks)] = true;
                    }
                    if melt * share > 0.0 {
                        self.melt[index] = (self.melt[index] + melt * share).min(MOST_MELT);
                        self.carve(index, at);
                    }
                }
            }
        }
        self.is_carved |= melt > 0.0;
        self.touch(low, high, melt > 0.0);
    }

    /// Turns what is down. Lava looks for new ways only when it is far off.
    pub fn set_down(&mut self, down: Vec3) {
        let down = down.normalize_or(Vec3::NEG_Y);
        if down.dot(self.down) < 0.999 {
            self.down = down;
            self.known.fill(false);
        }
    }

    pub fn down(&self) -> Vec3 {
        self.down
    }

    /// Lava runs in streaks along gravity, so what decides about them only
    /// changes across it.
    fn find_streaks(&mut self, brick: usize, low: IVec3, high: IVec3) {
        self.known[brick] = true;
        for z in low.z..high.z {
            for y in low.y..high.y {
                for x in low.x..high.x {
                    let at = Vec3::new(x as f32, y as f32, z as f32);
                    let flat = at - self.down * at.dot(self.down);
                    let height = noise(flat * STREAKS + self.seed);
                    let index = self.body.grid.index(IVec3::new(x, y, z));
                    let edge = 1.0 - STREAKS_COVER;
                    self.streaks[index] = smoothstep(edge, 1.0 - STREAKS_COVER * 0.5, height);
                }
            }
        }
    }

    /// Lets some time go by, a thirtieth of a second at most.
    pub fn step(&mut self, seconds: f32, nature: &Nature) {
        let grid = self.body.grid;
        let bricks = bricks_of(&grid);
        // Heat can reach the bricks around those that are hot.
        let mut awake = vec![false; self.hot.len()];
        for brick in 0..self.hot.len() {
            if !self.hot[brick] {
                continue;
            }
            let at = place_of(brick, bricks);
            let (low, high) = ((at - 1).max(IVec3::ZERO), (at + 1).min(bricks - 1));
            for z in low.z..=high.z {
                for y in low.y..=high.y {
                    for x in low.x..=high.x {
                        awake[number(IVec3::new(x, y, z), bricks)] = true;
                    }
                }
            }
        }
        let awake: Vec<usize> = (0..awake.len()).filter(|brick| awake[*brick]).collect();
        let area = |brick: usize| {
            let low = place_of(brick, bricks) * BRICK;
            // The outermost places stay cold, so everything has neighbors.
            (low.max(IVec3::ONE), (low + BRICK).min(grid.size - 1))
        };
        for brick in &awake {
            if !self.known[*brick] {
                let (low, high) = area(*brick);
                self.find_streaks(*brick, low, high);
            }
        }

        let steps = grid.steps();
        let spreads = (SPREADS * nature.spreading * seconds).clamp(0.0, 1.0);
        let runs = (RUNS * nature.dripping.max(0.0) * seconds).min(1.0);
        let run_keeps = (-RUN_COOLS * seconds).exp();
        let keeps = (-COOLS * nature.cooling * seconds).exp();
        let loses = COOLS_ALWAYS * nature.cooling * seconds;
        let melts = MELT_RATE / nature.hardness.max(0.05) * seconds;
        let fades = (-SCORCH_FADES * seconds).exp();
        // Lava comes from the place one cell higher, which lies between up to
        // eight others.
        let up = (-self.down).to_array();
        let mut sources: Vec<(isize, f32)> = vec![(0, 1.0)];
        for axis in 0..3 {
            let step = steps[axis] as isize * up[axis].signum() as isize;
            let share = up[axis].abs();
            sources = sources
                .into_iter()
                .flat_map(|(offset, weight)| {
                    [
                        (offset, weight * (1.0 - share)),
                        (offset + step, weight * share),
                    ]
                })
                .filter(|(_, weight)| *weight > 0.01)
                .collect();
        }

        for brick in &awake {
            let (low, high) = area(*brick);
            for z in low.z..high.z {
                for y in low.y..high.y {
                    let row = grid.index(IVec3::new(0, y, z));
                    for index in row + low.x as usize..row + high.x as usize {
                        if self.body.depth[index] < AIR {
                            self.next[index] = 0.0;
                            continue;
                        }
                        let here = self.heat[index];
                        let around = (self.heat[index + steps[0]]
                            + self.heat[index - steps[0]]
                            + self.heat[index + steps[1]]
                            + self.heat[index - steps[1]]
                            + self.heat[index + steps[2]]
                            + self.heat[index - steps[2]])
                            / 6.0;
                        let mut heat = here + (around - here) * spreads;
                        let streak = self.streaks[index];
                        if streak > 0.0 {
                            let above: f32 = sources
                                .iter()
                                .map(|(offset, weight)| {
                                    self.heat[(index as isize + offset) as usize] * weight
                                })
                                .sum();
                            let flows = streak * smoothstep(RUNS_AT, RUNS_AT + 0.5, above) * runs;
                            heat = heat.max(here + (above * run_keeps - here) * flows);
                        }
                        self.next[index] = (heat * keeps - loses).clamp(0.0, HOTTEST);
                    }
                }
            }
        }

        for brick in awake {
            let (low, high) = area(brick);
            let (mut hottest, mut was_hot, mut has_shape) = (0.0f32, 0.0f32, false);
            for z in low.z..high.z {
                for y in low.y..high.y {
                    let row = grid.index(IVec3::new(0, y, z));
                    for x in low.x..high.x {
                        let index = row + x as usize;
                        let heat = self.next[index];
                        was_hot = was_hot.max(self.heat[index]);
                        self.heat[index] = heat;
                        if heat <= 0.0 && self.scorch[index] <= 0.0 {
                            continue;
                        }
                        hottest = hottest.max(heat);
                        if heat > MELTS_AT && self.melt[index] < MOST_MELT {
                            let melt = self.melt[index] + (heat - MELTS_AT) * melts;
                            self.melt[index] = melt.min(MOST_MELT);
                            self.carve(index, Vec3::new(x as f32, y as f32, z as f32));
                            has_shape = true;
                        }
                        self.scorch[index] =
                            (self.scorch[index] * fades).max((heat * 1.25).min(1.0));
                        // Only where the rock was really about to melt.
                        let glass = ((heat - GLASS_AT) * 2.0).clamp(0.0, 1.0);
                        let glass = glass * (self.melt[index] * 3.0).min(1.0);
                        self.glass[index] = self.glass[index].max(glass);
                    }
                }
            }
            self.hot[brick] = hottest > COLD;
            if !self.hot[brick] {
                // What is left would never go away by itself.
                for z in low.z..high.z {
                    for y in low.y..high.y {
                        let row = grid.index(IVec3::new(0, y, z));
                        self.heat[row + low.x as usize..row + high.x as usize].fill(0.0);
                    }
                }
            }
            self.is_carved |= has_shape;
            if hottest > COLD || was_hot > COLD {
                self.touch(low, high - 1, has_shape);
            }
        }
    }

    /// Lets small pieces melt that hang in the air because everything around
    /// them is gone. Says where they were, in cells.
    pub fn drop_crumbs(&mut self) -> Vec<Vec3> {
        if !std::mem::take(&mut self.is_carved) {
            return Vec::new();
        }
        let grid = self.body.grid;
        let steps = grid.steps();
        let mut piece = vec![0u32; grid.count()];
        let mut sizes = vec![0usize];
        let mut open = Vec::new();
        for start in 0..grid.count() {
            if self.density[start] <= 0.0 || piece[start] != 0 {
                continue;
            }
            let number = sizes.len() as u32;
            sizes.push(0);
            piece[start] = number;
            open.push(start);
            while let Some(index) = open.pop() {
                sizes[number as usize] += 1;
                // Nothing at the border of the grid is solid.
                for step in steps {
                    for next in [index + step, index - step] {
                        if self.density[next] > 0.0 && piece[next] == 0 {
                            piece[next] = number;
                            open.push(next);
                        }
                    }
                }
            }
        }
        let most = sizes.iter().copied().max().unwrap_or_default();
        let limit = (self.body.inside as f32 * CRUMB) as usize;
        let is_crumb = |number: u32| {
            let size = sizes[number as usize];
            number != 0 && size < most && size <= limit
        };
        if !(1..sizes.len() as u32).any(is_crumb) {
            return Vec::new();
        }
        let mut middles = vec![Vec3::ZERO; sizes.len()];
        for index in 0..piece.len() {
            // The skin of a crumb lies between it and the places around it.
            let own = piece[index];
            if !is_crumb(own) {
                continue;
            }
            let at = place_of(index, grid.size);
            middles[own as usize] += at.as_vec3() / sizes[own as usize] as f32;
            self.melt[index] = MOST_MELT;
            self.density[index] = -1.0;
            self.touch(at, at, true);
        }
        let gone = (1..sizes.len() as u32).filter(|number| is_crumb(*number));
        gone.map(|number| middles[number as usize]).collect()
    }

    /// The first solid place on a line, in cells, and which way it faces.
    /// Goes through holes.
    pub fn ray(&self, from: Vec3, way: Vec3, far: f32) -> Option<(f32, Vec3)> {
        let grid = &self.body.grid;
        let (low, high) = (Vec3::ZERO, (grid.size - 1).as_vec3());
        // Into the grid.
        let to = 1.0 / way;
        let (a, b) = ((low - from) * to, (high - from) * to);
        let enters = a.min(b).max_element().max(0.0);
        let leaves = a.max(b).min_element().min(far);
        let mut along = enters;
        let mut before = enters;
        while along <= leaves {
            let depth = grid.sample(&self.density, from + way * along);
            if depth > 0.0 {
                let (mut low, mut high) = (before, along);
                for _ in 0..6 {
                    let middle = (low + high) * 0.5;
                    match grid.sample(&self.density, from + way * middle) > 0.0 {
                        true => high = middle,
                        false => low = middle,
                    }
                }
                let at = from + way * high;
                return Some((high, self.slope(at).normalize_or(-way)));
            }
            before = along;
            // Distances are a little too long far away from the surface.
            along += (-depth * 0.85).max(0.35);
        }
        None
    }

    /// Points out of the rock, any length.
    pub fn slope(&self, at: Vec3) -> Vec3 {
        let grid = &self.body.grid;
        let along = |axis: Vec3| {
            grid.sample(&self.density, at - axis) - grid.sample(&self.density, at + axis)
        };
        Vec3::new(along(Vec3::X), along(Vec3::Y), along(Vec3::Z))
    }

    /// Share of the rock that is gone.
    pub fn gone(&self) -> f32 {
        let left = self.density.iter().filter(|depth| **depth > 0.0).count();
        1.0 - (left as f32 / self.body.inside.max(1) as f32).min(1.0)
    }

    /// Makes the rock as it was.
    pub fn restore(&mut self) {
        for values in [
            &mut self.heat,
            &mut self.next,
            &mut self.melt,
            &mut self.scorch,
            &mut self.glass,
        ] {
            values.fill(0.0);
        }
        self.density.copy_from_slice(&self.body.depth);
        self.hot.fill(false);
        self.is_carved = false;
        self.changed.extend(0..self.block_count());
    }
}
