//! Plays the game with the stick of a gamepad. It knows the maps, and looks for
//! its own way around everything that hurts.

use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

use real_engine::prelude::*;
use real_ui::Text2d;

use super::LEVELS;
use crate::coin_rush::{places, shows};

type Tile = (i32, i32);

/// The cheapest way to a tile.
#[derive(Clone, Copy)]
struct Way {
    cost: u32,
    steps: u32,
    /// How many of its last steps are where a ball sees the bot.
    seen: u32,
    /// The tile before its end.
    before: Tile,
}

/// What a step onto a tile costs, next to a danger and without one.
const STEP_COST: u32 = 10;
const NEAR_ENEMY: u32 = 260;
const CLOSE_TO_ENEMY: u32 = 70;
const IN_LANE: u32 = 12;
const ROLLING: u32 = 900;
/// How much more a step still to go counts than one that is made. High enough
/// to pass close to an enemy, but not through one.
const CLOSER: u32 = 12;
/// Closer than this to the middle of a ball's lane, in meters, it hits.
const LANE: f32 = 1.35;

/// Tiles in a second.
const WALKS: f32 = 4.5;
/// Here a shade at the edge of a fire's light does not reach the bot, in meters.
const FIRELIGHT: f32 = 2.65;
/// The time the bot wants to have left, in seconds.
const SPARE: f32 = 0.15;

// What `ball.lua` does: how long a ball warns, how fast it starts and gets,
// how much faster in a second, and how close it hits.
const WARNING: f32 = 0.55;
const STARTS: f32 = 2.0;
const ROLLS: f32 = 9.0;
const FASTER: f32 = 11.0;
const HITS: f32 = 1.1;

struct Ball {
    place: Vec2,
    upright: bool,
    /// How long it goes on warning, in seconds.
    waits: f32,
    /// How fast it rolls, or starts to.
    speed: f32,
    /// It warns or rolls.
    angry: bool,
}

impl Ball {
    /// How long it needs for some meters, in seconds.
    fn needs(&self, far: f32) -> f32 {
        let gains = (ROLLS - self.speed) / FASTER;
        let until_fast = (self.speed + ROLLS) / 2.0 * gains;
        let rolls = match far < until_fast {
            true => ((self.speed.powi(2) + 2.0 * FASTER * far).sqrt() - self.speed) / FASTER,
            false => gains + (far - until_fast) / ROLLS,
        };
        self.waits + rolls
    }
}

/// The mine as the bot sees it right now.
struct Mine {
    map: Vec<Vec<u8>>,
    /// Tiles with something on them that is in the way.
    solid: Vec<Tile>,
    crabs: Vec<Vec2>,
    shades: Vec<Vec2>,
    /// Bowls that burn.
    fires: Vec<Vec2>,
    balls: Vec<Ball>,
    /// All of them, and whether they are out or about to come out.
    spikes: Vec<(Vec2, bool)>,
}

#[derive(Resource, Default)]
struct Memory {
    /// Where the balls were one frame ago.
    balls: Vec<Vec2>,
    /// How long each of them has been warning, in seconds.
    warned: Vec<f32>,
    /// The letter it is after. It does not change its mind on the way.
    goal: Option<Tile>,
}

