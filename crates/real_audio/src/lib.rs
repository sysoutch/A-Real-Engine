//! Audio for Real Engine: sound effects, music and positional sound.
//!
//! ```no_run
//! use real_audio::{Audio, AudioListener, AudioSource, Falloff, Play, Sound, Synth};
//! use real_engine::prelude::*;
//!
//! fn setup(mut sounds: ResMut<Assets<Sound>>, mut audio: ResMut<Audio>, mut commands: Commands) {
//!     let coin = sounds.add(Synth::coin().into());
//!     audio.play(coin);
//!     audio.play_with(coin, Play { volume: 0.5, pitch_variation: 0.1, ..Play::default() });
//!
//!     commands.spawn((Camera::orthographic(10.0), AudioListener::two_d()));
//!     commands.spawn((
//!         Transform::from_xyz(4.0, 0.0, 0.0),
//!         AudioSource::looping(coin).with_falloff(Falloff::new(1.0, 12.0)),
//!     ));
//! }
//!
//! let mut app = App::new();
//! app.add_plugin(real_audio::plugin).add_systems(Stage::Startup, setup);
//! ```

mod audio;
mod device;
mod settings;
mod sound;
mod spatial;
#[cfg(any(test, target_arch = "wasm32"))]
// The tests use a few of its functions.
#[cfg_attr(test, allow(dead_code))]
mod stream;
mod synth;

pub use audio::{Audio, Music, Play, SoundId};
pub use settings::{AudioSettings, Group};
pub use sound::{Sound, SoundError};
pub use spatial::{AudioListener, AudioSource, Falloff};
pub use synth::{Synth, Wave};

use real_engine::prelude::*;

/// Adds [`Audio`], [`AudioSettings`] and `Assets<Sound>`.
///
/// The audio device opens on the first frame. Insert [`Audio::silent`] first
/// to never open one, for example in tests and tools.
pub fn plugin(app: &mut App) {
    app.world.init_resource::<Assets<Sound>>();
    app.world.init_resource::<AudioSettings>();
    app.world.init_resource::<Audio>();
    app.add_systems(Stage::PostUpdate, audio::sync_audio);
}
