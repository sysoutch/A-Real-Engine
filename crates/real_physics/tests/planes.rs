//! Airplanes that really fly.

use bevy_ecs::prelude::*;
use real_engine::prelude::*;
use real_physics::prelude::*;

const DT: f32 = 1.0 / 60.0;

struct Flight {
    app: App,
    plane: Entity,
    flat: bool,
}

impl Flight {
    /// Standing on the ground, or at a height with a speed.
    fn new(plane: PlanePhysics, flat: bool, start: Option<(f32, f32)>) -> Self {
        let mut app = App::new();
        app.add_plugin(real_physics::plugin);
        let dimension = if flat { Dimension::D2 } else { Dimension::D3 };
        app.world.spawn((
            Transform::from_xyz(0.0, -0.5, 0.0),
            Collider::cuboid(Vec3::new(20_000.0, 1.0, 20_000.0)),
            dimension,
        ));
        let (height, speed) = start.unwrap_or((plane.ride_height, 0.0));
        let ahead = if flat { Vec3::X } else { Vec3::NEG_Z };
        let size = match flat {
            true => Vec3::new(5.0, 0.9, 1.0),
            false => Vec3::new(1.0, 0.9, 5.0),
        };
        let velocity = Velocity {
            linear: ahead * speed,
            angular: Vec3::ZERO,
        };
        let body = (RigidBody::dynamic(), Collider::cuboid(size), velocity);
        let place = Transform::from_xyz(0.0, height, 0.0);
        let plane = app.world.spawn((place, dimension, body, plane)).id();
        Self { app, plane, flat }
    }

    fn go(&mut self, seconds: f32, controls: PlaneControls) -> PlaneState {
        self.app.world.entity_mut(self.plane).insert(controls);
        for _ in 0..(seconds / DT).round() as u32 {
            self.app.tick(DT);
            assert!(self.place().translation.is_finite());
        }
        self.state()
    }

    fn place(&self) -> Transform {
        *self.app.world.get(self.plane).unwrap()
    }

    fn state(&self) -> PlaneState {
        *self.app.world.get(self.plane).unwrap()
    }

    fn ahead(&self) -> Vec3 {
        self.place().rotation * if self.flat { Vec3::X } else { Vec3::NEG_Z }
    }

    fn height(&self) -> f32 {
        self.place().translation.y
    }
}

fn full() -> PlaneControls {
    PlaneControls {
        throttle: 1.0,
        ..Default::default()
    }
}

#[test]
fn it_stands_still_and_waits() {
    for tail_wheel in [false, true] {
        for flat in [false, true] {
            let plane = PlanePhysics {
                tail_wheel,
                ..Default::default()
            };
            let mut flight = Flight::new(plane, flat, None);
            let state = flight.go(3.0, PlaneControls::default());
            let place = flight.place().translation;
            assert_eq!(state.grounded, 3);
            assert!((place.y - plane.ride_height).abs() < 0.05, "{place}");
            assert!(place.with_y(0.0).length() < 0.05, "{place}");
            assert!(flight.ahead().y.abs() < 0.03, "{}", flight.ahead());
            assert_eq!(state.stalled, 0.0);
        }
    }
}

#[test]
fn it_takes_off_when_the_pilot_pulls_and_lands_again() {
    for flat in [false, true] {
        let plane = PlanePhysics::default();
        let mut flight = Flight::new(plane, flat, None);
        let state = flight.go(2.6, full());
        assert!(state.grounded > 0 && state.speed > plane.stall_speed);
        let pull = PlaneControls {
            pitch: 0.6,
            ..full()
        };
        flight.go(2.0, pull);
        let state = flight.go(3.0, full());
        println!("flat {flat}: {} m up, {} m/s", flight.height(), state.speed);
        assert!(flight.height() > 12.0 && state.grounded == 0);
        assert!(state.stalled < 0.1);

        // Down with little throttle and flaps, and up a little at the ground.
        let mut sinks: f32 = 0.0;
        for _ in 0..3000 {
            let low = flight.height() - plane.ride_height;
            let state = flight.state();
            let wanted = if low < 5.0 { -1.0 } else { -4.0 };
            let controls = PlaneControls {
                throttle: 0.15,
                pitch: ((wanted - state.climb) * 0.12).clamp(-0.5, 0.8),
                flaps: 1.0,
                brake: state.grounded > 1,
                ..Default::default()
            };
            if state.grounded == 0 {
                sinks = state.climb;
            }
            flight.go(DT, controls);
        }
        let state = flight.go(
            4.0,
            PlaneControls {
                brake: true,
                ..Default::default()
            },
        );
        println!("touched down with {sinks} m/s, now {state:?}");
        assert!(sinks > -2.5, "{sinks}");
        assert!(state.grounded == 3 && state.speed < 0.3, "{state:?}");
    }
}

#[test]
fn it_flies_level_at_its_top_speed() {
    let plane = PlanePhysics::default();
    let mut flight = Flight::new(plane, false, Some((200.0, 25.0)));
    let state = flight.go(30.0, full());
    println!("{} m/s at {} m", state.speed, flight.height());
    assert!((state.speed / plane.top_speed - 1.0).abs() < 0.06);
    assert!((flight.height() - 200.0).abs() < 15.0);
}

