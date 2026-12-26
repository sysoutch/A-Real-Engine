//! Makes cars, airplanes and ships solid, lets `CarPhysics` move the wheels of a
//! `Car`, and `PlanePhysics` everything that moves on an `Airplane`.

use real_engine::prelude::*;
use real_engine::transform::world_matrix;
use real_physics::{
    CarPhysics, CarState, CarWheel, CarWheels, Collider, ColliderShape, Dimension, Physics,
    PhysicsFilter, PhysicsSet, PlanePhysics, PlaneState, PlaneWheels,
};
use real_vehicles::{Airplane, Car, Driven, DrivenWheel, Flown, Ship, VehiclePart};

/// Wheels that go in do so this high above the ground, and come out again when
/// the plane sinks below the other height.
const WHEELS_IN: f32 = 9.0;
const WHEELS_OUT: f32 = 22.0;
/// What the wings and the tail of a plane weigh, compared to its body.
const LIGHT: f32 = 0.02;

pub(crate) fn plugin(app: &mut App) {
    app.add_plugin(real_vehicles::plugin).add_systems(
        Stage::FixedPost,
        (
            make_solid.before(PhysicsSet::Step),
            (place_wheels, place_plane_wheels).before(PhysicsSet::Drive),
            (move_wheels, move_planes).after(PhysicsSet::Step),
        ),
    );
}

/// The object that drives this car: itself, or one that it is inside of.
fn driver_of<P: Component>(world: &World, car: Entity) -> Option<Entity> {
    let mut entity = car;
    while !world.entity(entity).contains::<P>() {
        entity = world.get::<ChildOf>(entity)?.parent();
    }
    Some(entity)
}

/// Every vehicle that physics moves, and the object with that physics.
fn driven<V: Component, P: Component>(world: &mut World) -> Vec<(Entity, Entity)> {
    let mut cars = world.query_filtered::<Entity, With<V>>();
    let cars: Vec<Entity> = cars.iter(world).collect();
    cars.into_iter()
        .filter_map(|car| Some((car, driver_of::<P>(world, car)?)))
        .collect()
}

/// How much larger than usual a car is shown.
fn size_of(matrix: &Mat4) -> f32 {
    matrix.z_axis.truncate().length().max(1e-4)
}

/// The physics holds a car up where its wheels are seen.
fn place_wheels(world: &mut World) {
    for (car, body) in driven::<Car, CarPhysics>(world) {
        let car_place = world_matrix(world, car);
        let (_, turn, place) = world_matrix(world, body).to_scale_rotation_translation();
        let mut wheels = [None; 4];
        for part in world.get::<Children>(car).into_iter().flatten() {
            let Some(VehiclePart::Wheel {
                front,
                left,
                radius,
                ..
            }) = world.get::<VehiclePart>(*part)
            else {
                continue;
            };
            let Some(at) = world.get::<Transform>(*part) else {
                continue;
            };
            let at = car_place.transform_point3(at.translation.with_y(*radius));
            wheels[!front as usize * 2 + !left as usize] = Some(CarWheel {
                place: turn.inverse() * (at - place),
                radius: radius * size_of(&car_place),
            });
        }
        let [Some(a), Some(b), Some(c), Some(d)] = wheels else {
            continue;
        };
        let wheels = [a, b, c, d];
        let old = world.get::<CarWheels>(body);
        if !old.is_some_and(|old| are_same(&old.0, &wheels)) {
            world.entity_mut(body).insert(CarWheels(wheels));
        }
    }
}

/// Moving a car far away from the middle of the world changes the last digits.
fn are_same(old: &[CarWheel], new: &[CarWheel]) -> bool {
    old.iter().zip(new).all(|(old, new)| {
        old.place.distance(new.place) < 1e-3 && (old.radius - new.radius).abs() < 1e-4
    })
}

fn place_plane_wheels(world: &mut World) {
    for (plane, body) in driven::<Airplane, PlanePhysics>(world) {
        let shown = world_matrix(world, plane);
        let (_, turn, place) = world_matrix(world, body).to_scale_rotation_translation();
        let Some(airplane) = world.get::<Airplane>(plane) else {
            continue;
        };
        let wheels = airplane.wheels().map(|(at, radius)| CarWheel {
            place: turn.inverse() * (shown.transform_point3(at) - place),
            radius: radius * size_of(&shown),
        });
        let old = world.get::<PlaneWheels>(body);
        if !old.is_some_and(|old| are_same(&old.0, &wheels)) {
            world.entity_mut(body).insert(PlaneWheels(wheels));
        }
    }
}

