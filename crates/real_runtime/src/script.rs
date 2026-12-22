//! Offers physics, sound and particles to scripts.

use real_audio::{Audio, AudioSettings, Falloff, Group, Music, Play, Sound};
use real_engine::prelude::*;
use real_particles::{presets, ParticleEmitter};
use real_physics::{
    CharacterState, ColliderShape, CollisionStarted, CollisionStopped, Dimension, ExternalForces,
    Physics, PhysicsFilter, PhysicsHit, PhysicsSettings, Teleport, TriggerStarted, TriggerStopped,
    Velocity,
};
use real_script::{map, Args, Data, RunScripts, ScriptApi, ScriptEvent, ScriptEvents};

pub(crate) fn plugin(app: &mut App) {
    let mut api = app.world.resource_mut::<ScriptApi>();
    physics(&mut api);
    effects(&mut api);
    app.add_systems(Stage::Update, report_touches.before(RunScripts));
}

/// Tells both sides when things start or stop touching. Scripts on a body also
/// hear about colliders below it in the hierarchy.
fn report_touches(
    mut collided: MessageReader<CollisionStarted>,
    mut parted: MessageReader<CollisionStopped>,
    mut entered: MessageReader<TriggerStarted>,
    mut left: MessageReader<TriggerStopped>,
    physics: Res<Physics>,
    mut events: ResMut<ScriptEvents>,
) {
    let mut report = |name: &'static str, a: Entity, b: Entity| {
        for (target, other) in [(a, b), (b, a)] {
            let body = |collider| physics.body_of(collider).unwrap_or(collider);
            let arguments = vec![Data::Entity(body(other))];
            let mut targets = vec![target];
            if body(target) != target {
                targets.push(body(target));
            }
            for target in targets {
                events.0.push(ScriptEvent {
                    target,
                    name,
                    arguments: arguments.clone(),
                });
            }
        }
    };
    for hit in collided.read() {
        report("on_touch", hit.a, hit.b);
    }
    for hit in entered.read() {
        report("on_touch", hit.sensor, hit.other);
    }
    for hit in parted.read() {
        report("on_leave", hit.a, hit.b);
    }
    for hit in left.read() {
        report("on_leave", hit.sensor, hit.other);
    }
}

const BOTH: [Dimension; 2] = [Dimension::D2, Dimension::D3];

fn filter(args: Args, index: usize) -> Result<PhysicsFilter, String> {
    Ok(PhysicsFilter {
        exclude: args.maybe_entity(index)?,
        ..Default::default()
    })
}

fn bodies(physics: &Physics, colliders: impl IntoIterator<Item = Entity>) -> Vec<Entity> {
    let mut bodies: Vec<Entity> = Vec::new();
    for collider in colliders {
        let body = physics.body_of(collider).unwrap_or(collider);
        if !bodies.contains(&body) {
            bodies.push(body);
        }
    }
    bodies
}

fn get_or_add<T>(world: &mut World, entity: Entity) -> Mut<'_, T>
where
    T: Component<Mutability = bevy_ecs::component::Mutable> + Default,
{
    if world.get::<T>(entity).is_none() {
        world.entity_mut(entity).insert(T::default());
    }
    world.get_mut::<T>(entity).expect("was just added")
}

const DEGREES: f32 = 180.0 / std::f32::consts::PI;

