//! Keeps the meshes up to date with what is solid.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bevy_ecs::prelude::*;
use real_engine::background::{each, Task, Worker};
use real_engine::glam::{Vec2, Vec3};

use crate::figure::Figure;
use crate::link::LinkKind;
use crate::mesh::{Bridge, Mesh, Spot, MOST_TILES};
use crate::search::{self, Found};
use crate::solid::{Placed, Solid};
use crate::tile::{self, Tile};

/// Up to this many tiles are worked out before anybody asks for them. Larger
/// worlds are worked out where figures go.
const AHEAD: usize = 4096;
/// The size of the squares that solids are sorted into, and how many of them
/// one may cover before it is looked at everywhere.
const CHUNK: f32 = 32.0;
const MOST_CHUNKS: usize = 256;
/// How far a flat world goes on around everything that is in it.
const AROUND: f32 = 12.0;
/// How many tiles may be on their way at once, for each worker.
const AT_ONCE: usize = 4;
/// How long a browser works on it in each frame.
const MILLISECONDS: f32 = 2.0;
/// How far from the place in a question the ground may be.
pub(crate) const REACH: f32 = 2.0;
/// Tiles that a question may wait for.
const MOST_WAITED_FOR: usize = 400;

/// A way around everything.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Way {
    /// Its corners in the world, beginning where it starts.
    pub corners: Vec<Vec3>,
    /// Whether it leads to the goal. Otherwise it ends as close as one gets.
    pub complete: bool,
}

impl Way {
    /// Its length in meters.
    pub fn length(&self) -> f32 {
        let pairs = self.corners.windows(2);
        pairs.map(|pair| pair[0].distance(pair[1])).sum()
    }
}

/// A connection that figures take although there is no ground between.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Link {
    pub from: Vec3,
    pub to: Vec3,
    pub both_ways: bool,
    pub kind: LinkKind,
    /// How high a jump goes above its higher end.
    pub height: f32,
    /// How much longer than its length the way counts.
    pub cost: f32,
}

/// One tile to work out, and then what came of it.
struct Job {
    mesh: usize,
    at: [i32; 2],
    figure: Figure,
    solids: Vec<Arc<Placed>>,
    tile: Option<Tile>,
}

impl Task for Job {
    fn step(&mut self) -> bool {
        let solids = self.solids.iter().map(|solid| &**solid);
        self.tile = Some(tile::build(&self.figure, self.at, solids));
        true
    }
}

/// What is solid in a flat or in an upright world.
#[derive(Default)]
struct Ground {
    solids: HashMap<u64, Arc<Placed>>,
    chunks: HashMap<[i32; 2], Vec<u64>>,
    /// What covers too many chunks.
    wide: Vec<u64>,
    /// Around everything.
    bounds: Option<(Vec2, Vec2)>,
}

fn chunks(low: Vec3, high: Vec3) -> ([i32; 2], [i32; 2]) {
    let chunk = |value: f32| (value / CHUNK).floor() as i32;
    ([chunk(low.x), chunk(low.z)], [chunk(high.x), chunk(high.z)])
}

fn squares(low: [i32; 2], high: [i32; 2]) -> impl Iterator<Item = [i32; 2]> {
    (low[1]..=high[1]).flat_map(move |z| (low[0]..=high[0]).map(move |x| [x, z]))
}

fn count(low: [i32; 2], high: [i32; 2]) -> usize {
    let side = |axis: usize| (high[axis] as i64 - low[axis] as i64 + 1).max(0) as usize;
    side(0).saturating_mul(side(1))
}

impl Ground {
    fn add(&mut self, id: u64, solid: Arc<Placed>) {
        let (low, high) = chunks(solid.low, solid.high);
        if count(low, high) > MOST_CHUNKS {
            self.wide.push(id);
        } else {
            for chunk in squares(low, high) {
                self.chunks.entry(chunk).or_default().push(id);
            }
        }
        self.cover(solid.low, solid.high);
        self.solids.insert(id, solid);
    }

