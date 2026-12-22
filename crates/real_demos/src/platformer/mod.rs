//! A 2D platformer: tiles, coins, spikes, a crate, a moving platform and a goal.

mod art;

use art::Pose;
use bevy_ecs::prelude::*;
use real_audio::{Audio, Play, Sound, Synth};
use real_engine::prelude::*;
use real_particles::{presets, Blend, Burst, Curve, EmitterSettings, ParticleEmitter, Shape};
use real_physics::prelude::*;

/// `#` ground, `P` start, `o` coin, `^` spikes, `B` crate, `M` moving platform,
/// `F` goal. One character is one meter.
const LEVEL: [&str; 10] = [
    "                                                             ",
    "                                                             ",
    "                 o    oo             ooo                     ",
    "                ###  ####            ###                     ",
    "           oo                                   o            ",
    "          ####                  ##            o   o          ",
    "                         o                              F    ",
    "  P  B           ^^   #####  ##         oo           ####### ",
    "#####################################  ####    M     ####### ",
    "#####################################  ####          ####### ",
];

const GRAVITY: f32 = -30.0;
const WALK_SPEED: f32 = 6.5;
const JUMP_SPEED: f32 = 12.5;
/// Jumping still works this long after walking off an edge.
const COYOTE_TIME: f32 = 0.1;
/// A jump pressed this long before landing still counts.
const JUMP_BUFFER: f32 = 0.12;
const VIEW_HEIGHT: f32 = 11.0;

#[derive(Component, Default)]
pub struct Player {
    start: Vec3,
    since_ground: f32,
    since_jump_press: f32,
    fall_speed: f32,
    walked: f32,
}

#[derive(Component)]
struct Body;

#[derive(Component)]
struct Coin;

#[derive(Component)]
struct Spikes;

#[derive(Component)]
struct Goal;

#[derive(Component)]
struct Platform {
    center: f32,
    reach: f32,
}

/// Moves with the camera, slower the farther away it is.
#[derive(Component)]
struct Backdrop {
    home: Vec3,
    follow: f32,
}

#[derive(Component)]
struct CoinIcon(usize);

/// Holds the coin counter. It shrinks when the window is narrower than this
/// many meters.
#[derive(Component)]
struct Counter(f32);

#[derive(Component)]
struct Movable(Vec3);

#[derive(Resource, Default)]
pub struct Progress {
    pub coins: usize,
    pub total: usize,
    pub falls: u32,
    pub won: bool,
}

#[derive(Resource)]
struct Sounds {
    jump: Handle<Sound>,
    coin: Handle<Sound>,
    hurt: Handle<Sound>,
    land: Handle<Sound>,
    win: Handle<Sound>,
}

pub fn game(app: &mut App) {
    app.add_plugin(real_physics::plugin)
        .add_plugin(real_particles::plugin)
        .add_plugin(real_audio::plugin)
        .insert_resource(PhysicsSettings {
            gravity_2d: Vec2::new(0.0, GRAVITY),
            ..Default::default()
        })
        .insert_resource(Progress::default())
        .add_systems(Stage::Startup, setup)
        .add_systems(
            Stage::FixedUpdate,
            (move_platforms, walk, touch, restart).chain(),
        )
        .add_systems(
            Stage::Update,
            (animate, follow, move_backdrop, show_coins, spin_coins, quit).chain(),
        );
}

/// Whether there is ground at this row and column of the level. Left of the
/// level and below it the ground goes on.
fn is_ground(row: i32, x: i32) -> bool {
    let row = row.min(LEVEL.len() as i32 - 1);
    row >= 0 && LEVEL[row as usize].as_bytes().get(x.max(0) as usize) == Some(&b'#')
}

fn open_sides(row: i32, x: i32) -> art::Open {
    art::Open {
        top: !is_ground(row - 1, x),
        bottom: !is_ground(row + 1, x),
        left: !is_ground(row, x - 1),
        right: !is_ground(row, x + 1),
    }
}

fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut sounds: ResMut<Assets<Sound>>,
    mut progress: ResMut<Progress>,
) {
    let player_image = images.add(art::hero());
    let ground_image = images.add(art::ground());
    let coin_image = images.add(art::coin());
    let spike_image = images.add(art::spikes());
    let crate_image = images.add(art::crate_box());
    let plank_image = images.add(art::plank());
    let flag_image = images.add(art::flag());
    let decorations: Vec<_> = art::decorations()
        .into_iter()
        .map(|image| images.add(image))
        .collect();

    commands.insert_resource(Sounds {
        jump: sounds.add(Synth::jump().into()),
        coin: sounds.add(Synth::coin().into()),
        hurt: sounds.add(
            Synth {
                seconds: 0.45,
                frequency: (1500.0, 200.0),
                ..Synth::explosion()
            }
            .into(),
        ),
        land: sounds.add(Synth::hit().into()),
        win: sounds.add(
            Synth {
                seconds: 0.9,
                step: Some((0.18, 1.5)),
                ..Synth::coin()
            }
            .into(),
        ),
    });

    let sprite = |image, size| Sprite {
        image: Some(image),
        size,
        ..Default::default()
    };
    // One more row than the level has, so the ground reaches the lower edge
    // of the picture.
    for row in 0..=LEVEL.len() as i32 {
        let y = LEVEL.len() as f32 - 1.0 - row as f32;
        // And one more column on the left, for the same reason.
        for x in -1..LEVEL[0].len() as i32 {
            if !is_ground(row, x) {
                continue;
            }
            let open = open_sides(row, x);
            commands.spawn((
                Transform::from_xyz(x as f32, y, 0.0),
                Sprite {
                    region: art::ground_region(open, (x, row)),
                    ..sprite(ground_image, Vec2::ONE)
                },
            ));
            let above = LEVEL[(row - 1).max(0) as usize].as_bytes();
            let free = x >= 0 && above[x as usize] == b' ';
            let plant = if (row, x) == (8, 7) {
                Some(art::SIGN)
            } else {
                art::decoration_at(x, row)
            };
            if let (true, true, Some(plant)) = (open.top, free && row > 0, plant) {
                commands.spawn((
                    Transform::from_xyz(x as f32, y + 1.0, 0.5),
                    sprite(decorations[plant], Vec2::ONE),
                ));
            }
        }
    }
    for (row, line) in LEVEL.iter().enumerate() {
        let y = (LEVEL.len() - 1 - row) as f32;
        let tiles = line.as_bytes();
        let mut x = 0;
        while x < tiles.len() {
            let at = |z: f32| Transform::from_xyz(x as f32, y, z);
            match tiles[x] {
                b'#' => {
                    // One collider per row of tiles, so there are no seams to
                    // catch on.
                    let length = tiles[x..].iter().take_while(|tile| **tile == b'#').count();
                    commands.spawn((
                        Transform::from_xyz(x as f32 + (length as f32 - 1.0) * 0.5, y, 0.0),
                        Collider::rect(Vec2::new(length as f32, 1.0)),
                        Dimension::D2,
                    ));
                    x += length;
                    continue;
                }
                b'P' => {
                    let player = commands
                        .spawn((
                            Player {
                                start: Vec3::new(x as f32, y, 5.0),
                                since_jump_press: 1.0,
                                ..Default::default()
                            },
                            at(5.0),
                            CharacterController::default(),
                            Collider::capsule(0.36, 0.96),
                            Dimension::D2,
                        ))
                        .id();
                    // A child, so that squashing it does not change the collider.
                    commands.spawn((
                        Body,
                        Transform::default(),
                        Sprite {
                            region: art::pose_region(Pose::Stand),
                            ..sprite(player_image, Vec2::ONE)
                        },
                        ChildOf(player),
                    ));
                }
                b'o' => {
                    progress.total += 1;
                    commands.spawn((
                        Coin,
                        at(2.0),
                        Sprite {
                            region: art::coin_region(0.0),
                            ..sprite(coin_image, Vec2::splat(0.75))
                        },
                        Collider::circle(0.4).as_sensor(),
                        Dimension::D2,
                    ));
                }
                b'^' => {
                    commands.spawn((
                        Spikes,
                        at(1.0),
                        sprite(spike_image, Vec2::ONE),
                        Collider::rect(Vec2::new(0.7, 0.5))
                            .with_offset(Vec3::new(0.0, -0.25, 0.0))
                            .as_sensor(),
                        Dimension::D2,
                    ));
                }
                b'B' => {
                    commands.spawn((
                        Movable(at(1.0).translation),
                        at(1.0),
                        sprite(crate_image, Vec2::splat(0.96)),
                        RigidBody::dynamic(),
                        Collider::rect(Vec2::splat(0.96)),
                        Dimension::D2,
                    ));
                }
                b'M' => {
                    let size = Vec2::new(3.0, 0.5);
                    commands.spawn((
                        Platform {
                            center: x as f32 + 0.5,
                            reach: 2.6,
                        },
                        Transform::from_xyz(x as f32 + 0.5, y + 0.25, 1.0),
                        sprite(plank_image, size),
                        RigidBody::kinematic(),
                        Collider::rect(size),
                        Dimension::D2,
                    ));
                }
                b'F' => {
                    commands.spawn((
                        Goal,
                        Transform::from_xyz(x as f32, y + 0.5, 1.0),
                        Sprite {
                            region: art::flag_region(0.0),
                            ..sprite(flag_image, Vec2::new(1.0, 2.0))
                        },
                        Collider::rect(Vec2::new(1.0, 2.0)).as_sensor(),
                        Dimension::D2,
                    ));
                }
                _ => {}
            }
            x += 1;
        }
    }

    let camera = commands
        .spawn((
            Camera {
                clear: Some(srgb(0.55, 0.80, 0.95)),
                ..Camera::orthographic(VIEW_HEIGHT)
            },
            Transform::from_xyz(8.0, 4.5, 0.0),
        ))
        .id();

    // The coin counter: a dark plate with one place for every coin.
    let spacing = 0.55;
    let plate_size = Vec2::new(progress.total as f32 * spacing + 0.45, 0.8);
    let plate_image = images.add(art::plate((plate_size.x / plate_size.y * 14.0) as u32));
    let counter = commands
        .spawn((
            Counter(plate_size.x + 0.6),
            Transform::from_xyz(0.0, VIEW_HEIGHT * 0.5 - 0.75, 89.0),
            ChildOf(camera),
        ))
        .id();
    commands.spawn((
        Transform::default(),
        sprite(plate_image, plate_size),
        ChildOf(counter),
    ));
    for index in 0..progress.total {
        let x = (index as f32 - (progress.total as f32 - 1.0) * 0.5) * spacing;
        commands.spawn((
            CoinIcon(index),
            Transform::from_xyz(x, 0.0, 1.0),
            Sprite {
                region: art::coin_region(0.0),
                ..sprite(coin_image, Vec2::splat(0.5))
            },
            ChildOf(counter),
        ));
    }

    // The sky and the sun stay where they are in the picture.
    let sky_image = images.add(art::sky());
    let sun_image = images.add(art::sun());
    commands.spawn((
        Transform::from_xyz(0.0, 0.0, -99.0),
        sprite(sky_image, Vec2::new(80.0, VIEW_HEIGHT + 0.2)),
        ChildOf(camera),
    ));
    commands.spawn((
        Transform::from_xyz(4.5, 3.0, -98.0),
        sprite(sun_image, Vec2::splat(6.0)),
        ChildOf(camera),
    ));

    // Everything else far away moves with the camera, slower the nearer it is.
    let meters =
        |image: &Image| Vec2::new(image.width as f32, image.height as f32) / art::PIXELS as f32;
    let mut far = |image: Image, repeats: f32, scale: f32, x: f32, bottom: f32, follow, layer| {
        let size = meters(&image) * scale * Vec2::new(repeats, 1.0);
        let home = Vec3::new(x, bottom + size.y * 0.5, layer);
        let image = images.add(image);
        commands.spawn((
            Backdrop { home, follow },
            Transform::from_translation(home),
            Sprite {
                region: Vec4::new(0.0, 0.0, repeats, 1.0),
                ..sprite(image, size)
            },
        ));
    };
    far(art::mountains(), 10.0, 1.0, 6.0, -1.0, 0.85, -90.0);
    far(art::hills(), 10.0, 1.0, 12.0, 0.2, 0.65, -80.0);
    far(art::bushes(), 10.0, 1.0, 20.0, 0.6, 0.35, -70.0);
    for index in 0..14 {
        let cloud = art::clouds().swap_remove(index % 3);
        let near = index % 2 == 0;
        let wobble = (index as f32 * 2.3).sin();
        far(
            cloud,
            1.0,
            if near { 2.0 } else { 1.0 },
            index as f32 * 5.5 - 4.0 + wobble * 1.5,
            if near { 7.6 } else { 9.6 } + wobble * 0.8,
            if near { 0.8 } else { 0.9 },
            if near { -85.0 } else { -95.0 },
        );
    }
    // Under the hills and bushes it stays green down to the edge.
    let block = images.add(art::block());
    for (top, follow, layer, color) in [
        (0.3, 0.65, -80.5, srgb(0.314, 0.612, 0.494)),
        (0.7, 0.35, -70.5, srgb(0.204, 0.502, 0.322)),
    ] {
        let home = Vec3::new(20.0, top - 2.0, layer);
        commands.spawn((
            Backdrop { home, follow },
            Transform::from_translation(home),
            Sprite {
                color,
                ..sprite(block, Vec2::new(160.0, 4.0))
            },
        ));
    }
}

