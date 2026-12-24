//! Riding on things that move, in both dimensions.

use real_engine::prelude::*;
use real_physics::prelude::*;

const STEP: f32 = 1.0 / 60.0;
/// Middle of a character that stands on something with its top at zero.
const STAND: f32 = 0.92;

/// Where a platform is after this many seconds.
type Way = fn(f32) -> Transform;

/// Who moves the platform.
#[derive(Debug, Clone, Copy, PartialEq)]
enum By {
    /// Code in `FixedUpdate` that sets its place.
    Place,
    /// Code in `FixedUpdate` that sets its speed.
    Speed,
    /// Code that sets its place once per frame, as animations do.
    Frame,
    /// An object above it.
    Parent,
    /// A body above it that moves by its speed.
    Above,
    /// A platform without a body, only with a collider.
    Bare,
}

#[derive(Component)]
struct Platform(Way, By);

#[derive(Resource, Default)]
struct Clock(f32);

fn drive(
    mut clock: ResMut<Clock>,
    mut platforms: Query<(&Platform, &mut Transform, Option<&mut Velocity>)>,
) {
    for (Platform(way, by), mut place, velocity) in &mut platforms {
        let (now, next) = (way(clock.0), way(clock.0 + STEP));
        match (by, velocity) {
            (By::Speed | By::Above, Some(mut velocity)) => {
                let turn = next.rotation * now.rotation.inverse();
                velocity.linear = (next.translation - now.translation) / STEP;
                velocity.angular = turn.to_scaled_axis() / STEP;
            }
            (By::Frame, _) => {}
            _ => *place = next,
        }
    }
    clock.0 += STEP;
}

fn drive_frame(time: Res<Time>, mut platforms: Query<(&Platform, &mut Transform)>) {
    for (Platform(way, by), mut place) in &mut platforms {
        if *by == By::Frame {
            *place = way(time.elapsed as f32);
        }
    }
}

fn new_app() -> App {
    let mut app = App::new();
    app.add_plugin(real_physics::plugin);
    app.world.resource_mut::<Time>().fixed_delta = STEP;
    app.insert_resource(Clock::default());
    app.add_systems(Stage::FixedUpdate, drive);
    app.add_systems(Stage::Update, drive_frame);
    app
}

fn run(app: &mut App, steps: u32) {
    for _ in 0..steps {
        app.tick(STEP * 1.0001);
    }
}

/// Four meters wide, with its top at the height of its way.
fn platform(app: &mut App, dimension: Dimension, way: Way, by: By) -> Entity {
    let collider = Collider::cuboid(Vec3::new(4.0, 1.0, 4.0)).with_offset(Vec3::Y * -0.5);
    let mover = (Platform(way, by), way(0.0));
    let world = &mut app.world;
    match by {
        By::Parent => {
            let parent = world.spawn(mover).id();
            let body = (RigidBody::kinematic(), collider, dimension);
            world.spawn((body, ChildOf(parent))).id()
        }
        By::Above => {
            let parent = world.spawn((mover, RigidBody::kinematic(), dimension));
            let parent = parent.id();
            let body = (RigidBody::kinematic(), collider, dimension);
            world.spawn((body, ChildOf(parent))).id()
        }
        By::Bare => world.spawn((mover, collider, dimension)).id(),
        _ => {
            let body = (RigidBody::kinematic(), collider, dimension);
            world.spawn((mover, body)).id()
        }
    }
}

fn still(app: &mut App, dimension: Dimension, at: Vec3, size: Vec3) -> Entity {
    let place = Transform::from_translation(at);
    app.world
        .spawn((place, Collider::cuboid(size), dimension))
        .id()
}

fn character(app: &mut App, dimension: Dimension, at: Vec3) -> Entity {
    app.world
        .spawn((
            Transform::from_translation(at),
            CharacterController::default(),
            Collider::capsule(0.3, 1.8),
            dimension,
        ))
        .id()
}

fn thing(app: &mut App, dimension: Dimension, at: Vec3, collider: Collider) -> Entity {
    let place = Transform::from_translation(at);
    app.world
        .spawn((place, RigidBody::dynamic(), collider, dimension))
        .id()
}

