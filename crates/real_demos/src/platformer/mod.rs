//! A 2D platformer: coins, spikes, crabs, a crate, a moving platform, torches
//! that are lit on the way, and a goal. It has two looks, see [`ArtStyle`], and
//! lamps and shadows that work in both.

mod art;
mod pictures;
mod scenery;

use bevy_ecs::prelude::*;
use real_audio::{Audio, AudioSettings, Play, Sound, Synth};
use real_engine::prelude::*;
use real_particles::{presets, Blend, Burst, Curve, EmitterSettings, ParticleEmitter, Shape};
use real_physics::prelude::*;

use pictures::add_pair;
use scenery::{Daytime, Lamp, PageSky};

/// `#` ground, `P` start, `o` coin, `^` spikes, `B` crate, `M` moving platform,
/// `F` goal. One character is one meter. After changing the ground, run
/// `python crates/real_demos/tools/platformer_pictures.py scenes`.
pub const LEVEL: [&str; 10] = [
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
    /// Where a fall ends: at the last torch, or at the start.
    start: Vec3,
    home: Vec3,
    since_ground: f32,
    since_jump_press: f32,
    fall_speed: f32,
    walked: f32,
}

/// The picture of the hero, and how far the hero is in a jump of joy.
#[derive(Component, Default)]
struct Body {
    cheered: f32,
}

/// Things that are not the player, so that both can be used at once.
type Others<T> = (With<T>, Without<Player>);

/// Walks to and fro, and does not like to be jumped on.
#[derive(Component)]
struct Crab {
    from: f32,
    to: f32,
    speed: f32,
}

/// Burns once the hero was here. Falls end at the last one.
#[derive(Component)]
struct Torch {
    burning: bool,
    /// How high the ground is that it stands on.
    ground: f32,
}

/// A dark spot on the ground below something.
#[derive(Component)]
struct Blot {
    below: Entity,
    width: f32,
}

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
        .add_plugin(real_runtime::footsteps::plugin)
        .add_plugin(real_audio::plugin)
        .insert_resource(PhysicsSettings {
            gravity_2d: Vec2::new(0.0, GRAVITY),
            ..Default::default()
        })
        .insert_resource(Progress::default())
        .insert_resource(Daytime::default())
        .insert_resource(PageSky::default())
        .add_systems(Stage::Startup, setup)
        .add_systems(
            Stage::FixedUpdate,
            (
                move_platforms,
                walk,
                walk_crabs,
                light_torches,
                touch,
                restart,
            )
                .chain(),
        )
        .add_systems(
            Stage::Update,
            (
                animate,
                follow,
                scenery::move_backdrop,
                show_coins,
                spin_coins,
                put_blots,
                (quit, switch_music),
            )
                .chain(),
        )
        .add_systems(
            Stage::Update,
            (
                scenery::choose_daytime,
                scenery::paint_daytime,
                scenery::light_lamps,
                scenery::flow,
            )
                .chain(),
        );
}

/// Whether there is ground at this row and column of the level. Left of the
/// level and below it the ground goes on.
pub fn is_ground(row: i32, x: i32) -> bool {
    let row = row.min(LEVEL.len() as i32 - 1);
    row >= 0 && LEVEL[row as usize].as_bytes().get(x.max(0) as usize) == Some(&b'#')
}

/// How high the ground is below this place.
fn ground_below(place: Vec2) -> Option<f32> {
    let x = place.x.round() as i32;
    let first = LEVEL.len() as i32 - 1 - place.y.round() as i32;
    let row = (first..LEVEL.len() as i32).find(|row| is_ground(*row, x))?;
    Some(LEVEL.len() as f32 - 0.5 - row as f32)
}

