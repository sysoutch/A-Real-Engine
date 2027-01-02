use real_physics::{CharacterController, CharacterState, Collider, Velocity};

use super::*;

fn app() -> App {
    let mut app = App::new();
    app.insert_resource(real_audio::Audio::silent());
    app.add_plugin(crate::plugin);
    app.world.spawn((
        Collider::cuboid(Vec3::new(90.0, 1.0, 90.0)),
        Transform::from_xyz(0.0, -0.5, 0.0),
    ));
    app
}

fn walker(app: &mut App, at: Vec3) -> Entity {
    let parts = (
        CharacterController::default(),
        Collider::capsule(0.4, 1.8),
        Swimming::default(),
        Climbing::default(),
        Transform::from_translation(at),
    );
    app.world.spawn(parts).id()
}

/// What a script that only knows how to walk does in every step.
fn walk(app: &mut App, who: Entity, way: Vec3, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        let mut velocity = app.world.get_mut::<Velocity>(who).unwrap();
        velocity.linear = way.with_y(velocity.linear.y);
        app.tick(1.0 / 60.0);
    }
}

fn place(app: &App, who: Entity) -> Vec3 {
    app.world.get::<Transform>(who).unwrap().translation
}

#[test]
fn a_walker_swims_in_deep_water_and_dives() {
    let mut app = app();
    let (mesh, material) = {
        let mesh = Mesh::plane(40.0, 1);
        let mesh = app.world.resource_mut::<Assets<Mesh>>().add(mesh);
        let mut water = Material::water();
        water.params = Vec4::ZERO;
        let mut materials = app.world.resource_mut::<Assets<Material>>();
        (mesh, materials.add(water))
    };
    let water = MeshRenderer { mesh, material };
    let water = (water, Transform::from_xyz(0.0, 4.0, 0.0));
    let water = app.world.spawn(water).id();
    let who = walker(&mut app, Vec3::new(0.0, 6.0, 0.0));
    walk(&mut app, who, Vec3::ZERO, 5.0);
    let state = *app.world.get::<SwimState>(who).unwrap();
    assert!(state.swims);
    // A quarter of it is above the water.
    let head = place(&app, who).y + 0.9;
    assert!((head - 4.0 - 1.8 * 0.24).abs() < 0.15, "{head}");
    walk(&mut app, who, Vec3::X * 6.0, 2.0);
    let far = place(&app, who).x;
    assert!((3.0..7.0).contains(&far), "{far}");

    // Down while a script wants it, and up again afterwards.
    for _ in 0..60 {
        app.world.get_mut::<Velocity>(who).unwrap().linear = Vec3::NEG_Y * 3.0;
        app.tick(1.0 / 60.0);
    }
    assert!(place(&app, who).y < 2.3, "{}", place(&app, who));
    walk(&mut app, who, Vec3::ZERO, 5.0);
    assert!(place(&app, who).y > 3.2);

    app.world.despawn(water);
    walk(&mut app, who, Vec3::ZERO, 3.0);
    assert!(!app.world.get::<SwimState>(who).unwrap().swims);
    assert!(app.world.get::<CharacterState>(who).unwrap().grounded);
}

#[test]
fn a_walker_climbs_a_wall_and_stands_on_top() {
    let mut app = app();
    let wall = (
        Collider::cuboid(Vec3::new(4.0, 4.0, 30.0)),
        Climbable::default(),
        Transform::from_xyz(0.0, 2.0, -17.0),
    );
    app.world.spawn(wall);
    let who = walker(&mut app, Vec3::new(0.0, 0.95, 0.0));
    let climbs = |app: &App| app.world.get::<ClimbState>(who).unwrap().climbs();
    let ahead = Vec3::NEG_Z * 5.0;
    walk(&mut app, who, ahead, 1.2);
    assert!(climbs(&app), "{}", place(&app, who));
    let up = place(&app, who).y;
    assert!(up > 1.3, "{up}");
    // It holds on without falling, and climbs to the side and down.
    walk(&mut app, who, Vec3::ZERO, 0.5);
    assert!((place(&app, who).y - up).abs() < 0.1);
    walk(&mut app, who, Vec3::X * 5.0, 0.4);
    assert!(climbs(&app) && place(&app, who).x > 0.3);
    walk(&mut app, who, Vec3::Z * 5.0, 0.2);
    assert!(climbs(&app) && place(&app, who).y < up - 0.2);
    // To the top.
    walk(&mut app, who, ahead, 2.8);
    let top = place(&app, who);
    assert!(!climbs(&app) && (top.y - 4.9).abs() < 0.1, "{top}");

    // Jumping lets go.
    let who = walker(&mut app, Vec3::new(0.0, 0.95, 0.0));
    walk(&mut app, who, ahead, 1.0);
    let before = place(&app, who).z;
    app.world.get_mut::<Velocity>(who).unwrap().linear.y = 8.0;
    app.tick(1.0 / 60.0);
    walk(&mut app, who, Vec3::ZERO, 0.1);
    assert!(!app.world.get::<ClimbState>(who).unwrap().climbs());
    assert!(place(&app, who).z >= before);
}