    fn remove(&mut self, id: u64) -> Option<Arc<Placed>> {
        let solid = self.solids.remove(&id)?;
        let (low, high) = chunks(solid.low, solid.high);
        if count(low, high) > MOST_CHUNKS {
            self.wide.retain(|other| *other != id);
        } else {
            for chunk in squares(low, high) {
                if let Some(ids) = self.chunks.get_mut(&chunk) {
                    ids.retain(|other| *other != id);
                    if ids.is_empty() {
                        self.chunks.remove(&chunk);
                    }
                }
            }
        }
        Some(solid)
    }

    fn cover(&mut self, low: Vec3, high: Vec3) {
        let (low, high) = (Vec2::new(low.x, low.z), Vec2::new(high.x, high.z));
        self.bounds = Some(match self.bounds {
            Some((a, b)) => (a.min(low), b.max(high)),
            None => (low, high),
        });
    }

    /// Everything that reaches into an area.
    fn around(&self, low: Vec3, high: Vec3) -> Vec<Arc<Placed>> {
        let (from, until) = chunks(low, high);
        let near = squares(from, until).filter_map(|chunk| self.chunks.get(&chunk));
        let mut ids: Vec<u64> = near.flatten().chain(&self.wide).copied().collect();
        ids.sort_unstable();
        ids.dedup();
        let solids = ids.iter().map(|id| &self.solids[id]);
        solids
            .filter(|solid| {
                solid.low.x <= high.x
                    && solid.high.x >= low.x
                    && solid.low.z <= high.z
                    && solid.high.z >= low.z
            })
            .cloned()
            .collect()
    }
}

/// A mesh and what is still to do for it.
struct Known {
    mesh: Mesh,
    /// Worked out before, but something changed there.
    outdated: HashSet<[i32; 2]>,
    /// Somebody needs these to go on.
    asked: HashSet<[i32; 2]>,
    /// Not worked out yet.
    todo: HashSet<[i32; 2]>,
    working: HashSet<[i32; 2]>,
    /// For which version of the mesh the bridges were made.
    bridges: Option<(u32, u32)>,
}

/// Where everybody can walk, and the ways there.
///
/// Say what is solid with [`Nav::set_solid`]. Whatever changes is worked out
/// again in the background, only around the change, and until that is done
/// the old state counts.
#[derive(Resource)]
pub struct Nav {
    /// Upright and flat.
    grounds: [Ground; 2],
    known: Vec<Known>,
    links: Vec<Link>,
    links_version: u32,
    workers: Vec<Worker<Job>>,
    /// Around what to begin.
    middles: Vec<Vec3>,
    used: bool,
    /// How long looking for ways may take in each step, in seconds. This makes
    /// who gets a way first depend on the computer, so tests have no limit.
    pub(crate) budget: f32,
}

impl Default for Nav {
    fn default() -> Self {
        Self {
            grounds: Default::default(),
            known: Vec::new(),
            links: Vec::new(),
            links_version: 0,
            workers: Vec::new(),
            middles: Vec::new(),
            used: false,
            budget: crate::agent::BUDGET,
        }
    }
}

impl Nav {
    /// Whether anybody ever asked for a way. Until then nothing is worked
    /// out, and nobody needs to say what is solid.
    pub fn is_used(&self) -> bool {
        self.used
    }

    /// Makes [`Nav::is_used`] true before the first question.
    pub fn begin(&mut self) {
        self.used = true;
    }

    // ----------------------------------------------------------------- solids

    /// Adds something solid, or changes it. `flat` is for a world seen from
    /// above, where X and Y count.
    pub fn set_solid(&mut self, id: u64, solid: Solid, flat: bool) {
        self.remove_solid(id);
        let Some(placed) = Placed::new(solid, flat) else {
            return;
        };
        let (low, high) = (placed.low, placed.high);
        self.grounds[flat as usize].add(id, Arc::new(placed));
        self.changed(flat, low, high);
    }

