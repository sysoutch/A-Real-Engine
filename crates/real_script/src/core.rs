//! Functions for scripts that only need the engine itself.

use real_engine::glam::EulerRot;
use real_engine::names::{key, mouse, pad, pad_axis};
use real_engine::prelude::*;
use real_scene::{Loading, Prefabs, Registry, SceneEntity, Scenes};

use crate::api::ScriptApi;
use crate::component;
use crate::data::{map, Args, Data};
use crate::saves::Saves;

/// Objects to remove, and the scene to show, once all scripts have run. Until
/// then other scripts can still use them.
#[derive(Resource, Default)]
pub(crate) struct Later {
    remove: Vec<Entity>,
    scene: Option<String>,
}

pub(crate) fn finish(world: &mut World) {
    let later = std::mem::take(&mut *world.resource_mut::<Later>());
    for entity in later.remove {
        // It may be gone already, together with its parent.
        world.try_despawn(entity).ok();
    }
    if let Some(name) = later.scene {
        if let Err(error) = real_scene::change_when_ready(world, &name) {
            log::error!("could not show the scene: {error}");
        }
    }
}

/// Where an object is, from its own transform and those above it. Unlike
/// `GlobalTransform`, this is never out of date.
pub fn world_matrix(world: &World, entity: Entity) -> Mat4 {
    let mut matrix = Mat4::IDENTITY;
    let mut current = Some(entity);
    while let Some(entity) = current {
        if let Some(transform) = world.get::<Transform>(entity) {
            matrix = transform.matrix() * matrix;
        }
        current = world.get::<ChildOf>(entity).map(ChildOf::parent);
    }
    matrix
}

fn parent_matrix(world: &World, entity: Entity) -> Mat4 {
    let parent = world.get::<ChildOf>(entity).map(ChildOf::parent);
    parent.map_or(Mat4::IDENTITY, |parent| world_matrix(world, parent))
}

/// The camera that draws the game world, not one on top of it.
fn main_camera(world: &mut World) -> Option<(Entity, Camera)> {
    world
        .query::<(Entity, &Camera)>()
        .iter(world)
        .min_by_key(|(_, camera)| camera.order)
        .map(|(entity, camera)| (entity, *camera))
}

/// Whether the game is seen by a 2D camera.
pub fn is_two_d(world: &mut World) -> bool {
    main_camera(world)
        .is_some_and(|(_, camera)| matches!(camera.projection, Projection::Orthographic { .. }))
}

/// Start and direction of a ray from the camera through a point on screen.
pub fn camera_ray(world: &mut World, point: Vec2) -> Option<(Vec3, Vec3)> {
    let (entity, camera) = main_camera(world)?;
    let window = world.resource::<WindowState>();
    let size = Vec2::new(window.width as f32, window.height as f32).max(Vec2::ONE);
    let camera = camera.in_window(world, (window.width, window.height));
    let view = world_matrix(world, entity);
    let matrix = view * camera.matrix(size.x / size.y).inverse();
    let at = Vec2::new(point.x / size.x * 2.0 - 1.0, 1.0 - point.y / size.y * 2.0);
    let (a, b) = (
        matrix.project_point3(at.extend(0.25)),
        matrix.project_point3(at.extend(0.75)),
    );
    // Which one is nearer depends on how depth is stored.
    let forward = view.transform_vector3(Vec3::NEG_Z);
    let direction = (b - a).normalize_or_zero();
    let direction = direction * direction.dot(forward).signum();
    let start = match camera.projection {
        Projection::Perspective { .. } => view.w_axis.truncate(),
        Projection::Orthographic { .. } => a,
    };
    Some((start, direction))
}

fn transform(world: &mut World, entity: Entity) -> Result<Mut<'_, Transform>, String> {
    if world.get::<Transform>(entity).is_none() {
        world.entity_mut(entity).insert(Transform::default());
    }
    world
        .get_mut::<Transform>(entity)
        .ok_or_else(|| "this object has no place in the world".into())
}

fn read(world: &World, entity: Entity) -> Transform {
    world.get::<Transform>(entity).copied().unwrap_or_default()
}

/// As the rotation of objects: around Z first, then X, then Y.
pub fn from_degrees(degrees: Vec3) -> Quat {
    let angles = degrees * std::f32::consts::PI / 180.0;
    Quat::from_euler(EulerRot::YXZ, angles.y, angles.x, angles.z)
}

