//! Offers physics, sound and particles to scripts.

use real_audio::{Audio, AudioSettings, AudioSource, Falloff, Group, Music, Play, Sound};
use real_engine::prelude::*;
use real_particles::{presets, ParticleEmitter};
use real_physics::{
    CarControls, CarState, CharacterState, ColliderShape, CollisionStarted, CollisionStopped,
    Dimension, ExternalForces, Physics, PhysicsFilter, PhysicsHit, PhysicsSettings, PlaneControls,
    PlaneState, Teleport, TriggerStarted, TriggerStopped, Velocity,
};
use real_script::{
    from_degrees, map, Args, Data, Options, RunScripts, ScriptApi, ScriptEvent, ScriptEvents,
};

pub(crate) fn plugin(app: &mut App) {
    let mut api = app.world.resource_mut::<ScriptApi>();
    physics(&mut api);
    effects(&mut api);
    pictures(&mut api);
    app.add_systems(Stage::Update, report_touches.before(RunScripts));
}

fn pictures(api: &mut ScriptApi) {
    api.function(
        "camera.draw",
        "name",
        "Lets a camera that draws into an image do that again, for those that do it only once. The name is that of its `CameraPicture`",
        |world, args| {
            let name = args.text(0)?;
            match crate::pictures::draw_again(world, name) {
                true => Ok(Data::Nil),
                false => Err(format!("no camera draws the picture `{name}`")),
            }
        },
    );
}

/// Tells both sides when things start or stop touching. Scripts on a body also
/// hear about colliders below it in the hierarchy.
fn report_touches(
    mut collided: MessageReader<CollisionStarted>,
    mut parted: MessageReader<CollisionStopped>,
    mut entered: MessageReader<TriggerStarted>,
    mut left: MessageReader<TriggerStopped>,
    physics: Res<Physics>,
    there: Query<()>,
    mut events: ResMut<ScriptEvents>,
) {
    let mut report = |name: &'static str, a: Entity, b: Entity, sensor: bool| {
        for (target, other) in [(a, b), (b, a)] {
            // A script could not even ask what it was.
            if !there.contains(other) {
                continue;
            }
            let body = |collider| physics.body_of(collider).unwrap_or(collider);
            // Whether it is a sensor, and which part of the object it was.
            let arguments = vec![
                Data::Entity(body(other)),
                Data::Bool(sensor),
                Data::Entity(other),
            ];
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
        report("on_touch", hit.a, hit.b, false);
    }
    for hit in entered.read() {
        report("on_touch", hit.sensor, hit.other, true);
    }
    for hit in parted.read() {
        report("on_leave", hit.a, hit.b, false);
    }
    for hit in left.read() {
        report("on_leave", hit.sensor, hit.other, true);
    }
}

const BOTH: [Dimension; 2] = [Dimension::D2, Dimension::D3];

fn filter(args: Args, index: usize) -> Result<PhysicsFilter, String> {
    Ok(PhysicsFilter {
        exclude: args.maybe_entity(index)?,
        ..Default::default()
    })
}

/// What the last argument of the larger questions says.
fn filter_options(args: Args<'_>, index: usize) -> Result<(PhysicsFilter, Options<'_>), String> {
    let options = args.options(index)?;
    let filter = PhysicsFilter {
        mask: options.mask("mask")?,
        sensors: options.flag("sensors", false)?,
        exclude: options.entity("ignore")?,
    };
    Ok((filter, options))
}

/// A number is the radius of a ball, a vector the size of a box.
fn shape(args: Args) -> Result<ColliderShape, String> {
    Ok(match args.get(0) {
        Data::Number(radius) => ColliderShape::Sphere {
            radius: *radius as f32,
        },
        Data::Vector(size) => ColliderShape::Box { size: *size },
        other => {
            return Err(format!(
                "argument 1 should be the radius of a ball or the size of a box, not {}",
                other.kind()
            ))
        }
    })
}

