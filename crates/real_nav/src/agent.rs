//! Figures that walk to a goal by themselves.

use std::collections::HashMap;

use bevy_ecs::prelude::*;
use real_engine::glam::{Mat4, Quat, Vec2, Vec3};
use real_engine::time::Time;
use real_engine::transform::{GlobalTransform, Transform};
use serde::{Deserialize, Serialize};

use crate::avoid::{steer, Other, Wall};
use crate::figure::Figure;
use crate::link::LinkKind;
use crate::mesh::{Mesh, Spot};
use crate::nav::{Nav, REACH};
use crate::obstacle::{Obstacle, Obstacles};
use crate::search::Corner;

/// Lets an object walk to a goal, around walls and other figures. Say where
/// with [`NavState::walk_to`], or name an object to follow.
///
/// With a `CharacterController` or another body, physics moves it. Without
/// one it moves by itself, along the ground.
#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[require(Transform, NavState, NavBody)]
#[serde(default)]
pub struct NavAgent {
    /// In meters per second.
    pub speed: f32,
    /// How quickly it gets faster and slower, in meters per second squared.
    pub acceleration: f32,
    /// How fast it turns to where it walks, in radians per second. Zero leaves
    /// its rotation alone.
    pub turning: f32,
    /// How far from the goal it stops.
    pub stop_distance: f32,
    /// The name of an object that it follows without a script.
    pub follow: String,
    /// Whether it walks around others that move.
    pub avoid: bool,
    /// How much room it needs to each side.
    pub radius: f32,
    /// How much room it needs above.
    pub height: f32,
    /// The highest step it walks up.
    pub step: f32,
    /// The steepest slope it walks up, in radians.
    pub slope: f32,
}

impl Default for NavAgent {
    fn default() -> Self {
        let figure = Figure::default();
        Self {
            speed: 3.5,
            acceleration: 14.0,
            turning: 540_f32.to_radians(),
            stop_distance: 0.2,
            follow: String::new(),
            avoid: true,
            radius: figure.radius,
            height: figure.height,
            step: figure.step,
            slope: figure.slope,
        }
    }
}

impl NavAgent {
    /// Whose ways it takes. `flat` is for worlds seen from above.
    pub fn figure(&self, flat: bool) -> Figure {
        Figure {
            radius: self.radius,
            height: self.height,
            step: self.step,
            slope: self.slope,
            flat,
        }
    }
}

/// How an agent stands in the world. Whoever knows about bodies fills it in.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct NavBody {
    /// How far the ground is below the object's own place.
    pub feet: f32,
    /// It lives in a 2D world.
    pub flat: bool,
    /// Something else moves it, by [`NavState::velocity`].
    pub driven: bool,
    /// Whoever moves it did so in the last step. Its speed is left alone when
    /// it does not walk, so that scripts can push it.
    pub going: bool,
}

/// Where an agent wants to go.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Goal {
    #[default]
    None,
    Place(Vec3),
    Object(Entity),
}

/// What a [`NavAgent`] does at the moment.
#[derive(Component, Debug, Clone, Default)]
pub struct NavState {
    goal: Goal,
    /// It has a goal, but stands still for now.
    pub paused: bool,
    /// A script stopped it, so it does not follow by itself.
    stopped: bool,
    velocity: Vec3,
    arrived: bool,
    /// It was there, was nudged aside and takes the few steps back. For
    /// everyone else it is still there.
    steps_back: bool,
    unreachable: bool,
    /// Its way, lying down, and which corner is next.
    way: Vec<Corner>,
    next: usize,
    tiles: Vec<(usize, u32)>,
    unfinished: bool,
    left: f32,
    /// When it looked for a way, and for what.
    searched: Option<Searched>,
    /// Where it was and what it wanted when it arrived.
    settled: (Vec3, Vec3),
    crossing: Option<Crossing>,
    /// For how many seconds others kept it from going on.
    slow: f32,
    wanted: Vec2,
    flat: bool,
    layer: f32,
}

#[derive(Debug, Clone, Copy)]
struct Searched {
    time: f64,
    goal: Vec3,
    version: u32,
}

