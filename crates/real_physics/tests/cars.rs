//! Cars that really drive.

use bevy_ecs::prelude::*;
use real_engine::prelude::*;
use real_physics::prelude::*;

const DT: f32 = 1.0 / 60.0;
const SIZE: Vec3 = Vec3::new(1.6, 0.6, 3.4);

struct Drive {
    app: App,
    car: Entity,
}

impl Drive {
    /// On ground that rises by `slope` radians to negative Z.
    fn new(car: CarPhysics, slope: f32) -> Self {
        let mut app = App::new();
        app.add_plugin(real_physics::plugin);
        let turn = Quat::from_rotation_x(slope);
        app.world.spawn((
            Transform::from_translation(turn * Vec3::Y * -0.5).with_rotation(turn),
            Collider::cuboid(Vec3::new(2000.0, 1.0, 2000.0)),
        ));
        let place = turn * Vec3::Y * car.ride_height;
        let car = app.world.spawn((
            Transform::from_translation(place).with_rotation(turn),
            RigidBody::dynamic(),
            Collider::cuboid(SIZE).with_friction(0.0),
            car,
        ));
        let car = car.id();
        Self { app, car }
    }

    fn go(&mut self, seconds: f32, throttle: f32, steer: f32, handbrake: bool) -> &mut Self {
        self.app.world.entity_mut(self.car).insert(CarControls {
            throttle,
            steer,
            handbrake,
        });
        for _ in 0..(seconds / DT).round() as u32 {
            self.app.tick(DT);
        }
        self
    }

    fn place(&self) -> Transform {
        *self.app.world.get(self.car).unwrap()
    }

    fn state(&self) -> CarState {
        *self.app.world.get(self.car).unwrap()
    }

    fn velocity(&self) -> Velocity {
        *self.app.world.get(self.car).unwrap()
    }

    /// The angle between where it points and where it goes.
    fn aside(&self) -> f32 {
        let ahead = self.place().rotation * Vec3::NEG_Z;
        self.velocity().linear.angle_between(ahead)
    }

    fn level(&self) -> f32 {
        (self.place().rotation * Vec3::Y).y
    }
}

#[test]
fn it_stands_still_also_on_a_slope() {
    for slope in [0.0f32, 0.35] {
        let mut drive = Drive::new(CarPhysics::default(), slope);
        drive.go(2.0, 0.0, 0.0, false);
        let before = drive.place();
        drive.go(10.0, 0.0, 0.0, false);
        let after = drive.place();
        let moved = after.translation.distance(before.translation);
        assert!(moved < 0.02, "{slope}: {moved}");
        let high = (Quat::from_rotation_x(-slope) * after.translation).y;
        assert!((high - 0.5).abs() < 0.04, "{slope}: {high}");
        assert_eq!(drive.state().grounded, 4);
    }
}

#[test]
fn it_gets_fast_brakes_and_backs_up() {
    let mut drive = Drive::new(CarPhysics::default(), 0.0);
    drive.go(1.0, 1.0, 0.0, false);
    let first = drive.state().speed;
    assert!((7.0..9.5).contains(&first), "{first}");
    drive.go(9.0, 1.0, 0.0, false);
    let top = drive.state().speed;
    assert!((20.5..22.5).contains(&top), "{top}");
    assert!(drive.place().translation.x.abs() < 0.2);
    drive.go(1.0, -1.0, 0.0, false);
    let braked = drive.state().speed;
    assert!((3.0..9.0).contains(&braked), "{braked}");
    drive.go(5.0, -1.0, 0.0, false);
    let back = drive.state().speed;
    assert!((-7.2..-6.0).contains(&back), "{back}");
}

#[test]
fn it_turns_without_falling_over() {
    for driven in [DrivenWheels::Front, DrivenWheels::Back, DrivenWheels::All] {
        for side in [-1.0, 1.0] {
            let car = CarPhysics {
                driven,
                ..Default::default()
            };
            let mut drive = Drive::new(car, 0.0);
            drive.go(4.0, 1.0, 0.0, false);
            for _ in 0..60 {
                drive.go(0.1, 1.0, side, false);
                assert!(drive.level() > 0.95, "{driven:?} {}", drive.level());
            }
            // To the right is a turn around negative Y.
            let spin = drive.velocity().angular.y * -side;
            assert!((0.4..2.5).contains(&spin), "{driven:?} {spin}");
            let aside = drive.aside();
            assert!(aside < 0.45, "{driven:?} {aside}");
            // It leans to the outside of the corner.
            let lean = (drive.place().rotation * Vec3::X).y * side;
            assert!((0.005..0.2).contains(&lean), "{driven:?} {lean}");
        }
    }
}