    /// Like [`Nav::set_solid`], for when only a part of a large one changed,
    /// between two corners in the world.
    pub fn change_solid(&mut self, id: u64, solid: Solid, flat: bool, low: Vec3, high: Vec3) {
        let ground = &mut self.grounds[flat as usize];
        let known = ground.remove(id).is_some();
        match Placed::new(solid.clone(), flat) {
            Some(placed) if known => ground.add(id, Arc::new(placed)),
            _ => return self.set_solid(id, solid, flat),
        }
        let figure = Figure {
            flat,
            ..Default::default()
        };
        let (a, b) = (figure.lay_down(low), figure.lay_down(high));
        self.changed(flat, a.min(b), a.max(b));
    }

    /// `false` if there was no such thing.
    pub fn remove_solid(&mut self, id: u64) -> bool {
        for flat in [false, true] {
            if let Some(solid) = self.grounds[flat as usize].remove(id) {
                self.changed(flat, solid.low, solid.high);
                return true;
            }
        }
        false
    }

    /// What was given for this id.
    pub fn solid(&self, id: u64) -> Option<&Solid> {
        let mut grounds = self.grounds.iter();
        grounds.find_map(|ground| ground.solids.get(&id).map(|placed| placed.solid()))
    }

    fn changed(&mut self, flat: bool, low: Vec3, high: Vec3) {
        for known in &mut self.known {
            if known.mesh.figure.flat == flat {
                known.changed(low, high);
            }
        }
    }

    pub fn set_links(&mut self, links: Vec<Link>) {
        if self.links != links {
            self.links = links;
            self.links_version += 1;
        }
    }

    pub fn links(&self) -> &[Link] {
        &self.links
    }

    // ----------------------------------------------------------------- meshes

    /// The number of the mesh for a figure. It is new if there was none, and
    /// then empty for a moment.
    pub fn mesh_for(&mut self, figure: &Figure) -> usize {
        self.used = true;
        let figure = figure.usable();
        let like = |known: &Known| known.mesh.figure.is_like(&figure);
        if let Some(index) = self.known.iter().position(like) {
            return index;
        }
        let mut known = Known {
            mesh: Mesh::new(figure),
            outdated: HashSet::new(),
            asked: HashSet::new(),
            todo: HashSet::new(),
            working: HashSet::new(),
            bridges: None,
        };
        for solid in self.grounds[figure.flat as usize].solids.values() {
            known.changed(solid.low, solid.high);
        }
        self.known.push(known);
        self.known.len() - 1
    }

    pub fn mesh(&self, index: usize) -> &Mesh {
        &self.known[index].mesh
    }

    /// The meshes of all figures that somebody asked for.
    pub fn meshes(&self) -> impl Iterator<Item = &Mesh> {
        self.known.iter().map(|known| &known.mesh)
    }

    /// Whether everything is worked out that anybody needs.
    pub fn is_ready(&self) -> bool {
        self.known.iter().all(|known| {
            let nothing = |tiles: &HashSet<_>| tiles.is_empty();
            nothing(&known.outdated)
                && nothing(&known.asked)
                && nothing(&known.todo)
                && nothing(&known.working)
        })
    }

    /// Goes on in the background. `middles` are the places to begin around.
    pub fn work(&mut self, middles: &[Vec3]) {
        self.middles.clear();
        // Looking at some of a crowd is enough.
        let step = middles.len().div_ceil(16).max(1);
        self.middles.extend(middles.iter().step_by(step));
        self.extend_flat();
        let mut finished = Vec::new();
        for worker in &mut self.workers {
            finished.extend(worker.collect(MILLISECONDS));
        }
        for done in finished {
            let known = &mut self.known[done.task.mesh];
            known.working.remove(&done.task.at);
            if done.broken {
                log::error!("could not work out where to walk at {:?}", done.task.at);
            }
            known
                .mesh
                .put(done.task.at, done.task.tile.unwrap_or_default());
        }
        self.hand_out();
        self.make_bridges();
    }