fn physics(api: &mut ScriptApi) {
    api.function(
        "physics.raycast",
        "origin, direction, [distance], [ignore]",
        "The first thing in a direction, or nil: a table with `object`, `point`, `normal` and `distance`",
        |world, args| {
            let (origin, direction) = (args.vector(0)?, args.vector(1)?);
            let distance = args.maybe_number(2)?.unwrap_or(1000.0);
            let filter = filter(args, 3)?;
            let physics = world.resource::<Physics>();
            // A game normally uses only one of them, and the other is empty.
            let hits = BOTH.into_iter().filter_map(|dimension| {
                physics.raycast(dimension, origin, direction, distance, filter)
            });
            let hit = hits.min_by(|a, b| a.distance.total_cmp(&b.distance));
            Ok(hit.map(|hit: PhysicsHit| {
                let object = physics.body_of(hit.entity).unwrap_or(hit.entity);
                map([
                    ("object", object.into()),
                    ("point", hit.point.into()),
                    ("normal", hit.normal.into()),
                    ("distance", hit.distance.into()),
                ])
            }))
        },
    )
    .function(
        "physics.near",
        "place, radius, [ignore]",
        "A list of the objects with a collider that reach into a ball or circle",
        |world, args| {
            let place = args.vector(0)?;
            let radius = args.number(1)?;
            let filter = filter(args, 2)?.with_sensors();
            let shape = ColliderShape::Sphere { radius };
            let physics = world.resource::<Physics>();
            let found = BOTH.into_iter().flat_map(|dimension| {
                physics.overlap(dimension, &shape, place, Quat::IDENTITY, filter)
            });
            Ok(bodies(physics, found))
        },
    )
    .function(
        "physics.at",
        "place",
        "A list of the objects with a collider around a point, for example under the mouse",
        |world, args| {
            let place = args.vector(0)?;
            let filter = PhysicsFilter::default().with_sensors();
            let physics = world.resource::<Physics>();
            let found = BOTH
                .into_iter()
                .flat_map(|dimension| physics.overlap_point(dimension, place, filter));
            Ok(bodies(physics, found))
        },
    )
    .function(
        "physics.set_gravity",
        "gravity",
        "Normally `vec(0, -9.81, 0)`. Use `vec()` for a game seen from above",
        |world, args| {
            let gravity = args.vector(0)?;
            let mut settings = world.resource_mut::<PhysicsSettings>();
            settings.gravity_2d = gravity.truncate();
            settings.gravity_3d = gravity;
            Ok(())
        },
    )
    .get("velocity", "The speed in meters per second along X, Y and Z", |world, entity| {
        Ok(world
            .get::<Velocity>(entity)
            .map_or(Vec3::ZERO, |velocity| velocity.linear))
    })
    .set("velocity", |world, entity, args| {
        let linear = args.vector(0)?;
        get_or_add::<Velocity>(world, entity).linear = linear;
        Ok(())
    })
    .get("spin", "The turning speed in degrees per second around X, Y and Z", |world, entity| {
        Ok(world
            .get::<Velocity>(entity)
            .map_or(Vec3::ZERO, |velocity| velocity.angular * DEGREES))
    })
    .set("spin", |world, entity, args| {
        let angular = args.vector(0)? / DEGREES;
        get_or_add::<Velocity>(world, entity).angular = angular;
        Ok(())
    })
    .get("grounded", "Whether an object with a CharacterController stands on something", |world, entity| {
        Ok(world
            .get::<CharacterState>(entity)
            .is_some_and(|state| state.grounded))
    })
    .get("mass", "The mass in kilograms, or nil without a RigidBody", |world, entity| {
        Ok(world.resource::<Physics>().mass(entity))
    })
    .method("push", "impulse", "Gives a body a single push. Heavier ones move less", |world, entity, args| {
        let impulse = args.vector(0)?;
        get_or_add::<ExternalForces>(world, entity).impulse += impulse;
        Ok(())
    })
    .method("set_force", "force", "Pushes a body all the time, until it is changed", |world, entity, args| {
        let force = args.vector(0)?;
        get_or_add::<ExternalForces>(world, entity).force = force;
        Ok(())
    })
    .method("teleport", "place", "Moves a body somewhere else without touching what is in between, and stops it", |world, entity, args| {
        let place = args.vector(0)?;
        get_or_add::<Transform>(world, entity).translation = place;
        if let Some(mut velocity) = world.get_mut::<Velocity>(entity) {
            *velocity = Velocity::default();
        }
        world.entity_mut(entity).insert(Teleport);
        Ok(())
    });
}