impl Mine {
    fn new(world: &mut World, map: &str) -> Self {
        let map: Vec<Vec<u8>> = map
            .lines()
            .filter(|line| line.starts_with('#'))
            .map(|line| line.as_bytes().to_vec())
            .collect();
        let flat = |all: Vec<Vec3>| all.into_iter().map(Vec3::truncate).collect::<Vec<_>>();
        let warns = world
            .query::<(&Name, &Transform, &ChildOf)>()
            .iter(world)
            .filter(|(name, mark, _)| name.as_str() == "Mark" && mark.scale.x > 0.0)
            .map(|(_, _, ball)| ball.parent())
            .collect::<Vec<_>>();
        // Those that roll up and down never leave their column. A ball is two
        // tiles wide, and its letter is the left one.
        let columns = map.iter().flat_map(|row| {
            let letters = row.iter().enumerate();
            letters.filter(|(_, letter)| **letter == b'O')
        });
        let columns: Vec<f32> = columns.map(|(x, _)| x as f32 + 1.0).collect();
        let mut balls: Vec<(Entity, Vec2)> = world
            .query::<(Entity, &Name, &Transform)>()
            .iter(world)
            .filter(|(_, name, _)| name.as_str() == "Ball")
            .map(|(entity, _, place)| (entity, place.translation.truncate()))
            .collect();
        balls.sort_by_key(|(entity, _)| *entity);
        let mut memory = world.get_resource_or_init::<Memory>();
        let before = std::mem::take(&mut memory.balls);
        memory.balls = balls.iter().map(|(_, place)| *place).collect();
        memory.warned.resize(balls.len(), 0.0);
        let balls = balls.iter().enumerate().map(|(index, &(entity, place))| {
            let moved = before.get(index).map_or(0.0, |old| old.distance(place));
            let speed = moved / crate::STEP;
            let warns = warns.contains(&entity);
            let warned = &mut memory.warned[index];
            *warned = if warns { *warned + crate::STEP } else { 0.0 };
            // Slower than this it only goes back.
            let rolls = speed > 3.2;
            Ball {
                place,
                waits: if rolls {
                    0.0
                } else {
                    (WARNING - *warned).max(0.0)
                },
                speed: if rolls { speed.min(ROLLS) } else { STARTS },
                upright: columns.iter().any(|x| (x - place.x).abs() < 0.1),
                angry: warns || rolls,
            }
        });
        let balls = balls.collect();
        let dark = dark_bowls(world);
        let mut fires = places(world, "Brazier");
        fires.retain(|fire| !dark.contains(fire));
        let mut spikes = world.query::<(&Name, &Transform, &Text2d)>();
        let spikes = spikes
            .iter(world)
            .filter(|(name, ..)| name.as_str() == "Spikes")
            .map(|(_, place, text)| (place.translation.truncate(), text.picture > 0))
            .collect();
        let mut mine = Self {
            map,
            solid: Vec::new(),
            crabs: flat(places(world, "Crab")),
            shades: flat(places(world, "Shade")),
            fires: flat(fires),
            balls,
            spikes,
        };
        for name in ["Crate", "Brazier", "Drum", "Ruin", "Chest"] {
            let found = flat(places(world, name));
            // They stand at the lower edge of their tile.
            let tiles = found.into_iter().map(|at| mine.tile(at + Vec2::Y * 0.5));
            let tiles: Vec<_> = tiles.collect();
            mine.solid.extend(tiles);
        }
        mine
    }

    fn tile(&self, place: Vec2) -> Tile {
        let row = self.map.len() as f32 - place.y;
        (place.x.floor() as i32, row.floor() as i32)
    }

    fn middle(&self, tile: Tile) -> Vec2 {
        Vec2::new(
            tile.0 as f32 + 0.5,
            self.map.len() as f32 - tile.1 as f32 - 0.5,
        )
    }

    fn free(&self, tile: Tile) -> bool {
        let row = self.map.get(tile.1 as usize);
        let letter = row.and_then(|row| row.get(tile.0 as usize));
        letter.is_some_and(|letter| !b"#TD".contains(letter)) && !self.solid.contains(&tile)
    }

    /// Whether a ball that rolls comes past here.
    fn in_lane(&self, ball: &Ball, place: Vec2) -> bool {
        let off = place - ball.place;
        let (along, beside) = match ball.upright {
            true => (off.y, off.x),
            false => (off.x, off.y),
        };
        if beside.abs() > LANE {
            return false;
        }
        let way = match ball.upright {
            true => Vec2::Y,
            false => Vec2::X,
        } * along.signum();
        // Crates do not stop it.
        (0..along.abs() as i32).all(|step| {
            let (x, y) = self.tile(ball.place + way * step as f32 + Vec2::splat(-0.01));
            let row = self.map.get(y as usize);
            row.and_then(|row| row.get(x as usize))
                .is_some_and(|letter| !b"#TD".contains(letter))
        })
    }

    /// What a step onto a tile costs that comes after others.
    fn cost(&self, tile: Tile, way: &Way) -> u32 {
        let place = self.middle(tile);
        let mut cost = STEP_COST;
        // Shades stay out of the light of a fire.
        let mut fires = self.fires.iter();
        let lit = fires.any(|fire| fire.distance(place) < FIRELIGHT);
        let shades = self.shades.iter().filter(|_| !lit);
        for enemy in self.crabs.iter().chain(shades) {
            let far = (*enemy - place).abs();
            if far.x < 1.4 && far.y < 1.2 {
                cost += NEAR_ENEMY;
            } else if far.length() < 2.6 {
                cost += CLOSE_TO_ENEMY;
            }
        }
        for ball in &self.balls {
            let far = ball.place.distance(place);
            if far < 1.5 {
                cost += NEAR_ENEMY;
            }
            if self.in_lane(ball, place) {
                // The bot may be through before the ball comes. One that
                // sleeps wakes up when the bot steps into its lane.
                let steps = if ball.angry { way.steps } else { way.seen };
                let there = (steps + 1) as f32 / WALKS + SPARE;
                cost += match there < ball.needs((far - HITS).max(0.0)) {
                    true => IN_LANE,
                    false => ROLLING,
                };
            }
        }
        cost
    }

