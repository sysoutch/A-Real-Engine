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
pub mod presets;
mod settings;

pub use emitter::ParticleEmitter;
pub use settings::{
    Blend, Burst, Curve, EmitterSettings, Flipbook, FlipbookPlay, Shape, Space, Span,
};

use emitter::Placement;
use real_engine::prelude::*;

/// The soft round dot used by emitters without an image.
#[derive(Resource, Debug, Clone, Copy)]
pub struct DefaultParticleImage(pub Handle<Image>);

/// Contains the system that clears and fills [`Billboards`]. To draw your own,
/// add them in [`Stage::PostUpdate`], `.after(ParticleSet)`.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ParticleSet;

pub fn plugin(app: &mut App) {
    let dot = app.world.resource_mut::<Assets<Image>>().add(soft_dot(64));
    app.insert_resource(DefaultParticleImage(dot));
    app.add_systems(Stage::PostUpdate, update_particles.in_set(ParticleSet));
}

fn soft_dot(size: u32) -> Image {
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let offset = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
            let inside = (1.0 - offset.length_squared()).max(0.0);
            rgba.extend([255, 255, 255, (inside * inside * 255.0).round() as u8]);
        }
    }
    Image {
        width: size,
        height: size,
        rgba,
        nearest: false,
    }
}

fn update_particles(
    mut commands: Commands,
    time: Res<Time>,
    dot: Res<DefaultParticleImage>,
    mut billboards: ResMut<Billboards>,
    mut emitters: Query<(Entity, &mut ParticleEmitter)>,
    nodes: Query<(&Transform, Option<&ChildOf>)>,
) {
    billboards.0.clear();
    for (entity, mut emitter) in &mut emitters {
        // Simulating is not a change that editors or games care about.
        let emitter = emitter.bypass_change_detection();
        let placement = Placement::new(world_matrix(entity, &nodes), emitter.settings.flat);
        emitter.update(time.delta, &placement, entity.to_bits());
        emitter.draw(&placement, dot.0, &mut billboards.0);
        if emitter.settings.despawn_when_finished && emitter.is_finished() {
            commands.entity(entity).despawn();
        }
    }
}

/// Computed here because the engine's transform system is private, so this
/// system cannot ask to run after it.
fn world_matrix(entity: Entity, nodes: &Query<(&Transform, Option<&ChildOf>)>) -> Mat4 {
    let mut matrix = Mat4::IDENTITY;
    let mut next = Some(entity);
    while let Some((transform, parent)) = next.and_then(|entity| nodes.get(entity).ok()) {
        matrix = transform.matrix() * matrix;
        next = parent.map(|parent| parent.parent());
    }
    matrix
}