fn sound(world: &World, args: Args) -> Result<Handle<Sound>, String> {
    let name = args.text(0)?;
    let sounds = world.resource::<Assets<Sound>>();
    let names = sounds.names();
    real_scene::match_name(names.iter().copied(), name)
        .and_then(|name| sounds.find(name))
        .ok_or_else(|| format!("there is no sound named `{name}`"))
}

fn group(name: &str) -> Result<Group, String> {
    Ok(match name {
        "music" => Group::Music,
        "effects" => Group::Effects,
        "voice" => Group::Voice,
        "interface" => Group::Interface,
        _ => {
            return Err(format!(
                "there is no sound group named `{name}`, only music, effects, voice and interface"
            ))
        }
    })
}

fn effects(api: &mut ScriptApi) {
    api.function(
        "audio.play",
        "sound, [options]",
        "Plays a sound. Options: `volume`, `pitch`, `variation` (random pitch), `pan` and `position` in the world",
        |world, args| {
            let sound = sound(world, args)?;
            let options = args.options(1)?;
            let play = Play {
                volume: options.number("volume", 1.0)?,
                pitch: options.number("pitch", 1.0)?,
                pitch_variation: options.number("variation", 0.0)?,
                pan: options.number("pan", 0.0)?,
                position: options.vector("position")?,
                falloff: Falloff::default(),
                ..Default::default()
            };
            world.resource_mut::<Audio>().play_with(sound, play);
            Ok(())
        },
    )
    .function(
        "audio.music",
        "sound, [options]",
        "Plays music instead of the current one. Options: `volume`, `fade` in seconds and `loop`",
        |world, args| {
            let sound = sound(world, args)?;
            let options = args.options(1)?;
            let music = Music {
                volume: options.number("volume", 1.0)?,
                looping: options.flag("loop", true)?,
                fade: options.number("fade", 0.0)?,
            };
            world.resource_mut::<Audio>().play_music_with(sound, music);
            Ok(())
        },
    )
    .function("audio.stop_music", "[fade]", "Ends the music, fading out over some seconds", |world, args| {
        let fade = args.maybe_number(0)?.unwrap_or(0.0);
        world.resource_mut::<Audio>().stop_music(fade);
        Ok(())
    })
    .function(
        "audio.set_volume",
        "group, volume",
        "0 to 1 for `\"music\"`, `\"effects\"`, `\"voice\"` or `\"interface\"`",
        |world, args| {
            let group = group(args.text(0)?)?;
            let volume = args.number(1)?.max(0.0);
            world
                .resource_mut::<AudioSettings>()
                .set_volume(group, volume);
            Ok(())
        },
    )
    .function(
        "particles.play",
        "effect, place, [options]",
        "Shows `\"fire\"`, `\"embers\"`, `\"smoke\"`, `\"sparks\"`, `\"explosion\"`, `\"snow\"`, `\"rain\"`, `\"splash\"`, `\"magic\"`, `\"glitter\"`, `\"confetti\"` or `\"dust\"` once. Options: `scale`",
        |world, args| {
            let name = args.text(0)?;
            let place = args.vector(1)?;
            let scale = args.options(2)?.number("scale", 1.0)?;
            let (_, make) = presets::ALL
                .iter()
                .find(|(known, _)| *known == name)
                .ok_or_else(|| format!("there is no particle effect named `{name}`"))?;
            let mut settings = make().once();
            settings.flat = real_script::is_two_d(world);
            world.spawn((
                Transform::from_translation(place).with_scale(Vec3::splat(scale)),
                ParticleEmitter::new(settings),
            ));
            Ok(())
        },
    )
    .method("emit", "on", "Starts or stops the object's ParticleEmitter", |world, entity, args| {
        let on = args.flag(0)?;
        let mut emitter = world
            .get_mut::<ParticleEmitter>(entity)
            .ok_or("this object has no ParticleEmitter")?;
        match on {
            true => emitter.start(),
            false => emitter.stop(),
        }
        Ok(())
    });
}