    /// Whether the bot can stay there for a while.
    fn is_safe(&self, tile: Tile) -> bool {
        let mut angry = self.balls.iter().filter(|ball| ball.angry);
        !angry.any(|ball| self.in_lane(ball, self.middle(tile))) && !self.has_spikes(tile, false)
    }

    fn has_spikes(&self, tile: Tile, out: bool) -> bool {
        let place = self.middle(tile);
        let mut spikes = self.spikes.iter();
        spikes.any(|(at, are_out)| {
            let there = (place.x - at.x).abs() < 1.6 && (place.y - at.y).abs() < 0.9;
            there && (*are_out || !out)
        })
    }

    fn tiles(&self) -> impl Iterator<Item = Tile> + '_ {
        let rows = self.map.iter().enumerate();
        rows.flat_map(|(y, row)| (0..row.len()).map(move |x| (x as i32, y as i32)))
            .filter(|tile| self.free(*tile))
    }

    /// The cheapest ways from some tiles to all others.
    fn ways(&self, from: &[Tile], cost: impl Fn(Tile, &Way) -> u32) -> HashMap<Tile, Way> {
        let start = |before| Way {
            cost: 0,
            steps: 0,
            seen: 0,
            before,
        };
        let mut ways: HashMap<Tile, Way> = from.iter().map(|tile| (*tile, start(*tile))).collect();
        let mut open: BinaryHeap<_> = from.iter().map(|tile| Reverse((0, *tile))).collect();
        while let Some(Reverse((sum, tile))) = open.pop() {
            let way = ways[&tile];
            if sum > way.cost {
                continue;
            }
            for (x, y) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let next = (tile.0 + x, tile.1 + y);
                if !self.free(next) {
                    continue;
                }
                let cost = sum + cost(next, &way);
                if ways.get(&next).is_none_or(|known| known.cost > cost) {
                    let place = self.middle(next);
                    let seen = self.balls.iter().any(|ball| self.in_lane(ball, place));
                    let way = Way {
                        cost,
                        steps: way.steps + 1,
                        seen: if seen { way.seen + 1 } else { 0 },
                        before: tile,
                    };
                    ways.insert(next, way);
                    open.push(Reverse((cost, next)));
                }
            }
        }
        ways
    }

    /// The first step towards the closest goal, or to a safe place on the way
    /// there. None if no way leads to it.
    fn step(&self, here: Tile, goals: &[Tile]) -> Option<Tile> {
        let left = self.ways(goals, |_, _| STEP_COST);
        left.get(&here)?;
        let ways = self.ways(&[here], |tile, way| self.cost(tile, way));
        let safe = || ways.iter().filter(|(tile, _)| self.is_safe(**tile));
        let reached = safe().filter(|(_, way)| way.cost < ROLLING);
        let best = reached.min_by_key(|(tile, way)| {
            let left = left.get(tile).map_or(u32::MAX / 16, |way| way.cost);
            (left * CLOSER + way.cost, **tile)
        });
        // Without one, to the safe place that costs least.
        let best = best.or_else(|| safe().min_by_key(|(tile, way)| (way.cost, **tile)));
        let mut step = *best?.0;
        while ways[&step].before != here {
            step = ways[&step].before;
        }
        Some(step)
    }
}

/// Fires that do not burn yet.
fn dark_bowls(world: &mut World) -> Vec<Vec3> {
    let mut lights = world.query::<(&Light2d, &ChildOf)>();
    let dark: Vec<Entity> = lights
        .iter(world)
        .filter(|(light, _)| light.intensity <= 0.0)
        .map(|(_, bowl)| bowl.parent())
        .collect();
    let bowls = dark.into_iter().filter_map(|bowl| {
        let name = world.get::<Name>(bowl)?;
        let place = world.get::<Transform>(bowl)?;
        (name.as_str() == "Brazier").then_some(place.translation)
    });
    bowls.collect()
}