fn to_degrees(rotation: Quat) -> Vec3 {
    let (y, x, z) = rotation.to_euler(EulerRot::YXZ);
    Vec3::new(x, y, z) * 180.0 / std::f32::consts::PI
}

fn set_parent(world: &mut World, entity: Entity, parent: Option<Entity>) -> Result<(), String> {
    let mut above = parent;
    while let Some(other) = above {
        if other == entity {
            return Err("an object cannot be inside itself".into());
        }
        above = world.get::<ChildOf>(other).map(ChildOf::parent);
    }
    match parent {
        Some(parent) => world.entity_mut(entity).insert(ChildOf(parent)),
        None => world.entity_mut(entity).remove::<ChildOf>(),
    };
    real_scene::show_active(world, entity);
    Ok(())
}

fn spawn(world: &mut World, args: Args) -> Result<Entity, String> {
    let entity = match args.get(0) {
        Data::Text(name) => {
            let names = world.resource::<Prefabs>().0.keys();
            let name = real_scene::match_name(names.map(String::as_str), name)
                .ok_or_else(|| format!("there is no prefab named `{name}`"))?
                .to_string();
            let description = SceneEntity {
                prefab: Some(name),
                ..Default::default()
            };
            let entity =
                real_scene::spawn_one(world, &description).map_err(|error| error.to_string())?;
            transform(world, entity)?;
            entity
        }
        Data::Map(parts) => {
            let entity = world.spawn(Transform::default()).id();
            for (name, value) in parts {
                let result = match (name.as_str(), value) {
                    ("name", Data::Text(name)) => {
                        world.entity_mut(entity).insert(Name::new(name.clone()));
                        Ok(())
                    }
                    ("name", _) => Err("`name` should be text".into()),
                    (name, value) => component::set(world, entity, name, value),
                };
                if let Err(error) = result {
                    world.despawn(entity);
                    return Err(error);
                }
            }
            entity
        }
        other => {
            return Err(format!(
                "argument 1 should be the name of a prefab or a table of components, not {}",
                other.kind()
            ))
        }
    };
    if let Some(position) = args.maybe_vector(1)? {
        transform(world, entity)?.translation = position;
    }
    if let Some(rotation) = args.maybe_vector(2)? {
        transform(world, entity)?.rotation = from_degrees(rotation);
    }
    Ok(entity)
}

/// The whole name of a scene, from the part that people see.
fn scene_named(world: &World, wanted: &str) -> Result<String, String> {
    let known = world.resource::<Scenes>().all.keys();
    real_scene::match_name(known.map(String::as_str), wanted)
        .map(String::from)
        .ok_or_else(|| format!("there is no scene named `{wanted}`"))
}

fn named(world: &mut World, name: &str) -> Vec<Entity> {
    world
        .query::<(Entity, &Name)>()
        .iter(world)
        .filter(|(_, other)| other.as_str() == name)
        .map(|(entity, _)| entity)
        .collect()
}

/// The key that scripts know by this name, such as `w`, `space` or `left`.
pub fn key_named(name: &str) -> Result<KeyCode, String> {
    key(name)
}

pub(crate) fn register(api: &mut ScriptApi) {
    input(api);
    game(api);
    objects(api);
}