fn place(app: &App, entity: Entity) -> Vec3 {
    app.world.get::<Transform>(entity).unwrap().translation
}

fn state(app: &App, entity: Entity) -> CharacterState {
    *app.world.get(entity).unwrap()
}

fn set_speed(app: &mut App, entity: Entity, speed: Vec3) {
    app.world.get_mut::<Velocity>(entity).unwrap().linear = speed;
}

/// Where something is drawn, as seen from the platform.
fn drawn(app: &App, platform: Entity, rider: Entity) -> Transform {
    let matrix = |entity| app.world.get::<GlobalTransform>(entity).unwrap().0;
    let seen = matrix(platform).inverse() * matrix(rider);
    let (_, rotation, translation) = seen.to_scale_rotation_translation();
    Transform::from_translation(translation).with_rotation(rotation)
}

fn there_and_back(time: f32, speed: f32) -> f32 {
    1.0 - (time * speed).cos()
}

/// One radian per second, after two seconds.
fn softly(time: f32) -> f32 {
    if time < 2.0 {
        time * time / 4.0
    } else {
        time - 1.0
    }
}

/// Turns, tilts and moves in all directions. Nothing begins with a jerk, which
/// boxes would slip on.
const WAYS: [(&str, Way); 7] = [
    ("sideways", |t| {
        Transform::from_xyz(2.0 * there_and_back(t, 1.2), 0.0, 0.0)
    }),
    ("up and down", |t| {
        Transform::from_xyz(0.0, 1.5 * there_and_back(t, 1.5), 0.0)
    }),
    ("fast lift", |t| {
        Transform::from_xyz(0.0, 3.0 * there_and_back(t, 2.0), 0.0)
    }),
    ("circle upright", |t| {
        let angle = softly(t);
        Transform::from_xyz(1.5 * angle.sin(), 1.5 - 1.5 * angle.cos(), 0.0)
    }),
    ("circle flat", |t| {
        let angle = softly(t);
        Transform::from_xyz(1.5 * angle.sin(), 0.0, 1.5 - 1.5 * angle.cos())
    }),
    ("turns", |t| {
        Transform::default().with_rotation(Quat::from_rotation_y(softly(t)))
    }),
    ("tilts", |t| {
        let turn = Quat::from_rotation_z(0.08 * there_and_back(t, 1.5));
        Transform::default().with_rotation(turn)
    }),
];

const FRAMES: [f32; 3] = [60.0, 144.0, 31.0];

/// Everything that is wrong with riding in this dimension.
fn check_riding(dimension: Dimension) -> Vec<String> {
    let mut wrong = Vec::new();
    let flat = dimension == Dimension::D2;
    for (name, way) in WAYS {
        if flat && matches!(name, "circle flat" | "turns") {
            continue;
        }
        for by in [
            By::Place,
            By::Speed,
            By::Frame,
            By::Parent,
            By::Above,
            By::Bare,
        ] {
            for frames in FRAMES {
                let case = format!("{dimension:?} {name} by {by:?} at {frames}");
                let mut app = new_app();
                let platform = platform(&mut app, dimension, way, by);
                let z = |z: f32| if flat { 0.0 } else { z };
                let walker = character(&mut app, dimension, Vec3::new(-1.2, STAND, 0.0));
                let size = Collider::cuboid(Vec3::splat(0.5));
                let boxes = [0.25, 0.75, 1.25].map(|y| {
                    let at = Vec3::new(0.6, y, z(0.8));
                    thing(&mut app, dimension, at, size.clone())
                });
                let ball = Collider::sphere(0.25);
                let ball = thing(&mut app, dimension, Vec3::new(1.4, 0.25, z(-0.8)), ball);
                let riders = [
                    ("character", walker),
                    ("box", boxes[0]),
                    ("stack", boxes[2]),
                    ("ball", ball),
                ];
                for _ in 0..(frames * 0.5) as u32 {
                    app.tick(1.0 / frames);
                }
                let first = riders.map(|(_, rider)| drawn(&app, platform, rider));
                let mut last = first;
                let (mut far, mut shake, mut turned) = ([0.0_f32; 4], [0.0_f32; 4], 0.0_f32);
                let mut lost = 0;
                for _ in 0..(frames * 6.0) as u32 {
                    app.tick(1.0 / frames);
                    lost += !state(&app, walker).grounded as u32;
                    for (i, (_, rider)) in riders.iter().enumerate() {
                        let now = drawn(&app, platform, *rider);
                        far[i] = far[i].max(now.translation.distance(first[i].translation));
                        shake[i] = shake[i].max(now.translation.distance(last[i].translation));
                        last[i] = now;
                    }
                    if name == "turns" {
                        turned = turned.max(last[0].rotation.angle_between(first[0].rotation));
                    }
                }
                for (i, (rider, _)) in riders.iter().enumerate() {
                    // This lift falls faster than things do, and balls roll.
                    let falls = name == "fast lift" && *rider != "character";
                    let rolls = *rider == "ball" && name != "up and down";
                    if falls || rolls {
                        continue;
                    }
                    // Boxes creep a little when what they stand on tilts, and a
                    // character stays upright on it.
                    let (most, jerk) = match (*rider, name) {
                        ("character", "tilts") => (0.17, 0.01),
                        ("character", _) => (0.01, 0.003),
                        _ => (0.06, 0.012),
                    };
                    if far[i] > most || shake[i] > jerk {
                        let (far, shake) = (far[i], shake[i]);
                        wrong.push(format!(
                            "{case}: {rider} went {far:.3} away, in jerks of {shake:.4}"
                        ));
                    }
                }
                if lost > 0 {
                    wrong.push(format!("{case}: {lost} frames in the air"));
                }
                if turned > 0.03 {
                    wrong.push(format!("{case}: the character looks {turned:.2} aside"));
                }
            }
        }
    }
    wrong
}