/// On its way over a link.
#[derive(Debug, Clone, Copy)]
struct Crossing {
    from: Vec3,
    to: Vec3,
    kind: LinkKind,
    height: f32,
    seconds: f32,
    done: f32,
}

impl NavState {
    /// Walks there, and stays there when it has arrived.
    pub fn walk_to(&mut self, goal: Goal) {
        if self.goal != goal {
            self.goal = goal;
            self.searched = None;
            self.arrived = false;
            self.steps_back = false;
            self.unreachable = false;
        }
        self.stopped = goal == Goal::None;
        self.paused = false;
    }

    /// Forgets the goal.
    pub fn stop(&mut self) {
        self.walk_to(Goal::None);
        self.way.clear();
        self.left = 0.0;
        self.unfinished = false;
    }

    pub fn goal(&self) -> Goal {
        self.goal
    }

    /// In the world, in meters per second. While it is on a link this is only
    /// for showing.
    pub fn velocity(&self) -> Vec3 {
        self.velocity
    }

    /// It is as close to its goal as it wanted to be.
    pub fn has_arrived(&self) -> bool {
        self.arrived || self.steps_back
    }

    /// It has a goal and goes there.
    pub fn is_walking(&self) -> bool {
        self.goal != Goal::None && !self.has_arrived() && !self.paused && !self.is_at_end()
    }

    fn is_at_end(&self) -> bool {
        self.unreachable && self.left <= 0.1
    }

    /// Its way is still being worked out.
    pub fn is_searching(&self) -> bool {
        self.goal != Goal::None
            && !self.has_arrived()
            && (self.searched.is_none() || self.unfinished)
    }

    /// Whether there is a way to its goal. If not, it goes as close as it can.
    pub fn is_reachable(&self) -> bool {
        self.goal != Goal::None && !self.unreachable
    }

    /// How far it still has to walk, in meters.
    pub fn left(&self) -> f32 {
        self.left
    }

    /// Whether it is jumping or climbing over a link.
    pub fn is_crossing(&self) -> bool {
        self.crossing.is_some()
    }

    /// The corners it still goes around, and the end of its way.
    pub fn way(&self) -> Vec<Vec3> {
        let figure = Figure {
            flat: self.flat,
            ..Default::default()
        };
        let next = self.way.iter().skip(self.next);
        next.map(|corner| figure.stand_up(corner.place, self.layer))
            .collect()
    }

    /// Where its feet have to be while it is on a link.
    pub fn held_at(&self) -> Option<Vec3> {
        let crossing = self.crossing?;
        let place = crossing.place();
        let figure = Figure {
            flat: self.flat,
            ..Default::default()
        };
        Some(figure.stand_up(place, self.layer))
    }
}

impl Crossing {
    fn place(&self) -> Vec3 {
        let part = self.done / self.seconds.max(1e-3);
        self.kind.at(self.from, self.to, self.height, part)
    }
}

/// How long looking for ways may take in each step, in seconds. Whoever has to
/// wait for the next one goes on where it went before.
pub(crate) const BUDGET: f32 = 0.0015;
/// The least time between two searches of one agent.
const PAUSE: f64 = 0.2;
/// New ways may be shorter, so it looks again after a while.
const LOOK_AGAIN: f64 = 2.0;
/// How far ahead agents avoid each other and other things, in seconds.
const AHEAD_AGENTS: f32 = 1.4;
const AHEAD_THINGS: f32 = 0.7;
/// How fast those that touch move apart, in meters per second for each meter.
const APART: f32 = 12.0;
/// How far others may push one that has arrived before it walks back at once,
/// and before it does when nobody walks by any more.
const PUSHED: f32 = 0.6;
const NUDGED: f32 = 0.15;
/// Only the closest ones count.
const MOST_OTHERS: usize = 10;

struct Walker {
    entity: Entity,
    place: Vec3,
    velocity: Vec2,
    /// The speed it would have if nobody was in its way.
    wanted: Vec2,
    radius: f32,
    height: f32,
    mesh: usize,
    flat: bool,
    goal: Option<Vec3>,
    arrived: bool,
    /// How long others have kept it from going on, from zero to one.
    held_up: f32,
    /// Others can count on it to avoid them.
    helps: bool,
}