fn input(api: &mut ScriptApi) {
    api.function("input.key", "name", "Whether a key is held down, such as `\"a\"`, `\"space\"` or `\"left\"`", |world, args| {
        Ok(world.resource::<Input>().key(key(args.text(0)?)?))
    })
    .function("input.key_pressed", "name", "Whether a key was just pressed", |world, args| {
        Ok(world.resource::<Input>().key_pressed(key(args.text(0)?)?))
    })
    .function("input.key_released", "name", "Whether a key was just let go", |world, args| {
        Ok(world.resource::<Input>().key_released(key(args.text(0)?)?))
    })
    .function("input.mouse", "button", "Whether a mouse button is held down: `\"left\"`, `\"right\"` or `\"middle\"`", |world, args| {
        Ok(world.resource::<Input>().mouse(mouse(args.text(0)?)?))
    })
    .function("input.mouse_pressed", "button", "Whether a mouse button was just pressed", |world, args| {
        Ok(world.resource::<Input>().mouse_pressed(mouse(args.text(0)?)?))
    })
    .function("input.mouse_released", "button", "Whether a mouse button was just let go", |world, args| {
        Ok(world.resource::<Input>().mouse_released(mouse(args.text(0)?)?))
    })
    .function("input.pad", "button", "Whether a gamepad button is held down, such as `\"a\"`, `\"start\"` or `\"left trigger\"`", |world, args| {
        Ok(world.resource::<Input>().pad(pad(args.text(0)?)?))
    })
    .function("input.pad_pressed", "button", "Whether a gamepad button was just pressed", |world, args| {
        Ok(world.resource::<Input>().pad_pressed(pad(args.text(0)?)?))
    })
    .function("input.pad_axis", "axis", "A gamepad stick from -1 to 1: `\"left x\"`, `\"left y\"`, `\"right x\"` or `\"right y\"`", |world, args| {
        Ok(world.resource::<Input>().pad_axis(pad_axis(args.text(0)?)?))
    })
    .function("input.touch", "", "Whether the player uses fingers: on a phone or tablet, or after touching the screen. For hints that name the right controls", |world, _| {
        let input = world.resource::<Input>();
        Ok(input.touch || input.touch_device)
    })
    .function("input.axis", "negative, positive", "-1, 0 or 1 from two keys", |world, args| {
        let (negative, positive) = (key(args.text(0)?)?, key(args.text(1)?)?);
        Ok(world.resource::<Input>().key_axis(negative, positive))
    })
    .function("input.direction", "", "Where the player wants to go, from WASD, the arrow keys or the left stick. X is right, Y is up, and the length is at most 1", |world, _| {
        let input = world.resource::<Input>();
        let both = |a, b, c, d, axis| {
            input.key_axis(a, b) + input.key_axis(c, d) + input.pad_axis(axis)
        };
        use KeyCode::*;
        Ok(Vec3::new(
            both(KeyA, KeyD, ArrowLeft, ArrowRight, GamepadAxis::LeftStickX),
            both(KeyS, KeyW, ArrowDown, ArrowUp, GamepadAxis::LeftStickY),
            0.0,
        )
        .clamp_length_max(1.0))
    })
    .function("input.cursor", "", "The mouse position in pixels from the top left", |world, _| {
        Ok(world.resource::<Input>().cursor.extend(0.0))
    })
    .function("input.mouse_moved", "", "How far the mouse moved since the last frame", |world, _| {
        Ok(world.resource::<Input>().mouse_delta.extend(0.0))
    })
    .function("input.dragged", "", "How far a finger was dragged over the game since the last frame, for looking around. The picture counts as 720 high, or as 720 wide if it is higher than wide. Fingers on a button do not count", |world, _| {
        let window = world.resource::<WindowState>();
        let scale = 720.0 / window.width.min(window.height).max(1) as f32;
        Ok((world.resource::<Input>().dragged() * scale).extend(0.0))
    })
    .function("input.scroll", "", "How far the mouse wheel turned since the last frame", |world, _| {
        Ok(world.resource::<Input>().scroll.y)
    })
    .function("input.lock_mouse", "locked", "Hides the mouse and keeps it in the window, for looking around", |world, args| {
        // There is no mouse to catch while the player uses fingers.
        let input = world.resource::<Input>();
        let fingers = input.touch || input.touch_device;
        world.resource_mut::<WindowState>().cursor_locked = args.flag(0)? && !fingers;
        Ok(())
    })
    .function("input.mouse_locked", "", "Whether the game holds the mouse now. In a browser Escape takes it away without a key press, and so does another window: a good moment for a pause menu", |world, _| {
        Ok(world.resource::<WindowState>().cursor_held)
    })
    .function("input.fix_mouse_jumps", "on", "Whether false jumps of the mouse are left out, which browsers report now and then. The project's settings say how a game starts: on, unless changed. For a setting in the game's menu", |world, args| {
        world.resource_mut::<Input>().fix_mouse_jumps = args.flag(0)?;
        Ok(())
    })
    .function("display.full_screen", "", "Whether the game fills the whole screen now. The player can change that too, with F11, Alt+Enter or in a browser with Escape", |world, _| {
        Ok(world.resource::<WindowState>().fullscreen)
    })
    .function("display.set_full_screen", "on", "Shows the game on the whole screen, or in its window again, for example from a settings menu. Browsers allow it only right after a click or a key", |world, args| {
        world.resource_mut::<WindowState>().fullscreen = args.flag(0)?;
        Ok(())
    })
    .function("camera.ray", "[pixels]", "What the camera sees at a place on screen, or under the mouse: a table with `origin` and `direction`", |world, args| {
        let point = match args.maybe_vector(0)? {
            Some(point) => point.truncate(),
            None => world.resource::<Input>().cursor,
        };
        Ok(camera_ray(world, point).map(|(origin, direction)| {
            map([("origin", origin.into()), ("direction", direction.into())])
        }))
    })
    .function("camera.pixels", "", "How many pixels wide and high the picture is, as X and Y. For places such as `input.cursor`", |world, _| {
        let window = world.resource::<WindowState>();
        Ok(Vec3::new(window.width as f32, window.height as f32, 0.0))
    })
    .function("camera.mouse", "", "Where the mouse is in a 2D world", |world, _| {
        let point = world.resource::<Input>().cursor;
        Ok(camera_ray(world, point)
            .filter(|(_, direction)| direction.z.abs() > 1e-6)
            .map(|(origin, direction)| origin - direction * (origin.z / direction.z)))
    });
}