fn walk(
    time: Res<Time>,
    input: Res<Input>,
    sounds: Res<Sounds>,
    mut audio: ResMut<Audio>,
    mut commands: Commands,
    mut players: Query<(&mut Player, &mut Velocity, &CharacterState, &Transform)>,
) {
    let step = time.fixed_delta;
    let keys = input.key_axis(KeyCode::KeyA, KeyCode::KeyD)
        + input.key_axis(KeyCode::ArrowLeft, KeyCode::ArrowRight)
        + input.pad_axis(GamepadAxis::LeftStickX);
    let wanted = keys.clamp(-1.0, 1.0) * WALK_SPEED;
    let pressed = input.key_pressed(KeyCode::Space) || input.pad_pressed(GamepadButton::South);
    let held = input.key(KeyCode::Space) || input.pad(GamepadButton::South);

    for (mut player, mut velocity, state, transform) in &mut players {
        // Turning on the ground is quick; in the air there is less control.
        let change = if state.grounded { 70.0 } else { 45.0 } * step;
        velocity.linear.x += (wanted - velocity.linear.x).clamp(-change, change);

        player.since_jump_press += step;
        if pressed {
            player.since_jump_press = 0.0;
        }
        if state.grounded {
            if player.since_ground > 0.15 && player.fall_speed < -5.0 {
                puff(&mut commands, transform.translation);
                audio.play_with(
                    sounds.land,
                    Play {
                        volume: 0.3,
                        pitch_variation: 0.15,
                        ..Default::default()
                    },
                );
            }
            player.since_ground = 0.0;
        } else {
            player.since_ground += step;
            player.fall_speed = velocity.linear.y;
        }

        if player.since_jump_press < JUMP_BUFFER && player.since_ground < COYOTE_TIME {
            velocity.linear.y = JUMP_SPEED;
            player.since_jump_press = 1.0;
            player.since_ground = 1.0;
            puff(&mut commands, transform.translation);
            audio.play_with(
                sounds.jump,
                Play {
                    volume: 0.6,
                    pitch_variation: 0.05,
                    ..Default::default()
                },
            );
        }
        // Letting go early makes a lower jump.
        if !held && velocity.linear.y > 5.0 {
            velocity.linear.y = 5.0;
        }
        player.walked += velocity.linear.x.abs() * step;
    }
}