/// Shows what the plane does: propeller, rudders, flaps and wheels.
fn move_planes(world: &mut World) {
    for (plane, body) in driven::<Airplane, PlanePhysics>(world) {
        let shown = world_matrix(world, plane);
        let size = size_of(&shown);
        let Some(state) = world.get::<PlaneState>(body).copied() else {
            continue;
        };
        let before = world.get::<Flown>(plane);
        let were_out = before.is_none_or(|before| before.wheels_out);
        let far = if were_out { WHEELS_IN } else { WHEELS_OUT };
        let sinks = state.climb < 0.5;
        let wheels_out = state.grounded > 0 || {
            let dimension = world.get::<Dimension>(body).copied().unwrap_or_default();
            let (from, filter) = (
                shown.w_axis.truncate() + Vec3::Y * size,
                PhysicsFilter::default().excluding(body),
            );
            let physics = world.resource::<Physics>();
            let ground = physics.raycast(dimension, from, Vec3::NEG_Y, far, filter);
            ground.is_some() && (were_out || sinks)
        };
        let flown = Flown {
            throttle: state.throttle,
            pitch: state.pitch,
            roll: state.roll,
            yaw: state.yaw,
            flaps: state.flaps,
            over: state.over,
            steered: -state.steered,
            wheels_out,
            wheels: state.wheels.map(|wheel| DrivenWheel {
                lift: wheel.lift / size,
                rolled: wheel.rolled,
            }),
        };
        if before != Some(&flown) {
            world.entity_mut(plane).insert(flown);
        }
    }
}

fn move_wheels(world: &mut World) {
    for (car, body) in driven::<Car, CarPhysics>(world) {
        let size = size_of(&world_matrix(world, car));
        let Some(state) = world.get::<CarState>(body) else {
            continue;
        };
        let driven = Driven {
            steered: -state.steered,
            wheels: state.wheels.map(|wheel| DrivenWheel {
                lift: wheel.lift / size,
                rolled: wheel.rolled,
            }),
        };
        if world.get::<Driven>(car) != Some(&driven) {
            world.entity_mut(car).insert(driven);
        }
    }
}