fn flat(place: Vec3) -> Vec2 {
    Vec2::new(place.x, place.z)
}

/// The world matrix of what an object is inside of.
fn above(parent: Option<&ChildOf>, places: &Query<&GlobalTransform>) -> Mat4 {
    let parent = parent.and_then(|parent| places.get(parent.parent()).ok());
    parent.map_or(Mat4::IDENTITY, |place| place.0)
}

type Agents<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static NavAgent,
        &'static NavBody,
        &'static mut NavState,
        &'static mut Transform,
        Option<&'static ChildOf>,
    ),
>;

/// Looks for the objects that agents follow by name.
pub(crate) fn follow(
    mut agents: Query<(&NavAgent, &mut NavState)>,
    names: Query<(Entity, &Name)>,
    time: Res<Time>,
) {
    // Looking at every name in every frame would be a waste.
    if !time.frame.is_multiple_of(10) && time.frame > 10 {
        return;
    }
    let mut known: HashMap<&str, Option<Entity>> = HashMap::new();
    for (agent, mut state) in &mut agents {
        if agent.follow.is_empty() || state.stopped {
            continue;
        }
        let gone = match state.goal {
            Goal::None => true,
            Goal::Place(_) => false,
            Goal::Object(object) => !names.contains(object),
        };
        if gone {
            let find = || names.iter().find(|(_, name)| name.as_str() == agent.follow);
            let found = *known
                .entry(&agent.follow)
                .or_insert_with(|| find().map(|(entity, _)| entity));
            if let Some(object) = found {
                state.walk_to(Goal::Object(object));
            }
        }
    }
}