fn level(world: &World) -> Option<usize> {
    let scene = &world.resource::<real_scene::Scenes>().current;
    LEVELS.iter().position(|(name, _)| scene.contains(name))
}

/// Where the stick points to.
fn think(world: &mut World) -> Vec2 {
    let (Some(level), Some(hero)) = (level(world), places(world, "Hero").first().copied()) else {
        return Vec2::ZERO;
    };
    let hero = hero.truncate();
    let mine = Mine::new(world, LEVELS[level].1);
    let here = mine.tile(hero);
    let tiles = |all: Vec<Vec3>, up: f32| -> Vec<Tile> {
        let all = all.into_iter();
        all.map(|place| mine.tile(place.truncate() + Vec2::Y * up))
            .collect()
    };
    let beside = |all: &[Tile]| -> Vec<Tile> {
        let close = |tile: Tile| {
            all.iter()
                .any(|at| (at.0 - tile.0).abs() + (at.1 - tile.1).abs() == 1)
        };
        mine.tiles().filter(|tile| close(*tile)).collect()
    };
    let bowls = tiles(dark_bowls(world), 0.5);
    let closed = world
        .query::<(&Name, &Transform, &Text2d)>()
        .iter(world)
        .filter(|(name, _, text)| name.as_str() == "Chest" && text.picture == 0)
        .map(|(_, place, _)| place.translation)
        .collect();
    let chests = tiles(closed, 0.5);
    let gems = tiles(places(world, "Gem"), 0.0);
    // What is behind crates needs a ball that sees the bot.
    let mut bait = Vec::new();
    if let Some(ball) = mine.balls.iter().find(|ball| ball.upright) {
        bait.extend(mine.tiles().filter(|tile| {
            let place = mine.middle(*tile);
            let far = ball.place.distance(place);
            far > 3.5 && ball.place.y > place.y && mine.in_lane(ball, place)
        }));
    }
    let wishes = match gems.is_empty() && chests.is_empty() {
        true => vec![tiles(places(world, "Door"), -0.5)],
        false => {
            let letters = [gems, beside(&chests)].concat();
            let ways = mine.ways(&[here], |_, _| STEP_COST);
            let mut memory = world.get_resource_or_init::<Memory>();
            let kept = memory.goal.filter(|goal| letters.contains(goal));
            let near = letters.into_iter().filter(|tile| ways.contains_key(tile));
            memory.goal = kept.or_else(|| near.min_by_key(|tile| (ways[tile].cost, *tile)));
            vec![beside(&bowls), memory.goal.into_iter().collect(), bait]
        }
    };
    let mut steps = wishes.iter().filter_map(|goals| mine.step(here, goals));
    let Some(step) = steps.next() else {
        return Vec2::ZERO;
    };
    if step != here && mine.has_spikes(step, true) && !mine.has_spikes(here, false) {
        return Vec2::ZERO;
    }
    let mut goal = mine.middle(step);
    if step == here {
        // Leans against what it stands next to. Without anything there it is
        // the door, which is above.
        let things = bowls.iter().chain(&chests).map(|tile| mine.middle(*tile));
        let mut close = things.filter(|at| at.distance(mine.middle(here)) < 1.1);
        goal = close.next_back().unwrap_or(goal + Vec2::Y * 0.6);
    }
    // Over the middle of the tile, so that corners are not in the way.
    let way = goal - hero;
    let across = match step.0 != here.0 {
        true => Vec2::new(way.x, way.y * 3.0),
        false => Vec2::new(way.x * 3.0, way.y),
    };
    across.normalize_or_zero() * (way.length() * 8.0).min(1.0)
}

/// Plays all levels, one after the other. In menus, it presses the first
/// button.
pub fn bot(world: &mut World, time: f32) {
    let menu = shows(world, "Menu");
    // One press chooses the button, and the next one uses it.
    let enter = menu && time > 1.0 && ((time * 5.0) as u32).is_multiple_of(2);
    let way = if menu { Vec2::ZERO } else { think(world) };
    let mut input = world.resource_mut::<Input>();
    input.set_key(KeyCode::Enter, enter);
    input.set_pad_axis(GamepadAxis::LeftStickX, way.x);
    input.set_pad_axis(GamepadAxis::LeftStickY, way.y);
}
