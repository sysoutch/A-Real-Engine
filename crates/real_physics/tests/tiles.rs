//! Levels made of tiles: nobody gets caught between two of them, and some hold
//! up only what comes from above.

use real_engine::glam::{BVec3, IVec2, Vec2};
use real_engine::prelude::*;
use real_physics::*;

const STEP: f32 = 1.0 / 60.0;

fn app() -> App {
    let mut app = App::new();
    app.add_plugin(real_physics::plugin);
    app.world.resource_mut::<Time>().fixed_delta = STEP;
    app
}

fn spawn(app: &mut App, shape: ColliderShape) -> Entity {
    let collider = Collider::new(shape).with_friction(0.0);
    app.world.spawn((collider, Dimension::D2)).id()
}

/// Filled between two places, both included, in two blocks that meet at 32.
fn ground(app: &mut App, from: IVec2, to: IVec2) {
    let all = (from.x..=to.x).flat_map(|x| (from.y..=to.y).map(move |y| IVec2::new(x, y)));
    let (left, right): (Vec<_>, Vec<_>) = all.partition(|at| at.x < 32);
    let near = |cells: &[IVec2], x| cells.iter().copied().filter(|at| at.x == x).collect();
    let blocks = [
        (left.clone(), near(&right, 32)),
        (right.clone(), near(&left, 31)),
    ];
    for (cells, border) in blocks.into_iter().filter(|(cells, _)| !cells.is_empty()) {
        let size = Vec2::ONE;
        spawn(
            app,
            ColliderShape::Cells {
                cells,
                border,
                size,
            },
        );
    }
}

fn thing(app: &mut App, shape: Collider, at: Vec2, speed: Vec2) -> Entity {
    let body = RigidBody::dynamic();
    let velocity = Velocity::linear(speed.extend(0.0));
    let place = Transform::from_translation(at.extend(0.0));
    app.world
        .spawn((
            body,
            shape.with_friction(0.0),
            Dimension::D2,
            velocity,
            place,
        ))
        .id()
}

fn figure(app: &mut App, shape: Collider, at: Vec2) -> Entity {
    let place = Transform::from_translation(at.extend(0.0));
    let controller = CharacterController::default();
    app.world
        .spawn((controller, shape, Dimension::D2, place))
        .id()
}

fn shapes() -> [Collider; 3] {
    [
        Collider::capsule(0.3, 1.0),
        Collider::rect(Vec2::new(0.6, 1.0)),
        Collider::circle(0.5),
    ]
}

fn at(app: &App, entity: Entity) -> Vec2 {
    app.world
        .get::<Transform>(entity)
        .unwrap()
        .translation
        .truncate()
}

fn walk(app: &mut App, entity: Entity, speed: f32, steps: u32) {
    for _ in 0..steps {
        app.world.get_mut::<Velocity>(entity).unwrap().linear.x = speed;
        app.tick(STEP * 1.0001);
    }
}

#[test]
fn nothing_is_caught_between_tiles() {
    for shape in shapes() {
        let mut app = app();
        ground(&mut app, IVec2::new(-2, -2), IVec2::new(70, -1));
        let walker = figure(&mut app, shape.clone(), Vec2::new(0.5, 0.53));
        app.tick(STEP * 1.0001);
        for speed in [6.3, 21.0] {
            let from = at(&app, walker);
            walk(&mut app, walker, speed, 120);
            let to = at(&app, walker);
            assert!(
                (to.x - from.x - speed * 2.0).abs() < 0.05,
                "{shape:?} {from} {to}"
            );
            assert!((to.y - 0.52).abs() < 0.02, "{shape:?} {to}");
        }
        // Things that slide keep going, and do not hop.
        let slider = thing(
            &mut app,
            shape.clone(),
            Vec2::new(0.5, 0.501),
            Vec2::new(12.0, 0.0),
        );
        app.world
            .get_mut::<RigidBody>(slider)
            .unwrap()
            .lock_rotation = BVec3::TRUE;
        app.world.despawn(walker);
        for _ in 0..240 {
            app.tick(STEP * 1.0001);
            assert!(
                (at(&app, slider).y - 0.5).abs() < 0.02,
                "{shape:?} {}",
                at(&app, slider)
            );
        }
        assert!(at(&app, slider).x > 47.5, "{shape:?} {}", at(&app, slider));
    }
}

#[test]
fn walls_of_tiles_are_smooth() {
    for shape in shapes() {
        let mut app = app();
        ground(&mut app, IVec2::new(2, -40), IVec2::new(3, 40));
        let faller = figure(&mut app, shape.clone(), Vec2::new(1.0, 20.0));
        // It falls as far as it would without a wall that it runs against.
        let free = figure(&mut app, shape.clone(), Vec2::new(-30.0, 20.0));
        walk(&mut app, faller, 5.0, 90);
        let (faller, free) = (at(&app, faller), at(&app, free));
        assert!((faller.y - free.y).abs() < 0.3, "{shape:?} {faller} {free}");
        assert!(faller.x < 1.75 && faller.x > 1.4, "{shape:?} {faller}");
    }
}