    /// The ground of a flat world is everywhere around what is in it.
    fn extend_flat(&mut self) {
        let ground = &mut self.grounds[1];
        for known in &mut self.known {
            if !known.mesh.figure.flat {
                continue;
            }
            for middle in &self.middles {
                let place = known.mesh.figure.lay_down(*middle);
                if place.is_finite() {
                    ground.cover(place, place);
                }
            }
            let Some((low, high)) = ground.bounds else {
                continue;
            };
            let (low, high) = (low - AROUND, high + AROUND);
            let corner = |at: Vec2| known.mesh.tile_at(Vec3::new(at.x, 0.0, at.y));
            let (low, high) = (corner(low), corner(high));
            if count(low, high) <= AHEAD && known.mesh.tiles.len() < count(low, high) {
                for at in squares(low, high) {
                    if !known.mesh.has(at) && !known.working.contains(&at) {
                        known.todo.insert(at);
                    }
                }
            }
        }
    }

    fn hand_out(&mut self) {
        if self.known.iter().all(Known::has_nothing_to_do) {
            return;
        }
        if self.workers.is_empty() {
            let cores = std::thread::available_parallelism().map_or(1, |cores| cores.get());
            let count = if cfg!(target_arch = "wasm32") {
                1
            } else {
                (cores / 3).clamp(1, 3)
            };
            self.workers.resize_with(count, Worker::default);
        }
        let busy: usize = self.workers.iter().map(Worker::waiting).sum();
        let free = (self.workers.len() * AT_ONCE).saturating_sub(busy);
        if free == 0 {
            return;
        }
        let mut next: Vec<(f32, usize, [i32; 2])> = Vec::new();
        for (index, known) in self.known.iter().enumerate() {
            let size = known.mesh.tile_size();
            let middles = self.middles.iter();
            let middles: Vec<Vec3> = middles
                .map(|place| known.mesh.figure.lay_down(*place))
                .collect();
            let far = |at: &[i32; 2]| {
                let middle = Vec2::new(at[0] as f32 + 0.5, at[1] as f32 + 0.5) * size;
                let far = |place: &Vec3| middle.distance_squared(Vec2::new(place.x, place.z));
                middles.iter().map(far).fold(f32::MAX, f32::min)
            };
            // What changed is under somebody's feet, and comes first.
            for (tiles, wait) in [
                (&known.outdated, 0.0),
                (&known.asked, 1e12),
                (&known.todo, 1e18),
            ] {
                let waiting = tiles.iter().filter(|at| !known.working.contains(*at));
                next.extend(waiting.map(|at| (wait + far(at).min(1e11), index, *at)));
            }
        }
        let by_need = |a: &(f32, usize, [i32; 2]), b: &(f32, usize, [i32; 2])| {
            a.0.total_cmp(&b.0).then(a.2.cmp(&b.2))
        };
        if next.len() > free {
            next.select_nth_unstable_by(free, by_need);
            next.truncate(free);
        }
        next.sort_by(by_need);
        for (_, index, at) in next {
            // The same one can be in two lists.
            if !self.known[index].working.insert(at) {
                continue;
            }
            self.known[index].forget(at);
            let job = self.job(index, at);
            let least = self
                .workers
                .iter_mut()
                .min_by_key(|worker| worker.waiting());
            least.expect("made above").add(job);
        }
    }

    fn job(&self, index: usize, at: [i32; 2]) -> Job {
        let mesh = &self.known[index].mesh;
        let (size, reach) = (mesh.tile_size(), tile::reach(&mesh.figure));
        let low = Vec3::new(
            at[0] as f32 * size - reach,
            0.0,
            at[1] as f32 * size - reach,
        );
        let high = low + Vec3::new(size + reach * 2.0, 0.0, size + reach * 2.0);
        Job {
            mesh: index,
            at,
            figure: mesh.figure,
            solids: self.grounds[mesh.figure.flat as usize].around(low, high),
            tile: None,
        }
    }

