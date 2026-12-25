//! Lets scripts send figures somewhere and ask for ways.

use std::collections::HashSet;

use real_engine::prelude::*;
use real_nav::{Figure, Goal, Nav, NavAgent, NavBody, NavState};
use real_physics::{Collider, ColliderShape, Dimension};
use real_script::{map, Args, Data, RunScripts, ScriptApi, ScriptEvent, ScriptEvents};

use super::{is_flat, look_once};

pub(super) fn plugin(app: &mut App) {
    functions(&mut app.world.resource_mut());
    app.add_systems(Stage::Update, report.before(RunScripts));
}

/// Tells scripts when their object came to its goal.
fn report(
    agents: Query<(Entity, &NavState)>,
    mut there: Local<HashSet<Entity>>,
    mut events: ResMut<ScriptEvents>,
) {
    let mut now = HashSet::new();
    for (target, state) in &agents {
        if state.has_arrived() {
            now.insert(target);
            if !there.contains(&target) {
                events.0.push(ScriptEvent {
                    target,
                    name: "on_arrive",
                    arguments: Vec::new(),
                });
            }
        }
    }
    *there = now;
}

/// An agent that fits the object, if it has none yet.
fn make_agent(world: &mut World, entity: Entity) {
    if world.get::<NavAgent>(entity).is_some() {
        return;
    }
    let mut agent = NavAgent::default();
    let scale = world
        .get::<Transform>(entity)
        .map_or(Vec3::ONE, |place| place.scale.abs());
    let size = world
        .get::<Collider>(entity)
        .map(|collider| match collider.shape {
            ColliderShape::Box { size } => (size.x.max(size.z) * 0.5, size.y),
            ColliderShape::Sphere { radius } => (radius, radius * 2.0),
            ColliderShape::Capsule { radius, height } => (radius, height),
            _ => (agent.radius, agent.height),
        });
    if let Some((radius, height)) = size {
        agent.radius = radius * scale.x.max(scale.z);
        agent.height = height * scale.y;
    }
    world.entity_mut(entity).insert(agent);
}

fn state(world: &World, entity: Entity) -> Option<&NavState> {
    world.get::<NavState>(entity)
}

/// For whom a question is: the figure of an agent, or the one that most of the
/// game uses.
fn figure(world: &mut World, args: Args, index: usize) -> Result<Figure, String> {
    let options = args.options(index)?;
    let mut figure = match options.entity("agent")? {
        Some(entity) => {
            let agent = world.get::<NavAgent>(entity);
            let agent = agent
                .ok_or("the object named `agent` has no NavAgent")?
                .clone();
            let flat = world.get::<Dimension>(entity) == Some(&Dimension::D2)
                || world.get::<NavBody>(entity).is_some_and(|body| body.flat);
            agent.figure(flat)
        }
        None => {
            let flat = is_flat(world);
            let mut agents = world.query::<(Entity, &NavAgent)>();
            // Always the same one, whatever else changes.
            let first = agents.iter(world).min_by_key(|(entity, _)| *entity);
            first.map_or(
                Figure {
                    flat,
                    ..Default::default()
                },
                |(_, agent)| agent.figure(flat),
            )
        }
    };
    figure.radius = options.number("radius", figure.radius)?;
    figure.height = options.number("height", figure.height)?;
    figure.step = options.number("step", figure.step)?;
    look_once(world);
    Ok(figure)
}

