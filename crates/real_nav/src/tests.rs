use std::sync::Arc;

use bevy_ecs::prelude::*;
use real_engine::app::App;
use real_engine::glam::{Mat4, Quat, Vec3};
use real_engine::transform::Transform;

use crate::*;

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

fn block(nav: &mut Nav, id: u64, size: Vec3, at: Vec3) {
    turned(nav, id, size, at, Quat::IDENTITY);
}

fn turned(nav: &mut Nav, id: u64, size: Vec3, at: Vec3, rotation: Quat) {
    let shape = Arc::new(Shape::cuboid(size));
    let place = Mat4::from_rotation_translation(rotation, at);
    nav.set_solid(id, Solid { shape, place }, false);
}

/// A floor of 20 by 20 meters at height 0.
fn hall() -> Nav {
    let mut nav = Nav::default();
    block(&mut nav, 1, v(20.0, 1.0, 20.0), v(0.0, -0.5, 0.0));
    nav
}

fn way(nav: &mut Nav, from: Vec3, to: Vec3) -> Way {
    nav.way(&Figure::default(), from, to)
        .expect("both ends are on the ground")
}

#[test]
fn a_way_goes_around_corners_by_the_shortest_line() {
    let mut nav = hall();
    let straight = way(&mut nav, v(-5.0, 0.0, -5.0), v(5.0, 0.0, 3.0));
    assert_eq!(straight.corners.len(), 2, "{straight:?}");
    // A wall with one end free: the line bends at its two corners.
    block(&mut nav, 2, v(1.0, 3.0, 14.0), v(0.0, 1.5, -3.0));
    nav.finish();
    let around = way(&mut nav, v(-5.0, 0.0, 0.0), v(5.0, 0.0, 0.0));
    assert!(around.complete);
    let best = 2.0 * v(4.1, 0.0, 4.4).length() + 1.8;
    assert!(
        (around.length() - best).abs() < 0.4,
        "{} {best}",
        around.length()
    );
    // Its middle keeps the radius away from the wall.
    for corner in &around.corners[1..around.corners.len() - 1] {
        let edge = v(corner.x.clamp(-0.5, 0.5), 0.0, corner.z.min(4.0));
        assert!((0.35..0.6).contains(&corner.distance(edge)), "{corner}");
    }
    // Nobody walks through a wall, onto it, or out of the world.
    let figure = Figure::default();
    let (end, free) = nav
        .straight(&figure, v(-5.0, 0.0, 0.0), v(5.0, 0.0, 0.0))
        .unwrap();
    assert!(!free && (end.x + 0.95).abs() < 0.15, "{end}");
    assert_eq!(nav.nearest(&figure, v(40.0, 0.0, 0.0), 2.0), None);
}

#[test]
fn ways_are_as_short_among_pillars() {
    let mut nav = hall();
    for index in 0..25 {
        let at = v(
            (index % 5) as f32 * 3.5 - 7.0,
            1.0,
            (index / 5) as f32 * 3.5 - 7.0,
        );
        let turn = Quat::from_rotation_y(index as f32);
        turned(&mut nav, 10 + index, v(1.0, 2.0, 1.0), at, turn);
    }
    nav.finish();
    let (from, to) = (v(-9.0, 0.0, -9.0), v(9.0, 0.0, 8.0));
    let found = way(&mut nav, from, to);
    assert!(found.complete);
    let direct = from.distance(to);
    assert!(
        found.length() < direct * 1.12,
        "{} {direct}",
        found.length()
    );
    for pair in found.corners.windows(2) {
        let (_, free) = nav.straight(&Figure::default(), pair[0], pair[1]).unwrap();
        assert!(free, "{pair:?}");
    }
}

