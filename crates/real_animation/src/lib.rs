//! Plays the animations of models and sprites, blends between them, and
//! switches them by rules.

mod blend;
pub mod ik;
mod player;
mod sprite;
mod states;

pub use player::{find_clip, AnimationPlayer, Over, Playback};
pub use sprite::{SpriteAnimation, SpriteClip, SpriteMoves, SpritePlayback};
pub use states::{AnimationStates, Condition, State, StateClip, Test, Transition};

use real_engine::prelude::*;

/// Animations that reached their end in the last frame, with their names. Those
/// that repeat are not listed.
#[derive(Resource, Debug, Default)]
pub struct FinishedAnimations(pub Vec<(Entity, String)>);

/// In `PostUpdate`, before transforms: moves everything that is animated.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Animate;

pub fn plugin(app: &mut App) {
    app.world.init_resource::<FinishedAnimations>();
    app.add_systems(
        Stage::PostUpdate,
        every_frame.in_set(Animate).before(EngineSet::Transforms),
    );
}

fn every_frame(world: &mut World) {
    world.resource_mut::<FinishedAnimations>().0.clear();
    let delta = world.resource::<Time>().delta;
    move_sprites(world, delta);
    move_models(world, delta);
}

/// Shows animations without running the game, for tools. Without a `delta`,
/// models stay as they are, and sprites show their first picture.
pub fn preview(world: &mut World, delta: Option<f32>) {
    move_sprites(world, delta.unwrap_or(0.0));
    if let Some(delta) = delta {
        move_models(world, delta);
    }
    world.resource_mut::<FinishedAnimations>().0.clear();
}

/// Call this after giving a part of a model a new place while animations move
/// it. It then rests there.
pub fn placed(world: &mut World, entity: Entity) {
    let place = world.get::<Transform>(entity).copied();
    if let (Some(place), Some(mut rest)) = (place, world.get_mut::<blend::Rest>(entity)) {
        rest.0 = place;
    }
}

/// Ends a [`preview`]: everything is where it was before.
pub fn reset(world: &mut World) {
    world
        .run_system_cached(player::reset)
        .expect("only needs components that always exist");
    for mut playback in world.query::<&mut SpritePlayback>().iter_mut(world) {
        playback.restart();
    }
}

fn move_sprites(world: &mut World, delta: f32) {
    world
        .run_system_cached_with(sprite::advance, delta)
        .expect("only needs what the plugin adds");
}

fn move_models(world: &mut World, delta: f32) {
    world
        .run_system_cached_with(player::advance, delta)
        .expect("only needs what the plugin adds");
}