/// Jumps, walls, gaps, presses and platforms that are suddenly elsewhere.
fn check_moves(dimension: Dimension) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut check = |right: bool, text: String| {
        if !right {
            wrong.push(format!("{dimension:?} {text}"));
        }
    };
    const LEFT: Way = |t| Transform::from_xyz(-3.0 * t, 0.0, 0.0);
    const RISING: Way = |t| Transform::from_xyz(0.0, 2.0 * t, 0.0);
    let start = Vec3::Y * STAND;

    // A jump keeps the speed of the platform, walking is relative to it.
    for by in [By::Place, By::Speed, By::Frame] {
        let mut app = new_app();
        let platform = platform(&mut app, dimension, LEFT, by);
        let walker = character(&mut app, dimension, start);
        run(&mut app, 10);
        let before = place(&app, walker) - place(&app, platform);
        for _ in 0..30 {
            set_speed(&mut app, walker, Vec3::X * 2.0);
            run(&mut app, 1);
        }
        let walked = place(&app, walker) - place(&app, platform) - before;
        check(
            (walked.x - 1.0).abs() < 0.05,
            format!("{by:?} walked {walked}"),
        );
        let before = place(&app, walker) - place(&app, platform);
        set_speed(&mut app, walker, Vec3::Y * 4.0);
        run(&mut app, 20);
        let up = state(&app, walker);
        let moved = place(&app, walker) - place(&app, platform) - before;
        check(
            !up.grounded && moved.x.abs() < 0.1 && moved.y > 0.6,
            format!("{by:?} jump went {moved}"),
        );
        run(&mut app, 60);
        let moved = place(&app, walker) - place(&app, platform) - before;
        let down = state(&app, walker).grounded;
        check(
            down && moved.x.abs() < 0.1,
            format!("{by:?} landed {moved}"),
        );
    }
    let mut high = [0.0_f32; 2];
    for (high, way) in high
        .iter_mut()
        .zip([|_| Transform::default(), RISING as Way])
    {
        let mut app = new_app();
        platform(&mut app, dimension, way, By::Place);
        let walker = character(&mut app, dimension, start);
        run(&mut app, 30);
        let from = place(&app, walker).y;
        set_speed(&mut app, walker, Vec3::Y * 5.0);
        run(&mut app, 24);
        *high = place(&app, walker).y - from;
    }
    let more = high[1] - high[0];
    check(
        (more - 0.8).abs() < 0.1,
        format!("a lift added {more} to a jump"),
    );

    // From a moving platform to the ground beside it, and back.
    for side in [1.0, -1.0] {
        let mut app = new_app();
        const SHAKES: Way = |t| Transform::from_xyz(0.0, 0.0, 0.8 * (t * 2.0).sin());
        const SLOW: Way = |t| Transform::from_xyz(0.0, 0.05 * (t * 4.0).sin(), 0.0);
        let way = if dimension == Dimension::D2 {
            SLOW
        } else {
            SHAKES
        };
        platform(&mut app, dimension, way, By::Place);
        let wide = Vec3::new(8.0, 1.0, 8.0);
        still(&mut app, dimension, Vec3::new(6.01 * side, -0.5, 0.0), wide);
        let walker = character(&mut app, dimension, start);
        run(&mut app, 20);
        let mut lost = 0;
        for step in 0..180 {
            let speed = if step < 90 { 3.0 } else { -3.0 };
            set_speed(&mut app, walker, Vec3::X * speed * side);
            run(&mut app, 1);
            lost += !state(&app, walker).grounded as u32;
        }
        check(
            lost == 0,
            format!("lost the ground {lost} times on the way"),
        );
    }

    // A wall pushes, and stays out of the character.
    for by in [By::Place, By::Speed, By::Frame] {
        let mut app = new_app();
        still(
            &mut app,
            dimension,
            Vec3::Y * -0.5,
            Vec3::new(40.0, 1.0, 9.0),
        );
        const WALL: Way = |t| Transform::from_xyz(4.0 - 3.0 * t, 1.6, 0.0);
        let wall = platform(&mut app, dimension, WALL, by);
        let walker = character(&mut app, dimension, start);
        let mut deep = 0.0_f32;
        for _ in 0..120 {
            run(&mut app, 1);
            deep = deep.max(drawn(&app, wall, walker).translation.x + 2.3);
        }
        let at = place(&app, walker);
        check(
            deep < 0.01 && at.x < -3.0 && (at.y - STAND).abs() < 0.02,
            format!("{by:?} wall went {deep} into the character at {at}"),
        );
    }

    // A press comes down on a thin floor, and a lift goes up to a thin ceiling.
    for (way, height) in [
        (
            (|t| Transform::from_xyz(0.0, (3.5 - 1.5 * t).max(1.2), 0.0)) as Way,
            None,
        ),
        (
            |t| Transform::from_xyz(0.0, (1.5 * t).min(1.5), 0.0),
            Some(2.6),
        ),
    ] {
        let mut app = new_app();
        let thin = Vec3::new(20.0, 0.1, 20.0);
        still(&mut app, dimension, Vec3::Y * -1.1, thin);
        if let Some(height) = height {
            still(&mut app, dimension, Vec3::Y * height, thin);
        } else {
            still(&mut app, dimension, Vec3::Y * -0.05, thin);
        }
        platform(&mut app, dimension, way, By::Place);
        let walker = character(&mut app, dimension, start);
        let (mut low, mut high, mut fast) = (f32::MAX, f32::MIN, 0.0_f32);
        let mut last = start;
        for _ in 0..240 {
            run(&mut app, 1);
            let now = place(&app, walker);
            (low, high) = (low.min(now.y), high.max(now.y));
            fast = fast.max(now.distance(last));
            last = now;
        }
        let (least, most) = height.map_or((0.85, 9.0), |height| (-0.2, height - 0.9));
        check(
            low > least && high < most && fast < 0.5,
            format!("squeezed between {low} and {high}, {fast} in one step"),
        );
    }

    // A platform that is suddenly elsewhere throws nothing, and takes nobody
    // along.
    for by in [By::Place, By::Frame, By::Parent, By::Bare] {
        for reset in [
            (|t| Transform::from_xyz(if t < 1.0 { 0.0 } else { 8.0 }, 0.0, 0.0)) as Way,
            |t| Transform::from_xyz(0.0, if t < 1.0 { 0.0 } else { 1.0 }, 0.0),
            |t| Transform::from_xyz(0.0, if t < 1.0 { 0.0 } else { -6.0 }, 0.0),
        ] {
            let mut app = new_app();
            platform(&mut app, dimension, reset, by);
            let walker = character(&mut app, dimension, start - Vec3::X);
            let cube = Collider::cuboid(Vec3::splat(0.5));
            let cube = thing(&mut app, dimension, Vec3::new(1.0, 0.25, 0.0), cube);
            let mut fast = 0.0_f32;
            let mut last = [walker, cube].map(|rider| place(&app, rider));
            for _ in 0..90 {
                run(&mut app, 1);
                let now = [walker, cube].map(|rider| place(&app, rider));
                for i in 0..2 {
                    // Falling is fine, flying is not.
                    let way = now[i] - last[i];
                    let way = Vec3::new(way.x, way.y.max(0.0), way.z);
                    fast = fast.max(way.length() / STEP);
                }
                last = now;
            }
            let speed = app.world.get::<Velocity>(cube).unwrap().linear;
            let thrown = speed.x.abs().max(speed.y);
            let end = place(&app, cube) - Vec3::X;
            check(
                thrown < 1.0 && end.x.abs() < 0.5 && end.y < 2.0,
                format!("{by:?} reset threw a box to {end} at {speed}"),
            );
            check(
                (last[0].x + 1.0).abs() < 0.7 && last[0].y < 3.0,
                format!("{by:?} reset threw the character to {}", last[0]),
            );
        }
    }

    // A raft that floats, held by springs of force, with somebody on it.
    let mut app = new_app();
    let raft = Collider::cuboid(Vec3::new(4.0, 0.5, 4.0)).with_offset(Vec3::Y * -0.25);
    let body = RigidBody {
        additional_mass: 800.0,
        ..RigidBody::dynamic().with_gravity_scale(0.0)
    };
    let body = body.with_locked_rotation();
    let raft = app.world.spawn((body, raft, dimension)).id();
    let walker = character(&mut app, dimension, Vec3::new(-0.5, STAND, 0.0));
    let cube = Collider::cuboid(Vec3::splat(0.5));
    let cube = thing(&mut app, dimension, Vec3::new(1.0, 0.25, 0.0), cube);
    let (mut lost, mut far, mut shake) = (0, 0.0_f32, 0.0_f32);
    let (mut first, mut last) = ([Vec3::ZERO; 2], [Vec3::ZERO; 2]);
    for step in 0..400 {
        let time = step as f32 * STEP;
        let (at, speed) = (place(&app, raft), app.world.get::<Velocity>(raft).unwrap());
        let goal = Vec3::new(
            1.5 * there_and_back(time, 1.2),
            0.3 * (time * 2.0).sin(),
            0.0,
        );
        let force = (goal - at) * 40000.0 - speed.linear * 8000.0;
        app.world.entity_mut(raft).insert(ExternalForces {
            force,
            ..Default::default()
        });
        run(&mut app, 1);
        let now = [walker, cube].map(|rider| drawn(&app, raft, rider).translation);
        if step == 60 {
            first = now;
        } else if step > 60 {
            lost += !state(&app, walker).grounded as u32;
            for i in 0..2 {
                far = far.max(now[i].distance(first[i]));
                shake = shake.max(now[i].distance(last[i]));
            }
        }
        last = now;
    }
    check(
        lost == 0 && far < 0.04 && shake < 0.005 && place(&app, raft).x > 0.0,
        format!("raft: {lost} steps in the air, {far} away in jerks of {shake}"),
    );

    // A player that is made a child of the platform rides just the same.
    let mut app = new_app();
    let platform = platform(&mut app, dimension, LEFT, By::Place);
    let walker = character(&mut app, dimension, start);
    app.world.entity_mut(walker).insert(ChildOf(platform));
    run(&mut app, 60);
    let at = drawn(&app, platform, walker).translation;
    let down = state(&app, walker).grounded;
    check(
        down && at.distance(start) < 0.02,
        format!("a child went to {at}"),
    );
    wrong
}

fn check(dimension: Dimension) {
    let wrong = [check_riding(dimension), check_moves(dimension)].concat();
    assert!(wrong.is_empty(), "{}\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn platforms_carry_in_2d() {
    check(Dimension::D2);
}

#[test]
fn platforms_carry_in_3d() {
    check(Dimension::D3);
}