/// Decides for every agent where to and how fast.
pub(crate) fn think(
    mut nav: ResMut<Nav>,
    obstacles: Res<Obstacles>,
    time: Res<Time>,
    mut agents: Agents,
    places: Query<&GlobalTransform>,
    mut turn: Local<usize>,
) {
    let dt = time.fixed_delta;
    let now = time.elapsed;
    let mut walkers: Vec<Walker> = Vec::new();
    for (entity, agent, body, state, transform, parent) in &agents {
        let figure = agent.figure(body.flat);
        let world = above(parent, &places).transform_point3(transform.translation);
        let feet = figure.lay_down(world - Vec3::Y * if body.flat { 0.0 } else { body.feet });
        let goal = match state.goal {
            Goal::None => None,
            Goal::Place(place) => Some(figure.lay_down(place)),
            // Something that is gone is no goal any more.
            Goal::Object(object) => places
                .get(object)
                .ok()
                .map(|place| figure.lay_down(place.0.w_axis.truncate())),
        };
        let velocity = figure.lay_down(state.velocity);
        walkers.push(Walker {
            entity,
            place: feet,
            velocity: flat(velocity),
            wanted: state.wanted,
            radius: agent.radius.max(0.01),
            height: agent.height,
            mesh: nav.mesh_for(&figure),
            flat: body.flat,
            goal: goal.filter(|goal| goal.is_finite()),
            arrived: state.arrived,
            held_up: state.slow.max(0.0),
            helps: agent.avoid,
        });
    }
    if walkers.is_empty() {
        return;
    }
    let near = Neighbors::new(&walkers);
    let started = web_time::Instant::now();
    let count = walkers.len();
    // Everybody is the first one to look for a way at some time.
    *turn = (*turn + 1) % count;
    let first = *turn;
    let mut searched = false;
    for index in (first..count).chain(0..first) {
        let me = &walkers[index];
        let Ok((_, agent, body, mut state, mut transform, parent)) = agents.get_mut(me.entity)
        else {
            continue;
        };
        let state = &mut *state;
        state.flat = body.flat;
        if body.flat {
            state.layer = transform.translation.z;
        }
        if !me.place.is_finite() {
            continue;
        }

        if let Some(crossing) = &mut state.crossing {
            let before = crossing.place();
            crossing.done += dt;
            let speed = (crossing.place() - before) / dt;
            let way = flat(crossing.to - crossing.from);
            let figure = agent.figure(body.flat);
            state.velocity = figure.stand_up(speed, 0.0);
            if crossing.done >= crossing.seconds {
                state.next += 1;
                state.crossing = None;
            }
            if body.driven {
                face(
                    &mut transform,
                    parent,
                    &places,
                    way,
                    body.flat,
                    agent.turning * dt,
                );
            }
            continue;
        }

        let mesh = me.mesh;
        let around = me.radius * 2.0 + 0.5;
        let spot = nav.mesh(mesh).nearest(me.place, around);
        if me.goal.is_none() && state.goal != Goal::None {
            state.goal = Goal::None;
            state.way.clear();
        }
        let mut wanted = Vec2::ZERO;
        let mut look = Vec2::ZERO;
        if let Some(goal) = me.goal {
            look = flat(goal - me.place);
            if state.has_arrived() {
                // Going back while others walk by would only be in their way.
                let calm = || {
                    !near.around(me, me.radius + 1.0).any(|other| {
                        let one = &walkers[other];
                        let far = me.place.distance(one.place) - me.radius - one.radius;
                        other != index && one.wanted != Vec2::ZERO && far < 1.0
                    })
                };
                still_there(&nav, me, agent, state, spot, goal, calm);
            }
            if !state.arrived && needs_way(&nav, me, state, spot, goal, now) {
                // At least one in every step, however slow the computer is.
                if !searched || started.elapsed().as_secs_f32() < nav.budget {
                    searched = true;
                    search(&mut nav, me, state, goal, now);
                }
            }
            if !state.arrived {
                wanted = go_on(&nav, me, agent, state, spot, goal, dt);
                let there = |other: &Walker| {
                    let near = me.place.distance(other.place) < me.radius + other.radius + 0.15;
                    let same = other.goal.is_some_and(|other| other.distance(goal) < 0.5);
                    near && other.arrived && same
                };
                // Not everybody fits onto the same spot.
                if state.left < agent.stop_distance + me.radius * 12.0
                    && near
                        .around(me, me.radius * 4.0)
                        .any(|other| other != index && there(&walkers[other]))
                {
                    state.arrived = true;
                    wanted = Vec2::ZERO;
                }
                if state.arrived {
                    state.steps_back = false;
                    state.settled = (me.place, goal);
                }
            }
        }
        if state.paused {
            wanted = Vec2::ZERO;
        }

        state.wanted = wanted;

        // Nobody gets faster at once.
        let change = agent.acceleration.max(0.1) * dt;
        let mut velocity = me.velocity + (wanted - me.velocity).clamp_length_max(change);
        let mut push = Vec2::ZERO;
        if agent.avoid {
            let others = others(me, index, &walkers, &near, &obstacles.0, state.goal);
            if !others.is_empty() {
                // Two that meet exactly head on need to decide for a side, and
                // whoever does not get ahead tries all of them by turns.
                let turns = (now * 1.7 + index as f64 * 2.4).sin() as f32;
                let turn = 0.02 + turns * state.slow.max(0.0) * 0.5;
                let aside = Vec2::from_angle(turn).rotate(wanted) - wanted;
                let most = agent.speed.max(velocity.length());
                let at = flat(me.place);
                let walls = spot.map(|spot| walls(nav.mesh(mesh), spot, most * 0.2));
                let walls = walls.unwrap_or_default();
                let free = steer(
                    at,
                    me.velocity,
                    me.radius,
                    wanted + aside,
                    most,
                    &walls,
                    &others,
                );
                // Getting out of the way is quicker than getting going.
                let hurry = if free.distance(wanted + aside) < 0.1 {
                    1.0
                } else {
                    4.0
                };
                velocity = me.velocity + (free - me.velocity).clamp_length_max(change * hurry);
                // In a throng there may be no speed that is good for everyone.
                // Who touches somebody gets out of there.
                push = apart(at, me.radius, &others);
            }
        }
        let ahead = velocity.dot(wanted) > 0.3 * wanted.length_squared();
        let slower = if ahead || wanted == Vec2::ZERO {
            -2.0 * dt
        } else {
            dt
        };
        // Starts below zero, as everybody needs a moment to get going.
        state.slow = (state.slow + slower).clamp(-0.4, 1.0);
        velocity += push;
        if wanted == Vec2::ZERO && velocity.length() < 0.08 {
            velocity = Vec2::ZERO;
        }
        // Never over an edge, whoever is in the way.
        if let Some(spot) = spot {
            let off = flat(spot.place - me.place);
            if off.length() < nav.mesh(mesh).cell * 1.5 && velocity != Vec2::ZERO {
                let to = flat(spot.place) + velocity * dt;
                let end = nav.mesh(mesh).slide(spot, to);
                velocity = flat(end.place - spot.place) / dt;
            }
        }
        let figure = agent.figure(body.flat);
        state.velocity = figure.stand_up(Vec3::new(velocity.x, 0.0, velocity.y), 0.0);
        if body.driven {
            let way = facing(state, velocity, look, agent.speed);
            face(
                &mut transform,
                parent,
                &places,
                way,
                body.flat,
                agent.turning * dt,
            );
        }
    }
}

