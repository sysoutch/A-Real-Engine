//! A 3D playground: walk around, throw balls, blow up barrels.

use std::collections::VecDeque;

use bevy_ecs::prelude::*;
use real_audio::{Audio, AudioListener, Play, Sound, Synth};
use real_engine::prelude::*;
use real_particles::{presets, ParticleEmitter};
use real_physics::prelude::*;

const WALK_SPEED: f32 = 5.0;
const JUMP_SPEED: f32 = 4.6;
const THROW_SPEED: f32 = 24.0;
const MAX_BALLS: usize = 40;
const BLAST_RADIUS: f32 = 5.0;
const BLAST_SPEED: f32 = 13.0;
/// The paved square reaches this far from the center.
const PLAZA: f32 = 13.0;

#[derive(Component)]
struct Player;

/// Things that `R` puts back.
#[derive(Component)]
struct Prop;

#[derive(Component)]
struct Ball;

#[derive(Component)]
struct Barrel;

#[derive(Component)]
struct Flicker(f32);

/// A light that fades out and disappears.
#[derive(Component)]
struct Flash(f32);

/// Where the player looks, in radians.
#[derive(Resource, Default)]
pub struct Look {
    pub yaw: f32,
    pub pitch: f32,
}

#[derive(Resource, Default)]
struct Balls(VecDeque<Entity>);

#[derive(Resource, Clone, Copy)]
struct Kit {
    cube: Handle<Mesh>,
    sphere: Handle<Mesh>,
    wood: [Handle<Material>; 3],
    stone: Handle<Material>,
    red: Handle<Material>,
    ball: Handle<Material>,
    ice: Handle<Material>,
    hit: Handle<Sound>,
    throw: Handle<Sound>,
    explosion: Handle<Sound>,
}

