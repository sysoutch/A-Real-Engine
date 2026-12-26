//! Makes the things of `real_props` solid. Lids and doors take their shapes
//! along when they move.

use real_engine::prelude::*;
use real_physics::{Collider, ColliderShape, PhysicsSet};
use real_props::{Prop, PropPart, Solid};

pub(crate) fn plugin(app: &mut App) {
    app.add_plugin(real_props::plugin)
        .add_systems(Stage::FixedPost, make_solid.before(PhysicsSet::Step));
}

/// A thing that changes gets new parts, so each part needs this only once. Those
/// with a collider of their own keep that. Also while they are switched off: later they
/// would not be new any more.
#[allow(clippy::type_complexity)]
fn make_solid(
    mut commands: Commands,
    built: Query<(Entity, &PropPart, &ChildOf), (Added<PropPart>, Allow<Disabled>)>,
    others: Query<(), (With<Prop>, Without<Collider>, Allow<Disabled>)>,
) {
    for (part, shapes, parent) in &built {
        if !others.contains(parent.parent()) {
            continue;
        }
        for solid in &shapes.solid {
            let shape = match solid {
                Solid::Box(size, middle) => Collider::cuboid(*size).with_offset(*middle),
                Solid::Hull(points) => Collider::new(ColliderShape::Convex {
                    points: points.clone(),
                }),
            };
            commands.spawn((Name::new("Solid"), shape, ChildOf(part)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use real_physics::RigidBody;
    use real_props::PropKind;

    fn app() -> App {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(crate::plugin);
        app
    }

    /// Where a small ball lies that fell on it from above.
    fn height_on(prop: Prop, at: Vec3) -> f32 {
        let mut app = app();
        app.world.spawn((
            Collider::cuboid(Vec3::new(50.0, 1.0, 50.0)),
            Transform::from_xyz(0.0, -0.5, 0.0),
        ));
        app.world.spawn(prop);
        let body = RigidBody {
            linear_damping: 0.4,
            angular_damping: 8.0,
            ..Default::default()
        };
        let ball = (body, Collider::sphere(0.1), Transform::from_translation(at));
        let ball = app.world.spawn(ball).id();
        (0..150).for_each(|_| app.tick(0.02));
        app.world.get::<Transform>(ball).unwrap().translation.y
    }

    #[test]
    fn things_are_solid_and_an_open_door_lets_through() {
        for kind in [
            PropKind::Crate,
            PropKind::Block,
            PropKind::Drum,
            PropKind::IceBlock,
        ] {
            let prop = Prop::of(kind);
            let height = height_on(prop, Vec3::new(0.05, 4.0, 0.05));
            assert!(
                (height - prop.size.y - 0.1).abs() < 0.1,
                "{kind:?} {height}"
            );
            let height = height_on(
                Prop {
                    solid: false,
                    ..prop
                },
                Vec3::new(0.05, 4.0, 0.05),
            );
            assert!(height < 0.2, "{kind:?} {height}");
        }
        for (open, stops) in [(0.0, true), (1.0, false)] {
            let mut app = app();
            let door = Prop {
                open,
                ..Prop::of(PropKind::Door)
            };
            app.world.spawn(door);
            let body = RigidBody {
                gravity_scale: 0.0,
                ..Default::default()
            };
            let place = Transform::from_xyz(0.1, 0.8, -3.0);
            let ball = app.world.spawn((body, Collider::sphere(0.15), place)).id();
            app.world.entity_mut(ball).insert(real_physics::Velocity {
                linear: Vec3::Z * 4.0,
                ..Default::default()
            });
            (0..100).for_each(|_| app.tick(0.02));
            let z = app.world.get::<Transform>(ball).unwrap().translation.z;
            assert_eq!(z < 0.0, stops, "{open} {z}");
        }
    }

    /// A crate with physics falls as one body.
    #[test]
    fn a_crate_with_a_body_falls() {
        let mut app = app();
        app.world.spawn((
            Collider::cuboid(Vec3::new(50.0, 1.0, 50.0)),
            Transform::from_xyz(0.0, -0.5, 0.0),
        ));
        let parts = (
            Prop::default(),
            RigidBody::default(),
            Transform::from_xyz(0.0, 3.0, 0.0),
        );
        let crate_ = app.world.spawn(parts).id();
        (0..120).for_each(|_| app.tick(0.02));
        let place = app.world.get::<Transform>(crate_).unwrap().translation;
        assert!(place.y.abs() < 0.08, "{place}");
    }

    #[test]
    fn a_figure_walks_with_its_own_clips() {
        let mut app = app();
        let player = real_animation::AnimationPlayer {
            model: "Person".into(),
            clip: "Walk".into(),
            ..Default::default()
        };
        app.world.spawn((real_props::Figure::default(), player));
        app.tick(0.0);
        let mut bones = app.world.query::<(&Name, &Transform)>();
        let find = |world: &World, bones: &mut QueryState<(&Name, &Transform)>| {
            let mut all = bones.iter(world);
            all.find(|(name, _)| name.as_str() == "Leg left")
                .unwrap()
                .1
                .rotation
        };
        let before = find(&app.world, &mut bones);
        app.tick(0.2);
        app.tick(0.2);
        assert!(find(&app.world, &mut bones).angle_between(before) > 0.05);
    }
}