#[test]
fn the_handbrake_makes_it_drift_and_it_can_be_caught() {
    let mut drive = Drive::new(CarPhysics::default(), 0.0);
    drive.go(4.0, 1.0, 0.0, false);
    let mut most: f32 = 0.0;
    for _ in 0..10 {
        drive.go(0.1, 1.0, 1.0, true);
        most = most.max(drive.aside());
    }
    assert!((0.3..1.6).contains(&most), "{most}");
    assert!(drive.state().sliding > 0.5);
    drive.go(2.5, 1.0, 0.0, false);
    let aside = drive.aside();
    assert!(aside < 0.12, "{aside}");
    assert!(drive.state().speed > 10.0);
}

#[test]
fn it_flies_over_a_ramp_and_lands_on_its_wheels() {
    let mut drive = Drive::new(CarPhysics::default(), 0.0);
    let turn = Quat::from_rotation_x(0.35);
    drive.app.world.spawn((
        Transform::from_xyz(0.0, 0.0, -45.0).with_rotation(turn),
        Collider::cuboid(Vec3::new(6.0, 1.0, 8.0)),
    ));
    let mut flew = false;
    for _ in 0..70 {
        drive.go(0.1, 1.0, 0.0, false);
        flew |= drive.state().grounded == 0;
    }
    assert!(flew);
    assert!(drive.place().translation.z < -60.0);
    assert!(drive.level() > 0.98, "{}", drive.level());
    assert_eq!(drive.state().grounded, 4);
}

#[test]
fn it_rolls_over_a_curb() {
    let mut drive = Drive::new(CarPhysics::default(), 0.0);
    drive.app.world.spawn((
        Transform::from_xyz(0.0, 0.05, -20.0),
        Collider::cuboid(Vec3::new(8.0, 0.1, 10.0)),
    ));
    drive.go(4.0, 0.6, 0.0, false);
    assert!(drive.place().translation.z < -26.0);
    assert!(drive.state().speed > 8.0);
}

#[test]
fn it_gets_back_onto_its_wheels() {
    for turn in [std::f32::consts::PI, 1.6] {
        let mut drive = Drive::new(CarPhysics::default(), 0.0);
        *drive.app.world.get_mut::<Transform>(drive.car).unwrap() =
            Transform::from_xyz(0.0, 1.0, 0.0).with_rotation(Quat::from_rotation_z(turn));
        drive.go(8.0, 0.0, 0.0, false);
        assert!(drive.level() > 0.98, "{turn} {}", drive.level());
        assert_eq!(drive.state().grounded, 4);
    }
}

#[test]
fn it_goes_along_with_what_it_stands_on() {
    let mut app = App::new();
    app.add_plugin(real_physics::plugin);
    app.world.spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBody::kinematic(),
        Velocity::linear(Vec3::X * 2.0),
        Collider::cuboid(Vec3::new(10.0, 1.0, 10.0)),
    ));
    let car = app.world.spawn((
        Transform::from_xyz(0.0, 0.5, 0.0),
        RigidBody::dynamic(),
        Collider::cuboid(SIZE),
        CarPhysics::default(),
    ));
    let car = car.id();
    for _ in 0..180 {
        app.tick(DT);
    }
    let way = app.world.get::<Transform>(car).unwrap().translation.x;
    assert!((5.0..6.1).contains(&way), "{way}");
}

#[test]
fn it_drives_in_a_2d_game_seen_from_above() {
    let mut app = App::new();
    app.add_plugin(real_physics::plugin);
    let car = CarPhysics {
        wheel_base: 1.0,
        wheel_gap: 0.6,
        top_speed: 9.0,
        ..Default::default()
    };
    let body = RigidBody::dynamic().with_gravity_scale(0.0);
    let shape = Collider::rect(Vec2::new(0.7, 1.4));
    let car = app.world.spawn((Dimension::D2, body, shape, car)).id();
    let go = |app: &mut App, steer: f32, handbrake: bool| {
        app.world.entity_mut(car).insert(CarControls {
            throttle: 1.0,
            steer,
            handbrake,
        });
        for _ in 0..90 {
            app.tick(DT);
        }
        let place = *app.world.get::<Transform>(car).unwrap();
        (place, *app.world.get::<CarState>(car).unwrap())
    };
    let (place, state) = go(&mut app, 0.0, false);
    assert!(place.translation.y > 5.0 && place.translation.x.abs() < 0.01);
    assert!(state.speed > 7.0, "{}", state.speed);
    let (place, _) = go(&mut app, 1.0, false);
    assert!(place.translation.x > 0.5, "{:?}", place.translation);
    let (_, state) = go(&mut app, 1.0, true);
    assert!(state.sliding > 0.4, "{}", state.sliding);
}