/// The whole name of a scene, prefab, model or image.
fn file(world: &World, wanted: &str) -> Result<String, String> {
    let scenes = world.resource::<Scenes>().all.keys();
    let prefabs = world.resource::<Prefabs>().0.keys();
    let images = world.resource::<Assets<Image>>().names().into_iter();
    let known: Vec<&str> = scenes
        .chain(prefabs)
        .map(String::as_str)
        .chain(images)
        .collect();
    let name = real_scene::match_name(known.iter().copied(), wanted);
    name.map(String::from)
        .ok_or_else(|| format!("there is no scene, prefab, model or image named `{wanted}`"))
}

fn quality_part(name: &str) -> Result<QualityPart, String> {
    QualityPart::from_name(&name.trim().to_lowercase()).ok_or_else(|| {
        let names = QualityPart::ALL.map(QualityPart::name).join(", ");
        format!("the picture has no part `{name}`, only {names}")
    })
}

fn game(api: &mut ScriptApi) {
    api.function("sky.set", "name", "Gives the game a ready-made sky and turns its sun to suit: Clear, Fair, Overcast, Storm, Golden hour, Sunset, Night, Aurora or Candy", |world, args| {
        let name = args.text(0)?;
        let sky = SkyPreset::from_name(name).ok_or_else(|| {
            let names = SkyPreset::ALL.map(SkyPreset::name).join(", ");
            format!("there is no sky {name}, only {names}")
        })?;
        // A time of the day would paint over it at once.
        let mut suns = world.query_filtered::<Entity, With<DirectionalLight>>();
        let suns: Vec<Entity> = suns.iter(world).collect();
        world.resource_scope(|world, registry: Mut<Registry>| {
            for sun in suns {
                registry.remove(world, sun, "DayCycle");
            }
        });
        sky.apply(world);
        Ok(())
    })
    .function("water.height", "place", "How high the surface of the water at a place is right now, with its waves, or nil where there is no water. For boats and swimmers", |world, args| {
        let place = args.vector(0)?;
        Ok(real_engine::render::water_height(world, place))
    })
    .function("save.write", "name, value", "Keeps a value for the next time the game is played: a number, text, true or false, a vector or a table of them. nil forgets it. The name is made of letters, digits, - and _", |world, args| {
        world.resource_mut::<Saves>().write(args.text(0)?, args.get(1))
    })
    .function("save.read", "name", "What save.write kept under this name, or nil", |world, args| {
        world.resource_mut::<Saves>().read(args.text(0)?)
    })
    .function("time.delta", "", "Seconds since the last frame", |world, _| {
        Ok(world.resource::<Time>().delta)
    })
    .function("time.now", "", "Seconds since the game started", |world, _| {
        Ok(world.resource::<Time>().elapsed)
    })
    .function("time.set_speed", "speed", "1 is normal, 0.5 is slow motion, 0 stops everything", |world, args| {
        world.resource_mut::<Time>().scale = args.number(0)?.max(0.0);
        Ok(())
    })
    .function("scene.load", "name", "Leaves this scene and shows another one. If that is not loaded yet, this scene goes on until it is", |world, args| {
        let name = scene_named(world, args.text(0)?)?;
        world.resource_mut::<Later>().scene = Some(name);
        Ok(())
    })
    .function("scene.restart", "", "Starts this scene again", |world, _| {
        let name = world.resource::<Scenes>().current.clone();
        if name.is_empty() {
            return Err("no scene is loaded".into());
        }
        world.resource_mut::<Later>().scene = Some(name);
        Ok(())
    })
    .function("scene.name", "", "The name of the scene that is shown", |world, _| {
        Ok(world.resource::<Scenes>().current.clone())
    })
    .function("scene.names", "", "The names of all scenes of the game, for example for a choice of levels", |world, _| {
        let mut names: Vec<String> = world.resource::<Scenes>().all.keys().cloned().collect();
        names.sort();
        Ok(names)
    })
    .function("scene.add", "name, [position]", "Adds everything in another scene to this one, which goes on, and gives a list of its objects that are in no other. The sky stays that of this scene. Their scripts start with the next picture", |world, args| {
        let name = scene_named(world, args.text(0)?)?;
        let position = args.maybe_vector(1)?;
        let added = real_scene::add(world, &name).map_err(|error| error.to_string())?;
        if let Some(position) = position {
            for &entity in &added {
                transform(world, entity)?.translation += position;
            }
        }
        Ok(added)
    })
    .function("loading.is_ready", "name", "Whether a scene, a prefab, a model or an image is loaded with everything in it. Until then it can be used already, but it is not shown, or only parts of it", |world, args| {
        let name = file(world, args.text(0)?)?;
        let loading = world.get_resource::<Loading>();
        Ok(loading.is_none_or(|loading| loading.is_ready(&name)))
    })
    .function("loading.start", "name", "Loads a scene, a prefab, a model or an image before all others, because the game needs it soon", |world, args| {
        let name = file(world, args.text(0)?)?;
        if let Some(mut loading) = world.get_resource_mut::<Loading>() {
            loading.hurry(&name);
        }
        Ok(())
    })
    .function("loading.progress", "[name]", "How much of a scene, a prefab, a model or an image is loaded, from 0 to 1. Without a name, how much of the whole game", |world, args| {
        let name = match args.get(0) {
            Data::Nil => None,
            _ => Some(file(world, args.text(0)?)?),
        };
        let loading = world.get_resource::<Loading>();
        Ok(loading.map_or(1.0, |loading| loading.progress(name.as_deref())))
    })
    .function("platform", "", "What the game runs on: `\"windows\"`, `\"macos\"`, `\"linux\"`, `\"android\"`, `\"ios\"` or `\"web\"`", |_, _| {
        Ok(if cfg!(target_arch = "wasm32") { "web" } else { std::env::consts::OS })
    })
    .function("quality.get", "", "How much the picture may cost on this computer: `\"lowest\"`, `\"low\"`, `\"medium\"`, `\"high\"` or `\"ultra\"`", |world, _| {
        Ok(world.resource::<Quality>().level.name())
    })
    .function("quality.set", "name", "Changes the quality to `\"lowest\"`, `\"low\"`, `\"medium\"`, `\"high\"` or `\"ultra\"`, for example from a settings menu", |world, args| {
        let name = args.text(0)?;
        let level = QualityLevel::ALL
            .into_iter()
            .find(|level| level.name().eq_ignore_ascii_case(name.trim()))
            .ok_or_else(|| format!("there is no quality named `{name}`. Use lowest, low, medium, high or ultra"))?;
        world.resource_mut::<Quality>().level = level;
        Ok(())
    })
    .function("quality.auto", "on", "With `true` the picture gets cheaper by itself when the game stays below 50 pictures a second: first a 3D picture is drawn smaller, and larger again when there is room, then the quality steps down. It never steps up by itself, except on phones and tablets: there it starts low and goes up while the game is fast", |world, args| {
        world.resource_mut::<Quality>().auto_tune = args.flag(0)?;
        Ok(())
    })
    .function("quality.textures", "size", "How large the images on models are: `\"full\"`, `\"half\"`, `\"quarter\"`, or `\"auto\"` to go with the quality. Smaller ones need less memory. Can change while the game runs", |world, args| {
        let name = args.text(0)?.trim().to_lowercase();
        let size = TextureSize::from_name(&name)
            .ok_or_else(|| format!("there is no size `{name}` for images. Use auto, full, half or quarter"))?;
        world.resource_mut::<Quality>().textures = size;
        Ok(())
    })
    .function("quality.part", "part", "How fine one part of the picture is: `\"off\"`, `\"low\"`, `\"medium\"`, `\"high\"` or `\"ultra\"`. The parts are resolution, antialiasing, shadows, water, snow, plants, ground, soft edges, corner shade, glow, reflections, clouds and models", |world, args| {
        let part = quality_part(args.text(0)?)?;
        Ok(world.resource::<Quality>().part(part).name())
    })
    .function("quality.set_part", "part, name", "Sets one part of the picture on its own, such as `\"shadows\"` to `\"low\"`. With `\"auto\"` it goes with the quality again", |world, args| {
        let part = quality_part(args.text(0)?)?;
        let name = args.text(1)?.trim().to_lowercase();
        let detail = part.choices().iter().copied().find(|choice| choice.name() == name);
        if detail.is_none() && name != "auto" {
            let choices: Vec<_> = part.choices().iter().map(|choice| choice.name()).collect();
            return Err(format!("{} cannot be `{name}`. Use auto, {}", part.name(), choices.join(", ")));
        }
        world.resource_mut::<Quality>().set_part(part, detail);
        Ok(())
    })
    .function("quality.resolution", "", "How much of the window's width and height is drawn now: 1 is all of it. Texts and buttons are always drawn in full", |world, _| {
        Ok(world.resource::<Quality>().resolution())
    })
    .function("quality.set_resolution", "share", "Draws so much of the window's width and height, from 0.25 to 2: `0.5` is faster and softer, `1` is every pixel, and `2` draws twice as many each way and shrinks them, which smooths everything (known as *supersampling*) and costs the most. 0 goes with the quality again", |world, args| {
        let share = args.number(0)?;
        world.resource_mut::<Quality>().set_resolution((share > 0.0).then_some(share));
        Ok(())
    })
    .function("quality.frame_limit", "", "How many pictures a second the game draws at most, 0 for as many as the display shows", |world, _| {
        Ok(world.resource::<FrameRate>().most as f32)
    })
    .function("quality.set_frame_limit", "most", "Draws at most about so many pictures a second, such as 30, 60 or 120: the nearest rate at which each stays on the display equally long, so 72 at 144 Hz. Saves power and keeps a computer or phone cool. 0 is as many as the display shows, or as the computer can after `quality.set_wait_for_display(false)`. The project's settings say what a game starts with", |world, args| {
        world.resource_mut::<FrameRate>().most = args.number(0)?.clamp(0.0, 1000.0).round() as u32;
        Ok(())
    })
    .function("quality.paused_frame_limit", "", "How many pictures a second a paused game draws at most, 0 for as many as otherwise", |world, _| {
        Ok(world.resource::<FrameRate>().in_pause as f32)
    })
    .function("quality.set_paused_frame_limit", "most", "Draws at most so many pictures a second while the game is paused, such as 30: after `time.set_speed(0)`, or while `quality.set_resting(true)` counts. A still picture behind a menu needs no more, and the computer stays cool. 0 is as many as otherwise", |world, args| {
        world.resource_mut::<FrameRate>().in_pause = args.number(0)?.clamp(0.0, 1000.0).round() as u32;
        Ok(())
    })
    .function("quality.is_resting", "", "Whether a script said that the game is paused, with `quality.set_resting`", |world, _| {
        Ok(world.resource::<FrameRate>().rests)
    })
    .function("quality.set_resting", "on", "Tells the engine that the game is paused or shows a still menu, though its time goes on. Then the limit for paused games counts. Not needed after `time.set_speed(0)`", |world, args| {
        world.resource_mut::<FrameRate>().rests = args.flag(0)?;
        Ok(())
    })
    .function("quality.wait_for_display", "", "Whether each picture waits for the display to begin its next turn, known as *vertical sync* or V-Sync", |world, _| {
        Ok(!world.resource::<FrameRate>().free)
    })
    .function("quality.set_wait_for_display", "on", "With `false`, pictures are shown at once instead of waiting for the display (V-Sync off): as many as the computer can, up to the frame limit, and the mouse is answered sooner. Fast movement can then show a horizontal tear. Browsers always wait", |world, args| {
        world.resource_mut::<FrameRate>().free = !args.flag(0)?;
        Ok(())
    })
    .function("quality.graphics", "", "The graphics library that draws the game now: `\"vulkan\"`, `\"directx\"`, `\"opengl\"` or `\"metal\"`, in browsers `\"webgpu\"` or `\"webgl\"`. Empty while the game plays in the editor", |world, _| {
        Ok(world.resource::<GraphicsChoice>().running)
    })
    .function("quality.graphics_choices", "", "The graphics libraries that a player can choose from here, for a line in the game's settings: on Windows `\"auto\"`, `\"vulkan\"`, `\"directx\"` and `\"opengl\"`, in browsers `\"webgpu\"` and `\"webgl\"`. Empty where there is no choice, as in the editor", |world, _| {
        let offered = world.resource::<GraphicsChoice>().offered;
        Ok(offered.iter().map(|one| one.to_string()).collect::<Vec<String>>())
    })
    .function("quality.wanted_graphics", "", "The graphics library that was asked for with `quality.set_graphics`. Until the game starts again, `quality.graphics` can be another", |world, _| {
        Ok(world.resource::<GraphicsChoice>().wanted)
    })
    .function("quality.set_graphics", "name", "Asks for one of `quality.graphics_choices`. It is kept and counts from the next start on, so offer `restart()` with it. If it does not work on the computer, the game starts with another one and forgets the wish", |world, args| {
        let name = args.text(0)?.trim().to_lowercase();
        world.resource_mut::<GraphicsChoice>().want(&name)
    })
    .function("quality.is_auto", "", "Whether the quality steps down by itself", |world, _| {
        Ok(world.resource::<Quality>().auto_tune)
    })
    .function("style.get", "", "How the game is drawn: `\"stylized\"`, `\"low poly\"` or `\"pixel art\"`", |world, _| {
        Ok(world.resource::<ArtStyle>().name())
    })
    .function("style.set", "name", "Draws the whole game `\"stylized\"`, `\"low poly\"` with flat facets and plain colors, or in 2D `\"pixel art\"` with the images whose names end with `_pixel`", |world, args| {
        let name = args.text(0)?;
        let style = ArtStyle::from_name(name)
            .ok_or_else(|| format!("there is no style named `{name}`. Use stylized, low poly or pixel art"))?;
        *world.resource_mut::<ArtStyle>() = style;
        Ok(())
    })
    .function("style.is_ascii", "", "Whether the picture is made of colored letters", |world, _| {
        Ok(world.resource::<Ascii>().0)
    })
    .function("style.set_ascii", "on", "Shows the whole game as colored letters, whatever its style is. The interface stays as it is", |world, args| {
        world.resource_mut::<Ascii>().0 = args.flag(0)?;
        Ok(())
    })
    .function("style.is_fake_3d", "", "Whether objects with a fake 3D version show that instead of their model", |world, _| {
        Ok(world.resource::<Fake3dShown>().0)
    })
    .function("style.set_fake_3d", "on", "Shows the fake 3D version of all objects that have one, or their models again. The editor makes them for a whole scene", |world, args| {
        world.resource_mut::<Fake3dShown>().0 = args.flag(0)?;
        Ok(())
    })
    .function("quit", "", "Ends the game", |world, _| {
        world.resource_mut::<AppExit>().0 = true;
        Ok(())
    })
    .function("restart", "", "Ends the game and starts it again, for settings that only count from the start on. In a browser the page loads anew. Does nothing in the editor", |world, _| {
        world.resource_mut::<GraphicsChoice>().restart = true;
        Ok(())
    })
    .function("find", "name", "The object with this name, or nil", |world, args| {
        Ok(named(world, args.text(0)?).first().copied())
    })
    .function("find_all", "name", "A list of all objects with this name", |world, args| {
        Ok(named(world, args.text(0)?))
    })
    .function("find_with", "component", "A list of all objects that have a component, such as `\"Camera\"`", |world, args| {
        let registry = world.resource::<Registry>().clone();
        let name = args.text(0)?;
        // Parts of an interface have no place of their own.
        let objects: Vec<Entity> = world.query::<Entity>().iter(world).collect();
        let mut found = Vec::new();
        for entity in objects {
            if registry.has(world, entity, name)? {
                found.push(entity);
            }
        }
        Ok(found)
    })
    .function("spawn", "what, [position], [rotation]", "Adds an object: the name of a prefab, or a table of components such as `{ name = \"Box\", MeshRenderer = {} }`", spawn);
}