pub fn game(app: &mut App) {
    app.add_plugin(real_physics::plugin)
        .add_plugin(real_particles::plugin)
        .add_plugin(real_audio::plugin)
        .insert_resource(Look::default())
        .insert_resource(Balls::default())
        .add_systems(Stage::Startup, (setup, build_props).chain())
        .add_systems(
            Stage::FixedUpdate,
            (walk, throw, hits, rebuild.pipe(build_again)).chain(),
        )
        .add_systems(Stage::Update, (look, flicker, fade_flashes));
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    mut images: ResMut<Assets<Image>>,
    mut sounds: ResMut<Assets<Sound>>,
) {
    let mut paint = |color: Vec4, roughness| {
        materials.add(Material::lit(color).metallic_roughness(0.0, roughness))
    };
    let kit = Kit {
        cube: meshes.add(Mesh::cuboid(Vec3::ONE)),
        sphere: meshes.add(Mesh::sphere(0.5)),
        wood: [
            paint(srgb(0.80, 0.58, 0.36), 0.75),
            paint(srgb(0.72, 0.49, 0.29), 0.75),
            paint(srgb(0.88, 0.68, 0.45), 0.75),
        ],
        stone: paint(srgb(0.55, 0.56, 0.60), 0.85),
        red: paint(srgb(0.82, 0.16, 0.12), 0.4),
        ball: paint(srgb(0.15, 0.35, 0.80), 0.25),
        ice: materials.add(Material::snow_ice()),
        hit: sounds.add(Synth::hit().into()),
        throw: sounds.add(
            Synth {
                seconds: 0.14,
                frequency: (420.0, 160.0),
                volume: 0.2,
                ..Synth::jump()
            }
            .into(),
        ),
        explosion: sounds.add(Synth::explosion().into()),
    };
    commands.insert_resource(kit);
    commands.insert_resource(Environment {
        fog_density: 0.008,
        ..Default::default()
    });

    commands.spawn((
        DirectionalLight::default(),
        Transform::default().looking_at(Vec3::new(-0.5, -0.85, -0.55), Vec3::Y),
    ));

    // Ground. One collider carries both the plaza and the meadow.
    commands.spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        Collider::cuboid(Vec3::new(90.0, 1.0, 90.0)),
    ));
    let paving = images.add(paving(16));
    commands.spawn(MeshRenderer {
        mesh: meshes.add(Mesh::plane(PLAZA * 2.0, 1)),
        material: materials.add(Material {
            texture: Some(paving),
            ..Material::lit(Vec4::ONE).metallic_roughness(0.0, 0.8)
        }),
    });
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::plane(90.0, 1)),
            material: materials
                .add(Material::lit(srgb(0.24, 0.36, 0.10)).metallic_roughness(0.0, 0.95)),
        },
        Transform::from_xyz(0.0, -0.03, 0.0),
    ));
    commands.spawn(MeshRenderer {
        mesh: meshes.add(Mesh::grass(64.0, 110_000, 0.5, |x, z| {
            (x.abs().max(z.abs()) > PLAZA + 0.1).then_some(-0.03)
        })),
        material: materials.add(Material::grass()),
    });

    // Torches.
    for (index, (x, z)) in [(-7.5, -8.0), (7.5, -8.0)].into_iter().enumerate() {
        let size = Vec3::new(0.35, 1.8, 0.35);
        commands.spawn((
            Transform::from_xyz(x, size.y * 0.5, z).with_scale(size),
            MeshRenderer {
                mesh: kit.cube,
                material: kit.stone,
            },
            Collider::cuboid(Vec3::ONE),
        ));
        commands.spawn((
            Transform::from_xyz(x, size.y + 0.1, z),
            ParticleEmitter::new(presets::fire()),
        ));
        commands.spawn((
            Flicker(index as f32 * 9.0),
            Transform::from_xyz(x, size.y + 0.7, z),
            PointLight {
                color: Vec3::new(1.0, 0.55, 0.2),
                intensity: 14.0,
                range: 9.0,
            },
        ));
    }

    let player = commands
        .spawn((
            Player,
            Transform::from_xyz(0.0, 0.95, 9.0),
            CharacterController::default(),
            Collider::capsule(0.35, 1.8),
        ))
        .id();
    let camera = commands
        .spawn((
            Camera::perspective(),
            AudioListener::three_d(),
            Transform::from_xyz(0.0, 0.7, 0.0),
            ChildOf(player),
        ))
        .id();
    // The aiming dot.
    commands.spawn((
        Transform::from_xyz(0.0, 0.0, -0.3),
        Sprite {
            size: Vec2::splat(0.0022),
            color: Vec4::new(1.0, 1.0, 1.0, 0.85),
            ..Default::default()
        },
        ChildOf(camera),
    ));
}

/// Stone tiles with darker joints and slightly different shades.
fn paving(tiles: u32) -> Image {
    const TILE: u32 = 32;
    let size = tiles * TILE;
    let rgba = (0..size * size)
        .flat_map(|index| {
            let (x, y) = (index % size, index / size);
            let shade = (x / TILE * 7 + y / TILE * 13 + (x / TILE) * (y / TILE) * 5) % 9;
            let joint = x % TILE == 0 || y % TILE == 0;
            let level = if joint { 118 } else { 164 + shade as u8 * 3 };
            [level, level, level.saturating_sub(8), 255]
        })
        .collect();
    Image {
        width: size,
        height: size,
        rgba,
        nearest: false,
    }
}

fn spawn_prop(
    commands: &mut Commands,
    kit: &Kit,
    material: Handle<Material>,
    transform: Transform,
    density: f32,
) -> Entity {
    let (mesh, collider) = if material == kit.ice {
        (kit.sphere, Collider::sphere(0.5))
    } else {
        (kit.cube, Collider::cuboid(Vec3::ONE))
    };
    commands
        .spawn((
            Prop,
            transform,
            MeshRenderer { mesh, material },
            RigidBody::dynamic(),
            collider.with_density(density).with_friction(0.6),
        ))
        .id()
}