#[test]
fn figures_walk_over_hills() {
    for shape in &shapes()[..2] {
        let mut app = app();
        // Up three tiles, along, and down again.
        ground(&mut app, IVec2::new(-5, -2), IVec2::new(30, -1));
        let mut cells = Vec::new();
        let mut parts = Vec::new();
        for y in 0..3 {
            cells.extend((6 + y..15 - y).map(|x| IVec2::new(x, y)));
            let row = y as f32;
            let (a, b) = (5.0 + row, 15.0 - row);
            parts.push(vec![
                Vec3::new(a, row, 0.0),
                Vec3::new(a + 1.0, row, 0.0),
                Vec3::new(a + 1.0, row + 1.0, 0.0),
            ]);
            parts.push(vec![
                Vec3::new(b, row, 0.0),
                Vec3::new(b + 1.0, row, 0.0),
                Vec3::new(b, row + 1.0, 0.0),
            ]);
        }
        let size = Vec2::ONE;
        // The high sides of slopes go over into the tiles next to them.
        let border = (0..3)
            .flat_map(|y| [IVec2::new(5 + y, y), IVec2::new(15 - y, y)])
            .collect();
        spawn(
            &mut app,
            ColliderShape::Cells {
                cells,
                border,
                size,
            },
        );
        spawn(&mut app, ColliderShape::Parts { parts });
        let walker = figure(&mut app, shape.clone(), Vec2::new(0.0, 0.53));
        let mut highest = 0.0f32;
        for _ in 0..400 {
            let before = at(&app, walker).x;
            walk(&mut app, walker, 4.0, 1);
            let now = at(&app, walker);
            assert!(
                now.x > before + 0.01 || now.x < 0.2,
                "{shape:?} stands at {now}"
            );
            highest = highest.max(now.y);
        }
        assert!((3.4..3.7).contains(&highest), "{shape:?} {highest}");
        let end = at(&app, walker);
        assert!(
            end.x > 18.0 && (end.y - 0.52).abs() < 0.03,
            "{shape:?} {end}"
        );
    }
}

#[test]
fn ledges_hold_only_what_comes_from_above() {
    let mut app = app();
    ground(&mut app, IVec2::new(-9, -1), IVec2::new(9, -1));
    let ledge = Collider::rect(Vec2::new(18.0, 0.2)).as_one_way();
    app.world
        .spawn((ledge, Dimension::D2, Transform::from_xyz(0.0, 1.9, 0.0)));
    let walker = figure(&mut app, Collider::capsule(0.3, 1.0), Vec2::new(0.0, 0.53));
    let crate_box = thing(
        &mut app,
        Collider::rect(Vec2::splat(0.6)),
        Vec2::new(-4.0, 4.0),
        Vec2::ZERO,
    );
    let ball = thing(
        &mut app,
        Collider::circle(0.3),
        Vec2::new(5.0, 0.5),
        Vec2::new(0.0, 9.0),
    );
    app.tick(STEP * 1.0001);
    // Up through it, and it stands on top.
    app.world.get_mut::<Velocity>(walker).unwrap().linear.y = 8.0;
    let mut highest = Vec2::ZERO;
    for _ in 0..150 {
        app.tick(STEP * 1.0001);
        highest = highest.max(Vec2::new(at(&app, walker).y, at(&app, ball).y));
    }
    assert!(highest.x > 3.3 && highest.y > 3.5, "{highest}");
    let (on, lies, fell) = (at(&app, walker), at(&app, crate_box), at(&app, ball));
    assert!((on.y - 2.52).abs() < 0.03, "{on}");
    assert!((lies.y - 2.3).abs() < 0.03, "{lies}");
    assert!((fell.y - 2.3).abs() < 0.03, "{fell}");
    assert!(app.world.get::<CharacterState>(walker).unwrap().grounded);
    // It walks on it, and down through it when it wants to.
    walk(&mut app, walker, 3.0, 60);
    assert!((at(&app, walker).y - 2.52).abs() < 0.03 && at(&app, walker).x > 2.9);
    app.world
        .get_mut::<CharacterController>(walker)
        .unwrap()
        .fall_through = true;
    for _ in 0..60 {
        app.tick(STEP * 1.0001);
    }
    assert!(
        (at(&app, walker).y - 0.52).abs() < 0.03,
        "{}",
        at(&app, walker)
    );
}
