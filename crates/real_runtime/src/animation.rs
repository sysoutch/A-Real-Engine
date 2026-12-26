//! Connects animations to scene files, scripts and physics.

use std::collections::VecDeque;

use real_animation::{
    find_clip, Animate, AnimationPlayer, AnimationStates, FinishedAnimations, Over, Playback,
    SpriteAnimation, SpriteMoves, SpritePlayback,
};
use real_engine::prelude::*;
use real_physics::{CharacterState, PhysicsSet, Velocity};
use real_scene::{Hint, Registry};
use real_script::{Data, RunScripts, ScriptApi, ScriptEvent, ScriptEvents};

pub(crate) fn plugin(app: &mut App) {
    app.world
        .resource_mut::<Registry>()
        .register::<AnimationPlayer>("AnimationPlayer")
        .register::<AnimationStates>("AnimationStates")
        .register::<SpriteAnimation>("SpriteAnimation")
        .register::<SpriteMoves>("SpriteMoves")
        .hint("AnimationPlayer.clip", Hint::Animation)
        .hint("AnimationPlayer.speed", Hint::Range(-10.0, 10.0))
        .hint("AnimationPlayer.fade", Hint::Range(0.0, 10.0))
        .hint("AnimationStates.states.*.clips.*.clip", Hint::Animation)
        .hint("AnimationStates.transitions.*.fade", Hint::Range(0.0, 10.0));
    functions(&mut app.world.resource_mut());
    // So that things can ride on what animations move.
    app.world
        .resource_mut::<Schedules>()
        .configure_sets(Stage::PostUpdate, Animate.before(PhysicsSet::Show));
    app.add_systems(Stage::Update, report.before(RunScripts))
        .add_systems(
            Stage::PostUpdate,
            (know_movement, move_sprites).before(Animate),
        );
}

/// Tells the rules of a character how it moves, so that most need no script.
fn know_movement(
    mut characters: Query<(Entity, &mut Playback), With<AnimationStates>>,
    parents: Query<&ChildOf>,
    bodies: Query<(&Velocity, Option<&CharacterState>)>,
) {
    for (entity, mut playback) in &mut characters {
        let above = std::iter::once(entity).chain(parents.iter_ancestors(entity));
        let mut bodies = above.filter_map(|entity| bodies.get(entity).ok());
        let Some((velocity, character)) = bodies.next() else {
            continue;
        };
        // What is left after running into a wall.
        // Whoever stands on something that moves does not walk.
        let moved = character.map_or(velocity.linear, |state| {
            state.velocity - state.ground_velocity
        });
        playback.set("speed", moved.x.hypot(moved.z));
        playback.set("rise", moved.y);
        if let Some(character) = character {
            playback.set("grounded", character.grounded as u32 as f32);
        }
    }
}

/// How a sprite with [`SpriteMoves`] moved.
#[derive(Component, Debug)]
struct Going {
    place: Vec3,
    /// In meters per second, over the last few frames.
    speed: Vec3,
}

/// A sprite whose pictures follow how it moves.
type Moving = (
    Entity,
    &'static SpriteMoves,
    &'static mut SpriteAnimation,
    &'static mut SpritePlayback,
    &'static mut Sprite,
    Option<&'static mut Going>,
    Has<Standing>,
);