fn puff(commands: &mut Commands, position: Vec3) {
    commands.spawn((
        ParticleEmitter::new(presets::dust().in_2d()),
        Transform::from_translation(position.with_z(4.0) - Vec3::Y * 0.45)
            .with_scale(Vec3::splat(0.6)),
    ));
}

fn sparkle(color: Vec4, count: u32) -> ParticleEmitter {
    let fade = |alpha: f32| color.truncate().extend(alpha);
    ParticleEmitter::new(
        EmitterSettings {
            rate: 0.0,
            bursts: vec![Burst { time: 0.0, count }],
            duration: 0.1,
            max_particles: count,
            shape: Shape::Circle { radius: 0.15 },
            lifetime: (0.3, 0.7).into(),
            speed: (1.5, 5.0).into(),
            drag: 3.0,
            size: (0.12, 0.3).into(),
            color: Curve::new([(0.0, fade(1.0)), (1.0, fade(0.0))]),
            blend: Blend::Additive,
            ..Default::default()
        }
        .in_2d()
        .once(),
    )
}

fn move_platforms(time: Res<Time>, mut platforms: Query<(&Platform, &Transform, &mut Velocity)>) {
    for (platform, transform, mut velocity) in &mut platforms {
        let wanted = platform.center + (time.elapsed as f32 * 0.9).sin() * platform.reach;
        velocity.linear.x = (wanted - transform.translation.x) / time.fixed_delta * 0.2;
    }
}