    /// Works everything out now. For tests and tools; games would stop for a
    /// moment.
    pub fn finish(&mut self) {
        self.extend_flat();
        loop {
            for worker in &mut self.workers {
                for done in worker.collect(1e9) {
                    let known = &mut self.known[done.task.mesh];
                    known.working.remove(&done.task.at);
                    known
                        .mesh
                        .put(done.task.at, done.task.tile.unwrap_or_default());
                }
            }
            if self.known.iter().all(|known| known.working.is_empty()) {
                break;
            }
            std::thread::yield_now();
        }
        for index in 0..self.known.len() {
            let known = &mut self.known[index];
            let mut tiles: Vec<[i32; 2]> = known.outdated.drain().collect();
            tiles.extend(known.asked.drain());
            tiles.extend(known.todo.drain());
            self.build_now(index, tiles);
        }
        self.make_bridges();
    }

    fn build_now(&mut self, index: usize, mut tiles: Vec<[i32; 2]>) {
        tiles.sort_unstable();
        tiles.dedup();
        let jobs: Vec<Job> = tiles.iter().map(|at| self.job(index, *at)).collect();
        let built = each(jobs.len(), |job| {
            let solids = jobs[job].solids.iter().map(|solid| &**solid);
            tile::build(&jobs[job].figure, jobs[job].at, solids)
        });
        for (at, tile) in tiles.into_iter().zip(built) {
            self.known[index].mesh.put(at, tile);
        }
    }

    /// Works out what is around some places, if nobody did yet, so that the
    /// first question has an answer.
    fn look_at(&mut self, index: usize, places: &[Vec3]) {
        self.extend_flat();
        let known = &self.known[index];
        let places = places.iter().filter(|place| place.is_finite());
        let (low, high) = places.fold((Vec3::MAX, Vec3::MIN), |(low, high), place| {
            (low.min(*place), high.max(*place))
        });
        if low.x > high.x {
            return;
        }
        let size = known.mesh.tile_size();
        let (low, high) = (
            known.mesh.tile_at(low - size),
            known.mesh.tile_at(high + size),
        );
        if count(low, high) > MOST_WAITED_FOR {
            return;
        }
        let is_new = |at: &[i32; 2]| !known.mesh.has(*at) && known.todo.contains(at);
        let tiles: Vec<[i32; 2]> = squares(low, high).filter(is_new).collect();
        if tiles.is_empty() {
            return;
        }
        for at in &tiles {
            self.known[index].todo.remove(at);
        }
        self.build_now(index, tiles);
        self.make_bridges();
    }

    /// Finds out which rectangles links connect.
    fn make_bridges(&mut self) {
        for known in &mut self.known {
            let now = (known.mesh.version, self.links_version);
            if known.bridges == Some(now) {
                continue;
            }
            known.bridges = Some(now);
            known.mesh.bridges.clear();
            for (index, link) in self.links.iter().enumerate() {
                let mesh = &mut known.mesh;
                let spot = |place: Vec3| {
                    let reach = mesh.figure.radius * 2.0 + 0.5;
                    mesh.nearest(mesh.figure.lay_down(place), reach)
                };
                let (Some(from), Some(to)) = (spot(link.from), spot(link.to)) else {
                    continue;
                };
                let cost = from.place.distance(to.place) + link.cost.max(0.0);
                let mut add = |from: Spot, to: Spot, back: bool| {
                    mesh.bridges.entry(from.rect).or_default().push(Bridge {
                        link: index,
                        back,
                        from: from.place,
                        to: to.place,
                        into: to.rect,
                        cost,
                    });
                };
                add(from, to, false);
                if link.both_ways {
                    add(to, from, true);
                }
            }
        }
    }

    // -------------------------------------------------------------- questions