/// A vehicle that changes gets new parts, so each body needs this only once.
/// Those with a collider of their own keep that. Also while they are switched off:
/// later they would not be new any more.
#[allow(clippy::type_complexity)]
fn make_solid(
    mut commands: Commands,
    built: Query<(Entity, &VehiclePart, &ChildOf), (Added<VehiclePart>, Allow<Disabled>)>,
    cars: Query<&Car, (Without<Collider>, Allow<Disabled>)>,
    ships: Query<&Ship, (Without<Collider>, Allow<Disabled>)>,
    planes: Query<&Airplane, (Without<Collider>, Allow<Disabled>)>,
) {
    for (body, part, parent) in &built {
        if *part != VehiclePart::Body {
            continue;
        }
        let car = cars.get(parent.parent()).ok().and_then(Car::solid_size);
        let car = car.map(|(size, middle)| Collider::cuboid(size).with_offset(middle));
        let ship = ships.get(parent.parent()).ok();
        let ship = ship
            .and_then(Ship::solid_shape)
            .map(|(vertices, indices)| Collider::new(ColliderShape::Mesh { vertices, indices }));
        if let Some(shape) = car.or(ship) {
            commands.entity(body).insert(shape);
        }
        let boxes = planes.get(parent.parent()).map(Airplane::solid_boxes);
        let boxes = boxes.unwrap_or_default().into_iter();
        for (index, (size, middle)) in boxes.enumerate() {
            let mut shape = Collider::cuboid(size).with_offset(middle);
            // The weight is where its wings can carry it.
            shape.density *= if index == 0 { 1.0 } else { LIGHT };
            commands.spawn((Name::new("Solid"), shape, ChildOf(body)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use real_physics::RigidBody;

    #[test]
    fn one_can_stand_on_a_ship_and_on_a_car() {
        for (is_ship, low, high) in [(true, 1.4, 3.2), (false, 1.2, 1.8)] {
            let mut app = App::new();
            app.insert_resource(real_audio::Audio::silent());
            app.add_plugin(crate::plugin);
            if is_ship {
                app.world.spawn(Ship::default());
            } else {
                app.world.spawn(Car::default());
            }
            let ball = (RigidBody::default(), Collider::sphere(0.2));
            let place = Transform::from_xyz(if is_ship { 0.9 } else { 0.1 }, 5.0, 0.4);
            let ball = app.world.spawn((ball, place)).id();
            for _ in 0..150 {
                app.tick(0.02);
            }
            let height = app.world.get::<Transform>(ball).unwrap().translation.y;
            assert!(height > low && height < high, "{is_ship} {height}");
        }
    }

    #[test]
    fn an_airplane_takes_off_and_takes_its_wheels_in() {
        use real_physics::PlaneControls;
        use real_vehicles::AirplaneKind;
        for kind in AirplaneKind::ALL {
            let mut app = App::new();
            app.insert_resource(real_audio::Audio::silent());
            app.add_plugin(crate::plugin);
            app.world.spawn((
                Collider::cuboid(Vec3::new(2000.0, 1.0, 2000.0)),
                Transform::from_xyz(0.0, -0.5, 0.0),
            ));
            let plane = app
                .world
                .spawn((Airplane::of(kind), PlanePhysics::default()))
                .id();
            let run = |app: &mut App, steps: u32| (0..steps).for_each(|_| app.tick(1.0 / 60.0));
            run(&mut app, 90);
            // It stands on all of its wheels, and where it was put.
            let state = *app.world.get::<PlaneState>(plane).unwrap();
            let place = app.world.get::<Transform>(plane).unwrap().translation;
            assert_eq!(state.grounded, 3, "{kind:?} {state:?}");
            assert!(place.length() < 0.35, "{kind:?} {place}");
            *app.world.get_mut::<PlaneControls>(plane).unwrap() = PlaneControls {
                throttle: 1.0,
                pitch: 0.5,
                ..Default::default()
            };
            run(&mut app, 420);
            let place = app.world.get::<Transform>(plane).unwrap().translation;
            assert!(place.y > 15.0, "{kind:?} {place}");
            let flown = app.world.get::<Flown>(plane).unwrap();
            assert!(!flown.wheels_out && flown.throttle == 1.0);
        }
    }

    #[test]
    fn a_car_drives_on_its_own_wheels_and_leaves_marks() {
        use real_physics::{CarControls, CarPhysics, CarState};
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(crate::plugin);
        let size = Vec3::new(200.0, 1.0, 200.0);
        let mesh = app
            .world
            .resource_mut::<Assets<Mesh>>()
            .add(Mesh::cuboid(size));
        let gray = Material::lit(Vec4::new(0.3, 0.3, 0.3, 1.0)).metallic_roughness(0.0, 0.9);
        let material = app.world.resource_mut::<Assets<Material>>().add(gray);
        app.world.spawn((
            Collider::cuboid(size),
            MeshRenderer { mesh, material },
            Transform::from_xyz(0.0, -0.5, 0.0),
        ));
        let parts = (
            Car::default(),
            CarPhysics::default(),
            crate::TireMarks::default(),
        );
        let car = app.world.spawn(parts).id();
        let run = |app: &mut App, steps: u32| (0..steps).for_each(|_| app.tick(1.0 / 60.0));
        run(&mut app, 60);
        // It stands where it was put, because its wheels are where they are seen.
        let place = |app: &App| app.world.get::<Transform>(car).unwrap().translation;
        assert!(place(&app).length() < 0.03, "{}", place(&app));
        let marks = |app: &mut App| {
            let mut shown = app
                .world
                .query_filtered::<(), (With<MeshRenderer>, With<LowPoly>, With<NoShadow>)>();
            shown.iter(&app.world).count()
        };
        let before = marks(&mut app);
        let control = |app: &mut App, throttle, steer, handbrake| {
            let controls = CarControls {
                throttle,
                steer,
                handbrake,
            };
            *app.world.get_mut::<CarControls>(car).unwrap() = controls;
        };
        control(&mut app, 1.0, 0.0, false);
        run(&mut app, 120);
        assert!(place(&app).z < -8.0, "{}", place(&app));
        control(&mut app, 1.0, 1.0, true);
        run(&mut app, 40);
        let state = *app.world.get::<CarState>(car).unwrap();
        assert!(state.sliding > 0.3 && state.grounded == 4, "{state:?}");
        assert!(marks(&mut app) > before, "no marks");
        let driven = app.world.get::<Driven>(car).unwrap();
        assert!(driven.wheels[2].rolled != 0.0);
    }
}