/// Where it should look: where it walks, and then at what it followed.
fn facing(state: &NavState, velocity: Vec2, goal: Vec2, speed: f32) -> Vec2 {
    let follows = matches!(state.goal, Goal::Object(_));
    if velocity.length() > speed * 0.12 {
        velocity
    } else if follows && state.arrived {
        goal
    } else {
        Vec2::ZERO
    }
}

/// Turns an object by at most an angle. Its front is its forward direction, or
/// in 2D its upper side.
fn face(
    transform: &mut Mut<Transform>,
    parent: Option<&ChildOf>,
    places: &Query<&GlobalTransform>,
    way: Vec2,
    is_flat: bool,
    most: f32,
) {
    if way.length_squared() < 1e-6 || most <= 0.0 {
        return;
    }
    let above = above(parent, places).to_scale_rotation_translation().1;
    let own = above * transform.rotation;
    let (now, axis) = match is_flat {
        // Y points away when the world lies down.
        true => {
            let up = own * Vec3::Y;
            (Vec2::new(up.x, -up.y), Vec3::Z)
        }
        false => (flat(own * Vec3::NEG_Z), Vec3::Y),
    };
    let angle = |way: Vec2| (-way.x).atan2(-way.y);
    let (now, wanted) = (angle(now), angle(way));
    let turn = std::f32::consts::TAU;
    let half = std::f32::consts::PI;
    let rest = (wanted - now + half).rem_euclid(turn) - half;
    if rest.abs() < 1e-3 {
        return;
    }
    let turned = Quat::from_axis_angle(axis, now + rest.clamp(-most, most));
    transform.rotation = (above.inverse() * turned).normalize();
}

/// Moves agents that nothing else moves, in every frame.
pub(crate) fn glide(
    mut nav: ResMut<Nav>,
    time: Res<Time>,
    mut agents: Agents,
    places: Query<&GlobalTransform>,
) {
    let dt = time.delta;
    if dt <= 0.0 {
        return;
    }
    for (_, agent, body, state, mut transform, parent) in &mut agents {
        if body.driven {
            continue;
        }
        let figure = agent.figure(body.flat);
        let matrix = above(parent, &places);
        let world = matrix.transform_point3(transform.translation);
        let feet = Vec3::Y * if body.flat { 0.0 } else { body.feet };
        let place = if let Some(place) = state.held_at() {
            place
        } else if state.velocity != Vec3::ZERO {
            let index = nav.mesh_for(&figure);
            let mesh = nav.mesh(index);
            let from = figure.lay_down(world - feet);
            let to = from + figure.lay_down(state.velocity) * dt;
            let Some(spot) = mesh.nearest(from, agent.radius * 2.0 + 0.5) else {
                continue;
            };
            let off = flat(spot.place - from).length();
            let end = match off < mesh.cell * 1.5 {
                true => mesh.slide(spot, flat(to)).place,
                // Somebody put it next to the ground. It walks back first.
                false => Vec3::new(to.x, spot.place.y, to.z),
            };
            figure.stand_up(end, world.z)
        } else {
            continue;
        };
        let place = match body.flat {
            true => place.with_z(world.z),
            false => place,
        };
        transform.translation = matrix.inverse().transform_point3(place + feet);
        let velocity = flat(figure.lay_down(state.velocity));
        let goal = match state.goal {
            Goal::Object(object) => places.get(object).ok(),
            _ => None,
        };
        let goal = goal.map_or(Vec2::ZERO, |goal| {
            flat(figure.lay_down(goal.0.w_axis.truncate() - world))
        });
        let way = facing(&state, velocity, goal, agent.speed);
        face(
            &mut transform,
            parent,
            &places,
            way,
            body.flat,
            agent.turning * dt,
        );
    }
}