#[allow(clippy::too_many_arguments)]
fn touch(
    mut commands: Commands,
    mut triggers: MessageReader<TriggerStarted>,
    sounds: Res<Sounds>,
    mut audio: ResMut<Audio>,
    mut progress: ResMut<Progress>,
    mut players: Query<(Entity, &mut Player, &mut Transform, &mut Velocity)>,
    coins: Query<&Transform, (With<Coin>, Without<Player>)>,
    spikes: Query<(), With<Spikes>>,
    goals: Query<&Transform, (With<Goal>, Without<Player>)>,
) {
    let Ok((entity, mut player, mut transform, mut velocity)) = players.single_mut() else {
        return;
    };
    let mut hurt = transform.translation.y < -4.0;
    for trigger in triggers.read().filter(|trigger| trigger.other == entity) {
        if let Ok(coin) = coins.get(trigger.sensor) {
            commands.entity(trigger.sensor).despawn();
            commands.spawn((sparkle(srgb(1.0, 0.8, 0.3), 14), *coin));
            progress.coins += 1;
            audio.play(sounds.coin);
        }
        hurt |= spikes.contains(trigger.sensor);
        if let Ok(goal) = goals.get(trigger.sensor) {
            if !progress.won {
                progress.won = true;
                commands.spawn((sparkle(srgb(0.6, 0.9, 1.0), 90), *goal));
                audio.play(sounds.win);
            }
        }
    }
    if hurt {
        progress.falls += 1;
        commands.spawn((
            sparkle(srgb(1.0, 0.35, 0.3), 30),
            Transform::from_translation(transform.translation),
        ));
        audio.play_with(
            sounds.hurt,
            Play {
                volume: 0.4,
                pitch: 1.6,
                ..Default::default()
            },
        );
        transform.translation = player.start;
        velocity.linear = Vec3::ZERO;
        player.since_ground = 0.0;
        commands.entity(entity).insert(Teleport);
    }
}

fn restart(
    mut commands: Commands,
    input: Res<Input>,
    mut progress: ResMut<Progress>,
    mut players: Query<(Entity, &Player, &mut Transform, &mut Velocity), Without<Movable>>,
    mut crates: Query<(&Movable, &mut Transform, &mut Velocity), Without<Player>>,
) {
    if !input.key_pressed(KeyCode::KeyR) {
        return;
    }
    progress.won = false;
    for (entity, player, mut transform, mut velocity) in &mut players {
        transform.translation = player.start;
        *velocity = Velocity::default();
        commands.entity(entity).insert(Teleport);
    }
    for (home, mut transform, mut velocity) in &mut crates {
        *transform = Transform::from_translation(home.0);
        *velocity = Velocity::default();
    }
}

fn animate(
    time: Res<Time>,
    players: Query<(&Player, &Velocity, &CharacterState)>,
    mut bodies: Query<(&ChildOf, &mut Transform, &mut Sprite), With<Body>>,
) {
    for (parent, mut transform, mut sprite) in &mut bodies {
        let Ok((player, velocity, state)) = players.get(parent.parent()) else {
            continue;
        };
        if velocity.linear.x.abs() > 0.3 {
            sprite.flip_x = velocity.linear.x < 0.0;
        }
        let pose = if !state.grounded {
            if velocity.linear.y > 0.0 {
                Pose::Jump
            } else {
                Pose::Fall
            }
        } else if velocity.linear.x.abs() > 0.3 {
            if (player.walked * 1.8).fract() > 0.5 {
                Pose::Stride
            } else {
                Pose::Pass
            }
        } else if time.elapsed % 3.2 > 3.05 {
            Pose::Blink
        } else {
            Pose::Stand
        };
        sprite.region = art::pose_region(pose);

        // Stretch while moving fast up or down, and squash just after landing.
        let stretch = if state.grounded {
            0.0
        } else {
            (velocity.linear.y.abs() * 0.016).min(0.2)
        };
        let goal = Vec3::new(1.0 - stretch, 1.0 + stretch, 1.0);
        let blend = 1.0 - (-18.0 * time.delta).exp();
        transform.scale = transform.scale.lerp(goal, blend);
    }
}

fn follow(
    time: Res<Time>,
    window: Res<WindowState>,
    player: Single<&Transform, (With<Player>, Without<Camera>)>,
    mut camera: Single<&mut Transform, With<Camera>>,
) {
    let half_width = VIEW_HEIGHT * 0.5 * window.width as f32 / window.height.max(1) as f32;
    let left = half_width - 0.5;
    let right = (LEVEL[0].len() as f32 - 0.5 - half_width).max(left);
    let goal = Vec3::new(
        player.translation.x.clamp(left, right),
        player.translation.y.clamp(4.5, 7.0),
        0.0,
    );
    let blend = 1.0 - (-7.0 * time.delta).exp();
    camera.translation = camera.translation.lerp(goal, blend);
}

