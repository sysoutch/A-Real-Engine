# Games in Rust

The engine is a Rust library. A game can be a Rust program of its own, without
the editor, or a project of the editor with some Rust in it. This guide shows
both: first a small game from an empty folder, then an island with a flock of
gulls.

![A red marble on a small island with grass, coins around it and a pile of crates](../website/img/docs/marble.webp "The game that you write in the first half of this guide.")

You should know the basics of Rust: structs, functions, borrowing. You do not need
to know other engines.

## Rust or a script?

Most games do not need Rust. [Lua](scripting.md), [JavaScript](javascript.md)
and [C#](csharp.md) are the better choice for doors, enemies, menus and scores,
because a script changes while the game runs, and the editor can export the game with one click.

| Take Rust for | Take a script for |
| --- | --- |
| Many things at once: flocks, crowds, thousands of bullets | What a single object does |
| Work that must be fast: searching paths, making levels | What you want to try out and change often |
| Something that the engine does not have yet | Games that people without Rust work on too |
| A game that is only code, without the editor | Games that are ready to export from the installed editor |

You can mix them. In the second half of this guide, Rust moves the birds and a Lua
script scares them.

## A new game

Install Rust from <https://rustup.rs>, then make a crate:

```
cargo new marble
cd marble
```

Put this into its `Cargo.toml`, below `[package]`:

```toml
[dependencies]
bevy_ecs = "0.20"
real_audio = { git = "https://github.com/sysoutch/A-Real-Engine" }
real_engine = { git = "https://github.com/sysoutch/A-Real-Engine" }
real_particles = { git = "https://github.com/sysoutch/A-Real-Engine" }
real_physics = { git = "https://github.com/sysoutch/A-Real-Engine" }
real_ui = { git = "https://github.com/sysoutch/A-Real-Engine" }

# Without this, physics is very slow while you develop.
[profile.dev]
opt-level = 1

[profile.dev.package."*"]
opt-level = 2
```

- The engine is not on crates.io. Cargo takes it from GitHub and writes the exact
  version into `Cargo.lock`. `cargo update` takes a newer one, and that may need
  changes in your code, because the engine is young.
- Take only the parts that you use. `real_engine` has the window, the pictures and
  the input. The others add one thing each.
- `bevy_ecs` has to be the version that the engine uses.
  `#[derive(Component)]` does not work without it.

## A window

This is a whole program. Put it into `src/main.rs` and start it with `cargo run`.
The first time takes some minutes, because Cargo builds the engine. After that,
only your own code is built again.

```rust
use real_engine::prelude::*;

fn main() {
    let mut app = App::new();
    app.add_systems(Stage::Startup, setup);
    app.add_systems(Stage::Update, turn);
    app.run().expect("the window closed with an error");
}

#[derive(Component)]
struct Turning {
    speed: f32, // radians per second
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
) {
    commands.spawn((
        Camera::perspective(),
        Transform::from_xyz(0.0, 1.5, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(3.0, 5.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::cuboid(Vec3::ONE)),
            material: materials.add(Material::lit(srgb(0.95, 0.55, 0.15))),
        },
        Turning { speed: 1.0 },
    ));
}

fn turn(time: Res<Time>, mut turning: Query<(&Turning, &mut Transform)>) {
    for (turning, mut transform) in &mut turning {
        transform.rotation *= Quat::from_rotation_y(turning.speed * time.delta);
    }
}
```

You see an orange cube that turns. X points right, Y up, and Z towards you.
Lengths are in meters. For a 2D game, take `Camera::orthographic(10.0)` and spawn a
`Sprite` instead of a `MeshRenderer`.

## How a game is put together

The engine uses `bevy_ecs`, a part of the engine Bevy. It has four ideas:

| Word | What it is |
| --- | --- |
| Entity | One thing in the game. It is only a number |
| Component | Data on an entity: `Transform` says where it is, `Turning` how fast it turns |
| System | A function that runs every frame. Its parameters say what it wants to read and change |
| Resource | Data that exists once: `Time`, `Input`, `Assets<Mesh>` |

`turn` asks for every entity that has a `Turning` and a `Transform`. So ten cubes
with `Turning` turn without another line of code.

A system runs at the stage where you add it:

| Stage | When | Good for |
| --- | --- | --- |
| `Startup` | Once, before the first frame | Loading, building the level |
| `FixedUpdate` | 60 times a second, also when the computer is slow | Everything that moves with physics |
| `Update` | Once per frame | The camera, effects, texts |

Systems of the same stage can run in any order. Where the order matters, write
`(first, second).chain()`. The [guide of bevy_ecs](https://docs.rs/bevy_ecs) explains
queries and systems in depth, and all of it holds here, except for the names of the
stages.

## The marble

Now the game from the picture. Empty `src/main.rs`, then put the pieces of the next
parts into it, one after the other. Together they are the whole game.

```rust
use real_audio::{Audio, AudioListener, Sound, Synth};
use real_engine::prelude::*;
use real_particles::{presets, ParticleEmitter};
use real_physics::prelude::*;
use real_ui::{Anchor, UiElement, UiText};

fn main() {
    real_engine::show_log();
    let mut app = App::new();
    app.insert_resource(WindowConfig {
        title: "Marble".into(),
        ..Default::default()
    });
    game(&mut app);
    app.run().expect("the window closed with an error");
}

pub fn game(app: &mut App) {
    app.add_plugin(real_physics::plugin)
        .add_plugin(real_audio::plugin)
        .add_plugin(real_particles::plugin)
        .add_plugin(real_ui::plugin)
        .insert_resource(Score::default())
        .add_systems(Stage::Startup, (load, build).chain())
        .add_systems(Stage::FixedUpdate, (roll, collect, fall))
        .add_systems(Stage::Update, (place_coins, spin, follow, show_score));
}

#[derive(Component)]
struct Marble;

#[derive(Component)]
struct Coin;

#[derive(Resource, Default)]
struct Score(u32);
```

Every part of the engine has a `plugin`, which adds its systems and resources. A
component without data, like `Marble`, only marks an entity, so that queries can
find it.

### Loading

What many entities share is made once and kept in a resource. A `Handle` is a small
number that stands for a mesh, a material or a sound, so copying it costs nothing.

```rust
/// What is used again and again while the game runs.
#[derive(Resource)]
struct Kit {
    coin: MeshRenderer,
    coin_sound: Handle<Sound>,
    jump_sound: Handle<Sound>,
    splash_sound: Handle<Sound>,
}

fn load(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    mut sounds: ResMut<Assets<Sound>>,
) {
    let mut gold = Material::lit(srgb(1.0, 0.75, 0.15)).metallic_roughness(0.3, 0.3);
    gold.emissive = Vec3::new(0.35, 0.18, 0.0); // shines a little by itself
    commands.insert_resource(Kit {
        coin: MeshRenderer {
            mesh: meshes.add(Mesh::cylinder(0.45, 0.12)),
            material: materials.add(gold),
        },
        coin_sound: sounds.add(Synth::coin().into()),
        jump_sound: sounds.add(Synth::jump().into()),
        splash_sound: sounds.add(Synth::hit().into()),
    });
}
```

These sounds are computed. For a file, use
`Sound::from_bytes(include_bytes!("coin.ogg"))`, and for a picture
`Image::from_bytes`. Files that are built into the program with `include_bytes!`
also work in browsers.

### The island

```rust
const START: Vec3 = Vec3::new(0.0, 1.0, 4.0);
const RADIUS: f32 = 0.5;

fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    mut environment: ResMut<Environment>,
) {
    // The sky, and a sun that suits it.
    let sky = SkyPreset::Fair;
    sky.change(&mut environment);
    commands.spawn((
        sky.light(DirectionalLight::default()),
        Transform::default().with_rotation(sky.turn(Quat::from_rotation_y(0.7))),
    ));
    commands.spawn((Camera::perspective(), AudioListener::three_d()));

    // Water all around. It is only a picture, nothing can touch it.
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::plane(160.0, 200)),
            material: materials.add(Material::water()),
        },
        Transform::from_xyz(0.0, -1.2, 0.0),
    ));

    // The ground has a collider and no body, so it stays where it is.
    let size = Vec3::new(16.0, 3.0, 16.0);
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::cuboid(size)),
            material: materials.add(Material::ground()),
        },
        Transform::from_xyz(0.0, -1.5, 0.0),
        Collider::cuboid(size),
    ));
    commands.spawn(MeshRenderer {
        mesh: meshes.add(Mesh::grass(15.4, 24_000, 0.28, |_, _| Some(0.0))),
        material: materials.add(Material::grass()),
    });

    // Crates to push around. A body makes them fall and tumble.
    let crates = MeshRenderer {
        mesh: meshes.add(Mesh::cuboid(Vec3::ONE)),
        material: materials.add(Material::lit(srgb(0.72, 0.45, 0.22))),
    };
    for (x, y) in [
        (-1.1, 0.5),
        (0.0, 0.5),
        (1.1, 0.5),
        (-0.55, 1.5),
        (0.55, 1.5),
        (0.0, 2.5),
    ] {
        commands.spawn((
            crates,
            Transform::from_xyz(x, y, -4.0),
            RigidBody::dynamic(),
            Collider::cuboid(Vec3::ONE).with_density(0.3),
        ));
    }

    let glossy = Material::lit(srgb(0.85, 0.08, 0.10)).metallic_roughness(0.0, 0.2);
    commands.spawn((
        Marble,
        MeshRenderer {
            mesh: meshes.add(Mesh::icosphere(RADIUS, 1).faceted()),
            material: materials.add(glossy),
        },
        Transform::from_translation(START),
        RigidBody::dynamic().with_damping(0.4, 0.4),
        Collider::sphere(RADIUS).with_friction(1.0),
        ExternalForces::default(),
        Presence { radius: 0.9 }, // the grass bends away from it
    ));

    commands.spawn((
        UiElement {
            anchor: Anchor::Top,
            position: Vec2::new(0.0, 24.0),
            ..Default::default()
        },
        UiText::new("", 36.0),
    ));
}
```

Physics takes what has the right components:

- `Collider` alone is solid and never moves: ground and walls.
- `RigidBody::dynamic()` with a collider falls, rolls and bounces.
- `RigidBody::kinematic()` moves only as you tell it, such as a platform.
- `CharacterController` is for figures that walk. It climbs steps and slopes.

Whatever stands on something that moves goes along with it, in 2D and 3D. It does not
matter if the platform gets a new `Transform` or a `Velocity`, hangs on something that
moves, or floats as a dynamic body. The velocity of a character is the one on the
platform, and a jump keeps the speed of the platform. If something should be elsewhere
at once and leave behind what is on it, add `Teleport` with the new `Transform`.

[Landscapes](landscape.md) shows more of water, grass and skies, and
[User interfaces](interface.md) more of texts and buttons.

### Rolling and jumping

```rust
fn roll(
    input: Res<Input>,
    physics: Res<Physics>,
    kit: Res<Kit>,
    mut audio: ResMut<Audio>,
    marble: Single<(Entity, &Transform, &mut ExternalForces), With<Marble>>,
) {
    let (entity, transform, mut forces) = marble.into_inner();
    let right = input.key_axis(KeyCode::KeyA, KeyCode::KeyD)
        + input.key_axis(KeyCode::ArrowLeft, KeyCode::ArrowRight)
        + input.pad_axis(GamepadAxis::LeftStickX);
    let ahead = input.key_axis(KeyCode::KeyS, KeyCode::KeyW)
        + input.key_axis(KeyCode::ArrowDown, KeyCode::ArrowUp)
        + input.pad_axis(GamepadAxis::LeftStickY);
    forces.force = Vec3::new(right, 0.0, -ahead).clamp_length_max(1.0) * 5.0;

    let jump = input.key_pressed(KeyCode::Space) || input.pad_pressed(GamepadButton::South);
    let ground = physics.raycast(
        Dimension::D3,
        transform.translation,
        Vec3::NEG_Y,
        RADIUS + 0.1,
        PhysicsFilter::default().excluding(entity),
    );
    if jump && ground.is_some() {
        forces.impulse = Vec3::Y * 3.0;
        audio.play(kit.jump_sound);
    }
}
```

`roll` runs in `FixedUpdate`, right before each step of the physics. That way the
marble rolls the same on every computer, however many pictures a second it draws.
Two things to know about this stage:

- A frame can have no fixed step, or several. `key_pressed` knows that: each press
  is seen by exactly one step, so no jump gets lost.
- Use `time.fixed_delta` there, and `time.delta` in `Update`.

`Single` is a query for something that exists once. The system does not run while
there is none.

### Coins

```rust
/// Keeps five coins on the island.
fn place_coins(
    mut commands: Commands,
    kit: Res<Kit>,
    coins: Query<(), With<Coin>>,
    mut placed: Local<u32>,
) {
    for _ in coins.iter().count()..5 {
        // Each coin lies a part of a turn further around the middle.
        let angle = *placed as f32 * 2.4;
        let distance = 3.0 + (*placed % 4) as f32;
        commands.spawn((
            Coin,
            kit.coin,
            Transform::from_xyz(angle.sin() * distance, 0.8, angle.cos() * distance),
            Collider::sphere(0.6).as_sensor(),
        ));
        *placed += 1;
    }
}

fn collect(
    mut commands: Commands,
    mut touches: MessageReader<TriggerStarted>,
    marble: Single<Entity, With<Marble>>,
    coins: Query<&Transform, With<Coin>>,
    kit: Res<Kit>,
    mut score: ResMut<Score>,
    mut audio: ResMut<Audio>,
) {
    for touch in touches.read().filter(|touch| touch.other == *marble) {
        let Ok(place) = coins.get(touch.sensor) else {
            continue;
        };
        commands.entity(touch.sensor).despawn();
        commands.spawn((ParticleEmitter::new(presets::glitter()), *place));
        audio.play(kit.coin_sound);
        score.0 += 1;
    }
}
```

- `spawn` makes an entity and `despawn` removes it, together with its children.
  Both happen after the system is done, not at once.
- A sensor reports what enters it and stops nothing. Solid things report
  `CollisionStarted` in the same way.
- `Local` is a value that only this system knows and keeps.
- The `glitter` effect removes itself when it is over. `presets` has fire, smoke,
  sparks, explosions and more.

### Falling, turning, following

```rust
fn fall(
    mut commands: Commands,
    kit: Res<Kit>,
    mut audio: ResMut<Audio>,
    marble: Single<(&mut Transform, &mut Velocity), With<Marble>>,
) {
    let (mut transform, mut velocity) = marble.into_inner();
    if transform.translation.y < -1.5 {
        commands.spawn((ParticleEmitter::new(presets::splash()), *transform));
        audio.play(kit.splash_sound);
        transform.translation = START;
        *velocity = Velocity::default();
    }
}

fn spin(time: Res<Time>, mut coins: Query<&mut Transform, With<Coin>>) {
    for mut transform in &mut coins {
        // On its edge, and turning.
        let turn = Quat::from_rotation_y(time.elapsed as f32 * 2.0);
        transform.rotation = turn * Quat::from_rotation_x(1.57);
    }
}

fn follow(
    time: Res<Time>,
    marble: Single<&Transform, (With<Marble>, Without<Camera>)>,
    mut camera: Single<&mut Transform, With<Camera>>,
    mut target: Local<Vec3>,
) {
    let part = 1.0 - (-4.0 * time.delta).exp();
    *target = target.lerp(marble.translation.with_y(0.5), part);
    let place = *target * 0.8 + Vec3::new(0.0, 4.2, 8.0);
    **camera = Transform::from_translation(place).looking_at(*target * 0.8 + Vec3::Y, Vec3::Y);
}

fn show_score(score: Res<Score>, mut texts: Query<&mut UiText>) {
    if score.is_changed() {
        for mut text in &mut texts {
            text.text = format!("Coins: {}", score.0);
        }
    }
}
```

The camera moves in `Update`, where the marble has the smooth place that is drawn.
`Without<Camera>` in `follow` is needed: a system may not read and change the same
`Transform`, and this tells it that the marble and the camera are never the same
entity. If you forget it, the program stops at the start and names the system.

That is the whole game. Roll with WASD, the arrow keys or a gamepad, and jump with
Space.

## Together with the editor

The second game is a project of the editor: the island, the lighthouse, the models
and the prefabs are made by hand there. Rust adds what the engine does not have, a
flock of gulls.

![A lighthouse on a small island in the evening, with gulls flying around it](../website/img/docs/lighthouse.webp "The scene comes from the editor, the gulls from Rust.")

It is finished in the engine's source code, in
[games/lighthouse](https://github.com/sysoutch/A-Real-Engine/tree/main/games/lighthouse).
These are its files:

| File | What it is |
| --- | --- |
| `project` | A project like any other. Make yours with the installed editor |
| `src/lib.rs` | What Rust adds to the game |
| `src/main.rs` | The program that plays it |
| `examples/editor.rs` | The editor, with the game's own Rust in it |
| `Cargo.toml` | The parts of the engine that it uses |

Start with `cargo new lighthouse`, and put this into its `Cargo.toml`:

```toml
[dependencies]
bevy_ecs = "0.20"
real_engine = { git = "https://github.com/sysoutch/A-Real-Engine" }
real_runtime = { git = "https://github.com/sysoutch/A-Real-Engine" }
real_scene = { git = "https://github.com/sysoutch/A-Real-Engine" }
real_script = { git = "https://github.com/sysoutch/A-Real-Engine" }
serde = { version = "1", features = ["derive"] }

[target.'cfg(target_arch = "wasm32")'.dependencies]
js-sys = "0.3"

[target.'cfg(not(target_arch = "wasm32"))'.dev-dependencies]
real_editor = { git = "https://github.com/sysoutch/A-Real-Engine" }

[profile.dev]
opt-level = 1

[profile.dev.package."*"]
opt-level = 2
```

`real_runtime` brings all other parts along, with physics, sounds, particles and
scripts. Its `plugin` adds them all at once, and `open` calls it for you.

### A component of your own

The next pieces together are `src/lib.rs`. A component that is registered can be
saved in scenes, shows up in the editor, and can be read and changed by scripts.

```rust
use real_engine::prelude::*;
use real_engine::render::Vertex;
use real_scene::{spawn_one, Registry, SceneEntity, Scenes};
use real_script::ScriptApi;
use serde::{Deserialize, Serialize};

/// Everything this game adds to the engine.
pub fn game(app: &mut App) {
    app.world
        .resource_mut::<Registry>()
        .register::<Flock>("Flock");
    add_functions(&mut app.world.resource_mut());
    app.add_systems(Stage::FixedUpdate, (hatch, fly).chain())
        .add_systems(Stage::Update, drop_crate);
}

/// Gulls that circle around this object.
#[derive(Component, Clone, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct Flock {
    pub birds: u32,
    pub speed: f32,
    pub radius: f32,
}

impl Default for Flock {
    fn default() -> Self {
        Self {
            birds: 150,
            speed: 6.0,
            radius: 9.0,
        }
    }
}
```

- Keep the name `"Flock"`, because scene files contain it.
- `#[serde(default)]` fills in fields that a scene does not have. So you can add
  fields later, and old scenes still open.
- `Registry::hint` tells the editor what a field means, such as a color, an angle or
  a range from 0 to 1. It then shows a fitting control.
- A component with a mesh, a sound or another handle needs `register_as`, which
  writes the name of the asset into the scene.

### The birds

```rust
#[derive(Component)]
struct Bird {
    velocity: Vec3,
}

/// Makes the birds of every new flock.
fn hatch(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    flocks: Query<(Entity, &Flock), Added<Flock>>,
) {
    for (entity, flock) in &flocks {
        let mut white = Material::lit(srgb(0.96, 0.97, 1.0));
        white.double_sided = true;
        white.emissive = Vec3::splat(0.12); // not too dark from below
        let look = MeshRenderer {
            mesh: meshes.add(gull()),
            material: materials.add(white),
        };
        for number in 0..flock.birds {
            // Spread around the circle, a little higher and lower.
            let turn = Quat::from_rotation_y(number as f32 * 2.4);
            let height = (number as f32 * 1.7).sin() * 2.0;
            commands.spawn((
                look,
                Transform::from_translation(turn * Vec3::new(flock.radius, height, 0.0)),
                Bird {
                    velocity: turn * Vec3::NEG_Z * flock.speed,
                },
                ChildOf(entity),
            ));
        }
    }
}

/// Two wings that point up a little, flying towards -Z.
fn gull() -> Mesh {
    let mut mesh = Mesh::default();
    for side in [-1.0, 1.0] {
        let corners = [
            Vec3::new(0.0, 0.0, -0.2),
            Vec3::new(0.0, 0.0, 0.16),
            Vec3::new(side * 0.25, 0.12, 0.02),
            Vec3::new(side * 0.25, 0.12, -0.12),
            Vec3::new(side * 0.62, 0.05, 0.12),
        ];
        let first = mesh.vertices.len() as u32;
        let vertex = |corner| Vertex::new(corner, Vec3::Y, Vec2::ZERO);
        mesh.vertices.extend(corners.map(vertex));
        mesh.indices
            .extend([0, 1, 2, 0, 2, 3, 3, 2, 4].map(|corner| first + corner));
    }
    mesh
}
```

`Added<Flock>` finds only flocks that are new, so this also works when a scene is
loaded later or a script makes another flock. The birds are children of the flock:
they move with it, and disappear with it.

```rust
/// Birds look at all others of their flock: they keep some distance, fly where
/// their neighbors fly, and stay near the circle.
fn fly(
    time: Res<Time>,
    flocks: Query<(&Flock, &Children)>,
    mut birds: Query<(&mut Transform, &mut Bird)>,
) {
    for (flock, children) in &flocks {
        let others: Vec<(Vec3, Vec3)> = birds
            .iter_many(children)
            .flatten()
            .map(|(transform, bird)| (transform.translation, bird.velocity))
            .collect();
        for child in children {
            let Ok((mut transform, mut bird)) = birds.get_mut(*child) else {
                continue;
            };
            let here = transform.translation;
            let mut apart = Vec3::ZERO;
            let mut together = Vec3::ZERO;
            for (there, velocity) in &others {
                let away = here - *there;
                let distance = away.length();
                if distance > 0.0 && distance < 1.5 {
                    apart += away / distance * (1.5 - distance);
                }
                if distance < 3.0 {
                    together += *velocity;
                }
            }
            let outward = here.with_y(0.0).normalize_or(Vec3::X);
            let around = Vec3::Y.cross(outward);
            let back = outward * flock.radius - here;
            let wish = apart * 4.0 + together.normalize_or_zero() + around + back * 0.5;

            let velocity = bird.velocity + wish * flock.speed * time.fixed_delta;
            bird.velocity = velocity.clamp_length(flock.speed * 0.7, flock.speed * 2.0);
            transform.translation += bird.velocity * time.fixed_delta;
            let ahead = transform.translation + bird.velocity;
            *transform = transform.looking_at(ahead, Vec3::Y);
            // The wings beat, each bird at its own moment.
            let beat = time.elapsed as f32 * 9.0 + here.x + here.z;
            transform.scale.y = beat.sin();
        }
    }
}
```

180 birds that all look at each other are 32,400 pairs, 60 times a second. A script
would be too slow for that, and in Rust it is hardly noticed.

### Functions for scripts

```rust
fn add_functions(api: &mut ScriptApi) {
    api.function(
        "birds.scare",
        "place, [distance]",
        "Birds near a place fly away from it. Returns how many",
        |world, args| {
            let place = args.vector(0)?;
            let reach = args.maybe_number(1)?.unwrap_or(10.0);
            let mut scared = 0.0;
            let mut birds = world.query::<(&GlobalTransform, &mut Bird)>();
            for (transform, mut bird) in birds.iter_mut(world) {
                let away = transform.translation() - place;
                if away.length() < reach {
                    bird.velocity += away.normalize_or(Vec3::Y) * 25.0;
                    scared += 1.0;
                }
            }
            Ok(scared)
        },
    );
}
```

A function gets the whole world, so it can read and change everything. `args` checks
what the script passed: if it is wrong, the script's console says which value and in
which line. `[distance]` in the list of parameters only means that it can be left
out. `ScriptApi` also has `method`, `get` and `set`, for `object:name()` and
`object.name`.

A script on the lighthouse calls it like any other function:

```lua
-- Space sounds the horn of the lighthouse, and the gulls fly off.
local Horn = {
	reach = 12,
}

function Horn:update()
	if input.key_pressed("space") then
		audio.play("explosion", { pitch = 0.5 })
		local count = birds.scare(self.entity.position, self.reach)
		print(count .. " gulls fly off")
	end
end

return Horn
```

In JavaScript it is `birds.scare(this.entity.position, this.reach)`. In C#,
functions of a game are called by name:

```csharp
var count = Call("birds.scare", Entity.Position, 12).Number;
```

### Prefabs from Rust

Prefabs and [models](models.md) of the project have the names of their files.
`spawn_one` makes an object from one of them.

```rust
/// The C key lets a crate fall from the sky, made from a prefab of the editor.
fn drop_crate(input: Res<Input>, mut commands: Commands, mut count: Local<u32>) {
    if !input.key_pressed(KeyCode::KeyC) {
        return;
    }
    *count += 1;
    let angle = *count as f32 * 2.4;
    let place = Vec3::new(angle.sin() * 3.5, 9.0, angle.cos() * 3.5);
    commands.queue(move |world: &mut World| {
        let supplies = SceneEntity {
            prefab: Some("prefabs/crate.prefab.ron".into()),
            ..Default::default()
        };
        match spawn_one(world, &supplies) {
            Ok(entity) => {
                world
                    .entity_mut(entity)
                    .insert(Transform::from_translation(place));
            }
            Err(error) => eprintln!("no crate: {error}"),
        }
    });
}
```

`commands.queue` runs a function with the whole world as soon as the system is done.
Assets work the same way: `Assets<Material>` has a `find` that takes a name such as
`"materials/red.material.ron"`, and `real_scene::change` goes to another scene.

### Playing the project

```rust
/// Adds the game to a project that was opened.
pub fn with_game(mut app: App) -> Result<App, String> {
    game(&mut app);
    // The first scene was made before the program knew `Flock`, so make it again.
    let scene = app.world.resource::<Scenes>().current.clone();
    real_scene::change(&mut app.world, &scene).map_err(|error| error.to_string())?;
    Ok(app)
}
```

And `src/main.rs`:

```rust
// No console window next to the finished game.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    real_engine::show_log();
    let app = open()
        .and_then(lighthouse::with_game)
        .expect("the game could not start");
    app.run().expect("the window closed with an error");
}

/// The pack of an exported game, or else the project's folder.
#[cfg(not(target_arch = "wasm32"))]
fn open() -> Result<real_engine::app::App, String> {
    match real_runtime::pack_of_program() {
        Some(pack) => real_runtime::open_pack(&pack),
        None => real_runtime::open("project".as_ref()),
    }
}

/// In a browser, the page of an exported game has loaded the pack.
#[cfg(target_arch = "wasm32")]
fn open() -> Result<real_engine::app::App, String> {
    let pack = js_sys::Reflect::get(&js_sys::global(), &"realPack".into());
    let pack = pack.map_err(|_| "the page brings no pack")?;
    real_runtime::open_pack_bytes(&js_sys::Uint8Array::new(&pack).to_vec())
}
```

`open` reads the project's folder and shows its first scene, `open_pack` does the
same with the one file that an export makes. Both do not know your components yet,
so the log says once that `Flock` is unknown, before `with_game` adds it and makes
the scene again.

`cargo run` now plays the game. C lets a crate fall, and Space sounds the horn.

## The editor with your Rust in it

The editor that you install knows only what comes with the engine. It opens the
project and keeps `Flock` in the scene when you save, but it cannot show or play it.
For that, the editor has to be built together with your code. It is a library too, so
this file, `examples/editor.rs`, is enough:

```rust
fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    real_editor::run(lighthouse::game);
}
```

Start it from the folder of the crate:

```
cargo run --example editor -- project
```

![The editor plays the lighthouse. The inspector shows the component Flock with its birds, speed and radius](../website/img/docs/rust-editor.webp "The component Flock in the inspector, next to those of the engine.")

**Add component** has `Flock` now, its fields can be changed, and **Play** runs your
systems.

- After changing Rust code, close the editor and start it again. Only scripts change
  while a game runs.
- Systems run only while the game plays. In the scene view, you do not see the birds.
- The parts of the installed editor that are programs of their own are not next to
  yours. An [assistant](assistant.md) needs `real_mcp`, which you find in the folder
  of the installed editor.

## For Windows

A game that is only code, like the marble, is one file:

```
cargo build --release
```

`target/release/marble.exe` is the game. Put
`#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` in the first line
of `src/main.rs`, so that no console opens next to it.

A game with a project needs its files as well. The export of the editor makes them,
but it takes the player that lies next to the editor, and that one does not know your
Rust. So put your own there, under the player's name:

```
cargo build --release
cargo build --release --example editor
copy target\release\lighthouse.exe target\release\examples\real_player.exe
cargo run --release --example editor -- --export project dist\windows
```

`dist\windows` then has your program, named after the project, and the project in one
`.pack` file. **Export** in the window of your own editor does the same.
[Starting a project](projects.md#exporting-a-game) says more about exports.

Your own editor packs every image, also those that only a model seems to use, because
your Rust could ask for them by name.

The libraries inside of your program have licenses that ask for their texts to come
along. The installed editor has them for the engine in `licenses.txt`. Add those of
the libraries that you use yourself.

## For browsers

A browser needs another build, and a small program that connects it with the page:

```
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
cargo tree --target wasm32-unknown-unknown -i wasm-bindgen --depth 0
```

The last line prints the version of `wasm-bindgen` that your game uses. Install the
program with exactly that version, for example:

```
cargo install wasm-bindgen-cli --version 0.2.130
```

For the marble:

```
wasm-bindgen --target web --no-typescript --out-dir web --out-name game target/wasm32-unknown-unknown/release/marble.wasm
```

Then copy
[index.html](https://github.com/sysoutch/A-Real-Engine/blob/main/web/index.html) from the
engine into the folder `web`. It loads the game and shows it. Upload the folder to any
website.

For a project, the export makes the page. Like above, it needs your own player, this
time in `dist/web_player`:

```
wasm-bindgen --target web --no-typescript --out-dir dist/web_player --out-name game target/wasm32-unknown-unknown/release/lighthouse.wasm
cargo run --release --example editor -- --export project dist/web web
```

- Browsers do not open a game from a file. Any small web server works to try it out,
  such as `python -m http.server` in the folder of the game.
- Files cannot be read from the disk there. Use `include_bytes!`, or a project. C# scripts
  only run in a project that the editor exports.
- Sound starts with the first click or key, because browsers want it so.

If your game is an example inside of the engine's own source code,
`web\build.ps1 <name> -Package <crate>` does all of these steps. The marble is there as
`guide_marble`:

```
.\web\build.ps1 guide_marble -Package real_demos
node web/serve.mjs
```

## When something goes wrong

| What you see | What it means |
| --- | --- |
| `Component` is not implemented, or two versions of `bevy_ecs` | `bevy_ecs` in your `Cargo.toml` is another version than the engine's |
| The program stops and says that a system conflicts with a previous one | Two parameters of a system could change the same component. Add `Without<…>` to one of them |
| The program stops and says that a resource does not exist | Its plugin is missing. `Audio` needs `real_audio::plugin` |
| Nothing but black | There is no camera, or no light |
| `unknown component` in the log, and it stays missing | It is not registered, or registered under another name |
| A thing falls through the ground | One of them has no `Collider`, or it is so fast that it needs `with_ccd()` |

`real_engine::show_log()` at the start of `main` prints what the engine has to say,
such as a file that could not be read.
