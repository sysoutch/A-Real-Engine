use super::*;

fn meshes_of(world: &mut World) -> Vec<(VehiclePart, Mat4, Mesh, Mesh)> {
    let mut shown = world.query::<(&MeshRenderer, &LowPoly, &ChildOf)>();
    let meshes = world.resource::<Assets<Mesh>>();
    let get = |mesh| meshes.get(mesh).unwrap().clone();
    let all = shown.iter(world).map(|(full, low, part)| {
        let kind = *world.get::<VehiclePart>(part.parent()).unwrap();
        let place = world.get::<Transform>(part.parent()).unwrap().matrix();
        (kind, place, get(full.mesh), get(low.mesh))
    });
    all.collect()
}

/// Waits until nothing is taken out of the vehicles any more.
fn cleaned(app: &mut App) {
    let started = std::time::Instant::now();
    while app.world.resource::<Garage>().is_cleaning() {
        assert!(started.elapsed().as_secs() < 60);
        app.tick(0.0);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[test]
fn every_car_stands_on_its_wheels_and_has_its_size() {
    for kind in CarKind::ALL {
        for seed in 1..6 {
            let mut app = App::new();
            app.add_plugin(plugin);
            let car = Car {
                seed,
                ..Car::of(kind)
            };
            app.world.spawn(car);
            app.world.flush();
            let parts = meshes_of(&mut app.world);
            let mut wheels = app.world.query::<&VehiclePart>();
            let wheels = wheels.iter(&app.world);
            let wheels = wheels.filter(|part| matches!(part, VehiclePart::Wheel { .. }));
            assert_eq!(wheels.count(), 4);
            let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
            let (mut fine, mut plain) = (0, 0);
            for (_, place, full, simple) in &parts {
                fine += full.indices.len() / 3;
                plain += simple.indices.len() / 3;
                for vertex in full.vertices.iter().chain(&simple.vertices) {
                    let at = place.transform_point3(vertex.position.into());
                    assert!(at.is_finite() && Vec3::from(vertex.normal).is_finite());
                    (low, high) = (low.min(at), high.max(at));
                }
            }
            println!("{kind:?}: {fine} triangles, {plain} in low poly");
            assert!(low.y > -0.03 && low.y < 0.03, "{kind:?} {low}");
            let size = high - low;
            assert!((size.x / car.width - 1.0).abs() < 0.25, "{kind:?} {size}");
            assert!((size.z / car.length - 1.0).abs() < 0.25, "{kind:?} {size}");
            assert!(fine < 40_000 && plain < 8_000 && plain > 400);
        }
    }
}

#[test]
fn every_airplane_stands_on_its_wheels_and_has_its_size() {
    for kind in AirplaneKind::ALL {
        for size in [1.0, 2.5] {
            let usual = Airplane::of(kind);
            let plane = Airplane {
                length: usual.length * size,
                span: usual.span * size * 1.1,
                ..usual
            };
            let mut app = App::new();
            app.add_plugin(plugin);
            app.world.spawn(plane);
            app.world.flush();
            let parts = meshes_of(&mut app.world);
            let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
            let (mut fine, mut plain) = (0, 0);
            for (_, place, full, simple) in &parts {
                fine += full.indices.len() / 3;
                plain += simple.indices.len() / 3;
                for vertex in full.vertices.iter().chain(&simple.vertices) {
                    let at = place.transform_point3(vertex.position.into());
                    assert!(at.is_finite() && Vec3::from(vertex.normal).is_finite());
                    (low, high) = (low.min(at), high.max(at));
                }
            }
            println!("{kind:?}: {fine} triangles, {plain} in low poly");
            assert!(low.y.abs() < 0.03 * size, "{kind:?} {low}");
            let shown = high - low;
            assert!(
                (shown.x / plane.span - 1.0).abs() < 0.05,
                "{kind:?} {shown}"
            );
            assert!(
                (shown.z / plane.length - 1.0).abs() < 0.12,
                "{kind:?} {shown}"
            );
            assert!(fine < 45_000 && plain < 7_000 && plain > 400);
        }
    }
}

#[test]
fn rudders_turn_the_right_way() {
    let mut app = App::new();
    app.add_plugin(plugin);
    let flown = Flown {
        throttle: 1.0,
        pitch: 1.0,
        roll: 1.0,
        yaw: 1.0,
        flaps: 1.0,
        wheels_out: true,
        ..Default::default()
    };
    app.world.spawn((Airplane::default(), flown));
    app.tick(0.02);
    let mut parts = app.world.query::<(&VehiclePart, &Transform)>();
    let mut seen = 0;
    for (part, place) in parts.iter(&app.world) {
        let VehiclePart::Rudder { kind, .. } = part else {
            continue;
        };
        seen += 1;
        // Where the back edge goes.
        let back = place.rotation * Vec3::Z;
        let (up, right) = match kind {
            MovingKind::Flap => (-1.0, 0.0),
            MovingKind::Elevator => (1.0, 0.0),
            // The left wing goes up, the right one down.
            MovingKind::Aileron { left } => (if *left { -1.0 } else { 1.0 }, 0.0),
            MovingKind::Rudder => (0.0, 1.0),
        };
        assert!(up == 0.0 || back.y * up > 0.2, "{kind:?} {back}");
        assert!(right == 0.0 || back.x * right > 0.2, "{kind:?} {back}");
    }
    assert_eq!(seen, 7);
}

#[test]
fn ships_of_any_size_can_be_built_and_stood_on() {
    for (length, masts, sails) in [
        (6.0, 1, 1.0),
        (12.0, 2, 0.4),
        (18.0, 3, 1.0),
        (40.0, 3, 0.0),
    ] {
        let mut app = App::new();
        app.add_plugin(plugin);
        let ship = Ship {
            length,
            masts,
            sails,
            width: length * 0.3,
            ..Ship::default()
        };
        app.world.spawn(ship);
        app.world.flush();
        let parts = meshes_of(&mut app.world);
        let count = |low: bool| -> usize {
            let one = |(.., full, simple): &(_, _, Mesh, Mesh)| match low {
                true => simple.indices.len() / 3,
                false => full.indices.len() / 3,
            };
            parts.iter().map(one).sum()
        };
        println!(
            "{length} m: {} triangles, {} in low poly",
            count(false),
            count(true)
        );
        assert!(count(false) < 60_000 && count(true) < 16_000);
        let (places, faces) = ship.solid_shape().unwrap();
        assert!(places.iter().all(|place| place.is_finite()));
        assert!(faces
            .iter()
            .flatten()
            .all(|corner| (*corner as usize) < places.len()));
    }
}

#[test]
fn wheels_roll_as_far_as_the_car_drives_and_steer_into_the_bend() {
    let mut app = App::new();
    app.add_plugin(plugin);
    let car = app.world.spawn(Car::default()).id();
    app.tick(0.02);
    let front = |world: &mut World| {
        let mut parts = world.query::<(&VehiclePart, &Transform)>();
        let mut found = parts.iter(world).filter_map(|(part, place)| match part {
            VehiclePart::Wheel {
                front: true,
                left: false,
                radius,
                ..
            } => Some((*radius, place.rotation)),
            _ => None,
        });
        found.next().unwrap()
    };
    let (radius, _) = front(&mut app.world);
    // A quarter of a turn.
    let way = radius * std::f32::consts::FRAC_PI_2;
    for _ in 0..10 {
        let mut place = app.world.get_mut::<Transform>(car).unwrap();
        place.translation.z -= way / 10.0;
        app.tick(0.02);
    }
    let (_, turn) = front(&mut app.world);
    // What was on top is in front now.
    assert!(
        (turn * Vec3::Y).dot(Vec3::NEG_Z) > 0.99,
        "{}",
        turn * Vec3::Y
    );
    // To the left, around its own height.
    for _ in 0..40 {
        let mut place = app.world.get_mut::<Transform>(car).unwrap();
        place.rotation = Quat::from_rotation_y(0.02) * place.rotation;
        let ahead = place.rotation * Vec3::NEG_Z;
        place.translation += ahead * 0.1;
        app.tick(0.02);
    }
    let (_, turn) = front(&mut app.world);
    let axle = turn * Vec3::X;
    assert!(axle.z < -0.2, "{axle}");
}

#[test]
fn pulling_a_slider_does_not_fill_the_memory() {
    let mut app = App::new();
    app.add_plugin(plugin);
    let entity = app.world.spawn(Car::of(CarKind::Kart)).id();
    for step in 0..40 {
        let length = 2.0 + step as f32 * 0.01;
        app.world.entity_mut(entity).insert(Car {
            length,
            ..Car::of(CarKind::Kart)
        });
    }
    app.world.flush();
    assert!(app.world.resource::<Garage>().known.len() <= SPARE + 1);
}

#[test]
fn no_vehicle_loses_a_part_after_many_others() {
    many_after_each_other(60, false);
}

#[test]
fn no_vehicle_gets_the_cleaned_parts_of_another() {
    many_after_each_other(20, true);
}

fn many_after_each_other(count: u32, clean: bool) {
    let mut app = App::new();
    app.add_plugin(plugin);
    app.world.resource_mut::<Garage>().cleaning.is_off = !clean;
    let vehicle = app.world.spawn(Transform::default()).id();
    let ship = app
        .world
        .spawn((Ship::default(), Transform::default()))
        .id();
    app.tick(0.02);
    let shown = |world: &mut World, vehicle: Entity| -> Vec<Vec<[usize; 2]>> {
        let parts = world.get::<Children>(vehicle).unwrap().to_vec();
        let mut all = Vec::new();
        for part in parts {
            let covers = world.get::<Children>(part).unwrap().to_vec();
            let meshes = world.resource::<Assets<Mesh>>();
            let sizes = covers.iter().map(|cover| {
                let full = world.get::<MeshRenderer>(*cover).unwrap().mesh;
                let plain = world.get::<LowPoly>(*cover).unwrap().mesh;
                [full, plain].map(|mesh| meshes.get(mesh).unwrap().indices.len())
            });
            all.push(sizes.collect());
        }
        all
    };
    cleaned(&mut app);
    let before = shown(&mut app.world, ship);
    for seed in 0..count {
        let car = Car {
            seed,
            ..Car::of(CarKind::ALL[seed as usize % 6])
        };
        app.world.entity_mut(vehicle).insert(car);
        app.tick(0.02);
        // Most of them are gone before they are finished.
        if clean && seed % 5 != 4 {
            continue;
        }
        cleaned(&mut app);
        // The same car in a world of its own.
        let mut fresh = App::new();
        fresh.add_plugin(plugin);
        fresh.world.resource_mut::<Garage>().cleaning.is_off = !clean;
        let alone = fresh.world.spawn((car, Transform::default())).id();
        fresh.tick(0.02);
        cleaned(&mut fresh);
        let wanted = shown(&mut fresh.world, alone);
        assert_eq!(shown(&mut app.world, vehicle), wanted, "car {seed}");
        assert_eq!(shown(&mut app.world, ship), before, "ship after {seed}");
    }
}

#[test]
fn what_nobody_sees_is_taken_out_in_the_background() {
    let mut app = App::new();
    app.add_plugin(plugin);
    app.world.spawn(Car::of(CarKind::Van));
    app.world.spawn(Ship::default());
    app.world.flush();
    let count = |world: &mut World| -> [usize; 2] {
        let parts = meshes_of(world);
        let sum = |all: &mut dyn Iterator<Item = &Mesh>| all.map(|it| it.indices.len() / 3).sum();
        [
            sum(&mut parts.iter().map(|part| &part.2)),
            sum(&mut parts.iter().map(|part| &part.3)),
        ]
    };
    let before = count(&mut app.world);
    let started = std::time::Instant::now();
    cleaned(&mut app);
    let after = count(&mut app.world);
    println!("{before:?} {after:?} in {:?}", started.elapsed());
    // Cuts where parts meet need some again.
    assert!(after[0] < before[0] * 21 / 20 && after[1] < before[1]);
    assert!(after[1] > before[1] / 2);
}