/// Shows sprites as they move, wherever that comes from: physics, a script that sets
/// the place, or finding a way.
fn move_sprites(
    mut commands: Commands,
    time: Res<Time>,
    mut sprites: Query<Moving>,
    places: Query<&GlobalTransform>,
    parents: Query<&ChildOf>,
    characters: Query<&CharacterState>,
    cameras: Query<(&Camera, &GlobalTransform)>,
) {
    /// Physics moves things in steps, so some frames have none.
    const CALM: f32 = 0.06;
    /// Faster than this, it was put somewhere else.
    const JUMPED: f32 = 60.0;
    let delta = time.delta;
    if delta <= 0.0 {
        return;
    }
    // Right and ahead for who looks at sprites that stand in a 3D world, on the ground.
    let first = cameras.iter().min_by_key(|(camera, _)| camera.order);
    let (right, ahead) = first.map_or((Vec3::X, Vec3::NEG_Z), |(_, eye)| {
        let right = eye.0.x_axis.truncate().with_y(0.0).normalize_or(Vec3::X);
        (right, Vec3::Y.cross(right))
    });
    for (entity, moves, mut animation, mut playback, mut sprite, going, stands) in &mut sprites {
        let Ok(place) = places.get(entity) else {
            continue;
        };
        let place = place.translation();
        let Some(mut going) = going else {
            let speed = Vec3::ZERO;
            commands.entity(entity).insert(Going { place, speed });
            continue;
        };
        let mut speed = (place - going.place) / delta;
        if speed.length() > JUMPED {
            speed = Vec3::ZERO;
        }
        going.place = place;
        let part = 1.0 - (-delta / CALM).exp();
        going.speed = going.speed.lerp(speed, part);

        let mut above = std::iter::once(entity).chain(parents.iter_ancestors(entity));
        let character = above.find_map(|above| characters.get(above).ok());
        // Whoever stands on something that moves does not walk.
        let own = character.map(|state| state.velocity - state.ground_velocity);
        let speed = match (own.unwrap_or(going.speed), stands) {
            (speed, true) => Vec2::new(speed.dot(right), speed.dot(ahead)),
            (speed, false) if own.is_some() => Vec2::new(speed.x, 0.0),
            (speed, false) => speed.truncate(),
        };
        let flies = character.is_some_and(|state| !state.grounded);
        let moving = speed.length() > moves.from;
        let wanted = match flies && !moves.jumps.is_empty() {
            true => &moves.jumps,
            false if moving => &moves.moves,
            false => &moves.stands,
        };
        let way = if moving { speed } else { Vec2::ZERO };
        if let Some(mirrored) = animation.go_toward(wanted, way, &mut playback) {
            if sprite.flip_x != mirrored {
                sprite.flip_x = mirrored;
            }
        }
    }
}

/// Tells the object and all it belongs to.
fn report(
    finished: Res<FinishedAnimations>,
    parents: Query<&ChildOf>,
    mut events: ResMut<ScriptEvents>,
) {
    for (entity, name) in &finished.0 {
        for target in std::iter::once(*entity).chain(parents.iter_ancestors(*entity)) {
            events.0.push(ScriptEvent {
                target,
                name: "on_animation_end",
                arguments: vec![Data::Text(name.clone())],
            });
        }
    }
}

enum Animated {
    Model(Entity),
    Sprite(Entity),
}

/// The object itself, or the closest one below it that has animations.
fn animated(world: &World, entity: Entity) -> Option<Animated> {
    let mut open = VecDeque::from([entity]);
    while let Some(entity) = open.pop_front() {
        if world.get::<AnimationPlayer>(entity).is_some() {
            return Some(Animated::Model(entity));
        }
        if world.get::<SpriteAnimation>(entity).is_some() {
            return Some(Animated::Sprite(entity));
        }
        open.extend(world.get::<Children>(entity).into_iter().flatten());
    }
    None
}

const NOTHING: &str = "this object has no AnimationPlayer or SpriteAnimation";
const NO_MODEL: &str = "this object has no AnimationPlayer";

fn model(world: &World, entity: Entity) -> Result<Entity, String> {
    match animated(world, entity) {
        Some(Animated::Model(entity)) => Ok(entity),
        _ => Err(NO_MODEL.into()),
    }
}

fn playback(world: &mut World, entity: Entity) -> Result<Mut<'_, Playback>, String> {
    let entity = model(world, entity)?;
    world.get_mut(entity).ok_or_else(|| NO_MODEL.into())
}

fn check_clip(world: &World, entity: Entity, name: &str) -> Result<(), String> {
    let model = &world.get::<AnimationPlayer>(entity).ok_or(NO_MODEL)?.model;
    match find_clip(world.resource(), model, name) {
        Some(_) => Ok(()),
        None => Err(format!("there is no animation named `{name}`")),
    }
}