#[test]
fn ramps_steps_and_two_floors() {
    let mut nav = hall();
    // An upper floor, and a ramp of 30 degrees that leads there.
    block(&mut nav, 2, v(8.0, 0.4, 20.0), v(6.0, 3.0, 0.0));
    let turn = Quat::from_rotation_z(30_f32.to_radians());
    let long = 3.2 / 30_f32.to_radians().sin();
    let middle = v(2.0, 3.2, 8.0) - turn * v(long * 0.5, 0.1, 0.0);
    turned(&mut nav, 3, v(long, 0.2, 2.0), middle, turn);
    nav.finish();
    let (below, on_top) = (v(6.0, 0.0, -5.0), v(6.0, 3.2, -5.0));
    let up = way(&mut nav, below, on_top);
    assert!(up.complete, "{up:?}");
    assert!(up.length() > 25.0, "{}", up.length());
    let highest = up.corners.last().unwrap();
    assert!((highest.y - 3.2).abs() < 0.05, "{highest}");
    // The height goes on evenly on the ramp.
    let spot = nav
        .nearest(&Figure::default(), v(0.0, 2.0, 8.0), 0.5)
        .unwrap();
    let real = 3.2 - 2.0 * 30_f32.to_radians().tan();
    assert!((spot.y - real).abs() < 0.05, "{spot} {real}");
    // Someone who cannot climb stays below, and so does someone too tall.
    let lame = Figure {
        slope: 0.3,
        ..Default::default()
    };
    assert!(!nav.way(&lame, below, on_top).unwrap().complete);
    let giant = Figure {
        height: 3.5,
        ..Default::default()
    };
    assert!(nav.nearest(&giant, below, 1.0).is_none());

    // Stairs instead of the ramp.
    nav.remove_solid(3);
    nav.finish();
    assert!(!way(&mut nav, below, on_top).complete);
    for step in 0..16 {
        let top = (step + 1) as f32 * 0.2;
        block(
            &mut nav,
            20 + step,
            v(0.35, top, 2.0),
            v(step as f32 * 0.35 - 3.425, top * 0.5, 8.0),
        );
    }
    nav.finish();
    assert!(way(&mut nav, below, on_top).complete);
}

#[test]
fn doors_open_ways_and_only_what_is_near_is_worked_out_again() {
    let mut nav = hall();
    block(&mut nav, 2, v(1.0, 3.0, 9.0), v(0.0, 1.5, -5.5));
    block(&mut nav, 3, v(1.0, 3.0, 9.0), v(0.0, 1.5, 5.5));
    let (from, to) = (v(-5.0, 0.0, 0.0), v(5.0, 0.0, 0.0));
    assert!(
        way(&mut nav, from, to).complete,
        "a door of two meters is open"
    );
    nav.finish();
    let figure = Figure::default();
    let index = nav.mesh_for(&figure);
    let before = nav.mesh(index).version();
    block(&mut nav, 4, v(0.3, 2.5, 2.0), v(0.0, 1.25, 0.0));
    nav.finish();
    let shut = way(&mut nav, from, to);
    assert!(!shut.complete);
    // As close as it gets.
    assert!(shut.corners.last().unwrap().x < -0.2, "{shut:?}");
    let changed = nav.mesh(index).version() - before;
    assert!(changed <= 4, "{changed} tiles");
    nav.remove_solid(4);
    nav.finish();
    assert!(way(&mut nav, from, to).complete);
}

#[test]
fn a_dug_tunnel_leads_through_a_hill() {
    // A hill as ground made of volume is: a surface without an inside.
    let mut nav = Nav::default();
    let grid = |hole: bool| {
        let (mut points, mut triangles) = (Vec::new(), Vec::new());
        let mut quad = |a: Vec3, b: Vec3, c: Vec3, d: Vec3| {
            let first = points.len() as u32;
            points.extend([a, b, c, d]);
            triangles.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
        };
        for x in -20..20 {
            for z in -10..10 {
                let height = |x: i32| if (-4..=4).contains(&x) { 6.0 } else { 0.0 };
                let at = |x: i32, z: i32| v(x as f32, height(x), z as f32);
                if hole && (-2..2).contains(&z) && (-5..5).contains(&x) {
                    // The tunnel has a floor and a ceiling.
                    let low = |x: i32, z: i32| v(x as f32, 0.0, z as f32);
                    quad(low(x, z), low(x, z + 1), low(x + 1, z + 1), low(x + 1, z));
                    if !(-4..4).contains(&x) {
                        continue;
                    }
                    let high = |x: i32, z: i32| v(x as f32, 3.0, z as f32);
                    quad(
                        high(x, z),
                        high(x + 1, z),
                        high(x + 1, z + 1),
                        high(x, z + 1),
                    );
                }
                quad(at(x, z), at(x, z + 1), at(x + 1, z + 1), at(x + 1, z));
            }
        }
        let shape = Arc::new(Shape::new(points, triangles));
        Solid {
            shape,
            place: Mat4::IDENTITY,
        }
    };
    nav.set_solid(1, grid(false), false);
    let (from, to) = (v(-10.0, 0.0, 0.0), v(10.0, 0.0, 0.0));
    assert!(!way(&mut nav, from, to).complete);
    nav.finish();
    nav.change_solid(1, grid(true), false, v(-6.0, -1.0, -3.0), v(6.0, 7.0, 3.0));
    nav.finish();
    let through = way(&mut nav, from, to);
    assert!(through.complete);
    assert!(through.length() < 20.5, "{}", through.length());
}