fn move_backdrop(
    camera: Single<&Transform, (With<Camera>, Without<Backdrop>)>,
    mut parts: Query<(&Backdrop, &mut Transform)>,
) {
    for (part, mut transform) in &mut parts {
        transform.translation.x = part.home.x + camera.translation.x * part.follow;
    }
}

fn show_coins(
    progress: Res<Progress>,
    window: Res<WindowState>,
    mut icons: Query<(&CoinIcon, &mut Sprite)>,
    mut counters: Query<(&Counter, &mut Transform)>,
) {
    let view_width = VIEW_HEIGHT * window.width as f32 / window.height.max(1) as f32;
    for (counter, mut transform) in &mut counters {
        let scale = (view_width / counter.0).min(1.0);
        transform.scale = Vec3::new(scale, scale, 1.0);
        // The upper edge stays where it is.
        transform.translation.y = VIEW_HEIGHT * 0.5 - 0.35 - 0.4 * scale;
    }
    for (icon, mut sprite) in &mut icons {
        sprite.color = if icon.0 < progress.coins {
            Vec4::ONE
        } else {
            Vec4::new(0.0, 0.0, 0.0, 0.45)
        };
    }
}

#[allow(clippy::type_complexity)]
fn spin_coins(
    time: Res<Time>,
    mut coins: Query<(&Transform, &mut Sprite), (With<Coin>, Without<Goal>)>,
    mut flags: Query<&mut Sprite, With<Goal>>,
) {
    for (transform, mut sprite) in &mut coins {
        sprite.region =
            art::coin_region(time.elapsed as f32 * 1.1 + transform.translation.x * 0.13);
    }
    for mut sprite in &mut flags {
        sprite.region = art::flag_region(time.elapsed as f32 * 1.6);
    }
}

fn quit(input: Res<Input>, mut exit: ResMut<AppExit>) {
    exit.0 |= input.key_pressed(KeyCode::Escape);
}

/// Finishes the level.
pub fn bot(world: &mut World, _: f32) {
    let Some((x, grounded)) = world
        .query_filtered::<(&Transform, &CharacterState), With<Player>>()
        .iter(world)
        .next()
        .map(|(transform, state)| (transform.translation.x, state.grounded))
    else {
        return;
    };
    let platform = world
        .query_filtered::<&Transform, With<Platform>>()
        .iter(world)
        .next()
        .map_or(0.0, |transform| transform.translation.x);
    let won = world.resource::<Progress>().won;

    // Walk right, and jump from these places.
    let jumps = [
        (3.4, 4.2),
        (15.4, 16.2),
        (20.4, 21.4),
        (27.0, 28.4),
        (35.6, 36.6),
        (41.6, 42.6),
        (50.4, 52.0),
    ];
    let waiting = (41.6..42.7).contains(&x) && !(44.8..46.0).contains(&platform);
    let steering = (42.7..50.4).contains(&x) && platform < 49.4;
    let (left, right) = if won || (waiting && grounded) {
        (false, false)
    } else if steering {
        (x > platform + 0.3, x < platform)
    } else {
        (false, true)
    };
    let jump = grounded && right && jumps.iter().any(|(from, to)| (*from..*to).contains(&x));

    let mut input = world.resource_mut::<Input>();
    // Let go after landing, or the next jump would not count as a new press.
    let held = input.key(KeyCode::Space);
    let jump = jump && !held;
    let jumping = held && !grounded;
    input.set_key(KeyCode::KeyA, left);
    input.set_key(KeyCode::KeyD, right);
    input.set_key(KeyCode::Space, jump || jumping);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_level_can_be_finished() {
        let mut app = App::new();
        app.insert_resource(Audio::silent());
        game(&mut app);
        let mut last_fall = Vec3::ZERO;
        let mut before = Vec3::ZERO;
        let won = crate::play(&mut app, bot, 40.0, |app| {
            let place = app
                .world
                .query_filtered::<&Transform, With<Player>>()
                .single(&app.world)
                .unwrap()
                .translation;
            if place.x < before.x - 3.0 {
                last_fall = before;
            }
            before = place;
            app.world.resource::<Progress>().won
        });
        let progress = app.world.resource::<Progress>();
        assert!(
            won,
            "stuck at {before} after {} falls, the last at {last_fall}",
            progress.falls
        );
        assert!(progress.coins > 0);
    }
}