fn objects(api: &mut ScriptApi) {
    api.get("name", "The name from the editor", |world, entity| {
        Ok(world.get::<Name>(entity).map_or("", |name| name.as_str()).to_string())
    })
    .set("name", |world, entity, args| {
        let name = Name::new(args.text(0)?.to_string());
        world.entity_mut(entity).insert(name);
        Ok(())
    })
    .get("position", "The place inside its parent. Change it as a whole: writing to `position.x` only changes a copy", |world, entity| {
        Ok(read(world, entity).translation)
    })
    .set("position", |world, entity, args| {
        transform(world, entity)?.translation = args.vector(0)?;
        Ok(())
    })
    .get("rotation", "The rotation in degrees around X, Y and Z", |world, entity| {
        Ok(to_degrees(read(world, entity).rotation))
    })
    .set("rotation", |world, entity, args| {
        transform(world, entity)?.rotation = from_degrees(args.vector(0)?);
        Ok(())
    })
    .get("scale", "The size along X, Y and Z", |world, entity| {
        Ok(read(world, entity).scale)
    })
    .set("scale", |world, entity, args| {
        transform(world, entity)?.scale = args.vector(0)?;
        Ok(())
    })
    .get("world_position", "The place in the world, whatever its parent is", |world, entity| {
        Ok(world_matrix(world, entity).w_axis.truncate())
    })
    .set("world_position", |world, entity, args| {
        let parent = parent_matrix(world, entity);
        let place = parent.inverse().transform_point3(args.vector(0)?);
        if !place.is_finite() {
            return Err("the parent has a scale of zero".into());
        }
        transform(world, entity)?.translation = place;
        Ok(())
    })
    .get("forward", "Where it looks, with a length of 1", |world, entity| {
        let matrix = world_matrix(world, entity);
        Ok(matrix.transform_vector3(Vec3::NEG_Z).normalize_or_zero())
    })
    .get("right", "The direction to its right, with a length of 1", |world, entity| {
        let matrix = world_matrix(world, entity);
        Ok(matrix.transform_vector3(Vec3::X).normalize_or_zero())
    })
    .get("up", "The direction above it, with a length of 1", |world, entity| {
        let matrix = world_matrix(world, entity);
        Ok(matrix.transform_vector3(Vec3::Y).normalize_or_zero())
    })
    .method("copy", "[position], [rotation]", "Adds another object like this one, with everything inside, and gives it. It has no parent. Its scripts begin anew with the values from the editor", |world, entity, args| {
        let copies = real_scene::copy(world, entity).map_err(|error| error.to_string())?;
        let copy = copies[0].1;
        if let Some(position) = args.maybe_vector(0)? {
            transform(world, copy)?.translation = position;
        }
        if let Some(rotation) = args.maybe_vector(1)? {
            transform(world, copy)?.rotation = from_degrees(rotation);
        }
        real_scene::show_active(world, copy);
        Ok(copy)
    })
    .get("active", "Whether the object takes part in the game, with everything inside. If `false`, it is neither seen, heard nor touched, its scripts rest, and `find` does not find it", |world, entity| {
        Ok(real_scene::is_active(world, entity))
    })
    .set("active", |world, entity, args| {
        let active = args.flag(0)?;
        real_scene::set_active(world, entity, active);
        Ok(())
    })
    .get("parent", "The object it belongs to, or nil", |world, entity| {
        Ok(world.get::<ChildOf>(entity).map(ChildOf::parent))
    })
    .set("parent", |world, entity, args| {
        let parent = args.maybe_entity(0)?;
        set_parent(world, entity, parent)
    })
    .get("children", "A list of the objects that belong to it", |world, entity| {
        let children = world.get::<Children>(entity);
        Ok(children.map(|children| children.to_vec()).unwrap_or_default())
    })
    .method("turn", "degrees", "Turns by an angle around its own X, Y and Z", |world, entity, args| {
        let by = from_degrees(args.vector(0)?);
        let mut transform = transform(world, entity)?;
        transform.rotation = (transform.rotation * by).normalize();
        Ok(())
    })
    .method("look_at", "place", "Turns towards a place in the world", |world, entity, args| {
        let inverse = parent_matrix(world, entity).inverse();
        let target = inverse.transform_point3(args.vector(0)?);
        let mut transform = transform(world, entity)?;
        if target.is_finite() && target != transform.translation {
            *transform = transform.looking_at(target, Vec3::Y);
        }
        Ok(())
    })
    .method("get", "component", "A copy of a component's settings as a table, or nil if it has no such component", |world, entity, args| {
        component::get(world, entity, args.text(0)?)
    })
    .method("set", "component, [changes]", "Changes some settings of a component, and adds it if it is missing: `object:set(\"PointLight\", { intensity = 5 })`", |world, entity, args| {
        let changes = match args.get(1) {
            Data::Nil => Data::Map(Default::default()),
            changes => changes.clone(),
        };
        component::set(world, entity, args.text(0)?, &changes)
    })
    .method("remove", "component", "Takes a component away", |world, entity, args| {
        let registry = world.resource::<Registry>().clone();
        registry.remove(world, entity, args.text(0)?);
        Ok(())
    })
    .method("destroy", "", "Removes the object and everything that belongs to it, after all scripts have run", |world, entity, _| {
        world.resource_mut::<Later>().remove.push(entity);
        Ok(())
    })
    .method("keep", "", "Keeps the object and everything inside when another scene is loaded", |world, entity, _| {
        world.entity_mut(entity).insert(real_scene::Keep);
        Ok(())
    });
}