fn describe(physics: &Physics, hit: PhysicsHit) -> Data {
    let object = physics.body_of(hit.entity).unwrap_or(hit.entity);
    map([
        ("object", object.into()),
        ("collider", hit.entity.into()),
        ("point", hit.point.into()),
        ("normal", hit.normal.into()),
        ("distance", hit.distance.into()),
    ])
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
        "physics.raycast_all",
        "origin, direction, [options]",
        "Everything in a direction, nearest first: a list of tables with `object`, `collider`, `point`, `normal` and `distance`. The collider is a part of the object, or the object itself. Options: `distance`, `mask` (the layers of colliders), `sensors` and `ignore`",
        |world, args| {
            let (origin, direction) = (args.vector(0)?, args.vector(1)?);
            let (filter, options) = filter_options(args, 2)?;
            let distance = options.number("distance", 1000.0)?;
            let physics = world.resource::<Physics>();
            let hits = BOTH.into_iter().flat_map(|dimension| {
                physics.raycast_all(dimension, origin, direction, distance, filter)
            });
            let mut hits: Vec<PhysicsHit> = hits.collect();
            hits.sort_by(|a, b| a.distance.total_cmp(&b.distance));
            Ok(hits.into_iter().map(|hit| describe(physics, hit)).collect::<Vec<Data>>())
        },
    )
    .function(
        "physics.sweep",
        "what, place, direction, [options]",
        "Moves a ball or a box and gives the first thing it bumps into, or nil: a table as in `physics.raycast_all`. `what` is the radius of a ball or the size of a box. Options: `rotation`, `distance`, `mask`, `sensors` and `ignore`",
        |world, args| {
            let shape = shape(args)?;
            let (place, direction) = (args.vector(1)?, args.vector(2)?);
            let (filter, options) = filter_options(args, 3)?;
            let distance = options.number("distance", 1000.0)?;
            let rotation = from_degrees(options.vector("rotation")?.unwrap_or_default());
            let physics = world.resource::<Physics>();
            let hits = BOTH.into_iter().filter_map(|dimension| {
                physics.shape_cast(dimension, &shape, place, rotation, direction, distance, filter)
            });
            let hit = hits.min_by(|a, b| a.distance.total_cmp(&b.distance));
            Ok(hit.map(|hit| describe(physics, hit)))
        },
    )
    .function(
        "physics.overlap",
        "what, place, [options]",
        "A list of the objects with a collider that reach into a ball or a box. `what` is the radius of a ball or the size of a box. Options: `rotation`, `mask`, `sensors` and `ignore`",
        |world, args| {
            let shape = shape(args)?;
            let place = args.vector(1)?;
            let (filter, options) = filter_options(args, 2)?;
            let rotation = from_degrees(options.vector("rotation")?.unwrap_or_default());
            let physics = world.resource::<Physics>();
            let found = BOTH
                .into_iter()
                .flat_map(|dimension| physics.overlap(dimension, &shape, place, rotation, filter));
            Ok(bodies(physics, found))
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
    .get("grounded", "Whether an object with a CharacterController stands on something, or one with CarPhysics or PlanePhysics on its wheels", |world, entity| {
        let walks = world.get::<CharacterState>(entity).is_some_and(|state| state.grounded);
        let drives = world.get::<CarState>(entity).is_some_and(|state| state.grounded >= 2);
        let rolls = world.get::<PlaneState>(entity).is_some_and(|state| state.grounded >= 2);
        Ok(walks || drives || rolls)
    })
    .get("car_speed", "How fast an object with CarPhysics drives, in meters per second. Below zero when it backs up", |world, entity| {
        Ok(world.get::<CarState>(entity).map_or(0.0, |state| state.speed))
    })
    .get("sliding", "How much the tires of an object with CarPhysics slide, from 0 to 1", |world, entity| {
        Ok(world.get::<CarState>(entity).map_or(0.0, |state| state.sliding))
    })
    .method("drive", "throttle, steer, [handbrake]", "Drives an object with CarPhysics until it is told otherwise. The throttle goes from -1, brake and back, to 1, and the steering from -1, left, to 1, right", |world, entity, args| {
        let (throttle, steer) = (args.number(0)?, args.number(1)?);
        let handbrake = args.maybe_flag(2)?.unwrap_or(false);
        let Some(mut controls) = world.get_mut::<CarControls>(entity) else {
            return Err("it has no CarPhysics".into());
        };
        *controls = CarControls { throttle, steer, handbrake };
        Ok(())
    })
    .get("air_speed", "How fast an object with PlanePhysics flies, in meters per second", |world, entity| {
        Ok(world.get::<PlaneState>(entity).map_or(0.0, |state| state.speed))
    })
    .get("climb", "How fast an object with PlanePhysics gets higher, in meters per second. Below zero when it sinks", |world, entity| {
        Ok(world.get::<PlaneState>(entity).map_or(0.0, |state| state.climb))
    })
    .get("bank", "How far an object with PlanePhysics leans to the right, in degrees", |world, entity| {
        Ok(world.get::<PlaneState>(entity).map_or(0.0, |state| state.bank * DEGREES))
    })
    .get("stalled", "How far the wings of an object with PlanePhysics have lost the air, from 0 to 1. It is too slow, or its nose is too high", |world, entity| {
        Ok(world.get::<PlaneState>(entity).map_or(0.0, |state| state.stalled))
    })
    .method("fly", "throttle, pitch, roll, [yaw], [flaps], [brake]", "Flies an object with PlanePhysics until it is told otherwise. The throttle goes from 0 to 1, pitch from -1, nose down, to 1, nose up, and roll and yaw, the rudder, from -1, left, to 1, right. Flaps go from 0, in, to 1, out. Roll and yaw also steer on the ground, where the brake works", |world, entity, args| {
        let (throttle, pitch, roll) = (args.number(0)?, args.number(1)?, args.number(2)?);
        let yaw = args.maybe_number(3)?.unwrap_or(0.0);
        let flaps = args.maybe_number(4)?.unwrap_or(0.0);
        let brake = args.maybe_flag(5)?.unwrap_or(false);
        let Some(mut controls) = world.get_mut::<PlaneControls>(entity) else {
            return Err("it has no PlanePhysics".into());
        };
        *controls = PlaneControls { throttle, pitch, roll, yaw, flaps, brake };
        Ok(())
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
    .get("playing", "Whether the object's AudioSource makes a sound now", |world, entity| {
        let source = world.get::<AudioSource>(entity);
        Ok(source.is_some_and(|source| !source.paused && !source.finished()))
    })
    .method("tune", "options", "Changes how the object's AudioSource sounds while it plays. `set` would start it from the beginning. Options: `volume`, `pitch`, `pan`, `paused`, and `restart`, which does start it from the beginning", |world, entity, args| {
        let options = args.options(0)?;
        let mut source = world
            .get_mut::<AudioSource>(entity)
            .ok_or("this object has no AudioSource")?;
        source.volume = options.number("volume", source.volume)?;
        source.pitch = options.number("pitch", source.pitch)?;
        source.pan = options.number("pan", source.pan)?;
        source.paused = options.flag("paused", source.paused)?;
        if options.flag("restart", false)? {
            source.restart();
        }
        Ok(())
    })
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

#[cfg(test)]
mod tests {
    use super::*;
    use real_physics::{Collider, RigidBody};
    use real_script::{Script, ScriptFiles, Scripts};

    const AREA: &str = r#"local Area = {}
        function Area:on_leave(other)
            self.entity.name = "called"
            self.entity.name = "left by " .. other.name
        end
        return Area"#;

    /// A script could not even ask for the name of what was destroyed.
    #[test]
    fn only_what_is_still_there_leaves() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(crate::plugin);
        let mut files = app.world.resource_mut::<ScriptFiles>();
        files.set("scripts/area.lua", AREA);
        let mut area = Collider::cuboid(Vec3::splat(4.0));
        area.sensor = true;
        let scripts = Scripts(vec![Script::new("scripts/area.lua")]);
        let area = app
            .world
            .spawn((Name::new("Area"), Transform::default(), area, scripts));
        let area = area.id();
        let ball = |app: &mut App| {
            let shape = (RigidBody::kinematic(), Collider::sphere(0.5));
            let ball = app
                .world
                .spawn((Name::new("Ball"), Transform::default(), shape));
            let ball = ball.id();
            (0..5).for_each(|_| app.tick(1.0 / 60.0));
            ball
        };
        let name = |app: &App| app.world.get::<Name>(area).unwrap().to_string();
        let gone = ball(&mut app);
        app.world.despawn(gone);
        (0..5).for_each(|_| app.tick(1.0 / 60.0));
        assert_eq!(name(&app), "Area");
        let away = ball(&mut app);
        app.world.get_mut::<Transform>(away).unwrap().translation.x = 50.0;
        (0..5).for_each(|_| app.tick(1.0 / 60.0));
        assert_eq!(name(&app), "left by Ball");
    }
}