    /// A way from one place to another, or `None` where nobody can stand at
    /// one of its ends.
    pub fn way(&mut self, figure: &Figure, from: Vec3, to: Vec3) -> Option<Way> {
        let index = self.mesh_for(figure);
        let figure = self.known[index].mesh.figure;
        let (start, end) = (figure.lay_down(from), figure.lay_down(to));
        self.look_at(index, &[start, end]);
        let mut found = self.find(index, start, end)?;
        // Parts that were not worked out yet are, one after the other.
        for _ in 0..MOST_WAITED_FOR / 8 {
            let next: Vec<[i32; 2]> = found.unknown.iter().copied().take(8).collect();
            if found.complete || next.is_empty() {
                break;
            }
            for at in &next {
                self.known[index].forget(*at);
            }
            self.build_now(index, next);
            self.make_bridges();
            found = self.find(index, start, end)?;
        }
        let corners = found.corners.iter();
        Some(Way {
            corners: corners
                .map(|one| figure.stand_up(one.place, from.z))
                .collect(),
            complete: found.complete,
        })
    }

    /// The same for places that lie down, and without waiting for anything.
    pub(crate) fn find(&mut self, index: usize, from: Vec3, to: Vec3) -> Option<Found> {
        let known = &mut self.known[index];
        let mesh = &known.mesh;
        let start = mesh.nearest(from, REACH);
        let goal = mesh.nearest(to, REACH * 2.0);
        let (Some(start), Some(goal)) = (start, goal) else {
            for place in [from, to].into_iter().filter(|place| place.is_finite()) {
                let at = known.mesh.tile_at(place);
                if !known.mesh.has(at) {
                    known.asked.insert(at);
                }
            }
            return None;
        };
        let mut found = search::find(mesh, start, goal);
        // Closer to the goal there may be ground that is not worked out yet. The
        // way then only leads to the end of what is known.
        let far = Vec2::new(goal.place.x - to.x, goal.place.z - to.z).length();
        let side = Vec3::new(far, 0.0, far);
        let nearer = squares(mesh.tile_at(to - side), mesh.tile_at(to + side));
        let nearer: Vec<[i32; 2]> = nearer.filter(|at| !mesh.has(*at)).collect();
        found.unknown.retain(|at| !nearer.contains(at));
        found.unknown.splice(0..0, nearer.iter().copied());
        let ground = &self.grounds[mesh.figure.flat as usize];
        let (size, flat) = (mesh.tile_size(), mesh.figure.flat);
        found.unknown.retain(|at| {
            if flat {
                return known.todo.contains(at) || known.working.contains(at);
            }
            let low = Vec3::new(at[0] as f32, 0.0, at[1] as f32) * size;
            !ground
                .around(low, low + Vec3::new(size, 0.0, size))
                .is_empty()
        });
        found.complete &= !found.unknown.iter().any(|at| nearer.contains(at));
        let room = MOST_TILES.saturating_sub(mesh.tiles.len());
        let asked = found.unknown.iter().take(room.min(16)).copied();
        known
            .asked
            .extend(asked.filter(|at| !known.working.contains(at)));
        Some(found)
    }

    /// The closest place to stand within `reach` meters. The place is at the
    /// feet.
    pub fn nearest(&mut self, figure: &Figure, place: Vec3, reach: f32) -> Option<Vec3> {
        let index = self.mesh_for(figure);
        let figure = self.known[index].mesh.figure;
        let lying = figure.lay_down(place);
        let around = Vec3::new(reach, 0.0, reach).min(Vec3::splat(20.0));
        self.look_at(index, &[lying - around, lying + around]);
        let spot = self.known[index].mesh.nearest(lying, reach)?;
        Some(figure.stand_up(spot.place, place.z))
    }

    /// Walks straight from one place towards another one. Gives where that
    /// ends, and whether it got there.
    pub fn straight(&mut self, figure: &Figure, from: Vec3, to: Vec3) -> Option<(Vec3, bool)> {
        let index = self.mesh_for(figure);
        let figure = self.known[index].mesh.figure;
        let (start, end) = (figure.lay_down(from), figure.lay_down(to));
        self.look_at(index, &[start, end]);
        let mesh = &self.known[index].mesh;
        let start = mesh.nearest(start, REACH)?;
        let (spot, free) = mesh.straight(start, Vec2::new(end.x, end.z));
        Some((figure.stand_up(spot.place, from.z), free))
    }