#[test]
fn it_glides_without_its_engine() {
    let plane = PlanePhysics::default();
    let mut flight = Flight::new(plane, false, Some((300.0, 25.0)));
    let state = flight.go(20.0, PlaneControls::default());
    let place = flight.place().translation;
    let ratio = -place.z / (300.0 - place.y);
    println!("{} m/s, {} m ahead for each down", state.speed, ratio);
    assert!(state.speed > plane.stall_speed && state.stalled < 0.2);
    assert!(ratio > 4.0 && ratio < 20.0, "{ratio}");
}

#[test]
fn it_turns_by_leaning_and_gets_level_again() {
    let plane = PlanePhysics::default();
    let mut flight = Flight::new(plane, false, Some((200.0, 30.0)));
    let right = PlaneControls {
        roll: 1.0,
        ..full()
    };
    let state = flight.go(1.5, right);
    assert!(
        state.bank > 0.8 && state.bank < plane.limit + 0.15,
        "{state:?}"
    );
    flight.go(2.0, right);
    let ahead = flight.ahead();
    println!("{ahead}, {} m", flight.height());
    // From negative Z to the right is positive X, and on.
    assert!(ahead.x > 0.5 || ahead.z > 0.0, "{ahead}");
    assert!(
        (flight.height() - 200.0).abs() < 25.0,
        "{}",
        flight.height()
    );
    let state = flight.go(4.0, full());
    assert!(state.bank.abs() < 0.1, "{state:?}");
}

#[test]
fn the_rudder_turns_it_too() {
    let mut flight = Flight::new(PlanePhysics::default(), false, Some((200.0, 30.0)));
    let right = PlaneControls { yaw: 1.0, ..full() };
    for _ in 0..3 {
        println!("{:?} {}", flight.go(1.0, right).bank, flight.ahead());
    }
    let ahead = flight.ahead();
    assert!(ahead.x > 0.1 && ahead.x < 0.9, "{ahead}");
}

#[test]
fn it_stalls_and_recovers() {
    let slow = PlaneControls {
        pitch: 1.0,
        ..Default::default()
    };
    let mut worst = [0.0f32; 2];
    for (index, help) in [1.0, 0.0].into_iter().enumerate() {
        let plane = PlanePhysics {
            help,
            limit: 0.0,
            ..Default::default()
        };
        let mut flight = Flight::new(plane, false, Some((400.0, 22.0)));
        for _ in 0..60 {
            worst[index] = worst[index].max(flight.go(0.1, slow).stalled);
        }
        // Letting go and some throttle bring it back.
        let state = flight.go(8.0, full());
        println!("help {help}: stalled {}, {state:?}", worst[index]);
        assert!(state.stalled < 0.1 && flight.height() > 100.0);
    }
    assert!(worst[1] > 0.9, "{worst:?}");
}

#[test]
fn it_loops_and_rolls_without_a_limit() {
    let plane = PlanePhysics {
        limit: 0.0,
        ..Default::default()
    };
    for flat in [false, true] {
        let mut flight = Flight::new(plane, flat, Some((300.0, 40.0)));
        let pull = PlaneControls {
            pitch: 1.0,
            ..full()
        };
        let (mut inverted, mut done) = (false, false);
        for _ in 0..120 {
            flight.go(0.1, pull);
            let ahead = flight.ahead();
            let start = if flat { Vec3::X } else { Vec3::NEG_Z };
            inverted |= ahead.dot(start) < -0.8;
            done |= inverted && ahead.dot(start) > 0.8;
        }
        assert!(done, "flat {flat}: no loop");
    }
    let mut flight = Flight::new(plane, false, Some((300.0, 35.0)));
    let mut over = false;
    let roll = PlaneControls {
        roll: 1.0,
        ..full()
    };
    for _ in 0..40 {
        over |= flight.go(0.1, roll).bank.abs() > 3.0;
    }
    assert!(over, "no roll");
}

#[test]
fn a_flat_plane_flies_left_on_its_belly() {
    let plane = PlanePhysics {
        limit: 0.0,
        ..Default::default()
    };
    let mut flight = Flight::new(plane, true, Some((200.0, 35.0)));
    let pull = PlaneControls {
        pitch: 1.0,
        ..full()
    };
    while flight.ahead().x > -0.95 {
        flight.go(DT, pull);
        assert!(flight.app.world.resource::<Time>().elapsed < 10.0);
    }
    let state = flight.go(3.0, full());
    assert!((state.over - std::f32::consts::PI).abs() < 0.01);
    assert!(flight.ahead().x < -0.9, "{}", flight.ahead());
    // Up is up again.
    let before = state.climb;
    let up = PlaneControls {
        pitch: 0.4,
        ..full()
    };
    let state = flight.go(1.5, up);
    assert!(state.climb > before + 6.0, "{state:?}");
}

#[test]
fn it_steers_on_the_ground() {
    for tail_wheel in [false, true] {
        let plane = PlanePhysics {
            tail_wheel,
            ..Default::default()
        };
        let mut flight = Flight::new(plane, false, None);
        let right = PlaneControls {
            throttle: 0.25,
            yaw: 1.0,
            ..Default::default()
        };
        let state = flight.go(4.0, right);
        println!("{} {state:?}", flight.ahead());
        assert!(flight.ahead().x > 0.3 || flight.ahead().z > 0.0);
        assert!(state.bank.abs() < 0.3 && state.grounded >= 2, "{state:?}");
    }
}