/// Whether it has to walk again, because its goal moved or it was pushed away.
fn still_there(
    nav: &Nav,
    me: &Walker,
    agent: &NavAgent,
    state: &mut NavState,
    spot: Option<Spot>,
    goal: Vec3,
    calm: impl Fn() -> bool,
) {
    let (place, old) = state.settled;
    let moved = goal.distance(old) > 0.3;
    let pushed = flat(place).distance(flat(me.place)) > PUSHED.max(me.radius);
    if !state.arrived {
        state.steps_back &= !moved && !pushed && !state.unreachable;
        return;
    }
    if !moved && !pushed {
        let from_goal = |place: Vec3| flat(place).distance(flat(old));
        if from_goal(me.place) > from_goal(place) + NUDGED && calm() {
            state.arrived = false;
            state.steps_back = true;
            state.searched = None;
        }
        return;
    }
    let far = flat(me.place).distance(flat(goal));
    let sees = spot.is_some_and(|spot| nav.mesh(me.mesh).straight(spot, flat(goal)).1);
    if far > agent.stop_distance + 0.25 || !sees {
        state.arrived = false;
        state.searched = None;
    } else {
        state.settled = (me.place, goal);
    }
}

fn needs_way(
    nav: &Nav,
    me: &Walker,
    state: &NavState,
    spot: Option<Spot>,
    goal: Vec3,
    now: f64,
) -> bool {
    let Some(last) = &state.searched else {
        return true;
    };
    let since = now - last.time;
    if since < PAUSE {
        return false;
    }
    // Far away, it does not matter that much where exactly the goal is.
    if last.goal.distance(goal) > (state.left * 0.1).clamp(0.2, 3.0) {
        return true;
    }
    let mesh = nav.mesh(me.mesh);
    if mesh.version != last.version {
        let changed = |(slot, version): &(usize, u32)| {
            mesh.tiles
                .get(*slot)
                .is_none_or(|tile| tile.version != *version)
        };
        if state.unfinished
            || state.unreachable
            || since > LOOK_AGAIN
            || state.tiles.iter().any(changed)
        {
            return true;
        }
    }
    // Others pushed it off its way.
    match (spot, state.way.get(state.next)) {
        (Some(spot), Some(corner)) => !leads(nav, me, spot, corner.place),
        _ => since > LOOK_AGAIN * 0.5,
    }
}

/// Whether one can go straight to a place of the way.
fn leads(nav: &Nav, me: &Walker, spot: Spot, to: Vec3) -> bool {
    let mesh = nav.mesh(me.mesh);
    let (end, free) = mesh.straight(spot, flat(to));
    // It could be another floor.
    free && (end.place.y - to.y).abs() <= mesh.figure.climb() * 2.0
}

fn search(nav: &mut Nav, me: &Walker, state: &mut NavState, goal: Vec3, now: f64) {
    let found = nav.find(me.mesh, me.place, goal);
    state.searched = Some(Searched {
        time: now,
        goal,
        version: nav.mesh(me.mesh).version,
    });
    state.next = 1;
    state.tiles.clear();
    match found {
        Some(found) => {
            state.unfinished = !found.complete && !found.unknown.is_empty();
            state.unreachable = !found.complete && !state.unfinished;
            state.tiles = found.tiles;
            state.way = found.corners;
        }
        None => {
            state.way.clear();
            state.left = 0.0;
            let mesh = nav.mesh(me.mesh);
            let known = [me.place, goal].into_iter();
            state.unfinished = !known.into_iter().all(|place| mesh.has(mesh.tile_at(place)));
            state.unreachable = !state.unfinished;
        }
    }
}

