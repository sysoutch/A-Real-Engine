//! Makes the trunks of trees solid.

use real_engine::prelude::*;
use real_physics::{Collider, PhysicsSet};
use real_plants::{Plant, PlantPart};

pub(crate) fn plugin(app: &mut App) {
    app.add_plugin(real_plants::plugin)
        .add_systems(Stage::FixedPost, make_solid.before(PhysicsSet::Step));
}

/// A plant that changes grows new parts, so each trunk needs this only once. Also while
/// it is switched off: later it would not be new any more.
#[allow(clippy::type_complexity)]
fn make_solid(
    mut commands: Commands,
    grown: Query<(Entity, &PlantPart, &ChildOf), (Added<PlantPart>, Allow<Disabled>)>,
    plants: Query<&Plant, (Without<Collider>, Allow<Disabled>)>,
) {
    for (trunk, part, parent) in &grown {
        let plant = plants.get(parent.parent()).ok();
        let size = plant.and_then(Plant::solid_size);
        let Some((radius, height)) = size.filter(|_| *part == PlantPart::Trunk) else {
            continue;
        };
        // The round lower end is in the ground.
        let middle = Vec3::Y * (height * 0.5 - radius);
        let shape = Collider::capsule(radius, height).with_offset(middle);
        commands.entity(trunk).insert(shape);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use real_physics::RigidBody;

    #[test]
    fn a_tree_that_starts_switched_off_is_ready_and_solid_once_it_is_on() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(crate::plugin);
        let tree = app.world.spawn(Plant::fir()).id();
        real_scene::set_active(&mut app.world, tree, false);
        (0..5).for_each(|_| app.tick(0.02));
        let solid = |app: &mut App| {
            let mut found = app
                .world
                .query_filtered::<(), (With<PlantPart>, With<Collider>)>();
            found.iter(&app.world).count()
        };
        assert_eq!(solid(&mut app), 0, "nothing of it is in the game yet");
        real_scene::set_active(&mut app.world, tree, true);
        assert_eq!(solid(&mut app), 1);
    }

    #[test]
    fn trunks_stop_things_and_bushes_do_not() {
        for (plant, stops) in [
            (Plant::fir(), true),
            (Plant::leafy(), true),
            (Plant::bush(), false),
            (
                Plant {
                    solid: false,
                    ..Plant::fir()
                },
                false,
            ),
        ] {
            let mut app = App::new();
            app.insert_resource(real_audio::Audio::silent());
            app.add_plugin(crate::plugin);
            app.world.spawn(plant);
            // A ball that flies through the middle of the trunk.
            let ball = app.world.spawn((
                RigidBody {
                    gravity_scale: 0.0,
                    ..Default::default()
                },
                Collider::sphere(0.1),
                real_physics::Velocity::linear(Vec3::X * 6.0),
                Transform::from_xyz(-3.0, 0.9, 0.0),
            ));
            let ball = ball.id();
            for _ in 0..90 {
                app.tick(1.0 / 60.0);
            }
            let reached = app.world.get::<Transform>(ball).unwrap().translation.x;
            assert_eq!(reached < 0.0, stops, "{:?} {reached}", plant.kind);
        }
    }
}
