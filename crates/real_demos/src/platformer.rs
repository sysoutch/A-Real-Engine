//! A 2D platformer: tiles, coins, spikes, a crate, a moving platform and a goal.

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

/// Builds an image from text, one character per pixel.
fn pixel_art(rows: &[&str]) -> Image {
    let rgba = rows
        .iter()
        .flat_map(|row| row.bytes())
        .flat_map(|pixel| match pixel {
            b'r' => [214, 64, 69, 255],
            b'h' => [92, 52, 38, 255],
            b's' => [246, 201, 160, 255],
            b'k' => [38, 34, 48, 255],
            b'b' => [54, 98, 196, 255],
            b'g' => [112, 196, 82, 255],
            b'G' => [78, 158, 66, 255],
            b'd' => [142, 96, 64, 255],
            b'D' => [116, 76, 54, 255],
            b'y' => [255, 214, 72, 255],
            b'Y' => [255, 244, 176, 255],
            b'o' => [214, 146, 40, 255],
            b'w' => [196, 140, 84, 255],
            b'W' => [148, 98, 56, 255],
            b'i' => [206, 214, 226, 255],
            b'I' => [138, 148, 168, 255],
            _ => [0, 0, 0, 0],
        })
        .collect();
    Image {
        width: rows[0].len() as u32,
        height: rows.len() as u32,
        rgba,
        nearest: true,
    }
}

fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut sounds: ResMut<Assets<Sound>>,
    mut progress: ResMut<Progress>,
) {
    // Two walking frames side by side.
    let player_image = images.add(pixel_art(&[
        "..rrrr....rrrr..",
        ".rrrrrr..rrrrrr.",
        ".hssks...hssks..",
        ".hssss...hssss..",
        "..bbbb....bbbb..",
        ".sbbbbs..sbbbbs.",
        "..b..b....bb.b..",
        "..k..k...k....k.",
    ]));
    let grass_image = images.add(pixel_art(&[
        "gggggggg", "gGggGggg", "GdGGdGGd", "dddddddd", "ddDddddd", "dddddDdd", "dddddddd",
        "dDddddDd",
    ]));
    let dirt_image = images.add(pixel_art(&[
        "dddddddd", "ddddDddd", "dDdddddd", "dddddddd", "ddddddDd", "ddDddddd", "dddddddd",
        "dddddDdd",
    ]));
    let coin_image = images.add(pixel_art(&[
        "..oooo..", ".oyyyyo.", "oyYyyyyo", "oyYyoyyo", "oyYyoyyo", "oyyyyyyo", ".oyyyyo.",
        "..oooo..",
    ]));
    let spike_image = images.add(pixel_art(&[
        "........", "........", "...i....", "...i...i", "..iI..iI", "..iI..iI", ".iiI.iiI",
        ".iiIIiiI",
    ]));
    let crate_image = images.add(pixel_art(&[
        "WWWWWWWW", "WwwwwwWW", "WwwwwWwW", "WwwwWwwW", "WwwWwwwW", "WwWwwwwW", "WWwwwwwW",
        "WWWWWWWW",
    ]));
    let flag_image = images.add(pixel_art(&[
        "kyyyyy..", "kyyyyyyy", "kyyyyy..", "kyy.....", "k.......", "k.......", "k.......",
        "k.......",
    ]));
    let round_image = images.add(disc(128));

    commands.insert_resource(Sounds {
        jump: sounds.add(Synth::jump().into()),
        coin: sounds.add(Synth::coin().into()),
        hurt: sounds.add(Synth::explosion().into()),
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
                    let open = row == 0 || LEVEL[row - 1].as_bytes().get(x) != Some(&b'#');
                    let size = Vec2::new(length as f32, 1.0);
                    commands.spawn((
                        Transform::from_xyz(x as f32 + (length as f32 - 1.0) * 0.5, y, 0.0),
                        Sprite {
                            region: Vec4::new(0.0, 0.0, size.x, 1.0),
                            ..sprite(if open { grass_image } else { dirt_image }, size)
                        },
                        Collider::rect(size),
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
                            region: Vec4::new(0.0, 0.0, 0.5, 1.0),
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
                        sprite(coin_image, Vec2::splat(0.7)),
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
                        Sprite {
                            region: Vec4::new(0.0, 0.0, 6.0, 1.0),
                            ..sprite(crate_image, size)
                        },
                        RigidBody::kinematic(),
                        Collider::rect(size),
                        Dimension::D2,
                    ));
                }
                b'F' => {
                    commands.spawn((
                        Goal,
                        Transform::from_xyz(x as f32, y + 0.5, 1.0),
                        sprite(flag_image, Vec2::splat(2.0)),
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
    for index in 0..progress.total {
        let x = (index as f32 - (progress.total as f32 - 1.0) * 0.5) * 0.55;
        commands.spawn((
            CoinIcon(index),
            Transform::from_xyz(x, VIEW_HEIGHT * 0.5 - 0.6, 90.0),
            sprite(coin_image, Vec2::splat(0.45)),
            ChildOf(camera),
        ));
    }

    // (x, y, width, height, how much it follows the camera, layer, color)
    let mut backdrop = vec![(5.0, 9.0, 2.6, 2.6, 1.0, -90.0, srgb(1.0, 0.95, 0.70))];
    for index in 0..9 {
        let x = index as f32 * 9.0 - 6.0;
        let wobble = (index as f32 * 2.3).sin();
        backdrop.push((
            x,
            -1.0,
            17.0 + wobble * 3.0,
            11.0 + wobble * 2.0,
            0.7,
            -80.0,
            srgb(0.53, 0.75, 0.78),
        ));
        backdrop.push((
            x + 4.0,
            -2.0,
            14.0 - wobble * 3.0,
            9.0,
            0.45,
            -70.0,
            srgb(0.44, 0.70, 0.58),
        ));
        for (dx, dy, size) in [(0.0, 0.0, 1.0), (0.9, 0.25, 1.4), (1.9, 0.0, 1.1)] {
            backdrop.push((
                x + dx,
                8.0 + wobble * 1.2 + dy,
                size * 1.5,
                size,
                0.85,
                -85.0,
                Vec4::ONE,
            ));
        }
    }
    for (x, y, width, height, follow, layer, color) in backdrop {
        let home = Vec3::new(x, y, layer);
        commands.spawn((
            Backdrop { home, follow },
            Transform::from_translation(home),
            Sprite {
                color,
                ..sprite(round_image, Vec2::new(width, height))
            },
        ));
    }
}

/// A white circle with a soft one-pixel edge.
fn disc(size: u32) -> Image {
    let radius = size as f32 * 0.5;
    let rgba = (0..size * size)
        .flat_map(|index| {
            let pixel = Vec2::new((index % size) as f32, (index / size) as f32) + 0.5;
            let inside = radius - pixel.distance(Vec2::splat(radius));
            [255, 255, 255, (inside.clamp(0.0, 1.0) * 255.0) as u8]
        })
        .collect();
    Image {
        width: size,
        height: size,
        rgba,
        nearest: false,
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
        let second = !state.grounded || (player.walked * 1.6).fract() > 0.5;
        let left = if second { 0.5 } else { 0.0 };
        sprite.region = Vec4::new(left, 0.0, left + 0.5, 1.0);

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

fn show_coins(progress: Res<Progress>, mut icons: Query<(&CoinIcon, &mut Sprite)>) {
    for (icon, mut sprite) in &mut icons {
        sprite.color = if icon.0 < progress.coins {
            Vec4::ONE
        } else {
            Vec4::new(0.05, 0.08, 0.15, 0.35)
        };
    }
}

fn spin_coins(time: Res<Time>, mut coins: Query<(&Transform, &mut Sprite), With<Coin>>) {
    for (transform, mut sprite) in &mut coins {
        let turn = (time.elapsed as f32 * 3.5 + transform.translation.x * 0.6).cos();
        sprite.size.x = 0.7 * turn.abs().max(0.15);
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
