//! 2D and 3D particles for Real Engine.
//!
//! ```no_run
//! use real_engine::prelude::*;
//! use real_particles::{presets, ParticleEmitter};
//!
//! fn setup(mut commands: Commands) {
//!     commands.spawn((
//!         ParticleEmitter::new(presets::fire()),
//!         Transform::from_xyz(0.0, 1.0, 0.0),
//!     ));
//! }
//!
//! let mut app = App::new();
//! app.add_plugin(real_particles::plugin);
//! app.add_systems(Stage::Startup, setup);
//! ```

mod emitter;
mod pictures;
pub mod presets;
mod settings;

pub use emitter::ParticleEmitter;
pub use pictures::{ParticlePictures, Picture};
pub use settings::{
    Blend, Burst, Curve, EmitterSettings, Flipbook, FlipbookPlay, Shape, Space, Span,
};

use emitter::Placement;
use real_engine::prelude::*;

/// Contains the system that clears and fills [`Billboards`]. To draw your own,
/// add them in [`Stage::PostUpdate`], `.after(ParticleSet)`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ParticleSet;

pub fn plugin(app: &mut App) {
    let pictures = ParticlePictures::new(&mut app.world.resource_mut());
    app.insert_resource(pictures);
    app.add_systems(
        Stage::PostUpdate,
        update_particles
            .in_set(ParticleSet)
            .after(EngineSet::Transforms),
    );
}

/// While this exists, finished emitters stay, for editors.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct KeepFinished;

/// Moves all particles on without running the game, for editors.
pub fn preview(world: &mut World, delta: f32) {
    world.init_resource::<KeepFinished>();
    world.resource_mut::<Time>().delta = delta;
    world
        .run_system_cached(update_particles)
        .expect("only needs what the plugin adds");
}

fn update_particles(
    mut commands: Commands,
    time: Res<Time>,
    pictures: Res<ParticlePictures>,
    keep: Option<Res<KeepFinished>>,
    mut billboards: ResMut<Billboards>,
    mut emitters: Query<(Entity, &mut ParticleEmitter, &GlobalTransform)>,
) {
    billboards.0.clear();
    for (entity, mut emitter, transform) in &mut emitters {
        // Simulating is not a change that editors or games care about.
        let emitter = emitter.bypass_change_detection();
        let placement = Placement::new(transform.0, emitter.settings.flat);
        emitter.update(time.delta, &placement, entity.to_bits());
        emitter.draw(&placement, &pictures, &mut billboards.0);
        let gone = emitter.settings.despawn_when_finished && emitter.is_finished();
        if gone && keep.is_none() {
            commands.entity(entity).despawn();
        }
    }
}