#[test]
fn flat_worlds_have_ground_everywhere() {
    let mut nav = Nav::default();
    let figure = Figure {
        flat: true,
        ..Default::default()
    };
    let shape = Arc::new(Shape::cuboid(v(1.0, 8.0, 1.0)));
    nav.set_solid(
        1,
        Solid {
            shape,
            place: Mat4::from_translation(v(0.0, 2.0, 0.0)),
        },
        true,
    );
    let found = nav
        .way(&figure, v(-4.0, 1.0, 0.3), v(4.0, 1.0, 0.0))
        .unwrap();
    assert!(found.complete);
    // Its lower end is closer than its upper one.
    let low = found
        .corners
        .iter()
        .map(|corner| corner.y)
        .fold(f32::MAX, f32::min);
    assert!((-2.6..-2.3).contains(&low), "{found:?}");
    assert!(found.corners.iter().all(|corner| corner.z == 0.3));
}

#[test]
fn links_lead_over_gaps() {
    let mut nav = Nav::default();
    block(&mut nav, 1, v(8.0, 1.0, 8.0), v(-6.0, -0.5, 0.0));
    block(&mut nav, 2, v(8.0, 1.0, 8.0), v(6.0, 0.5, 0.0));
    let (from, to) = (v(-8.0, 0.0, 0.0), v(8.0, 1.0, 0.0));
    assert!(!way(&mut nav, from, to).complete);
    let mut link = Link {
        from: v(-2.5, 0.0, 2.0),
        to: v(2.5, 1.0, 2.0),
        both_ways: false,
        kind: LinkKind::Jump,
        height: 1.0,
        cost: 0.0,
    };
    nav.set_links(vec![link]);
    nav.finish();
    assert!(way(&mut nav, from, to).complete);
    assert!(!way(&mut nav, to, from).complete, "only one way");
    link.both_ways = true;
    nav.set_links(vec![link]);
    nav.finish();
    assert!(way(&mut nav, to, from).complete);
    // A jump begins and ends on the ground, and goes over its higher end.
    let at = |part| LinkKind::Jump.at(link.from, link.to, link.height, part);
    assert!((at(0.0) - link.from).length() < 1e-4 && (at(1.0) - link.to).length() < 1e-3);
    let top = (0..100)
        .map(|step| at(step as f32 * 0.01).y)
        .fold(0.0, f32::max);
    assert!((top - 2.0).abs() < 0.01, "{top}");
}

fn game(nav: Nav) -> App {
    let mut app = App::new();
    app.add_plugin(plugin);
    app.insert_resource(nav);
    app
}

fn walker(app: &mut App, at: Vec3, goal: Vec3) -> Entity {
    let entity = app
        .world
        .spawn((Transform::from_translation(at), NavAgent::default()))
        .id();
    app.world
        .get_mut::<NavState>(entity)
        .unwrap()
        .walk_to(Goal::Place(goal));
    entity
}

fn place(app: &App, entity: Entity) -> Vec3 {
    app.world.get::<Transform>(entity).unwrap().translation
}

fn run(app: &mut App, seconds: f32) {
    for _ in 0..(seconds * 60.0) as u32 {
        app.tick(1.0 / 60.0);
        // Many tests at once would leave the background no time.
        app.world.resource_mut::<Nav>().finish();
    }
}