fn names(world: &World, entity: Entity) -> Vec<String> {
    match animated(world, entity) {
        Some(Animated::Model(entity)) => {
            let model = world.get::<AnimationPlayer>(entity);
            let start = format!("{}#", model.map_or("", |player| &player.model));
            let clips = world.resource::<Assets<AnimationClip>>();
            let names = clips.names().into_iter();
            let own = names.filter_map(|name| name.strip_prefix(&start));
            own.map(String::from).collect()
        }
        Some(Animated::Sprite(entity)) => {
            let sprite = world.get::<SpriteAnimation>(entity);
            let clips = sprite.into_iter().flat_map(|sprite| &sprite.clips);
            clips.map(|clip| clip.name.clone()).collect()
        }
        None => Vec::new(),
    }
}

fn functions(api: &mut ScriptApi) {
    api.method(
        "play",
        "animation, [options]",
        "Changes to an animation of the object or of what belongs to it. Does nothing if it is playing already. Options: `fade` in seconds, `speed`, `loop` and `restart`",
        |world, entity, args| {
            let name = args.text(0)?;
            let options = args.options(1)?;
            let restart = options.flag("restart", false)?;
            match animated(world, entity).ok_or(NOTHING)? {
                Animated::Model(entity) => {
                    let states = world.get::<AnimationStates>(entity);
                    if states.is_some_and(|states| !states.states.is_empty()) {
                        if states.and_then(|states| states.find(name)).is_none() {
                            return Err(format!("AnimationStates has no state named `{name}`"));
                        }
                        let mut playback = world.get_mut::<Playback>(entity).ok_or(NO_MODEL)?;
                        if restart || playback.current() != Some(name) {
                            playback.go_to(name);
                        }
                        return Ok(());
                    }
                    check_clip(world, entity, name)?;
                    let mut player = world.get_mut::<AnimationPlayer>(entity).ok_or(NO_MODEL)?;
                    player.fade = options.number("fade", player.fade)?;
                    player.speed = options.number("speed", 1.0)?;
                    player.looping = options.flag("loop", true)?;
                    // Once an animation is over, playing it again starts it again.
                    let ended = !player.looping && player.clip == name;
                    player.clip = name.into();
                    let mut playback = world.get_mut::<Playback>(entity).ok_or(NO_MODEL)?;
                    if restart || (ended && playback.is_finished()) {
                        playback.restart();
                    }
                }
                Animated::Sprite(entity) => {
                    let mut sprite = world.get_mut::<SpriteAnimation>(entity).ok_or(NOTHING)?;
                    let again = sprite.current().is_some_and(|clip| clip.name == name);
                    if !sprite.clips.iter().any(|clip| clip.name == name) {
                        return Err(format!("SpriteAnimation has nothing named `{name}`"));
                    }
                    sprite.clip = name.into();
                    sprite.speed = options.number("speed", sprite.speed)?;
                    let mut playback = world.get_mut::<SpritePlayback>(entity).ok_or(NOTHING)?;
                    if restart || (again && playback.is_finished()) {
                        playback.restart();
                    }
                }
            }
            Ok(())
        },
    )
    .method(
        "play_toward",
        "animation, x, y, [options]",
        "Changes to the pictures of an animation that look to where the object goes, for sprites made with 4 or 8 sides: `play_toward(\"run\", 1, 0)` plays \"run right\". With 0, 0 it keeps looking to the same side. The name of a sprite without animations is \"\". Options: `speed`",
        |world, entity, args| {
            let name = args.text(0)?;
            let direction = Vec2::new(args.number(1)?, args.number(2)?);
            let options = args.options(3)?;
            let Some(Animated::Sprite(entity)) = animated(world, entity) else {
                return Err("this object has no SpriteAnimation".into());
            };
            let mut sprite = world.get_mut::<SpriteAnimation>(entity).ok_or(NOTHING)?;
            let wanted = sprite.toward(name, direction).map(|clip| clip.name.clone());
            let wanted = wanted.ok_or_else(|| {
                format!("SpriteAnimation has nothing named `{name}`, `{name} right` and so on")
            })?;
            let speed = options.number("speed", sprite.speed)?;
            if sprite.speed != speed {
                sprite.speed = speed;
            }
            let current = sprite.current().map(|clip| clip.name.clone());
            let current = current.unwrap_or_default();
            if current == wanted {
                return Ok(());
            }
            // Another side of the same steps goes on with them.
            let goes_on = SpriteAnimation::is_side_of(&current, name);
            sprite.clip.clone_from(&wanted);
            let mut playback = world.get_mut::<SpritePlayback>(entity).ok_or(NOTHING)?;
            if goes_on {
                playback.go_on_as(&wanted);
            }
            Ok(())
        },
    )
    .method(
        "play_over",
        "animation, [options]",
        "Plays an animation on top of the current one, such as waving while walking. Options: `part` (only move this part of the model and what hangs on it), `fade`, `speed` and `loop`",
        |world, entity, args| {
            let name = args.text(0)?;
            let options = args.options(1)?;
            let usual = Over::new(name);
            let over = Over {
                part: options.text("part")?.map(String::from),
                fade: options.number("fade", usual.fade)?,
                speed: options.number("speed", usual.speed)?,
                looping: options.flag("loop", usual.looping)?,
                ..usual
            };
            let entity = model(world, entity)?;
            check_clip(world, entity, name)?;
            playback(world, entity)?.play_over(over);
            Ok(())
        },
    )
    .method("stop_over", "", "Ends what `play_over` started", |world, entity, _| {
        playback(world, entity)?.stop_over();
        Ok(())
    })
    .method(
        "animate",
        "value, number",
        "Sets a value that the rules in AnimationStates ask about. `speed`, `rise` and `grounded` are set by the engine if the object moves with physics",
        |world, entity, args| {
            let name = args.text(0)?;
            let value = match args.get(1) {
                Data::Bool(on) => *on as u32 as f32,
                _ => args.number(1)?,
            };
            playback(world, entity)?.set(name, value);
            Ok(())
        },
    )
    .method(
        "trigger",
        "value",
        "Sets off the rules in AnimationStates that wait for this trigger, for one frame",
        |world, entity, args| {
            let name = args.text(0)?;
            playback(world, entity)?.trigger(name);
            Ok(())
        },
    )
    .get("animation", "The name of the animation or state that is shown, or nil", |world, entity| {
        Ok(match animated(world, entity) {
            Some(Animated::Model(entity)) => world
                .get::<Playback>(entity)
                .and_then(|playback| playback.current().map(String::from)),
            Some(Animated::Sprite(entity)) => world
                .get::<SpriteAnimation>(entity)
                .and_then(|sprite| sprite.current().map(|clip| clip.name.clone())),
            None => None,
        })
    })
    .get("animations", "A list of the names that `play` knows", |world, entity| {
        Ok(names(world, entity))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERO: &[u8] = include_bytes!("../../../games/coin_rush/models/hero.glb");

    #[test]
    fn scripts_play_the_animations_of_models() {
        real_engine::show_log();
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        let script = r#"local Test = {}
            function Test:start()
                assert(#self.entity.animations == 11)
                assert(not pcall(function() self.entity:play("Fly") end))
                self.entity:play("Jump", { loop = false, fade = 0 })
            end
            function Test:on_animation_end(name)
                self.entity.name = name .. " " .. self.entity.animation
                self.entity:play("Walk")
            end
            return Test"#;
        let scene = r#"(version: 1, entities: [(
            name: Some("Hero"), prefab: Some("models/hero.glb"),
            components: {"Scripts": [(file: "test.lua")]},
        )])"#;
        let files = [
            ("project.ron", b"(main_scene: \"a.scene.ron\")".as_slice()),
            ("models/hero.glb", HERO),
            ("a.scene.ron", scene.as_bytes()),
            ("test.lua", script.as_bytes()),
        ];
        let files = files.map(|(name, bytes)| (name.to_string(), bytes.to_vec()));
        crate::add_files(&mut app, files.into()).unwrap();
        let hero = |app: &mut App| {
            let mut heroes = app.world.query::<(&Name, &Playback)>();
            let (name, playback) = heroes.single(&app.world).unwrap();
            (name.to_string(), playback.current().map(String::from))
        };
        app.tick(0.1);
        app.tick(0.1);
        assert_eq!(hero(&mut app), ("Hero".into(), Some("Jump".into())));
        let mut knees = app.world.query::<(&Name, &Transform)>();
        let mut knees = knees.iter(&app.world);
        let knee = knees
            .find(|(name, _)| name.as_str() == "Foot left")
            .unwrap();
        // The hero looks along -Z, so the shin goes back, towards +Z.
        let shin = knee.1.rotation * Vec3::NEG_Y;
        assert!(shin.z > 0.3, "{:?}", knee.1);
        for _ in 0..5 {
            app.tick(0.1);
        }
        assert_eq!(hero(&mut app), ("Jump Jump".into(), Some("Walk".into())));
    }

    #[test]
    fn sprites_show_how_they_move() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        let script = r#"local Test = {}
            function Test:update(dt)
                self.time = (self.time or 0) + dt
                local way = self.time < 0.5 and vec(0, 0, 0) or self.time < 1 and vec(-3, 0, 0) or vec(0, 0, 0)
                self.entity.position = self.entity.position + way * dt
            end
            return Test"#;
        let clip = |name: &str| format!("(name: {name:?}, count: 2)");
        let figure = |clips: String| {
            format!(
                r#"(name: Some("Figure"), components: {{ "Scripts": [(file: "test.lua")], "Sprite": (),
                "SpriteMoves": (), "SpriteAnimation": (columns: 4, clips: [{clips}]) }})"#
            )
        };
        let sided = ["idle left", "idle right", "run left", "run right"].map(clip);
        let scene = format!(
            "(version: 1, entities: [{}, {}])",
            figure([clip("idle"), clip("run")].join(", ")),
            figure(sided.join(", "))
        );
        let files = [
            ("project.ron", "(main_scene: \"a.scene.ron\")"),
            ("a.scene.ron", &scene),
            ("test.lua", script),
        ];
        let files = files.map(|(name, text)| (name.to_string(), text.as_bytes().to_vec()));
        crate::add_files(&mut app, files.into()).unwrap();
        let shown = |app: &mut App, seconds: f32| {
            for _ in 0..(seconds * 60.0) as u32 {
                app.tick(1.0 / 60.0);
            }
            let mut all = app.world.query::<(&SpriteAnimation, &Sprite)>();
            let mut all: Vec<_> = all
                .iter(&app.world)
                .map(|(animation, sprite)| (animation.clip.clone(), sprite.flip_x))
                .collect();
            all.sort();
            all
        };
        let is = |clip: &str, mirrored| (clip.to_string(), mirrored);
        assert_eq!(shown(&mut app, 0.3)[0], is("idle", false));
        assert_eq!(
            shown(&mut app, 0.5),
            [is("run", true), is("run left", false)]
        );
        // Nobody turns around when they stop.
        assert_eq!(
            shown(&mut app, 0.8),
            [is("idle", true), is("idle left", false)]
        );
    }

    #[test]
    fn scripts_turn_sprites_to_where_they_go() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        let script = r#"local Test = {}
            function Test:start()
                self.entity:play_toward("run", 0, 1)
                assert(self.entity.animation == "run up")
                assert(not pcall(function() self.entity:play_toward("fly", 1, 0) end))
            end
            function Test:update()
                if self.time and self.time > 0.35 then self.entity:play_toward("run", 5, 1) end
                self.time = (self.time or 0) + 0.1
            end
            return Test"#;
        let scene = r#"(version: 1, entities: [(components: {
            "Scripts": [(file: "test.lua")], "Sprite": (),
            "SpriteAnimation": (columns: 8, rows: 2, clips: [
                (name: "run up", first: 0, count: 8), (name: "run right", first: 8, count: 8)])},
        )])"#;
        let files = [
            ("project.ron", "(main_scene: \"a.scene.ron\")"),
            ("a.scene.ron", scene),
            ("test.lua", script),
        ];
        let files = files.map(|(name, text)| (name.to_string(), text.as_bytes().to_vec()));
        crate::add_files(&mut app, files.into()).unwrap();
        let shown = |app: &mut App| {
            let mut sprites = app.world.query::<(&SpriteAnimation, &Sprite)>();
            let (animation, sprite) = sprites.single(&app.world).unwrap();
            let corner = sprite.region * 8.0;
            (
                animation.current().unwrap().name.clone(),
                corner.x.round(),
                sprite.region.y,
            )
        };
        for _ in 0..4 {
            app.tick(0.1);
        }
        let (clip, before, row) = shown(&mut app);
        assert_eq!((clip.as_str(), row), ("run up", 0.0));
        assert!(before > 1.0);
        app.tick(0.1);
        app.tick(0.1);
        let (clip, after, row) = shown(&mut app);
        assert_eq!((clip.as_str(), row), ("run right", 0.5));
        assert!(after >= before, "the steps go on: {before} {after}");
    }

    /// The example in the guide does what it says.
    #[test]
    fn the_script_of_the_guide_runs_to_all_sides() {
        real_engine::show_log();
        let guide = include_str!("../../../docs/2d.md").replace("\r\n", "\n");
        let scripts = guide.split("```lua\n").skip(1);
        let mut scripts = scripts.filter_map(|part| part.split("```").next());
        let script = scripts.find(|script| script.contains("play_toward"));
        let script = script.unwrap();
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        let clips = ["idle", "run"].map(|name| {
            ["down", "right", "up", "left"].map(|way| format!("(name: \"{name} {way}\"),"))
        });
        let scene = format!(
            r#"(version: 1, entities: [(components: {{ "Scripts": [(file: "hero.lua")],
            "Sprite": (), "SpriteAnimation": (columns: 4, clips: [{}]) }})])"#,
            clips.as_flattened().concat()
        );
        let files = [
            ("project.ron", "(main_scene: \"a.scene.ron\")"),
            ("a.scene.ron", &scene),
            ("hero.lua", script),
        ];
        let files = files.map(|(name, text)| (name.to_string(), text.as_bytes().to_vec()));
        crate::add_files(&mut app, files.into()).unwrap();
        let mut play = |key: KeyCode, down: bool| {
            app.world.resource_mut::<Input>().set_key(key, down);
            app.tick(0.1);
            app.tick(0.1);
            let mut heroes = app.world.query::<(&SpriteAnimation, &Transform)>();
            let (sprite, place) = heroes.single(&app.world).unwrap();
            (sprite.clip.clone(), place.translation)
        };
        let (clip, place) = play(KeyCode::KeyD, true);
        assert_eq!(clip, "run right");
        assert!(place.x > 0.3, "{place}");
        assert_eq!(play(KeyCode::KeyD, false).0, "idle right");
        assert_eq!(play(KeyCode::KeyW, true).0, "run up");
    }

    /// Something solid that an animation moves takes along what is on it.
    #[test]
    fn animations_carry() {
        use real_engine::animation::{Interpolation, Keys, Track};
        use real_physics::{CharacterController, Collider};

        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(crate::plugin);
        let values = [0.0, 6.0, 0.0].map(|x| Vec4::new(x, 0.0, 0.0, 0.0));
        let clip = AnimationClip::new(vec![Track {
            node: "Lift".into(),
            translation: Keys::new(vec![0.0, 3.0, 6.0], values.into(), Interpolation::Linear),
            ..Default::default()
        }]);
        let mut clips = app.world.resource_mut::<Assets<AnimationClip>>();
        clips.add_named("lift.glb#Go", clip);
        let player = AnimationPlayer {
            clip: "Go".into(),
            model: "lift.glb".into(),
            ..Default::default()
        };
        let root = app.world.spawn(player).id();
        let floor = Collider::cuboid(Vec3::new(4.0, 1.0, 4.0));
        let lift = (Name::new("Lift"), floor, ChildOf(root));
        let lift = app.world.spawn(lift).id();
        let rider = app.world.spawn((
            Transform::from_xyz(0.0, 1.42, 0.0),
            CharacterController::default(),
            Collider::capsule(0.3, 1.8),
        ));
        let rider = rider.id();
        let mut far = 0.0_f32;
        for frame in 0..500 {
            app.tick(1.0 / 77.0);
            let place = |entity| app.world.get::<GlobalTransform>(entity).unwrap();
            let apart = place(rider).translation() - place(lift).translation();
            // The first steps only find out that it moves.
            if frame > 5 {
                far = far.max(apart.distance(Vec3::Y * 1.42));
            }
        }
        assert!(far < 0.1, "{far} away");
    }
}
