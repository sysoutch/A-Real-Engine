//! Characters that swim where the water is deep.

use real_engine::prelude::*;
use real_engine::render::water_height;
use real_physics::{CharacterController, Dimension, Velocity};
use serde::{Deserialize, Serialize};

use super::{fall, half_size};

/// Lets a character swim in deep water. The velocity that its script sets moves it
/// there too: to the sides as when walking, and up and down for diving.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform, SwimState)]
#[serde(default)]
pub struct Swimming {
    /// The fastest it gets, in meters per second.
    pub speed: f32,
    /// How much of it is above the water when it floats, from 0 to 1.
    pub above: f32,
    /// Comes up by itself. Otherwise it stays as deep as it is.
    pub floats: bool,
}

impl Default for Swimming {
    fn default() -> Self {
        Self {
            speed: 3.2,
            above: 0.24,
            floats: true,
        }
    }
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct SwimState {
    pub swims: bool,
    /// From the surface down to the head. Below zero while the head is above it.
    pub depth: f32,
    /// It glides on, because water is slow.
    glide: Vec3,
}

/// Starts to swim when this much of it is in the water, and stands again when less is.
const DEEP: f32 = 0.66;
const SHALLOW: f32 = 0.55;
/// How fast water takes on a new speed, for each second.
const TAKES: f32 = 3.5;
/// How hard it is carried to the surface.
const LIFT: f32 = 3.0;
const FASTEST_LIFT: f32 = 1.6;
/// Strokes at the surface may leap out of the water, those further down not.
const NEAR: f32 = 0.35;
const LEAP: f32 = 3.0;

pub(super) fn swim(world: &mut World) {
    let mut all = world
        .query_filtered::<(Entity, &Swimming, Option<&Dimension>), With<CharacterController>>();
    let all: Vec<(Entity, Swimming)> = all
        .iter(world)
        .filter(|(.., dimension)| dimension != &Some(&Dimension::D2))
        .map(|(entity, swimming, _)| (entity, *swimming))
        .collect();
    let delta = world.resource::<Time>().fixed_delta;
    for (entity, swimming) in all {
        one(world, entity, &swimming, delta);
    }
}

fn one(world: &mut World, entity: Entity, swimming: &Swimming, delta: f32) {
    let Some(place) = world.get::<Transform>(entity).map(|it| it.translation) else {
        return;
    };
    let tall = half_size(world, entity).y * 2.0;
    let level = water_height(world, place);
    let feet = place.y - tall * 0.5;
    let wet = level.map_or(0.0, |level| (level - feet) / tall.max(0.01));
    let fall = fall(world, entity, delta);
    let Some(mut state) = world.get::<SwimState>(entity).copied() else {
        return;
    };
    let was = state.swims;
    state.swims = wet > if was { SHALLOW } else { DEEP };
    state.depth = level.map_or(0.0, |level| level - (feet + tall));
    if let (true, Some(mut velocity)) = (state.swims, world.get_mut::<Velocity>(entity)) {
        if !was {
            // Whoever falls in is slowed down at once.
            state.glide = velocity.linear * Vec3::new(1.0, 0.45, 1.0);
        }
        let want = velocity.linear;
        let takes = 1.0 - (-TAKES * delta).exp();
        let flat = want.with_y(0.0).clamp_length_max(swimming.speed);
        let glide = state.glide.with_y(0.0).lerp(flat, takes);
        // What is not the speed of the last step comes from a script.
        let mut up = state.glide.y;
        if was && (want.y - state.glide.y).abs() > 0.01 {
            let surface = wet < 1.0 - swimming.above + NEAR;
            let most = swimming.speed * if surface { LEAP } else { 1.0 };
            up = want.y.clamp(-swimming.speed, most);
        }
        let float = (wet - (1.0 - swimming.above)) * tall;
        let wish = match swimming.floats {
            true => (float * LIFT).clamp(-FASTEST_LIFT, FASTEST_LIFT),
            // Nobody floats above the water.
            false => (float * LIFT).clamp(-FASTEST_LIFT, 0.0),
        };
        up += (wish - up) * takes;
        state.glide = glide.with_y(up);
        velocity.linear = state.glide - fall;
    }
    if let Some(mut own) = world.get_mut::<SwimState>(entity) {
        own.set_if_neq(state);
    }
}