#[test]
fn agents_walk_up_jump_and_arrive() {
    let mut nav = hall();
    block(&mut nav, 2, v(1.0, 3.0, 14.0), v(0.0, 1.5, -3.0));
    block(&mut nav, 3, v(6.0, 1.0, 6.0), v(16.0, 0.5, 0.0));
    let mut app = game(nav);
    app.world.spawn((
        Transform::from_xyz(9.5, 0.0, 0.0),
        NavLink {
            to: v(4.0, 1.0, 0.0),
            ..Default::default()
        },
    ));
    let entity = walker(&mut app, v(-5.0, 0.0, 0.0), v(17.0, 1.0, 1.0));
    let (mut jumped, mut highest) = (false, 0.0_f32);
    for _ in 0..90 {
        run(&mut app, 0.1);
        jumped |= app.world.get::<NavState>(entity).unwrap().is_crossing();
        highest = highest.max(place(&app, entity).y);
    }
    let state = app.world.get::<NavState>(entity).unwrap();
    assert!(state.has_arrived() && !state.is_walking(), "{state:?}");
    assert!(jumped && highest > 1.5, "{highest}");
    assert!(place(&app, entity).distance(v(17.0, 1.0, 1.0)) < 0.3);
}

#[test]
fn followers_keep_their_distance_and_look() {
    let mut app = game(hall());
    let player = app
        .world
        .spawn((Name::new("Player"), Transform::from_xyz(5.0, 1.0, 5.0)))
        .id();
    let agent = NavAgent {
        follow: "Player".into(),
        stop_distance: 2.0,
        ..Default::default()
    };
    let entity = app
        .world
        .spawn((Transform::from_xyz(-6.0, 0.0, -6.0), agent))
        .id();
    run(&mut app, 6.0);
    let far = |app: &App| {
        (place(app, entity) - place(app, player))
            .with_y(0.0)
            .length()
    };
    assert!((1.6..2.2).contains(&far(&app)), "{}", far(&app));
    let look = app.world.get::<Transform>(entity).unwrap().rotation * Vec3::NEG_Z;
    let wanted = (place(&app, player) - place(&app, entity))
        .with_y(0.0)
        .normalize();
    assert!(look.dot(wanted) > 0.98, "{look} {wanted}");
    app.world.get_mut::<Transform>(player).unwrap().translation = v(-7.0, 1.0, 7.0);
    run(&mut app, 6.0);
    assert!((1.6..2.2).contains(&far(&app)), "{}", far(&app));
}

#[test]
fn who_was_nudged_away_goes_back_when_nobody_walks_by() {
    let mut app = game(hall());
    let goal = v(-3.0, 0.0, 5.0);
    let entity = walker(&mut app, v(-6.0, 0.0, 5.0), goal);
    run(&mut app, 3.0);
    let state = |app: &App| app.world.get::<NavState>(entity).unwrap().clone();
    assert!(state(&app).has_arrived());
    // Somebody comes by just then, without touching it.
    let other = walker(&mut app, v(-4.6, 0.0, 6.4), v(-4.6, 0.0, -6.0));
    run(&mut app, 0.1);
    let nudged = goal - Vec3::X * 0.7;
    app.world.get_mut::<Transform>(entity).unwrap().translation = nudged;
    run(&mut app, 0.1);
    let far = |app: &App| place(app, entity).distance(goal);
    assert!(far(&app) > 0.6, "it waits: {}", far(&app));
    for _ in 0..80 {
        run(&mut app, 0.1);
        // Its scripts do not hear a second time that it is there.
        assert!(state(&app).has_arrived() && !state(&app).is_walking());
    }
    assert!(app.world.get::<NavState>(other).unwrap().has_arrived());
    assert!(far(&app) < 0.3, "{}", far(&app));
    // Further away it is on its way again.
    app.world.get_mut::<Transform>(entity).unwrap().translation = goal - Vec3::X * 3.0;
    run(&mut app, 0.1);
    assert!(state(&app).is_walking());
}

#[test]
fn those_that_stand_make_room_for_one_that_cannot_get_through() {
    let mut nav = Nav::default();
    block(&mut nav, 1, v(20.0, 1.0, 20.0), v(0.0, -0.5, 0.0));
    let mut app = game(nav);
    // A row that is a little too close together to walk through.
    for index in 0..9 {
        let at = v(0.0, 0.0, (index - 4) as f32 * 1.57);
        walker(&mut app, at, at);
    }
    run(&mut app, 1.0);
    let goal = v(5.0, 0.0, 0.785);
    let entity = walker(&mut app, v(-0.1, 0.0, 0.785), goal);
    run(&mut app, 8.0);
    let far = place(&app, entity).distance(goal);
    assert!(far < 0.3, "{far}");
}