/// Pictures of the hero side by side, and where each movement begins.
const HERO_FRAMES: u32 = 18;
const HERO_RUN: u32 = 4;
const HERO_JUMP: u32 = 12;
const HERO_FALL: u32 = 13;
const HERO_CHEER: u32 = 14;
/// Five jumps of joy, then the hero just stands there.
const CHEER_SECONDS: f32 = 5.0 / 1.4;
/// How far the grass in front reaches over the feet of things.
const GRASS_RAISED: f32 = 4.0 / art::PIXELS as f32;
const COIN_FRAMES: u32 = 8;
const FLAG_FRAMES: u32 = 8;
/// How loud the music is.
const MUSIC: f32 = 0.6;
/// Where torches stand, and on what height.
const TORCHES: [(f32, f32); 4] = [(9.0, 1.5), (24.0, 2.5), (33.0, 1.5), (39.8, 1.5)];
/// Where crabs walk.
const CRABS: [(f32, f32, f32); 3] = [(9.6, 14.2, 1.5), (30.9, 35.2, 1.5), (53.9, 56.0, 2.5)];

fn setup(world: &mut World) {
    let pictures = pictures::load(world);
    let blot = add_pair(world, art::blot());
    let mut sounds = world.resource_mut::<Assets<Sound>>();
    let sounds = Sounds {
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
    };
    world.insert_resource(sounds);
    let music = Sound::streamed(&include_bytes!("music.ogg")[..]).expect("the music is complete");
    let music = world.resource_mut::<Assets<Sound>>().add(music);
    world.resource_mut::<Audio>().play_music(music, 2.0);
    world.resource_mut::<AudioSettings>().music = MUSIC;

    for (name, [left, bottom, right, top]) in pictures::pieces() {
        // The grass at the edge is in front of whoever walks there.
        // It reaches over their feet, so that they stand in it.
        let (z, raised) = match name.starts_with("front") {
            true => (12.0, GRASS_RAISED),
            false => (0.0, 0.0),
        };
        world.spawn((
            Transform::from_xyz((left + right) * 0.5, (bottom + top) * 0.5 + raised, z),
            Sprite {
                size: Vec2::new(right - left, top - bottom),
                ..pictures.get(name).sprite()
            },
        ));
    }

    let mut total = 0;
    let mut blots = Vec::new();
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
                    world.spawn((
                        Transform::from_xyz(x as f32 + (length as f32 - 1.0) * 0.5, y, 0.0),
                        Collider::rect(Vec2::new(length as f32, 1.0)),
                        Dimension::D2,
                    ));
                    x += length;
                    continue;
                }
                b'P' => {
                    let start = Vec3::new(x as f32, y, 5.0);
                    let player = world
                        .spawn((
                            Player {
                                start,
                                home: start,
                                since_jump_press: 1.0,
                                ..Default::default()
                            },
                            at(5.0),
                            CharacterController::default(),
                            Collider::capsule(0.36, 0.96),
                            // Dust in the color of what it runs on.
                            real_runtime::Footsteps::default(),
                            Dimension::D2,
                            Shadow2d {
                                size: Some(Vec2::new(0.5, 1.0)),
                                round: true,
                                ..Default::default()
                            },
                        ))
                        .id();
                    // A child, so that squashing it does not change the collider.
                    world.spawn((
                        Body::default(),
                        Transform::default(),
                        pictures.get("hero").frame(HERO_FRAMES),
                        ChildOf(player),
                    ));
                    // Goes along, so that it is never too dark to jump.
                    world.spawn((
                        Lamp {
                            bright: (0.35, 0.75),
                            flicker: 0.03,
                        },
                        Light2d {
                            color: Vec3::new(1.0, 0.80, 0.52),
                            range: 4.6,
                            height: 1.4,
                            shadows: 0.0,
                            ..Default::default()
                        },
                        Transform::from_xyz(0.25, 0.35, 0.0),
                        ChildOf(player),
                    ));
                    blots.push((player, 0.95));
                }
                b'o' => {
                    total += 1;
                    world.spawn((
                        Coin,
                        at(2.0),
                        Sprite {
                            color: Vec4::new(1.5, 1.4, 1.2, 1.0),
                            ..pictures.get("coin").frame(COIN_FRAMES)
                        },
                        Collider::circle(0.4).as_sensor(),
                        Dimension::D2,
                    ));
                }
                b'^' => {
                    let picture = pictures.get("spikes");
                    world.spawn((
                        Spikes,
                        at(1.0),
                        Collider::rect(Vec2::new(0.7, 0.5))
                            .with_offset(Vec3::new(0.0, -0.25, 0.0))
                            .as_sensor(),
                        Dimension::D2,
                    ));
                    // As much higher as the grass in front, or it would hide them.
                    let bottom = y - 0.56 + GRASS_RAISED;
                    world.spawn((
                        Transform::from_xyz(x as f32, bottom + picture.size.y * 0.5, 1.0),
                        picture.sprite(),
                    ));
                }
                b'B' => {
                    let crate_box = world
                        .spawn((
                            Movable(at(1.0).translation),
                            at(1.0),
                            Sprite {
                                size: Vec2::splat(1.0),
                                ..pictures.get("crate").sprite()
                            },
                            Shadow2d::default(),
                            RigidBody::dynamic(),
                            Collider::rect(Vec2::splat(0.96)),
                            Dimension::D2,
                        ))
                        .id();
                    blots.push((crate_box, 1.3));
                }
                b'M' => {
                    let size = Vec2::new(3.0, 0.5);
                    let picture = pictures.get("raft");
                    world.spawn((
                        Platform {
                            center: x as f32 + 0.5,
                            reach: 2.6,
                        },
                        Transform::from_xyz(x as f32 + 0.5, y + 0.25, 1.0),
                        Sprite {
                            size: Vec2::new(3.0, picture.size.y),
                            ..picture.sprite()
                        },
                        Shadow2d {
                            size: Some(Vec2::new(2.9, 0.35)),
                            ..Default::default()
                        },
                        RigidBody::kinematic(),
                        Collider::rect(size),
                        Dimension::D2,
                    ));
                }
                b'F' => {
                    world.spawn((
                        Goal,
                        Transform::from_xyz(x as f32, y + 0.45, 1.0),
                        pictures.get("flag").frame(FLAG_FRAMES),
                        Collider::rect(Vec2::new(1.0, 2.0)).as_sensor(),
                        Dimension::D2,
                    ));
                }
                _ => {}
            }
            x += 1;
        }
    }
    world.resource_mut::<Progress>().total = total;

    for (x, ground) in TORCHES {
        let picture = pictures.get("brazier");
        world.spawn((
            Torch {
                burning: false,
                ground,
            },
            Transform::from_xyz(x, ground + picture.size.y * 0.5 - 0.05, 0.6),
            picture.sprite(),
        ));
    }
    for (index, (from, to, ground)) in CRABS.into_iter().enumerate() {
        let picture = pictures.get("crab");
        let crab = world
            .spawn((
                Crab {
                    from,
                    to,
                    speed: if index % 2 == 0 { 1.5 } else { -1.5 },
                },
                Transform::from_xyz(to, ground + picture.size.y * 0.5 - 0.06, 3.0),
                picture.sprite(),
                Shadow2d {
                    size: Some(Vec2::new(0.7, 0.5)),
                    round: true,
                    ..Default::default()
                },
            ))
            .id();
        blots.push((crab, 1.3));
    }
    for (below, width) in blots {
        world.spawn((
            Blot { below, width },
            Transform::from_xyz(0.0, -50.0, 0.5),
            Sprite {
                unlit: true,
                ..blot.sprite()
            },
        ));
    }

    let camera = world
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
    let plate_size = Vec2::new(total as f32 * spacing + 0.45, 0.875);
    let plate = add_pair(world, art::plate((plate_size.x * 16.0) as u32));
    let counter = world
        .spawn((
            Counter(plate_size.x + 0.6),
            Transform::from_xyz(0.0, VIEW_HEIGHT * 0.5 - 0.75, 89.0),
            ChildOf(camera),
        ))
        .id();
    world.spawn((
        Transform::default(),
        Sprite {
            unlit: true,
            ..plate.sprite()
        },
        ChildOf(counter),
    ));
    for index in 0..total {
        let x = (index as f32 - (total as f32 - 1.0) * 0.5) * spacing;
        world.spawn((
            CoinIcon(index),
            Transform::from_xyz(x, 0.0, 1.0),
            Sprite {
                size: Vec2::splat(0.5),
                unlit: true,
                ..pictures.get("coin").frame(COIN_FRAMES)
            },
            ChildOf(counter),
        ));
    }
    scenery::build(world, &pictures, camera);
    world.insert_resource(pictures);
}