#[rustfmt::skip]
fn functions(api: &mut ScriptApi) {
    api.function(
        "nav.path",
        "from, to, [options]",
        "The way from one place to another around everything solid, or nil if there is no ground close to one of them: a table with `points`, the corners from start to end, `length` in meters, and `complete`, which is false when the way ends as close as one gets. Options say for whom: `agent`, an object with a NavAgent, or `radius`, `height` and `step`. Without them, it is for the first NavAgent of the scene",
        |world, args| {
            let (from, to) = (args.vector(0)?, args.vector(1)?);
            let figure = figure(world, args, 2)?;
            let way = world.resource_mut::<Nav>().way(&figure, from, to);
            Ok(way.map(|way| {
                map([
                    ("length", way.length().into()),
                    ("complete", way.complete.into()),
                    ("points", way.corners.into()),
                ])
            }))
        },
    )
    .function(
        "nav.nearest",
        "place, [distance], [options]",
        "The closest place where a figure can stand, at most `distance` (5) meters away, or nil. The options are those of nav.path",
        |world, args| {
            let place = args.vector(0)?;
            let far = args.maybe_number(1)?.unwrap_or(5.0).clamp(0.0, 100.0);
            let figure = figure(world, args, 2)?;
            Ok(world.resource_mut::<Nav>().nearest(&figure, place, far))
        },
    )
    .function(
        "nav.random",
        "place, [distance], [options]",
        "Some place that can be reached from another one, at most `distance` (10) meters away, or nil. For figures that wander about. The options are those of nav.path",
        |world, args| {
            let place = args.vector(0)?;
            let far = args.maybe_number(1)?.unwrap_or(10.0).clamp(0.0, 100.0);
            let figure = figure(world, args, 2)?;
            Ok(world.resource_scope(|world, mut nav: Mut<Nav>| {
                let mut dice = world.resource_mut::<Dice>();
                nav.somewhere(&figure, place, far, || dice.roll())
            }))
        },
    )
    .function(
        "nav.ray",
        "from, to, [options]",
        "Walks straight from one place towards another and gives where a wall or an edge stops it, or nil if nothing does. The options are those of nav.path",
        |world, args| {
            let (from, to) = (args.vector(0)?, args.vector(1)?);
            let figure = figure(world, args, 2)?;
            let end = world.resource_mut::<Nav>().straight(&figure, from, to);
            Ok(match end {
                Some((_, true)) => None,
                Some((end, false)) => Some(end),
                None => Some(from),
            })
        },
    )
    .function(
        "nav.ready",
        "",
        "Whether everything is worked out. After changes, that takes a moment, and until then figures walk by what was there before",
        |world, _| {
            look_once(world);
            Ok(world.resource::<Nav>().is_ready())
        },
    )
    .method("walk_to", "target, [distance]", "Walks to a place or after an object, around walls and other figures, and stops `distance` meters before it. Then `on_arrive` is called. Uses the object's NavAgent, or gives it one", |world, entity, args| {
        let goal = match args.get(0) {
            Data::Vector(place) => Goal::Place(*place),
            _ => Goal::Object(args.entity(0)?),
        };
        make_agent(world, entity);
        if let Some(distance) = args.maybe_number(1)? {
            let mut agent = world.get_mut::<NavAgent>(entity).expect("was just added");
            agent.stop_distance = distance.max(0.0);
        }
        world.get_mut::<NavState>(entity).expect("comes with the agent").walk_to(goal);
        Ok(())
    })
    .method("stop_walking", "", "Ends what walk_to began, and what its NavAgent follows", |world, entity, _| {
        if let Some(mut state) = world.get_mut::<NavState>(entity) {
            state.stop();
        }
        Ok(())
    })
    .method("pause_walking", "on", "Stands still, or walks on to the same goal", |world, entity, args| {
        let on = args.flag(0)?;
        if let Some(mut state) = world.get_mut::<NavState>(entity) {
            state.paused = on;
        }
        Ok(())
    })
    .method("walk_state", "", "All about an object that walks, or nil without a NavAgent: a table with `walking`, `arrived`, `searching` while its way is worked out, `reachable`, `paused`, `crossing` while it is on a link, `goal`, the place it goes to, `left` in meters, `velocity`, and `points`, the corners that are still ahead", |world, entity, _| {
        Ok(state(world, entity).map(|state| {
            let goal = match state.goal() {
                Goal::None => None,
                Goal::Place(place) => Some(place),
                Goal::Object(object) => world.get::<GlobalTransform>(object).map(GlobalTransform::translation),
            };
            map([
                ("goal", goal.into()),
                ("walking", state.is_walking().into()),
                ("arrived", state.has_arrived().into()),
                ("searching", state.is_searching().into()),
                ("reachable", state.is_reachable().into()),
                ("paused", state.paused.into()),
                ("crossing", state.is_crossing().into()),
                ("left", state.left().into()),
                ("velocity", state.velocity().into()),
                ("points", state.way().into()),
            ])
        }))
    })
    .get("walking", "Whether an object with a NavAgent is on its way to a goal", |world, entity| {
        Ok(state(world, entity).is_some_and(NavState::is_walking))
    })
    .get("arrived", "Whether an object with a NavAgent came to its goal", |world, entity| {
        Ok(state(world, entity).is_some_and(NavState::has_arrived))
    })
    .get("way_left", "How many meters an object with a NavAgent still has to walk", |world, entity| {
        Ok(state(world, entity).map_or(0.0, NavState::left))
    });
}

/// Where random places come from. The same game always gets the same ones, so
/// that tests can rely on it.
#[derive(Resource)]
pub(super) struct Dice(u32);

impl Default for Dice {
    fn default() -> Self {
        Self(0x9E37_79B9)
    }
}

impl Dice {
    fn roll(&mut self) -> f32 {
        // Xorshift, by George Marsaglia.
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }
}