#[test]
fn a_walker_rides_a_horse_and_gets_off() {
    let mut app = app();
    let horse = (
        real_props::Figure::of(real_props::FigureKind::Horse),
        CharacterController::default(),
        Collider {
            offset: Vec3::Y * 0.95,
            ..Collider::capsule(0.5, 1.9)
        },
        Mount::default(),
        Transform::from_xyz(2.0, 0.05, 0.0),
    );
    let horse = app.world.spawn(horse).id();
    let who = walker(&mut app, Vec3::new(0.0, 0.95, 0.0));
    walk(&mut app, who, Vec3::ZERO, 0.2);
    assert!(ride(&mut app.world, who, who).is_err());
    ride(&mut app.world, who, horse).unwrap();
    walk(&mut app, who, Vec3::X * 5.0, 2.0);
    let (on, at) = (place(&app, horse), place(&app, who));
    // It turned to where the rider wanted and is faster than people.
    assert!(on.x > 9.0 && on.z.abs() < 4.0, "{on}");
    assert!(
        (at - on).with_y(0.0).length() < 0.4 && at.y > 1.5,
        "{at} {on}"
    );
    let grounded = |app: &App| app.world.get::<CharacterState>(who).unwrap().grounded;
    assert!(grounded(&app));
    app.world.get_mut::<Velocity>(who).unwrap().linear.y += 8.0;
    app.tick(1.0 / 60.0);
    walk(&mut app, who, Vec3::X * 6.0, 0.3);
    assert!(place(&app, horse).y > 0.7 && !grounded(&app));

    // Without a wish, it stops.
    walk(&mut app, who, Vec3::ZERO, 3.0);
    let on = place(&app, horse);
    walk(&mut app, who, Vec3::ZERO, 0.5);
    assert!(
        place(&app, horse).distance(on) < 0.05,
        "{on} {}",
        place(&app, horse)
    );
    get_off(&mut app.world, who);
    walk(&mut app, who, Vec3::ZERO, 0.5);
    let at = place(&app, who);
    let far = (at - on).with_y(0.0).length();
    assert!(
        (0.8..1.5).contains(&far) && (at.y - 0.9).abs() < 0.1,
        "{at} {on}"
    );
    walk(&mut app, who, Vec3::NEG_X * 3.0, 0.5);
    assert!(place(&app, who).x < at.x - 0.8);
    assert!(place(&app, horse).distance(on) < 0.1);
}

#[test]
fn a_horse_that_is_held_for_a_step_keeps_its_speed_but_not_at_a_wall() {
    let mut app = app();
    let horse = (
        CharacterController::default(),
        Collider::capsule(0.5, 1.9),
        Mount {
            seat: Vec3::Y,
            ..Default::default()
        },
        Transform::from_xyz(-15.0, 1.0, 0.0),
    );
    let horse = app.world.spawn(horse).id();
    let who = walker(&mut app, Vec3::new(-17.0, 0.95, 0.0));
    walk(&mut app, who, Vec3::ZERO, 0.2);
    ride(&mut app.world, who, horse).unwrap();
    let speed = |app: &App| app.world.get::<Velocity>(horse).unwrap().linear.x;
    walk(&mut app, who, Vec3::X * 5.0, 1.5);
    let before = speed(&app);
    assert!(before > 5.0, "{before}");
    let hold = |app: &mut App| {
        let mut state = app.world.get_mut::<CharacterState>(horse).unwrap();
        state.velocity = Vec3::ZERO;
        walk(app, who, Vec3::X * 5.0, 1.01 / 60.0);
    };
    hold(&mut app);
    assert!(speed(&app) >= before, "{}", speed(&app));

    let wall = Transform::from_xyz(place(&app, horse).x + 2.0, 2.0, 0.0);
    let wall = (Collider::cuboid(Vec3::new(1.0, 4.0, 20.0)), wall);
    app.world.spawn(wall);
    walk(&mut app, who, Vec3::X * 5.0, 1.0);
    assert!(speed(&app) < 1.5, "{}", speed(&app));
}