/// How long a crowd takes is printed with `--nocapture`.
#[test]
fn a_hundred_agents_get_past_each_other() {
    let mut nav = Nav::default();
    // With a limit, it would go differently each time and on each computer.
    nav.budget = f32::INFINITY;
    block(&mut nav, 1, v(32.0, 1.0, 32.0), v(0.0, -0.5, 0.0));
    for index in 0..16 {
        let at = v(
            (index % 4) as f32 * 6.0 - 9.0,
            1.0,
            (index / 4) as f32 * 5.0 - 7.5,
        );
        block(&mut nav, 10 + index, v(1.5, 2.0, 1.0), at);
    }
    let mut app = game(nav);
    let mut crowd = Vec::new();
    for index in 0..100 {
        let side = if index < 50 { 1.0 } else { -1.0 };
        let row = (index % 50 / 17) as f32 * 1.7;
        let at = v(
            (index % 50 % 17) as f32 * 1.7 - 13.6,
            0.0,
            (15.0 - row) * side,
        );
        let goal = at * v(-1.0, 0.0, -1.0);
        crowd.push((walker(&mut app, at, goal), goal));
    }
    run(&mut app, 0.1);
    let started = std::time::Instant::now();
    let (mut slowest, mut steps, mut closest) = (0.0_f32, 0, f32::MAX);
    for _ in 0..40 * 60 {
        let step = std::time::Instant::now();
        app.tick(1.0 / 60.0);
        slowest = slowest.max(step.elapsed().as_secs_f32() * 1000.0);
        steps += 1;
        let places: Vec<Vec3> = crowd.iter().map(|(one, _)| place(&app, *one)).collect();
        for (index, a) in places.iter().enumerate() {
            for b in &places[index + 1..] {
                if a.distance(*b) < closest {
                    closest = a.distance(*b);
                }
            }
        }
    }
    let average = started.elapsed().as_secs_f32() * 1000.0 / steps as f32;
    println!("a step with 100 agents: {average:.2} ms, the slowest {slowest:.2} ms");
    let there = |(one, goal): &&(Entity, Vec3)| place(&app, *one).distance(*goal) < 0.7;
    let there = crowd.iter().filter(there).count();
    println!("{there} are there, the closest two came to {closest:.2} m");
    assert!(there == 100, "{there}");
    assert!(closest > 0.5, "{closest}");
}

#[test]
fn who_was_pushed_aside_goes_back() {
    let mut app = game(hall());
    let home = Vec3::ZERO;
    let stands = walker(&mut app, home, home);
    run(&mut app, 0.5);
    let push = |app: &mut App, far: f32| {
        app.world.get_mut::<Transform>(stands).unwrap().translation = v(far, 0.0, 0.0);
        run(app, 2.0);
        place(app, stands).distance(home)
    };
    // A nudge is no reason to go, but it does not add up either.
    assert!(push(&mut app, 0.15) < 0.2);
    let far = push(&mut app, 0.55);
    assert!(far < 0.3, "{far}");
}

#[test]
fn two_that_stand_let_somebody_through() {
    for gap in [0.7, 0.74, 0.78] {
        let mut nav = hall();
        // A passage with two in it that leave too small a gap.
        block(&mut nav, 2, v(8.0, 2.0, 1.0), v(5.6, 1.0, 0.0));
        block(&mut nav, 3, v(8.0, 2.0, 1.0), v(-5.6, 1.0, 0.0));
        let mut app = game(nav);
        let homes = [-1.0, 1.0].map(|side| v(side * (0.4 + gap * 0.5), 0.0, 0.0));
        let stand = homes.map(|home| walker(&mut app, home, home));
        run(&mut app, 0.5);
        let goal = v(0.0, 0.0, -5.0);
        let one = walker(&mut app, v(0.0, 0.0, 5.0), goal);
        run(&mut app, 12.0);
        let far = place(&app, one).distance(goal);
        assert!(far < 0.3, "{gap}: {far}");
        for (one, home) in stand.into_iter().zip(homes) {
            let far = place(&app, one).distance(home);
            assert!(far < 0.5, "{gap}: {far}");
        }
    }
}
