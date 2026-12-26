use real_engine::prelude::*;
use real_physics::prelude::*;

const STEP: f32 = 1.0 / 60.0;
const BOTH: [Dimension; 2] = [Dimension::D2, Dimension::D3];

fn app() -> App {
    let mut app = App::new();
    app.add_plugin(real_physics::plugin);
    app.world.resource_mut::<Time>().fixed_delta = STEP;
    app
}

/// Runs whole steps. The tiny extra keeps rounding from skipping one.
fn run(app: &mut App, steps: u32) {
    for _ in 0..steps {
        app.tick(STEP * 1.0001);
    }
}

fn floor(app: &mut App, dimension: Dimension) -> Entity {
    app.world
        .spawn((
            Transform::from_xyz(0.0, -0.5, 0.0),
            Collider::cuboid(Vec3::new(40.0, 1.0, 40.0)),
            dimension,
        ))
        .id()
}

fn position(app: &App, entity: Entity) -> Vec3 {
    app.world.get::<Transform>(entity).unwrap().translation
}

fn read<M: Message + Copy>(app: &App) -> Vec<M> {
    let messages = app.world.resource::<Messages<M>>();
    messages.get_cursor().read(messages).copied().collect()
}

#[test]
fn falls_and_lands_in_both_dimensions() {
    for dimension in BOTH {
        let mut app = app();
        let floor = floor(&mut app, dimension);
        let start = Transform::from_xyz(0.0, 2.0, 7.0).with_scale(Vec3::splat(2.0));
        let body = app
            .world
            .spawn((start, RigidBody::dynamic(), Collider::default(), dimension))
            .id();
        let mut started = Vec::new();
        for _ in 0..120 {
            run(&mut app, 1);
            started.extend(read::<CollisionStarted>(&app));
        }
        let end = position(&app, body);
        assert!((end.y - 1.0).abs() < 0.02, "{dimension:?} rests at {end}");
        // The draw layer stays exact in 2D; 3D solving may drift a little.
        let tolerance = if dimension == Dimension::D2 {
            0.0
        } else {
            0.01
        };
        assert!((end.z - 7.0).abs() <= tolerance, "{end}");
        let expected = [floor, body];
        assert!(!started.is_empty());
        assert!(started
            .iter()
            .all(|hit| expected.contains(&hit.a) && expected.contains(&hit.b)));
    }
}

#[test]
fn sensors_report_enter_and_exit() {
    for dimension in BOTH {
        let mut app = app();
        let sensor = app
            .world
            .spawn((Collider::default().as_sensor(), dimension))
            .id();
        let mover = app
            .world
            .spawn((
                Transform::from_xyz(-2.0, 0.0, 0.0),
                RigidBody::kinematic(),
                Velocity::linear(Vec3::X * 6.0),
                Collider::sphere(0.25),
                dimension,
            ))
            .id();
        let (mut started, mut stopped) = (0, 0);
        app.world.init_resource::<Seen>();
        app.add_systems(Stage::Update, count_triggers);
        run(&mut app, 45);
        let seen = app.world.resource::<Seen>();
        started += seen.0.len();
        stopped += seen.1.len();
        assert_eq!((started, stopped), (1, 1), "{dimension:?}");
        assert_eq!(
            seen.0[0],
            TriggerStarted {
                sensor,
                other: mover
            }
        );

        // Despawning inside the sensor also ends the overlap.
        let inside = app
            .world
            .spawn((Collider::sphere(0.25), RigidBody::kinematic(), dimension))
            .id();
        run(&mut app, 2);
        app.world.despawn(inside);
        run(&mut app, 2);
        let seen = app.world.resource::<Seen>();
        let last = TriggerStopped {
            sensor,
            other: inside,
        };
        assert_eq!(seen.1.last(), Some(&last), "{dimension:?}");
    }
}

#[derive(Resource, Default)]
struct Seen(Vec<TriggerStarted>, Vec<TriggerStopped>);