fn walk(
    time: Res<Time>,
    input: Res<Input>,
    sounds: Res<Sounds>,
    mut audio: ResMut<Audio>,
    mut players: Query<(&mut Player, &mut Velocity, &CharacterState)>,
) {
    let step = time.fixed_delta;
    let keys = input.key_axis(KeyCode::KeyA, KeyCode::KeyD)
        + input.key_axis(KeyCode::ArrowLeft, KeyCode::ArrowRight)
        + input.pad_axis(GamepadAxis::LeftStickX);
    let wanted = keys.clamp(-1.0, 1.0) * WALK_SPEED;
    let pressed = input.key_pressed(KeyCode::Space) || input.pad_pressed(GamepadButton::South);
    let held = input.key(KeyCode::Space) || input.pad(GamepadButton::South);

    for (mut player, mut velocity, state) in &mut players {
        // Turning on the ground is quick; in the air there is less control.
        let change = if state.grounded { 70.0 } else { 45.0 } * step;
        velocity.linear.x += (wanted - velocity.linear.x).clamp(-change, change);

        player.since_jump_press += step;
        if pressed {
            player.since_jump_press = 0.0;
        }
        if state.grounded {
            if player.since_ground > 0.15 && player.fall_speed < -5.0 {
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
    goals: Query<&Transform, Others<Goal>>,
    crabs: Query<(Entity, &Transform), Others<Crab>>,
) {
    let Ok((entity, mut player, mut transform, mut velocity)) = players.single_mut() else {
        return;
    };
    let drowned = transform.translation.y < -0.9;
    let mut hurt = drowned;
    if drowned {
        commands.spawn((
            ParticleEmitter::new(presets::splash().in_2d()),
            Transform::from_translation(transform.translation.with_y(-0.3).with_z(13.0)),
        ));
    }
    for (crab, place) in &crabs {
        let away = transform.translation - place.translation;
        if away.x.abs() > 0.72 || away.y.abs() > 0.80 {
            continue;
        }
        if velocity.linear.y < -1.0 && away.y > 0.2 {
            commands.entity(crab).despawn();
            commands.spawn((sparkle(srgb(1.0, 0.45, 0.3), 24), *place));
            puff(&mut commands, place.translation);
            velocity.linear.y = JUMP_SPEED * 0.8;
            player.since_ground = 1.0;
            audio.play_with(
                sounds.land,
                Play {
                    volume: 0.7,
                    pitch: 1.5,
                    ..Default::default()
                },
            );
        } else {
            hurt = true;
        }
    }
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
        // Back at a torch, the flag is ahead again.
        progress.won = false;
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
    mut players: Query<(Entity, &mut Player, &mut Transform, &mut Velocity), Without<Movable>>,
    mut crates: Query<(&Movable, &mut Transform, &mut Velocity), Without<Player>>,
) {
    if !input.key_pressed(KeyCode::KeyR) {
        return;
    }
    progress.won = false;
    for (entity, mut player, mut transform, mut velocity) in &mut players {
        player.start = player.home;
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
    progress: Res<Progress>,
    mut bodies: Query<(&ChildOf, &mut Body, &mut Transform, &mut Sprite)>,
) {
    for (parent, mut body, mut transform, mut sprite) in &mut bodies {
        let Ok((player, velocity, state)) = players.get(parent.parent()) else {
            continue;
        };
        if velocity.linear.x.abs() > 0.3 {
            sprite.flip_x = velocity.linear.x < 0.0;
        }
        if !progress.won {
            body.cheered = 0.0;
        } else if state.grounded {
            body.cheered += time.delta;
        }
        let step = |speed: f32, count: u32| (speed * count as f32) as u32 % count;
        let frame = if !state.grounded {
            if velocity.linear.y > 0.0 {
                HERO_JUMP
            } else {
                HERO_FALL
            }
        } else if velocity.linear.x.abs() > 0.3 {
            // Two steps take about this many meters.
            HERO_RUN + step(player.walked / 2.6, 8)
        } else if (0.0..CHEER_SECONDS).contains(&body.cheered) && progress.won {
            HERO_CHEER + step(body.cheered * 1.4, 4)
        } else {
            step(time.elapsed as f32 * 0.5, 4)
        };
        sprite.region = art::cell(frame, HERO_FRAMES);

        // Stretch while moving fast up or down, and squash just after landing.
        let stretch = if state.grounded {
            0.0
        } else {
            (velocity.linear.y.abs() * 0.016).min(0.2)
        };
        let stretch = stretch * 0.6;
        let goal = Vec3::new(1.0 - stretch, 1.0 + stretch, 1.0);
        let blend = 1.0 - (-18.0 * time.delta).exp();
        transform.scale = transform.scale.lerp(goal, blend);
        // The feet are a little above the lower edge of the picture.
        transform.translation.y = sprite.size.y * 0.46 * transform.scale.y - 0.5;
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
        sprite.region = turned(
            time.elapsed as f32 * 0.9 + transform.translation.x * 0.13,
            COIN_FRAMES,
        );
    }
    for mut sprite in &mut flags {
        sprite.region = turned(time.elapsed as f32 * 1.1, FLAG_FRAMES);
    }
}

/// The picture for a moment of something that repeats after 1.
fn turned(turn: f32, count: u32) -> Vec4 {
    art::cell((turn.rem_euclid(1.0) * count as f32) as u32 % count, count)
}

fn walk_crabs(time: Res<Time>, mut crabs: Query<(&mut Crab, &mut Transform)>) {
    for (mut crab, mut transform) in &mut crabs {
        let mut place = transform.translation;
        place.x += crab.speed * time.fixed_delta;
        if place.x < crab.from || place.x > crab.to {
            place.x = place.x.clamp(crab.from, crab.to);
            crab.speed = -crab.speed;
        }
        transform.translation = place;
        // It rocks from one side to the other as it goes.
        let rock = (place.x * 9.0).sin();
        transform.rotation = Quat::from_rotation_z(rock * 0.09);
        transform.scale = Vec3::new(1.0, 1.0 + 0.05 * (place.x * 18.0).cos(), 1.0);
    }
}

fn light_torches(
    mut commands: Commands,
    sounds: Res<Sounds>,
    mut audio: ResMut<Audio>,
    mut players: Query<(&mut Player, &Transform)>,
    mut torches: Query<(Entity, &mut Torch, &Transform)>,
) {
    for (mut player, place) in &mut players {
        for (entity, mut torch, at) in &mut torches {
            let away = (place.translation - at.translation).truncate();
            if torch.burning || away.x.abs() > 0.8 || away.y.abs() > 2.0 {
                continue;
            }
            torch.burning = true;
            player.start = Vec3::new(at.translation.x, torch.ground + 0.5, player.home.z);
            audio.play_with(
                sounds.coin,
                Play {
                    volume: 0.5,
                    pitch: 0.6,
                    ..Default::default()
                },
            );
            let tip = Transform::from_xyz(0.0, 0.42, 0.2);
            commands.spawn((ParticleEmitter::new(scenery::flame()), tip, ChildOf(entity)));
            commands.spawn((
                Lamp {
                    bright: (0.45, 1.5),
                    flicker: 0.12,
                },
                Light2d {
                    color: Vec3::new(1.0, 0.56, 0.20),
                    range: 6.5,
                    height: 1.0,
                    shadows: 0.75,
                    softness: 0.35,
                    ..Default::default()
                },
                Transform::from_xyz(0.0, 0.7, 0.0),
                ChildOf(entity),
            ));
            commands.spawn((
                sparkle(srgb(1.0, 0.7, 0.3), 20),
                Transform::from_translation(at.translation + Vec3::Y * 0.6),
            ));
        }
    }
}

/// Spots get smaller the higher something is above the ground.
fn put_blots(
    mut commands: Commands,
    places: Query<&Transform, Without<Blot>>,
    mut blots: Query<(Entity, &Blot, &mut Transform, &mut Sprite)>,
) {
    for (entity, blot, mut transform, mut sprite) in &mut blots {
        let Ok(place) = places.get(blot.below) else {
            commands.entity(entity).despawn();
            continue;
        };
        let place = place.translation;
        let ground = ground_below(place.truncate());
        let near = ground.map_or(0.0, |ground| {
            (1.0 - (place.y - ground - 0.5) / 4.0).clamp(0.0, 1.0)
        });
        sprite.color.w = near;
        sprite.size.x = blot.width * (0.5 + 0.5 * near);
        transform.translation.x = place.x;
        transform.translation.y = ground.unwrap_or(-50.0);
    }
}

fn switch_music(input: Res<Input>, mut settings: ResMut<AudioSettings>) {
    if input.key_pressed(KeyCode::KeyM) {
        settings.music = MUSIC - settings.music;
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
    // And over crabs.
    let crab = world
        .query_filtered::<&Transform, With<Crab>>()
        .iter(world)
        .any(|place| (0.3..2.0).contains(&(place.translation.x - x)));
    let jump =
        grounded && right && (crab || jumps.iter().any(|(from, to)| (*from..*to).contains(&x)));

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

        // A fall afterwards ends the cheering, and the flag counts again.
        let mut places = app.world.query_filtered::<&mut Transform, With<Player>>();
        places.single_mut(&mut app.world).unwrap().translation.y = -2.0;
        for _ in 0..4 {
            app.tick(1.0 / 60.0);
        }
        assert!(!app.world.resource::<Progress>().won);
    }

    #[test]
    fn the_platform_takes_the_player_along() {
        let mut app = App::new();
        app.insert_resource(Audio::silent());
        game(&mut app);
        app.tick(1.0 / 60.0);
        let mut platforms = app.world.query_filtered::<Entity, With<Platform>>();
        let platform = platforms.iter(&app.world).next().unwrap();
        let mut players = app.world.query_filtered::<Entity, With<Player>>();
        let player = players.single(&app.world).unwrap();
        let place = |app: &App, entity| app.world.get::<Transform>(entity).unwrap().translation;
        let over = place(&app, platform) + Vec3::Y * 1.5;
        let mut transform = app.world.get_mut::<Transform>(player).unwrap();
        (transform.translation.x, transform.translation.y) = (over.x, over.y);
        for _ in 0..77 {
            app.tick(1.0 / 77.0);
        }
        let apart = |app: &App| (place(app, player) - place(app, platform)).truncate();
        let (first, from) = (apart(&app), place(&app, platform).x);
        let mut went = 0.0_f32;
        for _ in 0..600 {
            app.tick(1.0 / 77.0);
            let far = apart(&app).distance(first);
            let state = app.world.get::<CharacterState>(player).unwrap();
            assert!(far < 0.01 && state.grounded, "{far} away, {state:?}");
            went = went.max((place(&app, platform).x - from).abs());
        }
        assert!(went > 2.0, "it only went {went}");
    }
}
