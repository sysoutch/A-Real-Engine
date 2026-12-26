//! Backgrounds of 2D games that move slower than what is in front of them.

use real_engine::prelude::*;
use real_physics::PhysicsSet;
use real_scene::Registry;
use serde::{Deserialize, Serialize};

/// Moves with the camera a little, so that it looks far away. Everything inside of
/// the object moves along.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct Parallax {
    /// How much it follows, to the side and up. 0 stays with the level, 1 stays with
    /// the camera like the sky, and below 0 it is closer to the viewer than the level.
    pub follow: Vec2,
}

impl Default for Parallax {
    fn default() -> Self {
        Self {
            follow: Vec2::splat(0.6),
        }
    }
}

/// Where it is in the scene: what one sees there with the camera in the middle.
#[derive(Component)]
struct Home(Vec3);

pub(crate) fn plugin(app: &mut App) {
    let mut registry = app.world.resource_mut::<Registry>();
    registry.register::<Parallax>("Parallax");
    let after = follow.after(PhysicsSet::Show).before(EngineSet::Transforms);
    app.add_systems(Stage::PostUpdate, after);
}

fn follow(
    mut commands: Commands,
    cameras: Query<(&Camera, &Transform), Without<Parallax>>,
    mut layers: Query<(Entity, &Parallax, &mut Transform, Option<&Home>)>,
) {
    let main = cameras.iter().min_by_key(|(camera, _)| camera.order);
    let Some((_, camera)) = main else {
        return;
    };
    for (entity, parallax, mut place, home) in &mut layers {
        let known = home.map(|home| home.0);
        let home = known.unwrap_or(place.translation);
        if known.is_none() {
            commands.entity(entity).insert(Home(home));
        }
        let moved = camera.translation.truncate() * parallax.follow;
        let goal = home + moved.extend(0.0);
        if place.translation != goal {
            place.translation = goal;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_far_away_follows_the_camera() {
        let mut app = App::new();
        app.world.init_resource::<Registry>();
        plugin(&mut app);
        let camera = Transform::from_xyz(10.0, 2.0, 0.0);
        let camera = app.world.spawn((Camera::default(), camera)).id();
        let follow = Vec2::new(0.5, 0.0);
        let hills = Transform::from_xyz(1.0, 3.0, -8.0);
        let hills = app.world.spawn((Parallax { follow }, hills)).id();
        let mut at = |x: f32| {
            app.world
                .get_mut::<Transform>(camera)
                .unwrap()
                .translation
                .x = x;
            app.tick(0.1);
            app.tick(0.1);
            app.world.get::<Transform>(hills).unwrap().translation
        };
        assert_eq!(at(10.0), Vec3::new(6.0, 3.0, -8.0));
        assert_eq!(at(0.0), Vec3::new(1.0, 3.0, -8.0));
    }
}