fn count_triggers(
    mut seen: ResMut<Seen>,
    mut started: MessageReader<TriggerStarted>,
    mut stopped: MessageReader<TriggerStopped>,
) {
    seen.0.extend(started.read());
    seen.1.extend(stopped.read());
}

#[test]
fn nothing_leaks_when_entities_go_away() {
    let mut app = app();
    let count = |app: &App| {
        let physics = app.world.resource::<Physics>();
        BOTH.map(|dimension| physics.body_count(dimension))
    };
    let floor = floor(&mut app, Dimension::D3);
    let body = app
        .world
        .spawn((RigidBody::dynamic(), Collider::default()))
        .id();
    let child = app.world.spawn((Collider::sphere(1.0), ChildOf(body))).id();
    app.world.spawn(Joint::fixed(floor, body));
    run(&mut app, 1);
    assert_eq!(count(&app), [0, 2]);
    assert_eq!(app.world.resource::<Physics>().body_of(child), Some(body));

    app.world.entity_mut(body).insert(Dimension::D2);
    run(&mut app, 1);
    assert_eq!(count(&app), [1, 1]);

    // Frames too short for a step must not hide the change.
    app.world.despawn(body);
    app.world.entity_mut(floor).remove::<Collider>();
    for _ in 0..5 {
        app.tick(STEP * 0.1);
    }
    run(&mut app, 1);
    assert_eq!(count(&app), [0, 0]);
}

#[test]
fn queries_find_entities_and_respect_layers() {
    for dimension in BOTH {
        let mut app = app();
        let mut wall = |x: f32, layer: u32| {
            app.world
                .spawn((
                    Transform::from_xyz(x, 0.0, 0.0),
                    Collider::default().with_layers(layer, u32::MAX),
                    dimension,
                ))
                .id()
        };
        let (near, far) = (wall(3.0, 1), wall(6.0, 2));
        run(&mut app, 1);
        let physics = app.world.resource::<Physics>();
        let cast = |filter| physics.raycast(dimension, Vec3::ZERO, Vec3::X * 9.0, 50.0, filter);

        let hit = cast(PhysicsFilter::default()).unwrap();
        assert_eq!((hit.entity, hit.normal), (near, Vec3::NEG_X));
        assert!((hit.distance - 2.5).abs() < 1e-3);
        assert_eq!(cast(PhysicsFilter::mask(2)).unwrap().entity, far);
        let filter = PhysicsFilter::default().excluding(near);
        assert_eq!(cast(filter).unwrap().entity, far);
        let all = PhysicsFilter::default();
        let hits = physics.raycast_all(dimension, Vec3::ZERO, Vec3::X, 50.0, all);
        assert_eq!(hits.len(), 2);

        let ball = ColliderShape::Sphere { radius: 0.5 };
        let (from, turn) = (Vec3::ZERO, Quat::IDENTITY);
        let hit = physics
            .shape_cast(dimension, &ball, from, turn, Vec3::X, 50.0, all)
            .unwrap();
        assert_eq!((hit.entity, hit.normal), (near, Vec3::NEG_X));
        assert!((hit.distance - 2.0).abs() < 1e-2);
        let at = Vec3::X * 5.2;
        assert_eq!(physics.overlap(dimension, &ball, at, turn, all), [far]);
        let at = Vec3::X * 3.2;
        assert_eq!(physics.overlap_point(dimension, at, all), [near]);
    }
}

#[test]
fn interpolation_does_not_feed_back() {
    let mut app = app();
    let velocity = Velocity::linear(Vec3::X * 6.0);
    let body = RigidBody::dynamic().with_gravity_scale(0.0);
    let mover = app.world.spawn((body, velocity, Collider::default())).id();
    run(&mut app, 10);
    let simulated = position(&app, mover);
    assert!((simulated.x - 1.0).abs() < 1e-3);

    app.tick(STEP * 0.5);
    let drawn = app.world.get::<GlobalTransform>(mover).unwrap();
    assert!((drawn.translation().x - 0.95).abs() < 1e-3);
    assert_eq!(position(&app, mover), simulated);

    // A teleport shows up at once, without a smear from the old place.
    app.world.get_mut::<Transform>(mover).unwrap().translation.y = 50.0;
    app.tick(STEP);
    let drawn = app.world.get::<GlobalTransform>(mover).unwrap();
    assert_eq!(drawn.translation().y, 50.0);
}

