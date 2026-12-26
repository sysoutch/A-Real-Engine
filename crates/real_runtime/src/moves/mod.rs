//! Swimming and climbing. Both change what a script wants its character to do,
//! the velocity that it sets in every step, so scripts that only walk need no change.

mod climb;
mod ride;
mod swim;

pub use climb::{ClimbState, Climbable, Climbing};
pub use ride::{get_off, ride, Mount, Riding};
pub use swim::{SwimState, Swimming};

use real_animation::{Animate, AnimationStates, Playback};
use real_engine::prelude::*;
use real_physics::{Collider, ColliderShape, PhysicsSet, RigidBody};
use real_scene::{Hint, Registry};
use real_script::ScriptApi;

use crate::limbs::below;

pub(crate) fn plugin(app: &mut App) {
    app.world
        .resource_mut::<Registry>()
        .register::<Swimming>("Swimming")
        .register::<Climbing>("Climbing")
        .register::<Climbable>("Climbable")
        .register::<Mount>("Mount")
        .hint("Swimming.speed", Hint::Range(0.1, 20.0))
        .hint("Swimming.above", Hint::Range(0.0, 1.0))
        .hint("Climbing.speed", Hint::Range(0.1, 20.0))
        .hint("Climbing.reach", Hint::Range(0.05, 2.0))
        .hint("Climbable.rungs", Hint::Range(0.0, 1.0))
        .hint("Mount.speed", Hint::Range(0.5, 40.0))
        .hint("Mount.faster", Hint::Range(0.1, 5.0))
        .hint("Mount.turn", Hint::Angle)
        .hint("Mount.jump", Hint::Range(0.0, 20.0));
    functions(&mut app.world.resource_mut());
    app.add_systems(
        Stage::FixedPost,
        (swim::swim, climb::climb, ride::steer)
            .chain()
            .after(PhysicsSet::Drive)
            .before(PhysicsSet::Step),
    );
    app.add_systems(Stage::FixedPost, ride::carry.after(PhysicsSet::Step))
        .add_systems(
            Stage::PreUpdate,
            ride::follow.after(PhysicsSet::Interpolate),
        );
    app.add_systems(
        Stage::PostUpdate,
        (tell, climb::face).before(Animate).before(PhysicsSet::Show),
    )
    .add_systems(
        Stage::PostUpdate,
        (climb::hold, ride::settle)
            .after(Animate)
            .after(PhysicsSet::Show)
            .before(crate::limbs::BendLimbs),
    );
}

/// From the middle of a character to its feet and to its side.
fn half_size(world: &World, entity: Entity) -> Vec2 {
    let scale = world
        .get::<Transform>(entity)
        .map_or(Vec3::ONE, |place| place.scale);
    let half = match world.get::<Collider>(entity).map(|it| &it.shape) {
        Some(ColliderShape::Box { size }) => Vec2::new(size.x.max(size.z), size.y) * 0.5,
        Some(ColliderShape::Sphere { radius }) => Vec2::splat(*radius),
        Some(ColliderShape::Capsule { radius, height }) => Vec2::new(*radius, height * 0.5),
        _ => Vec2::new(0.4, 0.9),
    };
    half * Vec2::new(scale.x, scale.y)
}

/// What gravity will add to a character in the next step.
fn fall(world: &World, entity: Entity, delta: f32) -> Vec3 {
    let gravity = world.resource::<real_physics::PhysicsSettings>().gravity_3d;
    let scale = world.get::<RigidBody>(entity);
    gravity * scale.map_or(1.0, |body| body.gravity_scale) * delta
}

/// The rules of [`AnimationStates`] can ask whether someone swims or climbs.
fn tell(
    movers: Query<(Option<&SwimState>, Option<&ClimbState>, Has<Riding>)>,
    mut shown: Query<(Entity, &mut Playback), With<AnimationStates>>,
    parents: Query<&ChildOf>,
) {
    for (entity, mut playback) in &mut shown {
        let above = std::iter::once(entity).chain(parents.iter_ancestors(entity));
        for (swims, climbs, rides) in above.filter_map(|at| movers.get(at).ok()) {
            if swims.is_none() && climbs.is_none() && !rides {
                continue;
            }
            playback.set("riding", rides as u32 as f32);
            if let Some(state) = swims {
                playback.set("swimming", state.swims as u32 as f32);
            }
            if let Some(state) = climbs {
                playback.set("climbing", state.climbs() as u32 as f32);
                playback.set("climb_speed", state.speed());
            }
        }
    }
}

fn functions(api: &mut ScriptApi) {
    api.get(
        "swimming",
        "Whether an object with `Swimming` is in water that is deep enough to swim. Its velocity then moves it up and down too",
        |world, entity| Ok(world.get::<SwimState>(entity).is_some_and(|it| it.swims)),
    )
    .get(
        "climbing",
        "Whether an object with `Climbing` holds on to something with `Climbable`",
        |world, entity| Ok(world.get::<ClimbState>(entity).is_some_and(|it| it.climbs())),
    )
    .get("riding", "What an object rides, or nil", |world, entity| {
        Ok(world.get::<Riding>(entity).map(|riding| riding.on))
    })
    .method(
        "ride",
        "animal",
        "Sits down on an object with `Mount`, such as a horse. The velocity that a script sets for the rider then moves the animal, until `get_off`",
        |world, entity, args| ride(world, entity, args.entity(0)?),
    )
    .method("get_off", "", "Ends what `ride` started, beside the animal", |world, entity, _| {
        get_off(world, entity);
        Ok(())
    });
}

#[cfg(test)]
mod tests;