fn build_props(mut commands: Commands, kit: Res<Kit>) {
    // A brick wall.
    for row in 0..8 {
        for column in 0..6 {
            let shift = if row % 2 == 0 { 0.0 } else { 0.3 };
            let place = Transform::from_xyz(
                (column as f32 - 2.5) * 0.81 + shift - 0.2,
                0.2 + row as f32 * 0.4,
                -3.0,
            )
            .with_scale(Vec3::new(0.8, 0.4, 0.4));
            spawn_prop(
                &mut commands,
                &kit,
                kit.wood[(row + column) % 3],
                place,
                0.4,
            );
        }
    }
    // A pyramid of cubes.
    for row in 0..4 {
        for column in 0..4 - row {
            let x = -6.5 + column as f32 * 0.72 + row as f32 * 0.36;
            let place =
                Transform::from_xyz(x, 0.35 + row as f32 * 0.7, -1.5).with_scale(Vec3::splat(0.7));
            spawn_prop(
                &mut commands,
                &kit,
                kit.wood[(row * 2 + column) % 3],
                place,
                0.4,
            );
        }
    }
    // Dominoes in a curve, each turned to face along it.
    for index in 0..14 {
        let along = index as f32 * 0.42;
        let place = Transform::from_xyz(4.2 + (along * 0.55).sin() * 1.6, 0.5, 3.0 - along)
            .with_rotation(Quat::from_rotation_y(-((along * 0.55).cos() * 0.88).atan()))
            .with_scale(Vec3::new(0.55, 1.0, 0.12));
        spawn_prop(&mut commands, &kit, kit.stone, place, 0.5);
    }
    // Ice boulders.
    for (x, z, size) in [(-3.4, 1.6, 1.0), (7.0, -4.0, 1.3)] {
        let place = Transform::from_xyz(x, size * 0.5, z).with_scale(Vec3::splat(size));
        spawn_prop(&mut commands, &kit, kit.ice, place, 0.9);
    }
    // Barrels.
    for (x, z) in [(1.2, -4.3), (-3.6, -3.5), (6.3, -1.0)] {
        let place = Transform::from_xyz(x, 0.5, z).with_scale(Vec3::new(0.65, 1.0, 0.65));
        let barrel = spawn_prop(&mut commands, &kit, kit.red, place, 0.4);
        commands.entity(barrel).insert(Barrel);
    }
}

fn walk(
    input: Res<Input>,
    look: Res<Look>,
    mut players: Query<(&mut Velocity, &CharacterState), With<Player>>,
) {
    let right =
        input.key_axis(KeyCode::KeyA, KeyCode::KeyD) + input.pad_axis(GamepadAxis::LeftStickX);
    let back =
        input.key_axis(KeyCode::KeyW, KeyCode::KeyS) - input.pad_axis(GamepadAxis::LeftStickY);
    let direction = Quat::from_rotation_y(look.yaw) * Vec3::new(right, 0.0, back);
    let wanted = direction.clamp_length_max(1.0) * WALK_SPEED;
    for (mut velocity, state) in &mut players {
        velocity.linear.x = wanted.x;
        velocity.linear.z = wanted.z;
        let jump = input.key_pressed(KeyCode::Space) || input.pad_pressed(GamepadButton::South);
        if state.grounded && jump {
            velocity.linear.y = JUMP_SPEED;
        }
    }
}

fn look(
    time: Res<Time>,
    input: Res<Input>,
    mut look: ResMut<Look>,
    mut window: ResMut<WindowState>,
    mut exit: ResMut<AppExit>,
    mut camera: Single<&mut Transform, With<Camera>>,
) {
    // Escape first frees the mouse, then closes the game.
    if input.key_pressed(KeyCode::Escape) {
        exit.0 = !window.cursor_locked;
        window.cursor_locked = false;
    }
    if input.mouse_pressed(MouseButton::Left) {
        window.cursor_locked = true;
    }
    if window.cursor_locked {
        look.yaw -= input.mouse_delta.x * 0.0022;
        look.pitch -= input.mouse_delta.y * 0.0022;
    }
    look.yaw -= input.pad_axis(GamepadAxis::RightStickX) * 2.6 * time.delta;
    look.pitch += input.pad_axis(GamepadAxis::RightStickY) * 2.0 * time.delta;
    look.pitch = look.pitch.clamp(-1.5, 1.5);
    camera.rotation = Quat::from_euler(EulerRot::YXZ, look.yaw, look.pitch, 0.0);
}