#[test]
fn impulses_work_on_the_first_step() {
    for dimension in BOTH {
        let mut app = app();
        let forces = ExternalForces {
            impulse: Vec3::X * 3.0,
            ..Default::default()
        };
        let body = RigidBody::dynamic().with_gravity_scale(0.0);
        let entity = app
            .world
            .spawn((body, forces, Collider::default(), dimension))
            .id();
        run(&mut app, 3);
        let velocity = app.world.get::<Velocity>(entity).unwrap();
        assert!((velocity.linear.x - 3.0).abs() < 1e-3, "{velocity:?}");
    }
}

#[test]
fn joints_hold() {
    for dimension in BOTH {
        let mut app = app();
        let anchor = app.world.spawn((RigidBody::fixed(), dimension)).id();
        let mut attach = |joint: fn(Entity, Entity) -> Joint| {
            let body = app
                .world
                .spawn((
                    Transform::from_xyz(1.0, 0.0, 0.0).with_rotation(Quat::from_rotation_z(0.5)),
                    RigidBody::dynamic(),
                    // They all start in the same place.
                    Collider::sphere(0.1).with_layers(1, 0),
                    dimension,
                ))
                .id();
            app.world.spawn(joint(anchor, body));
            body
        };
        let fixed = attach(|a, b| Joint::fixed(a, b).with_anchors(Vec3::X, Vec3::ZERO));
        let hinge = attach(|a, b| {
            let anchor = Quat::from_rotation_z(-0.5) * Vec3::NEG_X;
            Joint::revolute(a, b, Vec3::Z).with_anchors(Vec3::ZERO, anchor)
        });
        let ball = attach(|a, b| {
            let anchor = Quat::from_rotation_z(-0.5) * Vec3::NEG_X;
            Joint::spherical(a, b).with_anchors(Vec3::ZERO, anchor)
        });
        let slider = attach(|a, b| {
            Joint::prismatic(a, b, Vec3::Y)
                .with_anchors(Vec3::X, Vec3::ZERO)
                .with_limits(-0.5, 0.5)
        });
        let spring = attach(|a, b| Joint::spring(a, b, 1.0, 50.0, 1.0));
        run(&mut app, 40);

        let at = |entity| *app.world.get::<Transform>(entity).unwrap();
        let start = Vec3::X;
        assert!(at(fixed).translation.distance(start) < 0.02);
        assert!(at(fixed).rotation.angle_between(Quat::from_rotation_z(0.5)) < 0.02);
        for swinging in [hinge, ball] {
            let place = at(swinging).translation;
            assert!((place.length() - 1.0).abs() < 0.02, "{dimension:?} {place}");
            assert!(place.y < -0.2, "{dimension:?} {place}");
        }
        assert!(at(slider).translation.distance(Vec3::new(1.0, -0.5, 0.0)) < 0.05);
        assert!(at(spring).translation.length() < 2.0);
    }
}