/// Takes the next steps of its way, and gives the speed it wants to have.
fn go_on(
    nav: &Nav,
    me: &Walker,
    agent: &NavAgent,
    state: &mut NavState,
    spot: Option<Spot>,
    goal: Vec3,
    dt: f32,
) -> Vec2 {
    let Some(spot) = spot else {
        // Next to the ground. Back to where there is some, if that is close.
        let back = nav.mesh(me.mesh).nearest(me.place, REACH);
        let way = back.map_or(Vec2::ZERO, |back| flat(back.place - me.place));
        return way.normalize_or_zero() * agent.speed;
    };
    let cell = nav.mesh(me.mesh).cell;
    let aside = flat(spot.place - me.place);
    // What comes after a corner may be in sight before it is reached.
    while let Some(corner) = state.way.get(state.next) {
        let far = flat(corner.place - me.place).length();
        if let Some(link) = corner.bridge {
            let height = (corner.place.y - me.place.y).abs();
            if far > (agent.speed * dt * 1.5).max(cell) || height > me.height {
                break;
            }
            if state.paused {
                return Vec2::ZERO;
            }
            let to = state.way.get(state.next + 1).map(|corner| corner.place);
            if let (Some(link), Some(to)) = (nav.links().get(link), to) {
                state.crossing = Some(Crossing {
                    from: me.place,
                    to,
                    kind: link.kind,
                    height: link.height,
                    seconds: link.kind.seconds(me.place, to, link.height, agent.speed),
                    done: 0.0,
                });
                state.next += 1;
                return Vec2::ZERO;
            }
            // The link is gone.
            state.searched = None;
            return Vec2::ZERO;
        }
        let Some(after) = state.way.get(state.next + 1) else {
            break;
        };
        if far < cell * 0.5 || leads(nav, me, spot, after.place) {
            state.next += 1;
        } else {
            break;
        }
    }
    let rest = &state.way[state.next.min(state.way.len())..];
    let Some(corner) = rest.first() else {
        state.left = 0.0;
        return aside.normalize_or_zero() * agent.speed * (aside.length() > cell) as u8 as f32;
    };
    let way = flat(corner.place - me.place);
    let after = rest
        .windows(2)
        .map(|pair| pair[0].place.distance(pair[1].place));
    state.left = way.length() + after.sum::<f32>();
    let end = state.left - agent.stop_distance.max(0.0);
    if !state.unreachable && !state.unfinished {
        // Close to a place is not close if a wall is between.
        let close = end <= 0.03 && (rest.len() == 1 || leads(nav, me, spot, goal));
        if close {
            state.arrived = true;
            return Vec2::ZERO;
        }
    } else if state.left < 0.1 {
        return Vec2::ZERO;
    }
    // Slows down in time to stop at the goal.
    let rest = if state.unreachable { state.left } else { end };
    let speed = (2.0 * agent.acceleration.max(0.1) * 0.6 * rest.max(0.0)).sqrt() + 0.05;
    let speed = speed.min(agent.speed).min(rest.max(0.02) / dt);
    let toward = way.normalize_or_zero();
    if aside.length() > cell * 1.5 {
        // It stands too close to a wall. Get away from there first.
        return (aside.normalize() + toward * 0.3).normalize_or_zero() * agent.speed;
    }
    toward * speed
}

/// The speed that takes it away from those it touches.
fn apart(at: Vec2, radius: f32, others: &[Other]) -> Vec2 {
    let one = |other: &Other| {
        let way = at - other.at;
        let inside = (radius + other.radius - way.length()).max(0.0);
        way.normalize_or(Vec2::X) * inside * other.share
    };
    (others.iter().map(one).sum::<Vec2>() * APART).clamp_length_max(2.0)
}

/// Where the ground ends close by. All its edges go along X or Z.
fn walls(mesh: &Mesh, spot: Spot, reach: f32) -> Vec<Wall> {
    let at = flat(spot.place);
    let ways = [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y];
    let walls = ways.into_iter().filter_map(|way| {
        let (end, free) = mesh.straight(spot, at + way * reach);
        let far = flat(end.place).distance(at);
        (!free).then_some(Wall { way, far })
    });
    walls.collect()
}

/// Who is close to whom, without looking at everybody each time.
struct Neighbors {
    cells: HashMap<(i32, i32), Vec<usize>>,
    /// How far the largest ones reach.
    largest: f32,
    fastest: f32,
}

const NEAR_CELL: f32 = 3.0;

