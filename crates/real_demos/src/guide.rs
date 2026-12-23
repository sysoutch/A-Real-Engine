//! Bots for the examples of the guide `docs/rust.md`. The examples themselves
//! are what a reader has in the own game, so they know nothing about bots.

use real_engine::prelude::*;
use real_physics::prelude::*;

/// Rolls the marble to the closest coin, and slows down on the way.
pub fn roll(world: &mut World, _time: f32) {
    let coins: Vec<Vec3> = world
        .query::<(&Transform, &Collider)>()
        .iter(world)
        .filter(|(_, collider)| collider.sensor)
        .map(|(transform, _)| transform.translation)
        .collect();
    // Only the marble has forces.
    let marble = world
        .query_filtered::<(&Transform, &Velocity), With<ExternalForces>>()
        .iter(world)
        .map(|(transform, velocity)| transform.translation + velocity.linear * 0.6)
        .next();
    let Some(ahead) = marble else { return };
    let way = coins
        .into_iter()
        .map(|coin| coin - ahead)
        .min_by(|a, b| a.length().total_cmp(&b.length()))
        .unwrap_or_default();
    let mut input = world.resource_mut::<Input>();
    input.set_key(KeyCode::KeyD, way.x > 0.2);
    input.set_key(KeyCode::KeyA, way.x < -0.2);
    input.set_key(KeyCode::KeyS, way.z > 0.2);
    input.set_key(KeyCode::KeyW, way.z < -0.2);
}

/// Lets crates fall next to the lighthouse, and then sounds its horn.
pub fn visit(world: &mut World, time: f32) {
    let mut input = world.resource_mut::<Input>();
    let crates = time > 1.0 && time < 4.0 && ((time * 4.0) as u32).is_multiple_of(2);
    input.set_key(KeyCode::KeyC, crates);
    input.set_key(KeyCode::Space, time > 10.0 && time < 10.2);
}