#[test]
fn characters_walk_step_jump_and_push() {
    // Both directions, because Rapier treats them differently in 2D.
    for (dimension, side) in BOTH.into_iter().flat_map(|d| [(d, 1.0), (d, -1.0)]) {
        let case = format!("{dimension:?} side {side}");
        let mut app = app();
        floor(&mut app, dimension);
        let mut block = |x: f32, y: f32, size: Vec3, degrees: f32| {
            let turn = Quat::from_rotation_z((degrees * side).to_radians());
            app.world.spawn((
                Transform::from_xyz(x * side, y, 0.0).with_rotation(turn),
                Collider::cuboid(size),
                dimension,
            ));
        };
        // A low step ahead, a ramp too steep to climb behind.
        block(4.0, 0.1, Vec3::new(4.0, 0.2, 4.0), 0.0);
        block(-5.0, 0.0, Vec3::new(8.0, 1.0, 8.0), -70.0);
        let player = character(&mut app, dimension, Vec3::new(0.0, 1.2, 0.0));

        let (rest, state) = walk(&mut app, player, 0.0, 60);
        assert!(
            state.grounded && (rest.y - 0.92).abs() < 0.02,
            "{case} {rest}"
        );

        for _ in 0..70 {
            let (_, state) = walk(&mut app, player, 3.0 * side, 1);
            assert!(state.grounded, "{case} lost the ground on a step");
        }
        let place = position(&app, player);
        assert!(place.x * side > 2.7, "{case} {place}");
        assert!((place.y - 1.12).abs() < 0.02, "{case} {place}");

        app.world.get_mut::<Velocity>(player).unwrap().linear.y = 5.0;
        let (up, state) = walk(&mut app, player, 0.0, 20);
        assert!(!state.grounded && up.y > 1.9, "{case} {up}");

        let (blocked, _) = walk(&mut app, player, -3.0 * side, 240);
        assert!(blocked.x * side < 0.0, "{case} stuck at {blocked}");
        assert!(blocked.y < 1.0, "{case} climbed to {blocked}");

        let start = Vec3::new(blocked.x + 1.2 * side, 0.5, blocked.z);
        let pushed = app
            .world
            .spawn((
                Transform::from_translation(start),
                RigidBody::dynamic(),
                Collider::default(),
                dimension,
            ))
            .id();
        walk(&mut app, player, 3.0 * side, 60);
        let moved = (position(&app, pushed).x - start.x) * side;
        assert!(moved > 0.5, "{case} pushed by {moved}");
    }
}