    /// A place that can be reached from another one, at most `radius` meters
    /// away. `dice` gives numbers from 0 to 1.
    pub fn somewhere(
        &mut self,
        figure: &Figure,
        around: Vec3,
        radius: f32,
        mut dice: impl FnMut() -> f32,
    ) -> Option<Vec3> {
        /// Most places are good, so that a few tries are enough.
        const TRIES: usize = 12;
        let mut fallback = None;
        for _ in 0..TRIES {
            let (angle, far) = (dice() * std::f32::consts::TAU, dice().sqrt() * radius);
            let (sin, cos) = angle.sin_cos();
            let aside = match figure.flat {
                true => Vec3::new(cos, sin, 0.0),
                false => Vec3::new(cos, 0.0, sin),
            };
            let Some(place) = self.nearest(figure, around + aside * far, 1.0) else {
                continue;
            };
            let Some(way) = self.way(figure, around, place) else {
                continue;
            };
            let end = way.corners.last().copied();
            if way.complete && way.length() <= radius * 2.0 {
                return end;
            }
            fallback = fallback.or(end);
        }
        fallback
    }
}

impl Known {
    fn has_nothing_to_do(&self) -> bool {
        self.outdated.is_empty() && self.asked.is_empty() && self.todo.is_empty()
    }

    fn forget(&mut self, at: [i32; 2]) {
        self.outdated.remove(&at);
        self.asked.remove(&at);
        self.todo.remove(&at);
    }

    /// Something is new or gone between two corners.
    fn changed(&mut self, low: Vec3, high: Vec3) {
        let reach = tile::reach(&self.mesh.figure);
        let around = Vec3::new(reach, 0.0, reach);
        let (low, high) = (
            self.mesh.tile_at(low - around),
            self.mesh.tile_at(high + around),
        );
        let inside =
            |at: &[i32; 2]| (0..2).all(|axis| (low[axis]..=high[axis]).contains(&at[axis]));
        let tiles = count(low, high);
        let limit = self.mesh.tiles.len().max(AHEAD);
        if tiles > limit {
            let built = self.mesh.tiles.iter().map(|placed| placed.at);
            self.outdated.extend(built.filter(inside));
            self.outdated
                .extend(self.working.iter().filter(|at| inside(at)));
            return;
        }
        for at in squares(low, high) {
            if self.mesh.has(at) || self.working.contains(&at) {
                self.outdated.insert(at);
            } else if self.mesh.tiles.len() + self.todo.len() < AHEAD {
                self.todo.insert(at);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use real_engine::glam::Mat4;

    use super::*;
    use crate::Shape;

    /// Whoever sets off before everything is worked out must not take the end
    /// of what is known for the goal.
    #[test]
    fn a_goal_that_is_not_worked_out_yet_is_not_reached() {
        let mut nav = Nav::default();
        let floor = Solid {
            shape: Arc::new(Shape::cuboid(Vec3::new(40.0, 1.0, 40.0))),
            place: Mat4::from_translation(Vec3::Y * -0.5),
        };
        nav.set_solid(1, floor, false);
        let index = nav.mesh_for(&Figure::default());
        let size = nav.known[index].mesh.tile_size();
        let start = Vec3::new(0.5, 0.0, 0.5) * size;
        let goal = Vec3::new(size + 1.5, 0.0, 0.5 * size);
        nav.build_now(index, vec![[0, 0]]);
        let found = nav.find(index, start, goal).unwrap();
        assert!(!found.complete && found.unknown.contains(&[1, 0]));
        nav.build_now(index, vec![[1, 0]]);
        let found = nav.find(index, start, goal).unwrap();
        assert!(found.complete);
        assert!(found.corners.last().unwrap().place.distance(goal) < 0.2);
    }
}
