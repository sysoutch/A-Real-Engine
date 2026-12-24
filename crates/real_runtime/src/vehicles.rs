//! Makes cars and ships solid.

use real_engine::prelude::*;
use real_physics::{Collider, ColliderShape, PhysicsSet};
use real_vehicles::{Car, Ship, VehiclePart};

pub(crate) fn plugin(app: &mut App) {
    app.add_plugin(real_vehicles::plugin)
        .add_systems(Stage::FixedPost, make_solid.before(PhysicsSet::Step));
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
}