impl Neighbors {
    fn new(walkers: &[Walker]) -> Self {
        let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (index, walker) in walkers.iter().enumerate() {
            cells
                .entry(Self::cell(walker.place))
                .or_default()
                .push(index);
        }
        let largest = walkers
            .iter()
            .map(|walker| walker.radius)
            .fold(0.0, f32::max);
        let speeds = walkers.iter().map(|walker| walker.velocity.length());
        let fastest = speeds.fold(0.0, f32::max);
        Self {
            cells,
            largest,
            fastest,
        }
    }

    fn cell(place: Vec3) -> (i32, i32) {
        let cell = |value: f32| (value / NEAR_CELL).floor() as i32;
        (cell(place.x), cell(place.z))
    }

    fn around(&self, me: &Walker, reach: f32) -> impl Iterator<Item = usize> + '_ {
        // Also a very large one looks at a few cells only.
        let reach = (reach + self.largest).min(NEAR_CELL * 6.0);
        let (low, high) = (Self::cell(me.place - reach), Self::cell(me.place + reach));
        let cells = (low.1..=high.1).flat_map(move |z| (low.0..=high.0).map(move |x| (x, z)));
        cells
            .filter_map(|cell| self.cells.get(&cell))
            .flatten()
            .copied()
    }
}

fn others(
    me: &Walker,
    index: usize,
    walkers: &[Walker],
    near: &Neighbors,
    obstacles: &[Obstacle],
    goal: Goal,
) -> Vec<Other> {
    let at = flat(me.place);
    // Also who stands has to see those that come quickly.
    let speed = me.velocity.length() + near.fastest;
    let reach = me.radius + 0.5 + speed * AHEAD_AGENTS;
    let mut found: Vec<(f32, Other)> = Vec::new();
    for other in near.around(me, reach) {
        let one = &walkers[other];
        let level = one.flat || (one.place.y - me.place.y).abs() < me.height.max(one.height);
        if other == index || one.flat != me.flat || !level || goal == Goal::Object(one.entity) {
            continue;
        }
        let far = at.distance(flat(one.place)) - one.radius;
        if far > reach {
            continue;
        }
        let other = Other {
            at: flat(one.place),
            // Whoever has time makes room for those that wait for it.
            velocity: match me.arrived && !one.arrived {
                true => one.velocity.lerp(one.wanted, 0.6),
                false => one.velocity,
            },
            // Two that stand a little too close together have to move apart for
            // one that cannot get through between them. Nobody else would.
            radius: match me.arrived && !one.arrived {
                true => one.radius * (1.0 + 0.5 * one.held_up),
                false => one.radius,
            },
            // Whoever stands at its goal makes room, but not first.
            share: match (one.helps, me.arrived, one.arrived) {
                (false, ..) => 1.0,
                (_, true, false) => 0.2,
                (_, false, true) => 0.8,
                _ => 0.5,
            },
            ahead: AHEAD_AGENTS,
        };
        found.push((far, other));
    }
    let figure = Figure {
        flat: me.flat,
        ..Default::default()
    };
    for thing in obstacles {
        if thing.flat != me.flat || goal == Goal::Object(thing.object) {
            continue;
        }
        let middle = figure.lay_down(thing.middle);
        let body = me.place.y + me.height * 0.5;
        let level = (middle.y - body).abs() < thing.height + me.height * 0.5;
        if !(me.flat || level) {
            continue;
        }
        // The closest point of it stands for all of it.
        let sides = thing.sides.map(|side| flat(figure.lay_down(side)));
        let mut point = flat(middle);
        for side in sides {
            let square = side.length_squared();
            if square > 1e-8 {
                let part = (at - flat(middle)).dot(side) / square;
                point += side * part.clamp(-1.0, 1.0);
            }
        }
        let far = at.distance(point) - thing.radius;
        if far > reach {
            continue;
        }
        let other = Other {
            at: point,
            velocity: flat(figure.lay_down(thing.velocity)),
            radius: thing.radius.max(0.05),
            share: 1.0,
            ahead: AHEAD_THINGS,
        };
        found.push((far, other));
    }
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.truncate(MOST_OTHERS);
    found.into_iter().map(|(_, other)| other).collect()
}
