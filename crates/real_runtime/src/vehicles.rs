//! Makes cars and ships solid, and lets `CarPhysics` move the wheels of a `Car`.

use real_engine::prelude::*;
use real_engine::transform::world_matrix;
use real_physics::{
    CarPhysics, CarState, CarWheel, CarWheels, Collider, ColliderShape, PhysicsSet,
};
use real_vehicles::{Car, Driven, DrivenWheel, Ship, VehiclePart};

pub(crate) fn plugin(app: &mut App) {
    app.add_plugin(real_vehicles::plugin).add_systems(
        Stage::FixedPost,
        (
            make_solid.before(PhysicsSet::Step),
            place_wheels.before(PhysicsSet::Drive),
            move_wheels.after(PhysicsSet::Step),
        ),
    );
}

/// The object that drives this car: itself, or one that it is inside of.
fn driver_of(world: &World, car: Entity) -> Option<Entity> {
    let mut entity = car;
    while !world.entity(entity).contains::<CarPhysics>() {
        entity = world.get::<ChildOf>(entity)?.parent();
    }
    Some(entity)
}

fn driven_cars(world: &mut World) -> Vec<(Entity, Entity)> {
    let mut cars = world.query_filtered::<Entity, With<Car>>();
    let cars: Vec<Entity> = cars.iter(world).collect();
    cars.into_iter()
        .filter_map(|car| Some((car, driver_of(world, car)?)))
        .collect()
}

/// How much larger than usual a car is shown.
fn size_of(matrix: &Mat4) -> f32 {
    matrix.z_axis.truncate().length().max(1e-4)
}

/// The physics holds a car up where its wheels are seen.
fn place_wheels(world: &mut World) {
    for (car, body) in driven_cars(world) {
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
        // Moving a car far away from the middle of the world changes the last digits.
        let is_same = world.get::<CarWheels>(body).is_some_and(|old| {
            let pairs = old.0.iter().zip(&wheels);
            pairs.into_iter().all(|(old, new)| {
                old.place.distance(new.place) < 1e-3 && (old.radius - new.radius).abs() < 1e-4
            })
        });
        if !is_same {
            world.entity_mut(body).insert(CarWheels(wheels));
        }
    }
}

fn move_wheels(world: &mut World) {
    for (car, body) in driven_cars(world) {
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
/// Those with a collider of their own keep that.
fn make_solid(
    mut commands: Commands,
    built: Query<(Entity, &VehiclePart, &ChildOf), Added<VehiclePart>>,
    cars: Query<&Car, Without<Collider>>,
    ships: Query<&Ship, Without<Collider>>,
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