#[test]
fn characters_handle_slopes_and_moving_platforms() {
    for (dimension, side) in BOTH.into_iter().flat_map(|d| [(d, 1.0), (d, -1.0)]) {
        let case = format!("{dimension:?} side {side}");
        for degrees in [30.0_f32, 65.0] {
            let mut app = app();
            let turn = Quat::from_rotation_z((degrees * side).to_radians());
            app.world.spawn((
                Transform::default().with_rotation(turn),
                Collider::cuboid(Vec3::new(60.0, 1.0, 60.0)),
                dimension,
            ));
            let player = character(&mut app, dimension, Vec3::Y * 2.5);
            walk(&mut app, player, 0.0, 60);
            let (before, _) = walk(&mut app, player, 0.0, 1);
            let (after, state) = walk(&mut app, player, 0.0, 30);
            let fell = before.y - after.y;
            if degrees < 50.0 {
                assert!(state.grounded && fell.abs() < 0.01, "{case} slid {fell}");
                let (top, _) = walk(&mut app, player, 3.0 * side, 30);
                assert!(top.y > after.y + 0.4, "{case} did not climb: {top}");
                for _ in 0..30 {
                    let (_, state) = walk(&mut app, player, -3.0 * side, 1);
                    assert!(state.grounded, "{case} hopped downhill");
                }
            } else {
                assert!(!state.grounded && fell > 0.5, "{case} stuck, fell {fell}");
            }
        }

        // Rising, level and sinking ones.
        for rise in [0.5, 0.0, -1.0] {
            let case = format!("{case} rise {rise}");
            let mut app = app();
            let platform = app
                .world
                .spawn((
                    RigidBody::kinematic(),
                    Velocity::linear(Vec3::new(2.0 * side, rise, 0.0)),
                    Collider::cuboid(Vec3::new(4.0, 1.0, 4.0)),
                    dimension,
                ))
                .id();
            let player = character(&mut app, dimension, Vec3::Y * 1.42);
            let (_, state) = walk(&mut app, player, 0.0, 60);
            assert_eq!(state.ground, Some(platform), "{case}");
            let offset = position(&app, player) - position(&app, platform);
            assert!(offset.x.abs() < 0.2, "{case} left behind by {offset}");
            assert!((offset.y - 1.42).abs() < 0.05, "{case} {offset}");
        }
    }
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

fn walk(app: &mut App, player: Entity, speed: f32, steps: u32) -> (Vec3, CharacterState) {
    for _ in 0..steps {
        app.world.get_mut::<Velocity>(player).unwrap().linear.x = speed;
        run(app, 1);
    }
    let state = *app.world.get::<CharacterState>(player).unwrap();
    (position(app, player), state)
}
#[test]
fn convex_and_mesh_shapes_collide_and_bad_ones_are_ignored() {
    for dimension in BOTH {
        let mut app = app();
        // In 2D the triangle's area is solid, in 3D the ground lies flat.
        let corners = match dimension {
            Dimension::D2 => [(-9.0, 0.0, 0.0), (9.0, 0.0, 0.0), (0.0, -9.0, 0.0)],
            Dimension::D3 => [(-9.0, 0.0, -9.0), (9.0, 0.0, -9.0), (0.0, 0.0, 9.0)],
        };
        let vertices = corners.map(Vec3::from).to_vec();
        app.world
            .spawn((Collider::mesh(vertices, vec![[0, 1, 2]]), dimension));
        app.world
            .spawn((Collider::mesh(Vec::new(), vec![[0, 1, 2]]), dimension));
        let cube = (0..8).map(|i| {
            let side = |bit: u32| if i & bit == 0 { -0.5 } else { 0.5 };
            Vec3::new(side(1), side(2), side(4))
        });
        let body = app
            .world
            .spawn((
                Transform::from_xyz(0.0, 1.0, 0.0),
                RigidBody::dynamic(),
                Collider::convex(cube.collect()),
                dimension,
            ))
            .id();
        run(&mut app, 90);
        let y = position(&app, body).y;
        assert!((y - 0.5).abs() < 0.03, "{dimension:?} rests at {y}");
    }
}

#[test]
fn settings_survive_saving() {
    let mut world = World::new();
    let (a, b) = (world.spawn_empty().id(), world.spawn_empty().id());
    let joint = Joint::revolute(a, b, Vec3::Z)
        .with_limits(-1.0, 1.0)
        .with_motor(JointMotor::velocity(2.0, 1.0));
    let collider = Collider::convex(vec![Vec3::X, Vec3::Y]).as_sensor();
    let saved = ron::to_string(&(RigidBody::kinematic(), &collider, joint)).unwrap();
    let loaded: (RigidBody, Collider, Joint) = ron::from_str(&saved).unwrap();
    assert_eq!(loaded, (RigidBody::kinematic(), collider, joint));
    let sparse: RigidBody = ron::from_str("(kind: Fixed)").unwrap();
    assert_eq!(sparse, RigidBody::fixed());
}

/// Between two steps, rays must not meet what was removed after the first one:
/// a rock that broke a crate still saw it there, and stopped halfway.
#[test]
fn nothing_meets_what_is_gone() {
    for dimension in BOTH {
        let mut app = app();
        let place = Transform::from_xyz(3.0, 0.0, 0.0);
        let wood = Collider::sphere(0.5);
        let wood = app.world.spawn((wood, place, dimension)).id();
        run(&mut app, 1);
        let meets = |app: &App| {
            let physics = app.world.resource::<Physics>();
            let all = PhysicsFilter::default();
            let hit = physics.raycast(dimension, Vec3::ZERO, Vec3::X, 9.0, all);
            let hits = physics.raycast_all(dimension, Vec3::ZERO, Vec3::X, 9.0, all);
            let point = physics.overlap_point(dimension, Vec3::X * 3.0, all);
            (hit.map(|hit| hit.entity), hits.len(), point.len())
        };
        assert_eq!(meets(&app), (Some(wood), 1, 1));
        app.world.despawn(wood);
        assert_eq!(meets(&app), (None, 0, 0));
        run(&mut app, 1);
        assert_eq!(meets(&app), (None, 0, 0));
    }
}