fn throw(
    mut commands: Commands,
    input: Res<Input>,
    look: Res<Look>,
    kit: Res<Kit>,
    mut balls: ResMut<Balls>,
    mut audio: ResMut<Audio>,
    player: Single<(&Transform, &Velocity), With<Player>>,
) {
    let pressed =
        input.mouse_pressed(MouseButton::Left) || input.pad_pressed(GamepadButton::RightTrigger2);
    if !pressed {
        return;
    }
    let (transform, velocity) = *player;
    let aim = Quat::from_euler(EulerRot::YXZ, look.yaw, look.pitch, 0.0) * Vec3::NEG_Z;
    let position = transform.translation + Vec3::Y * 0.7 + aim * 0.7;
    let ball = commands
        .spawn((
            Ball,
            Transform::from_translation(position).with_scale(Vec3::splat(0.36)),
            MeshRenderer {
                mesh: kit.sphere,
                material: kit.ball,
            },
            RigidBody::dynamic().with_ccd(),
            Collider::sphere(0.5)
                .with_density(5.0)
                .with_restitution(0.3),
            Velocity::linear(aim * THROW_SPEED + velocity.linear * 0.5),
        ))
        .id();
    balls.0.push_back(ball);
    if balls.0.len() > MAX_BALLS {
        if let Some(oldest) = balls.0.pop_front() {
            commands.entity(oldest).try_despawn();
        }
    }
    audio.play_with(
        kit.throw,
        Play {
            pitch_variation: 0.1,
            ..Default::default()
        },
    );
}

/// Impact sounds, and barrels that explode when a ball hits them.
fn hits(
    mut commands: Commands,
    mut collisions: MessageReader<CollisionStarted>,
    kit: Res<Kit>,
    mut audio: ResMut<Audio>,
    balls: Query<(), With<Ball>>,
    barrels: Query<&Transform, With<Barrel>>,
    mut bodies: Query<(&Transform, &RigidBody, &mut Velocity)>,
) {
    let mut exploding: Vec<Entity> = Vec::new();
    for collision in collisions.read() {
        let mut speed: f32 = 0.0;
        let mut place = Vec3::ZERO;
        for (one, other) in [(collision.a, collision.b), (collision.b, collision.a)] {
            if let Ok((transform, _, velocity)) = bodies.get(one) {
                if velocity.linear.length() > speed {
                    speed = velocity.linear.length();
                    place = transform.translation;
                }
            }
            if barrels.contains(one) && balls.contains(other) && !exploding.contains(&one) {
                exploding.push(one);
            }
        }
        if speed > 2.0 {
            audio.play_with(
                kit.hit,
                Play {
                    volume: (speed / 20.0).min(0.7),
                    pitch_variation: 0.25,
                    ..Play::at(place)
                },
            );
        }
    }

    // Barrels close to an explosion go off too.
    let mut next = 0;
    while let Some(center) = exploding
        .get(next)
        .and_then(|barrel| barrels.get(*barrel).ok())
        .map(|transform| transform.translation)
    {
        commands.entity(exploding[next]).try_despawn();
        next += 1;
        for (transform, body, mut velocity) in &mut bodies {
            let offset = transform.translation - center;
            let distance = offset.length();
            if body.kind == BodyKind::Dynamic && distance < BLAST_RADIUS {
                let strength = BLAST_SPEED * (1.0 - distance / BLAST_RADIUS);
                let push = (offset.normalize_or(Vec3::Y) + Vec3::Y * 0.5) * strength;
                velocity.linear += push;
                velocity.angular += Vec3::new(push.z, 0.0, -push.x) * 0.6;
            }
        }
        commands.spawn((
            Transform::from_translation(center),
            ParticleEmitter::new(presets::explosion()),
        ));
        commands.spawn((
            Transform::from_translation(center),
            ParticleEmitter::new(presets::sparks().once()),
        ));
        commands.spawn((
            Flash(1.0),
            Transform::from_translation(center + Vec3::Y * 0.6),
            PointLight {
                color: Vec3::new(1.0, 0.6, 0.25),
                intensity: 0.0,
                range: 14.0,
            },
        ));
        audio.play_with(kit.explosion, Play::at(center));
    }
}

