//! The small game of the guide `docs/rust.md`: roll a marble over an island and
//! collect coins. A test keeps the guide and this file the same.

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
