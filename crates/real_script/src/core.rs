//! Functions for scripts that only need the engine itself.

use bevy_ecs::entity_disabling::Disabled;
use real_engine::glam::EulerRot;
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
    show_active(world, entity);
    Ok(())
}

/// Marks an object that a script took out of the game. Everything inside it is
/// out as well.
#[derive(Component)]
struct Inactive;

/// Gives [`Disabled`] to what is out of the game, below `entity` too. No system
/// finds such objects, so they are neither drawn, heard nor touched.
fn show_active(world: &mut World, entity: Entity) {
    let parent = world.get::<ChildOf>(entity).map(ChildOf::parent);
    let above = parent.is_some_and(|parent| is_resting(world, parent));
    let mut open = vec![(entity, above)];
    while let Some((entity, above)) = open.pop() {
        let out = above || world.get::<Inactive>(entity).is_some();
        if out != is_resting(world, entity) {
            match out {
                true => world.entity_mut(entity).insert(Disabled),
                false => world.entity_mut(entity).remove::<Disabled>(),
            };
        }
        let children = world.get::<Children>(entity);
        open.extend(children.into_iter().flatten().map(|child| (*child, out)));
    }
}

/// Whether an object is out of the game, so that its scripts rest.
pub(crate) fn is_resting(world: &World, entity: Entity) -> bool {
    world.get::<Disabled>(entity).is_some()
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

fn named(world: &mut World, name: &str) -> Vec<Entity> {
    world
        .query::<(Entity, &Name)>()
        .iter(world)
        .filter(|(_, other)| other.as_str() == name)
        .map(|(entity, _)| entity)
        .collect()
}

macro_rules! names {
    ($function:ident, $list:ident, $type:ident, $what:literal, [$($name:literal $value:ident),* $(,)?]) => {
        pub(crate) const $list: &[&str] = &[$($name),*];

        fn $function(name: &str) -> Result<$type, String> {
            Ok(match name.to_ascii_lowercase().as_str() {
                $($name => $type::$value,)*
                _ => return Err(format!(concat!("there is no ", $what, " named `{}`"), name)),
            })
        }
    };
}

names!(key, KEYS, KeyCode, "key", [
    "a" KeyA, "b" KeyB, "c" KeyC, "d" KeyD, "e" KeyE, "f" KeyF, "g" KeyG, "h" KeyH,
    "i" KeyI, "j" KeyJ, "k" KeyK, "l" KeyL, "m" KeyM, "n" KeyN, "o" KeyO, "p" KeyP,
    "q" KeyQ, "r" KeyR, "s" KeyS, "t" KeyT, "u" KeyU, "v" KeyV, "w" KeyW, "x" KeyX,
    "y" KeyY, "z" KeyZ, "0" Digit0, "1" Digit1, "2" Digit2, "3" Digit3, "4" Digit4,
    "5" Digit5, "6" Digit6, "7" Digit7, "8" Digit8, "9" Digit9, "left" ArrowLeft,
    "right" ArrowRight, "up" ArrowUp, "down" ArrowDown, "space" Space, "enter" Enter,
    "escape" Escape, "tab" Tab, "backspace" Backspace, "delete" Delete, "insert" Insert,
    "home" Home, "end" End, "page up" PageUp, "page down" PageDown, "shift" ShiftLeft,
    "right shift" ShiftRight, "ctrl" ControlLeft, "right ctrl" ControlRight,
    "alt" AltLeft, "right alt" AltRight, "minus" Minus, "equal" Equal, "comma" Comma,
    "period" Period, "slash" Slash, "f1" F1, "f2" F2, "f3" F3, "f4" F4, "f5" F5, "f6" F6,
    "f7" F7, "f8" F8, "f9" F9, "f10" F10, "f11" F11, "f12" F12,
]);

/// The key that scripts know by this name, such as `w`, `space` or `left`.
pub fn key_named(name: &str) -> Result<KeyCode, String> {
    key(name)
}

names!(mouse, MOUSE_BUTTONS, MouseButton, "mouse button", [
    "left" Left, "right" Right, "middle" Middle, "back" Back, "forward" Forward,
]);

names!(pad, PAD_BUTTONS, GamepadButton, "gamepad button", [
    "a" South, "b" East, "x" West, "y" North, "left bumper" LeftTrigger,
    "right bumper" RightTrigger, "left trigger" LeftTrigger2,
    "right trigger" RightTrigger2, "left stick" LeftThumb, "right stick" RightThumb,
    "start" Start, "select" Select, "up" DPadUp, "down" DPadDown, "left" DPadLeft,
    "right" DPadRight,
]);

names!(pad_axis, PAD_AXES, GamepadAxis, "gamepad axis", [
    "left x" LeftStickX, "left y" LeftStickY, "right x" RightStickX, "right y" RightStickY,
]);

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
        let name = args.text(0)?;
        let known = world.resource::<Scenes>().all.keys();
        let name = real_scene::match_name(known.map(String::as_str), name)
            .ok_or_else(|| format!("there is no scene named `{name}`"))?
            .to_string();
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
    .function("quality.resolution", "", "How much of the window's width and height is drawn now, 0 to 1. Texts and buttons are always drawn in full", |world, _| {
        Ok(world.resource::<Quality>().resolution())
    })
    .function("quality.frame_limit", "", "How many pictures a second the game draws at most, 0 for as many as the display shows", |world, _| {
        Ok(world.resource::<FrameRate>().most as f32)
    })
    .function("quality.set_frame_limit", "most", "Draws at most so many pictures a second, such as 30, 60 or 120. Saves power and keeps a computer or phone cool. 0 is as many as the display shows. The project's settings say what a game starts with", |world, args| {
        world.resource_mut::<FrameRate>().most = args.number(0)?.clamp(0.0, 1000.0).round() as u32;
        Ok(())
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
    .function("quit", "", "Ends the game", |world, _| {
        world.resource_mut::<AppExit>().0 = true;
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
        for &(from, to) in &copies {
            if world.get::<Inactive>(from).is_some() {
                world.entity_mut(to).insert(Inactive);
            }
        }
        let copy = copies[0].1;
        if let Some(position) = args.maybe_vector(0)? {
            transform(world, copy)?.translation = position;
        }
        if let Some(rotation) = args.maybe_vector(1)? {
            transform(world, copy)?.rotation = from_degrees(rotation);
        }
        show_active(world, copy);
        Ok(copy)
    })
    .get("active", "Whether the object takes part in the game, with everything inside. If `false`, it is neither seen, heard nor touched, its scripts rest, and `find` does not find it", |world, entity| {
        Ok(world.get::<Inactive>(entity).is_none())
    })
    .set("active", |world, entity, args| {
        match args.flag(0)? {
            true => world.entity_mut(entity).remove::<Inactive>(),
            false => world.entity_mut(entity).insert(Inactive),
        };
        show_active(world, entity);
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