type PropOrBall = Or<(With<Prop>, With<Ball>)>;

fn rebuild(
    mut commands: Commands,
    input: Res<Input>,
    mut balls: ResMut<Balls>,
    props: Query<Entity, PropOrBall>,
) -> bool {
    let wanted = input.key_pressed(KeyCode::KeyR);
    if wanted {
        balls.0.clear();
        for prop in &props {
            commands.entity(prop).despawn();
        }
    }
    wanted
}

fn build_again(In(wanted): In<bool>, commands: Commands, kit: Res<Kit>) {
    if wanted {
        build_props(commands, kit);
    }
}

fn flicker(time: Res<Time>, mut lights: Query<(&Flicker, &mut PointLight)>) {
    for (flicker, mut light) in &mut lights {
        let t = time.elapsed as f32 * 7.0 + flicker.0;
        light.intensity = 14.0 + (t.sin() + (t * 2.3).sin() * 0.6 + (t * 5.1).sin() * 0.3) * 2.2;
    }
}

fn fade_flashes(
    mut commands: Commands,
    time: Res<Time>,
    mut flashes: Query<(Entity, &mut Flash, &mut PointLight)>,
) {
    for (entity, mut flash, mut light) in &mut flashes {
        light.intensity = 160.0 * flash.0 * flash.0;
        flash.0 -= time.delta * 2.2;
        if flash.0 <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

/// Throws at the wall, the dominoes, the pyramid and a barrel.
pub fn bot(world: &mut World, time: f32) {
    // (time, yaw, pitch)
    const THROWS: [(f32, f32, f32); 8] = [
        (1.0, 0.0, 0.0),
        (1.2, 0.06, -0.02),
        (1.4, -0.05, 0.02),
        (2.0, -0.62, -0.06),
        (2.4, 0.50, -0.02),
        (2.95, 0.28, 0.02),
        (3.8, 0.0, -0.02),
        (4.0, -0.1, -0.05),
    ];
    let next = THROWS.iter().find(|throw| throw.0 + 0.05 > time);
    let (at, yaw, pitch) = next.copied().unwrap_or((f32::MAX, 0.0, -0.06));
    let blend = 0.35;
    let mut look = world.resource_mut::<Look>();
    if at - time < 0.35 || at == f32::MAX {
        look.yaw += (yaw - look.yaw) * blend;
        look.pitch += (pitch - look.pitch) * blend;
    }
    let click = (0.0..0.05).contains(&(time - at));
    world
        .resource_mut::<Input>()
        .set_mouse(MouseButton::Left, click);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn standing(app: &mut App) -> (usize, usize) {
        let props = app
            .world
            .query_filtered::<&Transform, With<Prop>>()
            .iter(&app.world)
            .filter(|transform| transform.translation.y > 1.7)
            .count();
        let barrels = app
            .world
            .query_filtered::<(), With<Barrel>>()
            .iter(&app.world)
            .count();
        (props, barrels)
    }

    #[test]
    fn balls_knock_things_over_and_barrels_explode() {
        let mut app = App::new();
        app.insert_resource(Audio::silent());
        game(&mut app);
        crate::play(&mut app, |_, _| {}, 0.9, |_| false);
        let (tall, barrels) = standing(&mut app);
        assert!(tall > 20, "the wall fell over by itself: {tall}");
        crate::play(&mut app, bot, 6.0, |_| false);
        let (tall_after, barrels_after) = standing(&mut app);
        assert!(tall_after < tall / 2, "{tall_after} of {tall} still up");
        assert!(barrels_after < barrels, "no barrel exploded");
    }
}
